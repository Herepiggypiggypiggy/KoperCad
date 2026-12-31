//! Reads the project into the protection engine: which protective devices
//! there are, what each one is, and which device sits behind which, from
//! the netlist.
//!
//! Nothing here guesses silently. A value the project does not state is
//! either left unknown (the check then says nothing) or filled with a
//! stated default that is listed in [`ProjectDevice::assumed`], so the view
//! can show the designer what the analysis took for granted.
//!
//! Numbers come from properties on the device, else on its first part that
//! has them (the same convention as the calculation checks):
//!
//! | Key | Meaning |
//! | --- | --- |
//! | `rated_current_a` | rating `In` (a relay or motor breaker: top of its range) |
//! | `setting_a` | overload relay or motor breaker setting `Ir`, A |
//! | `breaking_capacity_ka` | `Icu`, kA |
//! | `trip_curve` | `B`, `C`, `D`, `K`, `Z` of a miniature breaker |
//! | `trip_factor` | instantaneous trip as a multiple of the rating (picks the curve letter when `trip_curve` is missing; sets the magnetic trip of a motor breaker) |
//! | `trip_class` | overload relay class: `10A`, `10`, `20`, `30` |
//! | `pre_arcing_i2t` | fuse melting energy, A²s (otherwise estimated) |
//! | `sccr_ka` | short-circuit current rating marked on the device, kA |
//! | `fuse_class` | UL fuse class (`J`, `CC`, `RK5`…), for SCCR combinations |
//! | `current_limiting` | breaker is a listed current-limiting type |
//! | `let_through` | limiter's let-through table for the SCCR credit: `rms A : peak A : A²s` points separated by `;` (maker data). The table must start at or below the rating of the device it protects and the credit stops at its last point |
//! | `withstand_peak_ka`, `withstand_i2t` | what the device withstands (peak kA, A²s), so a limiter ahead can raise its SCCR |
//!
//! The last three feed the limiter credit of the panel SCCR. They are the
//! designer's planning values from maker data, not a certified rating.
//! | `supply.short_circuit_ka` | project: prospective current at the supply, kA |
//!
//! Which devices are protective, and which side is the line side, follows
//! the symbol library (`iec/protection/…`, odd pins on the line side, IEC
//! 60445). A contactor between two protective devices (a motor starter) is
//! passed through, its pole pins pairing 1-2, 3-4, 5-6.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    DeviceId, Endpoint, Netlist, Project, Properties, SymbolId, SymbolInstance, SymbolRole, Value,
};

use super::coordination::{self, Finding, Node};
use super::curves::{Lsi, McbCurve, RelayClass, TripCurve};
use super::devices::{Device, LetThrough, MakerTables, Withstand};
use super::sccr::{self, Branch, Class, Component, Kind, Panel, Protector};
use super::selectivity::{Backup, Selectivity, Settings};

/// The project property for the prospective current at the supply, kA.
pub const SUPPLY_SHORT_CIRCUIT_KA: &str = "supply.short_circuit_ka";

/// Device property: breaker is a listed current-limiting type.
/// Device properties: series resistance and reactance in front of the device
/// (busbar, reactor), milliohm.
pub const BUSBAR_R_MOHM: &str = "busbar_r_mohm";
pub const BUSBAR_X_MOHM: &str = "busbar_x_mohm";
/// Catalogue data of a busbar system or trunking, milliohm per metre (on
/// the part), and its length on the device (`busbar_length_m`): used when
/// the totals above are not typed.
pub const BUSBAR_R_MOHM_PER_M: &str = "busbar_r_mohm_per_m";
pub const BUSBAR_X_MOHM_PER_M: &str = "busbar_x_mohm_per_m";
pub const BUSBAR_LENGTH_M: &str = "busbar_length_m";
pub const CURRENT_LIMITING: &str = "current_limiting";
/// Device property: UL fuse class.
pub const FUSE_CLASS: &str = "fuse_class";
/// Device property: let-through table, `rms A : peak A : A²s` points
/// separated by `;`.
pub const LET_THROUGH: &str = "let_through";
/// Device property: highest peak current the device withstands, kA.
pub const WITHSTAND_PEAK_KA: &str = "withstand_peak_ka";
/// Device property: highest let-through energy the device withstands, A²s.
pub const WITHSTAND_I2T: &str = "withstand_i2t";

/// Reads a let-through table written as `1000:800:5000; 6000:1500:20000`
/// (prospective rms A : peak A : A²s). Points are separated by `;`, fields
/// by `:`; a dot is the decimal mark.
pub fn parse_let_through(text: &str) -> Result<LetThrough, String> {
    let mut points = Vec::new();
    for chunk in text.split(';').map(str::trim).filter(|c| !c.is_empty()) {
        let nums: Vec<f64> = chunk
            .split(':')
            .map(|n| n.trim().parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|_| format!("\"{chunk}\" is not three numbers like 6000:1500:20000"))?;
        let [i, ip, e] = nums[..] else {
            return Err(format!(
                "\"{chunk}\" needs three numbers: rms A : peak A : A²s"
            ));
        };
        points.push((i, ip, e));
    }
    LetThrough::new(points).map_err(|e| format!("let-through table: {e}"))
}

/// A let-through table as [`parse_let_through`] reads it.
pub fn format_let_through(table: &LetThrough) -> String {
    table
        .points()
        .iter()
        .map(|(i, ip, e)| format!("{i}:{ip}:{e}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// `true` for a flag property that is set (`true`, `yes`, `1`).
fn flag(properties: &Properties, key: &str) -> bool {
    match properties.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Int(i)) => *i != 0,
        Some(Value::Text(t)) => matches!(
            t.trim().to_ascii_lowercase().as_str(),
            "true" | "yes" | "1" | "ja"
        ),
        _ => false,
    }
}

/// Device property: `electronic` (or `lsi`) marks a breaker whose trip unit
/// has settings of its own, read from the keys below instead of a curve
/// letter. Any of `tsd_s`, `isd`, `ii` or `tr_s` does the same.
pub const TRIP_UNIT: &str = "trip_unit";
/// Device properties of an electronic trip unit: long-time delay at six
/// times `Ir` (s), short-time pickup (multiple of `Ir`), short-time delay
/// (s), I²t ramp in the short-time zone, instantaneous pickup (multiple of
/// `Ir`, absent when off), opening time (s). `setting_a` is `Ir`.
pub const TR_S: &str = "tr_s";
pub const ISD: &str = "isd";
pub const TSD_S: &str = "tsd_s";
pub const I2T_RAMP: &str = "i2t_ramp";
pub const II: &str = "ii";
pub const OPENING_S: &str = "opening_s";
/// Device property: rated short-time withstand `Icw`, kA.
pub const ICW_KA: &str = "icw_ka";

/// Whether the device is a breaker with an electronic trip unit.
pub(crate) fn electronic_unit(project: &Project, id: DeviceId) -> bool {
    let unit = lookup(project, id, |p| text(p, TRIP_UNIT))
        .is_some_and(|t| matches!(t.to_ascii_lowercase().as_str(), "electronic" | "lsi"));
    unit || [TSD_S, ISD, II, TR_S]
        .iter()
        .any(|k| lookup(project, id, |p| number(p, k)).is_some())
}

/// The curve of an electronic trip unit from the device's settings, with
/// every default listed in `assumed`.
fn electronic_curve(
    project: &Project,
    id: DeviceId,
    rated: f64,
    assumed: &mut Vec<String>,
) -> Option<(TripCurve, bool)> {
    let num = |key: &str| lookup(project, id, |p| number(p, key));
    let ir_a = num("setting_a").filter(|a| *a > 0.0).unwrap_or_else(|| {
        assumed.push("setting not entered, set at the rated current".to_string());
        rated
    });
    let tr_s = num(TR_S).filter(|t| *t > 0.0).unwrap_or_else(|| {
        assumed.push("long-time delay tr_s not entered, 12 s at 6 times Ir assumed".to_string());
        12.0
    });
    let isd = num(ISD).filter(|m| *m > 0.0);
    let tsd_s = num(TSD_S).filter(|t| *t >= 0.0).unwrap_or_else(|| {
        if isd.is_some() {
            assumed.push("short-time delay tsd_s not entered, 0.1 s assumed".to_string());
        }
        0.1
    });
    let ii = num(II).filter(|m| *m > 0.0);
    if isd.is_none() && ii.is_none() {
        assumed.push("no short-time or instantaneous pickup: long-time zone only".to_string());
    }
    let opening_s = num(OPENING_S).filter(|t| *t > 0.0).unwrap_or(0.02);
    assumed.push(
        "electronic trip unit with typical tolerances (long-time 0.8-1.2 tr, pickups 0.9-1.1); enter the maker's curve for exact bands"
            .to_string(),
    );
    let settings = Lsi {
        ir_a,
        tr_s,
        isd,
        tsd_s,
        i2t_ramp: lookup(project, id, |p| flag(p, I2T_RAMP).then_some(())).is_some(),
        ii,
        opening_s,
    };
    match TripCurve::lsi(settings) {
        Ok(curve) => Some((curve, isd.is_some())),
        Err(e) => {
            assumed.push(format!("trip unit settings not usable: {e}"));
            None
        }
    }
}

/// What kind of protective device a symbol is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceType {
    /// Miniature breaker (also RCBO).
    Mcb,
    /// Fuse.
    Fuse,
    /// Motor protection breaker.
    MotorBreaker,
    /// Overload relay.
    OverloadRelay,
}

fn device_type(symbol: &SymbolInstance) -> Option<DeviceType> {
    let key = symbol.symbol.0.as_str();
    if !key.contains("/protection/") {
        return None;
    }
    let name = key.rsplit('/').next()?;
    if name.starts_with("mcb") || name.starts_with("rcbo") {
        Some(DeviceType::Mcb)
    } else if name.starts_with("fuse") {
        Some(DeviceType::Fuse)
    } else if name.starts_with("motor_protection_breaker") {
        Some(DeviceType::MotorBreaker)
    } else if name.starts_with("overload_relay") {
        Some(DeviceType::OverloadRelay)
    } else {
        None
    }
}

pub(crate) fn number(properties: &Properties, key: &str) -> Option<f64> {
    match properties.get(key)? {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Text(t) => t.trim().parse().ok(),
        Value::Bool(_) => None,
    }
}

pub(crate) fn text(properties: &Properties, key: &str) -> Option<String> {
    match properties.get(key)? {
        Value::Text(t) => Some(t.trim().to_string()),
        Value::Int(i) => Some(i.to_string()),
        Value::Float(f) => Some(f.to_string()),
        Value::Bool(_) => None,
    }
    .filter(|t| !t.is_empty())
}

/// A property of a device, else of its first part that has it.
pub(crate) fn lookup<T>(
    project: &Project,
    device: DeviceId,
    read: impl Fn(&Properties) -> Option<T>,
) -> Option<T> {
    let d = project.device(device)?;
    read(&d.properties).or_else(|| {
        d.parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| read(&p.properties))
    })
}

/// One protective device of the project, as the engine sees it.
#[derive(Debug, Clone)]
pub struct ProjectDevice {
    /// The model device.
    pub id: DeviceId,
    /// Its tag (`-Q1`).
    pub tag: String,
    /// What it is.
    pub kind: DeviceType,
    /// The engine's device: curve, breaking capacity.
    pub device: Device,
    /// What the analysis took for granted because the project does not
    /// say, in plain language.
    pub assumed: Vec<String>,
    /// Marked short-circuit rating, kA.
    pub sccr_ka: Option<f64>,
    /// Class for matching tested combinations and limiters.
    pub class: Class,
    /// Let-through table of a current limiter (planning data from the
    /// maker, entered by the designer).
    pub let_through: Option<LetThrough>,
    /// What the device itself withstands, for the limiter credit.
    pub withstand: Option<Withstand>,
    /// The trip has a short-time delay (an electronic unit with `isd`):
    /// selectivity behind it is by time, up to its `Icw`.
    pub short_time: bool,
    /// Devices directly behind it (indices into [`Study::devices`]).
    pub downstream: Vec<usize>,
    /// The cable to each device in `downstream` (same order).
    pub feeds: Vec<super::feeder::Segment>,
    /// The prospective current typed on the device (`ik_ka`), kA.
    pub typed_ik_ka: Option<f64>,
    /// Contactors and other pass-through power parts directly behind it:
    /// `(tag, marked SCCR kA)`.
    pub passes: Vec<(String, Option<f64>)>,
    /// The same contactors as ids (same order as `passes`).
    pub pass_ids: Vec<DeviceId>,
    /// Induction motors directly behind it (through contactors): they feed
    /// a fault back (IEC 60909-0 3.8).
    pub motors: Vec<MotorLoad>,
}

/// An induction motor behind a protective device.
#[derive(Debug, Clone, PartialEq)]
pub struct MotorLoad {
    pub tag: String,
    /// Rated current, A; `None` when the motor has none (it is then left
    /// out and listed).
    pub rated_a: Option<f64>,
    /// Locked-rotor current over rated current.
    pub ratio: f64,
    /// `true` when the ratio is the typical value, not the motor's own.
    pub ratio_assumed: bool,
}

fn motor_load(project: &Project, id: DeviceId) -> MotorLoad {
    let num = |key: &str| lookup(project, id, |p| number(p, key)).filter(|v| *v > 0.0);
    let ratio = num(super::plot::START_RATIO).or_else(|| num(super::plot::START_RATIO_ALT));
    MotorLoad {
        tag: project
            .device(id)
            .map_or_else(String::new, |d| d.tag.to_string()),
        rated_a: crate::calc_checks::rating_a(project, id).filter(|a| *a > 0.0),
        ratio: ratio.unwrap_or(super::plot::TYPICAL_START_RATIO),
        ratio_assumed: ratio.is_none(),
    }
}

/// The analysis of a pair of neighbouring protective devices of the project.
#[derive(Debug, Clone, PartialEq)]
pub struct StudyPair {
    /// Index of the upstream device in [`Study::devices`].
    pub upstream: usize,
    /// Index of the downstream device.
    pub downstream: usize,
    /// Selectivity between them.
    pub selectivity: Selectivity,
    /// Back-up protection of the downstream device.
    pub backup: Backup,
}

/// The chain analysis of a study.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StudyReport {
    /// Findings, each once however many chains it lies on.
    pub findings: Vec<Finding>,
    /// One entry per neighbouring pair.
    pub pairs: Vec<StudyPair>,
}

/// The protective devices of a project and how they sit behind each other.
#[derive(Debug, Clone, Default)]
pub struct Study {
    /// The devices, in tag order.
    pub devices: Vec<ProjectDevice>,
    /// Prospective short-circuit current at the supply, kA.
    pub supply_ka: Option<f64>,
    /// Smallest current the supply can deliver, kA, when stated
    /// (`supply.min_short_circuit_ka`).
    pub supply_min_ka: Option<f64>,
    /// Nominal line-to-line voltage of the feeder, V.
    pub voltage_v: f64,
    /// Disconnectors and main switches: not protective devices, but power
    /// components whose marked `sccr_ka` counts for the panel (tag, rating).
    pub switches: Vec<(String, Option<f64>)>,
}

fn read_device(project: &Project, id: DeviceId, kind: DeviceType) -> Option<ProjectDevice> {
    let d = project.device(id)?;
    let rated = crate::calc_checks::rating_a(project, id).filter(|a| *a > 0.0)?;
    let mut assumed = Vec::new();
    let num = |key: &str| lookup(project, id, |p| number(p, key));
    let txt = |key: &str| lookup(project, id, |p| text(p, key));
    let icu_ka = crate::calc_checks::breaking_ka(project, id);
    // An overload relay does not break a fault: no capacity to enter.
    if icu_ka.is_none() && kind != DeviceType::OverloadRelay {
        assumed.push("breaking capacity not entered, not checked".to_string());
    }
    let factor = num("trip_factor");
    let mut delayed = false;
    let curve = match kind {
        DeviceType::Mcb if electronic_unit(project, id) => {
            let (curve, short_time) = electronic_curve(project, id, rated, &mut assumed)?;
            delayed = short_time;
            curve
        }
        DeviceType::Mcb => {
            let letter = txt("trip_curve")
                .and_then(|t| McbCurve::parse(&t))
                .or_else(|| {
                    // The letter whose upper instantaneous limit is nearest.
                    factor.and_then(|f| {
                        [
                            McbCurve::Z,
                            McbCurve::B,
                            McbCurve::C,
                            McbCurve::K,
                            McbCurve::D,
                        ]
                        .into_iter()
                        .min_by(|a, b| {
                            let da = (a.instantaneous().hi - f).abs();
                            let db = (b.instantaneous().hi - f).abs();
                            da.total_cmp(&db)
                        })
                    })
                });
            let letter = letter.unwrap_or_else(|| {
                assumed.push("trip curve not entered, curve C assumed".to_string());
                McbCurve::C
            });
            // IEC 60898-1 guarantees only 0.1 s above the upper magnetic
            // limit; the drawn edges there (3 ms and 12 ms) are typical.
            assumed.push(
                "above the magnetic limit only 0.1 s is guaranteed; the 3 ms and 12 ms edges are typical, not guaranteed"
                    .to_string(),
            );
            TripCurve::mcb(rated, letter).ok()?
        }
        DeviceType::Fuse => {
            if num("pre_arcing_i2t").is_none() {
                assumed.push(
                    "gG fuse with estimated melting energy (enter the maker's I²t for accuracy)"
                        .to_string(),
                );
            }
            TripCurve::fuse_gg(rated, num("pre_arcing_i2t").filter(|e| *e > 0.0)).ok()?
        }
        DeviceType::OverloadRelay | DeviceType::MotorBreaker => {
            let ir = num("setting_a").filter(|a| *a > 0.0).unwrap_or_else(|| {
                assumed.push("setting not entered, set at the rated current".to_string());
                rated
            });
            let class = txt("trip_class")
                .and_then(|t| RelayClass::parse(&t))
                .unwrap_or_else(|| {
                    assumed.push("trip class not entered, class 10 assumed".to_string());
                    RelayClass::C10
                });
            if kind == DeviceType::OverloadRelay {
                TripCurve::overload_relay(ir, class).ok()?
            } else {
                let magnetic = factor.filter(|f| *f > 7.2).unwrap_or_else(|| {
                    assumed.push(
                        "magnetic trip not entered, 13 times the setting assumed".to_string(),
                    );
                    13.0
                });
                TripCurve::mpcb(ir, class, magnetic).ok()?
            }
        }
    };
    let tag = d.tag.to_string();
    // Maker tables name a device by its type, not its tag.
    let name = super::pairs::designation(project, id).unwrap_or_else(|| tag.clone());
    let mut device = Device::new(name, curve, icu_ka.unwrap_or(f64::INFINITY));
    if icu_ka.is_none() {
        device.icu_a = f64::INFINITY;
    }
    // The short-time withstand caps the current up to which a delayed trip
    // can be relied on. Only a unit with a delay needs it.
    if delayed {
        device.icw_a = num(ICW_KA).filter(|k| *k > 0.0).map(|k| k * 1000.0);
        if device.icw_a.is_none() {
            assumed.push(
                "short-time withstand icw_ka not entered: the delay is trusted at every current up to the fault current"
                    .to_string(),
            );
        }
    }
    let let_through = txt(LET_THROUGH).and_then(|t| match parse_let_through(&t) {
        Ok(table) => Some(table),
        Err(e) => {
            assumed.push(format!("let_through not read: {e}"));
            None
        }
    });
    let (peak, i2t) = (num(WITHSTAND_PEAK_KA), num(WITHSTAND_I2T));
    if peak.is_some() != i2t.is_some() {
        assumed
            .push("withstand needs both withstand_peak_ka and withstand_i2t, not used".to_string());
    }
    let withstand = peak
        .zip(i2t)
        .filter(|(p, e)| *p > 0.0 && *e > 0.0)
        .map(|(p, e)| Withstand {
            peak_a: p * 1000.0,
            i2t: e,
        });
    Some(ProjectDevice {
        short_time: delayed,
        id,
        tag,
        kind,
        device,
        assumed,
        // The marked rating, else the interrupting rating of a protective
        // device: the same order the Standards check and Calculations use.
        sccr_ka: num("sccr_ka")
            .filter(|k| *k > 0.0)
            .or(if kind == DeviceType::OverloadRelay {
                None
            } else {
                icu_ka
            }),
        class: match kind {
            DeviceType::Fuse => Class::Fuse(txt(FUSE_CLASS).unwrap_or_else(|| "gG".to_string())),
            _ if lookup(project, id, |p| flag(p, CURRENT_LIMITING).then_some(())).is_some() => {
                Class::LimitingBreaker
            }
            _ => Class::Breaker,
        },
        let_through,
        withstand,
        downstream: Vec::new(),
        feeds: Vec::new(),
        typed_ik_ka: num("ik_ka").filter(|k| *k > 0.0),
        passes: Vec::new(),
        pass_ids: Vec::new(),
        motors: Vec::new(),
    })
}

fn pin_number(symbol: &SymbolInstance, pin: usize) -> Option<u32> {
    symbol.pins.get(pin)?.name.trim().parse().ok()
}

impl Study {
    /// Reads the project.
    pub fn read(project: &Project, netlist: &Netlist) -> Study {
        let mut devices: Vec<ProjectDevice> = Vec::new();
        let mut index: BTreeMap<DeviceId, usize> = BTreeMap::new();
        // One symbol per device decides what the device is.
        let mut symbol_of: BTreeMap<DeviceId, &SymbolInstance> = BTreeMap::new();
        for s in project.symbols() {
            let SymbolRole::Device { device, .. } = s.role else {
                continue;
            };
            if let Some(kind) = device_type(s)
                && !index.contains_key(&device)
                && let Some(pd) = read_device(project, device, kind)
            {
                index.insert(device, devices.len());
                devices.push(pd);
                symbol_of.insert(device, s);
            }
        }
        // Tag order, natural.
        let mut order: Vec<usize> = (0..devices.len()).collect();
        order.sort_by(|&a, &b| novo_core::natural_cmp(&devices[a].tag, &devices[b].tag));
        let mut sorted: Vec<ProjectDevice> = order.iter().map(|&i| devices[i].clone()).collect();
        let mut index: BTreeMap<DeviceId, usize> = BTreeMap::new();
        for (i, d) in sorted.iter().enumerate() {
            index.insert(d.id, i);
        }
        for entry in &mut sorted {
            let id = entry.id;
            let Some(symbol) = symbol_of.get(&id) else {
                continue;
            };
            let (down, passes, feeds, motors) = downstream_of(project, netlist, symbol, id, &index);
            entry.downstream = down;
            entry.motors = motors.into_iter().map(|m| motor_load(project, m)).collect();
            entry.feeds = feeds;
            entry.pass_ids = passes.clone();
            entry.passes = passes
                .into_iter()
                .map(|d| {
                    let tag = project
                        .device(d)
                        .map_or_else(String::new, |x| x.tag.to_string());
                    (tag, lookup(project, d, |p| number(p, "sccr_ka")))
                })
                .collect();
        }
        // A motor belongs to the deepest protective device that feeds it
        // (a net can reach it past a downstream device too).
        let all: Vec<Vec<MotorLoad>> = sorted.iter().map(|d| d.motors.clone()).collect();
        for u in 0..sorted.len() {
            let mut below: BTreeSet<String> = BTreeSet::new();
            let mut stack: Vec<usize> = sorted[u].downstream.clone();
            let mut seen: BTreeSet<usize> = BTreeSet::new();
            while let Some(d) = stack.pop() {
                if d != u && seen.insert(d) {
                    below.extend(all[d].iter().map(|m| m.tag.clone()));
                    stack.extend(sorted[d].downstream.iter().copied());
                }
            }
            sorted[u].motors.retain(|m| !below.contains(&m.tag));
        }
        // A busbar or reactor in front of a device (`busbar_r_mohm`,
        // `busbar_x_mohm` on the device behind it) adds in series to the
        // run that feeds it.
        for u in 0..sorted.len() {
            for k in 0..sorted[u].downstream.len() {
                let d = sorted[u].downstream[k];
                let id = sorted[d].id;
                // Typed totals win; else the catalogue's per-metre values
                // times the length stated on the device.
                let length =
                    lookup(project, id, |p| number(p, BUSBAR_LENGTH_M)).filter(|l| *l > 0.0);
                let per_m = |total: &str, per: &str| {
                    lookup(project, id, |p| number(p, total))
                        .or_else(|| Some(lookup(project, id, |p| number(p, per))? * length?))
                };
                let (r, x) = (
                    per_m(BUSBAR_R_MOHM, BUSBAR_R_MOHM_PER_M),
                    per_m(BUSBAR_X_MOHM, BUSBAR_X_MOHM_PER_M),
                );
                if r.is_some() || x.is_some() {
                    let z = crate::calc::short_circuit::Impedance::new(
                        r.unwrap_or(0.0) / 1000.0,
                        x.unwrap_or(0.0) / 1000.0,
                    );
                    if let Some(seg) = sorted[u].feeds.get_mut(k) {
                        *seg = seg.with_series(z);
                    }
                }
            }
        }
        let mut switches: Vec<(String, Option<f64>)> = Vec::new();
        let mut seen_switch: BTreeSet<DeviceId> = BTreeSet::new();
        for symbol in project.symbols() {
            let SymbolRole::Device { device, .. } = symbol.role else {
                continue;
            };
            let key = symbol.symbol.0.as_str();
            let is_switch = key.contains("/switches/")
                && !key
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .starts_with("changeover");
            if is_switch && seen_switch.insert(device) {
                let tag = project
                    .device(device)
                    .map_or_else(String::new, |d| d.tag.to_string());
                switches.push((tag, lookup(project, device, |p| number(p, "sccr_ka"))));
            }
        }
        switches.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0));
        Study {
            devices: sorted,
            switches,
            supply_ka: number(&project.info().properties, SUPPLY_SHORT_CIRCUIT_KA)
                .filter(|k| *k > 0.0),
            supply_min_ka: number(
                &project.info().properties,
                crate::calc_checks::SUPPLY_MIN_SHORT_CIRCUIT_KA,
            )
            .filter(|k| *k > 0.0),
            voltage_v: crate::calc_checks::supply_voltage(project),
        }
    }

    /// The protective devices directly ahead of the primary of `symbol` (a
    /// transformer): those whose load-side pole (even pin number) sits on a
    /// net of a pin whose name starts with `1`, through switched poles
    /// (contactors, switches) on the way. Indices into [`Study::devices`].
    pub fn protecting(
        &self,
        project: &Project,
        netlist: &Netlist,
        symbol: &SymbolInstance,
    ) -> Vec<usize> {
        let index: BTreeMap<DeviceId, usize> = self
            .devices
            .iter()
            .enumerate()
            .map(|(i, d)| (d.id, i))
            .collect();
        let mut found: BTreeSet<usize> = BTreeSet::new();
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut work: Vec<Endpoint> = symbol
            .pins
            .iter()
            .enumerate()
            .filter(|(_, p)| p.name.starts_with('1'))
            .filter_map(|(i, _)| u16::try_from(i).ok().map(|i| Endpoint::pin(symbol.id, i)))
            .collect();
        let mut depth = 0;
        while !work.is_empty() && depth < 6 {
            depth += 1;
            let mut next = Vec::new();
            for end in work {
                let Some(net) = netlist.net_of(end) else {
                    continue;
                };
                if !seen.insert(net.0 as usize) {
                    continue;
                }
                for e in &netlist.net(net).endpoints {
                    let Endpoint::Pin { symbol: s2, pin } = *e else {
                        continue;
                    };
                    let Some(other) = project.symbol(s2) else {
                        continue;
                    };
                    let SymbolRole::Device { device: d2, .. } = other.role else {
                        continue;
                    };
                    if s2 == symbol.id {
                        continue;
                    }
                    let Some(n) = pin_number(other, pin as usize).filter(|n| n % 2 == 0) else {
                        continue;
                    };
                    if let Some(&i) = index.get(&d2) {
                        found.insert(i);
                    } else if device_type(other).is_none() {
                        let mate = other
                            .pins
                            .iter()
                            .position(|p| p.name.trim() == (n - 1).to_string());
                        if let Some(m) = mate.and_then(|m| u16::try_from(m).ok()) {
                            next.push(Endpoint::pin(s2, m));
                        }
                    }
                }
            }
            work = next;
        }
        found.into_iter().collect()
    }

    /// Whether any device is upstream of device `i`.
    pub fn has_upstream(&self, i: usize) -> bool {
        self.devices.iter().any(|d| d.downstream.contains(&i))
    }

    /// Every path from a device with nothing upstream down to a device with
    /// nothing behind it, as indices, upstream first. A device behind
    /// several upstream ones appears in a path for each.
    pub fn chains(&self) -> Vec<Vec<usize>> {
        let mut out = Vec::new();
        for root in (0..self.devices.len()).filter(|&i| !self.has_upstream(i)) {
            let mut path = vec![root];
            self.walk(&mut path, &mut out);
        }
        out
    }

    fn walk(&self, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        let last = *path.last().unwrap_or(&0);
        let next: Vec<usize> = self.devices[last]
            .downstream
            .iter()
            .copied()
            .filter(|n| !path.contains(n))
            .collect();
        if next.is_empty() {
            out.push(path.clone());
            return;
        }
        for n in next {
            path.push(n);
            self.walk(path, out);
            path.pop();
        }
    }

    /// The chain analysis over every path, each finding once. The fault
    /// current at each device is the one of [`Study::points`]: the supply's
    /// less the cable impedance on the way, the device's own typed `ik_ka`
    /// where there is one.
    pub fn report(&self, tables: &MakerTables, settings: &Settings) -> StudyReport {
        // Tables tested at another voltage than the feeder's do not apply.
        let tables = &tables.at_voltage(self.voltage_v);
        let points = self.points();
        let mut merged = StudyReport::default();
        let mut seen_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut seen_findings: BTreeSet<(String, String)> = BTreeSet::new();
        for path in self.chains() {
            let nodes: Vec<Node> = path
                .iter()
                .map(|&i| Node {
                    label: self.devices[i].tag.clone(),
                    device: self.devices[i].device.clone(),
                    ik_max_a: points[i].max_ka.map_or(f64::NAN, |k| k * 1000.0),
                    ik_min_a: None,
                    conductor: None,
                    max_disconnect_s: None,
                })
                .collect();
            let r = coordination::analyse_chain(&nodes, tables, settings);
            for f in r.findings {
                if seen_findings.insert((f.rule.key().to_string(), f.message.clone())) {
                    merged.findings.push(f);
                }
            }
            for p in r.pairs {
                let key = (path[p.upstream], path[p.upstream + 1]);
                if seen_pairs.insert(key) {
                    merged.pairs.push(StudyPair {
                        upstream: key.0,
                        downstream: key.1,
                        selectivity: p.selectivity,
                        backup: p.backup,
                    });
                }
            }
        }
        merged
    }

    /// The panel's power circuit for the SCCR analysis: protective devices
    /// nest as the chains do, the contactors between them are components of
    /// the branch they hang on. Devices with a marked `sccr_ka` use it, the
    /// others the default for their kind.
    pub fn sccr_panel(&self, name: &str) -> Panel {
        let mut root = Branch {
            name: name.to_string(),
            ..Default::default()
        };
        let roots: Vec<usize> = (0..self.devices.len())
            .filter(|&i| !self.has_upstream(i))
            .collect();
        let mut placed: BTreeSet<usize> = BTreeSet::new();
        for r in roots {
            if let Some(b) = self.branch(r, &mut placed) {
                root.branches.push(b);
            }
        }
        for (tag, sccr) in &self.switches {
            root.components
                .push(Component::new(tag.clone(), Kind::Switch, *sccr));
        }
        Panel {
            name: name.to_string(),
            root,
            available_ka: self.supply_ka,
        }
    }

    fn branch(&self, i: usize, placed: &mut BTreeSet<usize>) -> Option<Branch> {
        if !placed.insert(i) {
            return None;
        }
        let d = &self.devices[i];
        let kind = match d.kind {
            DeviceType::Fuse => Kind::FuseHolder,
            DeviceType::OverloadRelay => Kind::OverloadRelay,
            DeviceType::Mcb | DeviceType::MotorBreaker => Kind::CircuitBreaker,
        };
        let mut branch = Branch {
            name: d.tag.clone(),
            protector: Some(Protector {
                component: Component {
                    withstand: d.withstand,
                    ..Component::new(d.tag.clone(), kind, d.sccr_ka)
                },
                class: d.class.clone(),
                rating_a: d.device.rated_a(),
                let_through: d.let_through.clone(),
            }),
            ..Default::default()
        };
        for (tag, sccr) in &d.passes {
            branch
                .components
                .push(Component::new(tag.clone(), Kind::MotorController, *sccr));
        }
        for &n in &d.downstream {
            if let Some(b) = self.branch(n, placed) {
                branch.branches.push(b);
            }
        }
        Some(branch)
    }

    /// The SCCR of the panel read from the project.
    pub fn sccr(&self, name: &str) -> sccr::Report {
        sccr::analyse(&self.sccr_panel(name))
    }
}

/// The protective devices directly behind `symbol` (through its load-side
/// pins, odd-even pole pass-through of other devices) and the pass-through
/// devices met on the way.
fn downstream_of(
    project: &Project,
    netlist: &Netlist,
    symbol: &SymbolInstance,
    device: DeviceId,
    index: &BTreeMap<DeviceId, usize>,
) -> (
    Vec<usize>,
    Vec<DeviceId>,
    Vec<super::feeder::Segment>,
    Vec<DeviceId>,
) {
    let mut motors: BTreeSet<DeviceId> = BTreeSet::new();
    let mut found: BTreeMap<usize, Vec<Vec<super::feeder::Hop>>> = BTreeMap::new();
    let mut passes: BTreeSet<DeviceId> = BTreeSet::new();
    let mut seen_nets: BTreeSet<usize> = BTreeSet::new();
    // (symbol, pin) pairs to start from.
    let mut work: Vec<(Endpoint, SymbolId, Vec<super::feeder::Hop>)> = Vec::new();
    for pin in 0..symbol.pins.len() {
        if pin_number(symbol, pin).is_some_and(|n| n % 2 == 0)
            && let Ok(p) = u16::try_from(pin)
        {
            work.push((Endpoint::pin(symbol.id, p), symbol.id, Vec::new()));
        }
    }
    let mut depth = 0;
    while !work.is_empty() && depth < 6 {
        depth += 1;
        let mut next: Vec<(Endpoint, SymbolId, Vec<super::feeder::Hop>)> = Vec::new();
        for (end, here, hops) in work {
            let Some(net) = netlist.net_of(end) else {
                continue;
            };
            if !seen_nets.insert(net.0 as usize) {
                continue;
            }
            for e in &netlist.net(net).endpoints {
                let Endpoint::Pin { symbol: s2, pin } = *e else {
                    continue;
                };
                let Some(other) = project.symbol(s2) else {
                    continue;
                };
                let SymbolRole::Device { device: d2, .. } = other.role else {
                    continue;
                };
                if d2 == device {
                    continue;
                }
                if is_induction_motor(other) {
                    motors.insert(d2);
                    continue;
                }
                let Some(n) = pin_number(other, pin as usize).filter(|n| n % 2 == 1) else {
                    continue;
                };
                let mut path = hops.clone();
                path.push((net.0, here, s2));
                if let Some(&i) = index.get(&d2) {
                    found.entry(i).or_default().push(path);
                } else if device_type(other).is_none() {
                    // A pole: 1-2, 3-4, 5-6.
                    let mate = other
                        .pins
                        .iter()
                        .position(|p| p.name.trim() == (n + 1).to_string());
                    if let Some(m) = mate.and_then(|m| u16::try_from(m).ok()) {
                        passes.insert(d2);
                        next.push((Endpoint::pin(s2, m), s2, path));
                    }
                }
            }
        }
        work = next;
    }
    let mut down = Vec::new();
    let mut feeds = Vec::new();
    for (i, paths) in found {
        down.push(i);
        feeds.push(super::feeder::segment(project, netlist, &paths));
    }
    (
        down,
        passes.into_iter().collect(),
        feeds,
        motors.into_iter().collect(),
    )
}

/// A three-phase or single-phase induction motor symbol (not a DC machine
/// or generator): it feeds a fault back for a short time.
fn is_induction_motor(symbol: &SymbolInstance) -> bool {
    let key = symbol.symbol.0.as_str();
    let Some(name) = key.rsplit('/').next() else {
        return false;
    };
    key.contains("/motors/") && name.starts_with("motor_") && !name.contains("dc")
}
