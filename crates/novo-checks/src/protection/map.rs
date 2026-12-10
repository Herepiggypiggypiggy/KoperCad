//! The selectivity map of a whole project and the coordination row of each
//! motor starter.
//!
//! The map answers "which upstream device may trip for a fault behind which
//! downstream one" for **every** pair on a chain, not only neighbours, with
//! the fault current at the downstream device (the per-device Ik of
//! [`Study::points`]) next to the limit up to which the pair is selective.
//! A pair that loses selectivity below that current is either carried by
//! cascading (the upstream device helps the downstream one break, both trip,
//! by design) or is a gap (both may trip and nothing says the downstream
//! device survives).
//!
//! Basis, said honestly: a limit comes from the generic time-current bands
//! and let-through energy (a conservative envelope, [`Basis::Curves`] and
//! [`Basis::CurvesAndEnergy`]) unless the maker's table is loaded
//! ([`Basis::MakerTable`]). Only the table is a proof.
//!
//! The starter row compares what a motor starter must reach (coordination
//! type 1 or 2 of IEC 60947-4-1, project key `coordination.required_type`,
//! default 2) with what the maker states for the combination of short-circuit
//! protective device and contactor (`coordination_type`, `coordination_ka`
//! on the contactor or the protective device, or on their parts). Nothing
//! stated means "no maker data", never a pass.

use std::collections::BTreeSet;

use novo_core::{DeviceId, Project};

use super::devices::MakerTables;
use super::model::{DeviceType, Study, lookup, number};
use super::selectivity::{self, Backup, Basis, Selectivity, Settings, Verdict};

/// Device key: coordination type the maker states for the starter (1 or 2).
pub const COORDINATION_TYPE: &str = "coordination_type";
/// Device key: short-circuit current up to which that type is tested, kA.
pub const COORDINATION_KA: &str = "coordination_ka";
/// Device key: voltage the type is tested at, V.
pub const COORDINATION_VOLTAGE_V: &str = "coordination_voltage_v";
/// Project key: the type every starter must reach (1 or 2).
pub const REQUIRED_TYPE: &str = "coordination.required_type";

/// What a pair of the map looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellClass {
    /// Selective over the whole current the fault can reach.
    Selective,
    /// Not selective above the limit, but the upstream device covers the
    /// downstream one as back-up: both trip there on purpose.
    Cascading,
    /// Not selective above the limit and no back-up covers it.
    Gap,
    /// Not selective at any current.
    Never,
}

/// One pair of the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// Index of the upstream device in [`Study::devices`].
    pub upstream: usize,
    /// Index of the downstream device.
    pub downstream: usize,
    /// The two are neighbours (nothing between them).
    pub adjacent: bool,
    pub selectivity: Selectivity,
    pub backup: Backup,
    /// Fault current at the downstream device, kA.
    pub ik_ka: Option<f64>,
    /// The analysis ran up to the downstream breaking capacity because no
    /// fault current is known there.
    pub ik_assumed: bool,
    /// The limit the maker's table states for the pair, kA (not for `T`).
    pub table_limit_ka: Option<f64>,
    pub class: CellClass,
    /// The upstream device has a short-time delay: where the pair is
    /// selective it is by time, up to the upstream `Icw`.
    pub by_delay: bool,
    /// That `Icw` of the upstream device, kA, when entered.
    pub icw_ka: Option<f64>,
    /// The maker's tables for the pair are all tested at a lower voltage
    /// than the feeder's (the highest tested, V): they do not apply and
    /// the cell is an estimate.
    pub table_below_v: Option<f64>,
}

impl Cell {
    /// Limit of selectivity, kA.
    pub fn limit_ka(&self) -> f64 {
        self.selectivity.limit_a / 1000.0
    }

    /// Selective, but the limit is within 5 % of the fault current: a pass
    /// with no margin (a swapped breaker or a stiffer supply turns it).
    pub fn is_tight(&self) -> bool {
        let stated = self.table_limit_ka.unwrap_or_else(|| self.limit_ka());
        self.class == CellClass::Selective
            && self.ik_ka.is_some_and(|k| stated < k * 1.05)
            && (self.table_limit_ka.is_some() || self.selectivity.verdict != Verdict::Total)
    }

    /// Whether the numbers rest on generic bands, not a maker's table.
    pub fn is_estimate(&self) -> bool {
        self.selectivity.basis != Basis::MakerTable
    }
}

/// The map: every pair along every chain.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SelectivityMap {
    pub cells: Vec<Cell>,
}

impl SelectivityMap {
    /// Builds the map for a study.
    pub fn build(study: &Study, tables: &MakerTables, settings: &Settings) -> SelectivityMap {
        let all = tables;
        let resolved = tables.at_voltage(study.voltage_v);
        let tables = &resolved;
        let points = study.points();
        let mut cells = Vec::new();
        let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
        for up in 0..study.devices.len() {
            // Every device behind `up`, nearest first.
            let mut frontier: Vec<usize> = study.devices[up].downstream.clone();
            let mut adjacent = true;
            let mut visited: BTreeSet<usize> = BTreeSet::new();
            visited.insert(up);
            while !frontier.is_empty() {
                let mut next = Vec::new();
                for down in frontier {
                    if !visited.insert(down) {
                        continue;
                    }
                    if seen.insert((up, down)) {
                        let mut c = cell(study, &points, up, down, adjacent, tables, settings);
                        c.table_below_v = all.tested_below(
                            &study.devices[up].device.name,
                            &study.devices[down].device.name,
                            study.voltage_v,
                        );
                        cells.push(c);
                    }
                    next.extend(study.devices[down].downstream.iter().copied());
                }
                frontier = next;
                adjacent = false;
            }
        }
        SelectivityMap { cells }
    }

    /// The cell of a pair.
    pub fn get(&self, upstream: usize, downstream: usize) -> Option<&Cell> {
        self.cells
            .iter()
            .find(|c| c.upstream == upstream && c.downstream == downstream)
    }

    /// Devices that have something behind them, in study order.
    pub fn rows(&self) -> Vec<usize> {
        let set: BTreeSet<usize> = self.cells.iter().map(|c| c.upstream).collect();
        set.into_iter().collect()
    }

    /// Devices that have something in front of them, in study order.
    pub fn columns(&self) -> Vec<usize> {
        let set: BTreeSet<usize> = self.cells.iter().map(|c| c.downstream).collect();
        set.into_iter().collect()
    }

    /// Counts of each class, for the summary line.
    pub fn count(&self, class: CellClass) -> usize {
        self.cells.iter().filter(|c| c.class == class).count()
    }
}

fn cell(
    study: &Study,
    points: &[super::feeder::Point],
    up: usize,
    down: usize,
    adjacent: bool,
    tables: &MakerTables,
    settings: &Settings,
) -> Cell {
    let (u, d) = (&study.devices[up].device, &study.devices[down].device);
    let known = points[down].max_ka.filter(|k| k.is_finite() && *k > 0.0);
    let (ik_a, assumed) = match known {
        Some(k) => (k * 1000.0, false),
        None if d.icu_a.is_finite() => (d.icu_a, true),
        None => (f64::NAN, true),
    };
    let sel = selectivity::analyse(u, d, ik_a, tables, settings);
    let backup = selectivity::backup(u, d, ik_a, tables);
    let lost = ik_a.is_finite() && sel.limit_a < ik_a * (1.0 - 1e-9);
    let class = if !lost {
        CellClass::Selective
    } else if sel.verdict == Verdict::None {
        CellClass::Never
    } else if matches!(backup, Backup::Covered(_)) {
        CellClass::Cascading
    } else {
        CellClass::Gap
    };
    // A pair that is never selective but covered by back-up is cascading too.
    let class = if class == CellClass::Never && matches!(backup, Backup::Covered(_)) {
        CellClass::Cascading
    } else {
        class
    };
    Cell {
        upstream: up,
        downstream: down,
        adjacent,
        selectivity: sel,
        backup,
        ik_ka: known,
        ik_assumed: assumed,
        table_limit_ka: tables
            .row(&u.name, &d.name)
            .and_then(|r| match r.selectivity {
                Some(super::devices::Limit::Amps(a)) => Some(a / 1000.0),
                _ => None,
            }),
        class,
        by_delay: study.devices[up].short_time,
        icw_ka: u.icw_a.map(|a| a / 1000.0),
        table_below_v: None,
    }
}

// ---------------------------------------------------------------- starters

/// What the maker states for a starter.
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    /// Coordination type, 1 or 2.
    pub kind: u8,
    /// Tested up to, kA, when stated.
    pub ka: Option<f64>,
    /// Tested at this voltage, V, when stated.
    pub volts: Option<f64>,
    /// Tags of the devices the statement was read from.
    pub from: Vec<String>,
    /// Read from a maker's table row for this exact protective device and
    /// contactor (not a general statement on one of the parts).
    pub exact: bool,
}

/// How a starter stands against what it must reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarterVerdict {
    /// The stated type reaches the need at the stated current.
    Meets,
    /// The stated type is lower than needed.
    TypeTooLow,
    /// The stated type is enough but only tested up to a current below the
    /// fault current at the starter.
    BelowIk,
    /// Tested at a voltage below the circuit's.
    BelowVoltage,
    /// The maker's table lists the contactor but not with this protective
    /// device.
    NotInTable,
    /// The maker states nothing for this combination.
    NoData,
}

/// The coordination row of one motor feeder.
#[derive(Debug, Clone, PartialEq)]
pub struct StarterRow {
    /// Index of the short-circuit protective device in [`Study::devices`].
    pub scpd: usize,
    pub scpd_tag: String,
    /// Contactors and relays between it and the motors.
    pub parts: Vec<String>,
    /// The motors fed.
    pub motors: Vec<String>,
    /// Fault current at the protective device, kA.
    pub ik_ka: Option<f64>,
    /// Circuit voltage, V.
    pub voltage_v: f64,
    /// Type to reach.
    pub needed: u8,
    /// `needed` is the default, nothing in the project says it.
    pub needed_assumed: bool,
    pub claim: Option<Claim>,
    /// The maker's table lists the contactor, but not with this protective
    /// device: the combination is not coordinated as far as the table says.
    pub not_in_table: bool,
    pub verdict: StarterVerdict,
    /// Devices behind the row's protective device whose symbols carry the
    /// finding (the contactors), for locating it.
    pub devices: Vec<DeviceId>,
}

impl StarterRow {
    /// One sentence for a list or a problem.
    pub fn text(&self) -> String {
        let motors = if self.motors.is_empty() {
            String::new()
        } else {
            format!(" for {}", self.motors.join(", "))
        };
        let want = format!(
            "type {} needed{}",
            self.needed,
            if self.needed_assumed {
                " (default)"
            } else {
                ""
            }
        );
        let at = self
            .ik_ka
            .map_or(String::new(), |k| format!(" at {} kA", trim(k)));
        match (&self.claim, self.verdict) {
            (Some(c), StarterVerdict::TypeTooLow) => format!(
                "Starter {}{motors}: the maker states coordination type {}, {want}{at}",
                self.scpd_tag, c.kind
            ),
            (Some(c), StarterVerdict::BelowIk) => format!(
                "Starter {}{motors}: type {} is tested only up to {} kA, the fault current here is {} kA",
                self.scpd_tag,
                c.kind,
                c.ka.map_or("?".into(), trim),
                self.ik_ka.map_or("?".into(), trim)
            ),
            (Some(c), StarterVerdict::BelowVoltage) => format!(
                "Starter {}{motors}: type {} is tested at {} V, the circuit is {} V",
                self.scpd_tag,
                c.kind,
                c.volts.map_or("?".into(), trim),
                trim(self.voltage_v)
            ),
            (Some(c), _) => format!(
                "Starter {}{motors}: coordination type {} stated, {want}{at}",
                self.scpd_tag, c.kind
            ),
            (None, _) if self.not_in_table => format!(
                "Starter {}{motors}: the maker's table has no row for this protective device with {}, {want}{at}",
                self.scpd_tag,
                self.parts.join(", ")
            ),
            (None, _) => format!(
                "Starter {}{motors}: no coordination type stated by the maker, {want}{at}",
                self.scpd_tag
            ),
        }
    }
}

fn trim(x: f64) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// One row per short-circuit protective device that feeds a motor through
/// contactors (and relays).
pub fn starter_rows(study: &Study, project: &Project, tables: &MakerTables) -> Vec<StarterRow> {
    let resolved = tables.at_voltage(study.voltage_v);
    let tables = &resolved;
    let points = study.points();
    let (needed, assumed) = required_type(project);
    let mut rows = Vec::new();
    for (i, d) in study.devices.iter().enumerate() {
        if d.kind == DeviceType::OverloadRelay {
            continue;
        }
        // Walk through relays: the motors behind them are this device's.
        let mut motors: Vec<String> = d.motors.iter().map(|m| m.tag.clone()).collect();
        let mut parts: Vec<String> = d.passes.iter().map(|(t, _)| t.clone()).collect();
        let mut ids: Vec<DeviceId> = d.pass_ids.clone();
        let mut relays: Vec<usize> = Vec::new();
        let mut stack: Vec<usize> = d.downstream.clone();
        while let Some(r) = stack.pop() {
            let rd = &study.devices[r];
            if rd.kind != DeviceType::OverloadRelay || relays.contains(&r) {
                continue;
            }
            relays.push(r);
            parts.push(rd.tag.clone());
            ids.push(rd.id);
            parts.extend(rd.passes.iter().map(|(t, _)| t.clone()));
            ids.extend(rd.pass_ids.iter().copied());
            motors.extend(rd.motors.iter().map(|m| m.tag.clone()));
            stack.extend(rd.downstream.iter().copied());
        }
        if motors.is_empty() || ids.is_empty() {
            continue;
        }
        motors.sort();
        motors.dedup();
        parts.sort();
        parts.dedup();
        // A maker's row for this exact protective device and contactor is
        // the claim. A contactor with rows for other protective devices only
        // is not coordinated with this one as far as the maker says.
        let scpd_name = d.device.name.clone();
        let mut exact: Vec<(u8, Option<f64>, Option<f64>, String)> = Vec::new();
        let mut elsewhere = false;
        for &id in &ids {
            let tag = project
                .device(id)
                .map_or_else(String::new, |x| x.tag.to_string());
            let name = super::pairs::designation(project, id).unwrap_or_else(|| tag.clone());
            if let Some(r) = tables.coordination(&scpd_name, &name) {
                exact.push((r.kind, r.ka, r.volts, tag));
            } else if tables.knows_contactor(&name) {
                elsewhere = true;
            }
        }
        // The combination is as good as the weakest statement.
        let mut kind: Option<u8> = None;
        let mut ka: Option<f64> = None;
        let mut volts: Option<f64> = None;
        let mut from = Vec::new();
        for &id in std::iter::once(&d.id).chain(ids.iter()) {
            let Some(t) = lookup(project, id, |p| number(p, COORDINATION_TYPE)) else {
                continue;
            };
            let t = t.round() as i64;
            if !(1..=2).contains(&t) {
                continue;
            }
            let t = t as u8;
            kind = Some(kind.map_or(t, |k| k.min(t)));
            if let Some(k) =
                lookup(project, id, |p| number(p, COORDINATION_KA)).filter(|k| *k > 0.0)
            {
                ka = Some(ka.map_or(k, |a: f64| a.min(k)));
            }
            if let Some(v) =
                lookup(project, id, |p| number(p, COORDINATION_VOLTAGE_V)).filter(|v| *v > 0.0)
            {
                volts = Some(volts.map_or(v, |a: f64| a.min(v)));
            }
            if let Some(dev) = project.device(id) {
                from.push(dev.tag.to_string());
            }
        }
        let ik = points[i].max_ka;
        let is_exact = !exact.is_empty();
        if is_exact {
            kind = exact.iter().map(|e| e.0).min();
            ka = exact
                .iter()
                .filter_map(|e| e.1)
                .fold(None, |a: Option<f64>, k| Some(a.map_or(k, |x| x.min(k))));
            // The weakest tested voltage of the rows counts.
            for v in exact.iter().filter_map(|e| e.2) {
                volts = Some(volts.map_or(v, |a: f64| a.min(v)));
            }
            from = exact.iter().map(|e| e.3.clone()).collect();
        } else if elsewhere {
            kind = None;
        }
        let claim = kind.map(|kind| Claim {
            kind,
            ka,
            volts,
            from,
            exact: is_exact,
        });
        let verdict = match &claim {
            None if elsewhere && !is_exact => StarterVerdict::NotInTable,
            None => StarterVerdict::NoData,
            Some(c) if c.kind < needed => StarterVerdict::TypeTooLow,
            Some(c) if c.volts.is_some_and(|v| v + 1e-9 < study.voltage_v) => {
                StarterVerdict::BelowVoltage
            }
            Some(c) => match (c.ka, ik) {
                (Some(t), Some(k)) if t + 1e-9 < k => StarterVerdict::BelowIk,
                _ => StarterVerdict::Meets,
            },
        };
        rows.push(StarterRow {
            scpd: i,
            scpd_tag: d.tag.clone(),
            parts,
            motors,
            ik_ka: ik,
            voltage_v: study.voltage_v,
            needed,
            needed_assumed: assumed,
            claim,
            not_in_table: elsewhere && !is_exact,
            verdict,
            devices: ids,
        });
    }
    rows
}

/// The type every starter must reach: the project's, else 2.
pub fn required_type(project: &Project) -> (u8, bool) {
    let stated = project
        .info()
        .properties
        .get(REQUIRED_TYPE)
        .and_then(|v| match v {
            novo_core::Value::Int(i) => Some(*i as f64),
            novo_core::Value::Float(f) => Some(*f),
            novo_core::Value::Text(t) => t.trim().parse().ok(),
            novo_core::Value::Bool(_) => None,
        })
        .map(|x| x.round() as i64)
        .filter(|t| (1..=2).contains(t));
    match stated {
        Some(t) => (t as u8, false),
        None => (2, true),
    }
}
