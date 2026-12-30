//! The load balance of the whole site: what every feeder carries, what each board draws from its
//! supply, and whether the site supply is large enough.
//!
//! Demand is the rated running current of each load times its simultaneity factor. A board's
//! demand is the sum of its outgoing feeders expressed as apparent power, so a 24 V feeder and a
//! 400 V feeder add up. Losses in control power supplies are not counted. The start figure is the
//! demand with the one load whose start adds most current added on top.

use std::collections::BTreeSet;

use super::{Ratings, fed_from, power_of, power_ports, tag};
use crate::interface::{CurrentKind, Direction, PowerSpec};
use crate::model::{InstanceId, Severity, Site};

/// What one load takes from a feeder.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadLine {
    pub instance: InstanceId,
    pub tag: String,
    pub name: String,
    pub rated_a: f64,
    pub simultaneity: f64,
    /// Demand current: rated current times simultaneity.
    pub demand_a: f64,
    /// Current the start adds above the running current.
    pub start_extra_a: f64,
}

/// One outgoing feeder port of a board.
#[derive(Debug, Clone, PartialEq)]
pub struct Feeder {
    pub port: String,
    pub name: String,
    pub voltage_v: f64,
    pub phases: u8,
    pub current: CurrentKind,
    pub capacity_a: f64,
    pub connected_a: f64,
    pub demand_a: f64,
    pub start_a: f64,
    pub loads: Vec<LoadLine>,
}

impl Feeder {
    /// Demand as a share of capacity, 0 to 1 and above.
    pub fn utilisation(&self) -> f64 {
        if self.capacity_a > 0.0 {
            self.demand_a / self.capacity_a
        } else {
            0.0
        }
    }
    pub fn demand_kva(&self) -> f64 {
        kva(self.voltage_v, self.phases, self.current, self.demand_a)
    }
}

/// A board: any machine with an outgoing power port.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub instance: InstanceId,
    pub tag: String,
    pub name: String,
    pub feeders: Vec<Feeder>,
    pub demand_kva: f64,
    /// The demand as current at the board's own supply.
    pub incomer_a: f64,
    pub incomer_rated_a: Option<f64>,
    /// The board that feeds this one.
    pub fed_by: Option<InstanceId>,
}

/// One thing the engineer should look at.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoadBalance {
    pub boards: Vec<Board>,
    /// Demand of everything that draws from the site's supply.
    pub site_kva: f64,
    /// The same as current at the site voltage.
    pub site_a: f64,
    /// Share of the transformer used, when the transformer size is known.
    pub transformer_share: Option<f64>,
    /// Machines that need power and have no feeder, and are not where the mains comes in.
    pub unfed: Vec<InstanceId>,
    pub notes: Vec<Note>,
}

fn kva(voltage: f64, phases: u8, current: CurrentKind, amps: f64) -> f64 {
    let k = if phases == 3 && current == CurrentKind::Ac {
        3f64.sqrt()
    } else {
        1.0
    };
    k * voltage * amps / 1000.0
}

fn amps(voltage: f64, phases: u8, current: CurrentKind, kva_v: f64) -> f64 {
    let one = kva(voltage, phases, current, 1.0);
    if one > 0.0 { kva_v / one } else { 0.0 }
}

fn load_line(site: &Site, id: InstanceId, spec: &PowerSpec) -> LoadLine {
    let rated = spec.rated_current_a;
    let inst = &site.instances[&id];
    LoadLine {
        instance: id,
        tag: tag(site, id),
        name: inst.name.clone(),
        rated_a: rated,
        simultaneity: spec.simultaneity,
        demand_a: rated * spec.simultaneity,
        start_extra_a: spec.peak_current_a.map_or(0.0, |p| (p - rated).max(0.0)),
    }
}

fn is_board(site: &Site, ratings: &Ratings, id: InstanceId) -> bool {
    site.instances
        .get(&id)
        .is_some_and(|i| !power_ports(ratings, i, Direction::Out).is_empty())
}

/// A board and everything below it. `path` stops a ring of boards from recursing forever.
fn board(
    site: &Site,
    ratings: &Ratings,
    id: InstanceId,
    path: &mut BTreeSet<InstanceId>,
    notes: &mut Vec<Note>,
) -> Board {
    let inst = &site.instances[&id];
    let mut feeders = Vec::new();
    let supply = power_ports(ratings, inst, Direction::In)
        .first()
        .map(|(_, s)| (*s).clone());
    path.insert(id);
    for (port, spec) in power_ports(ratings, inst, Direction::Out) {
        let mut loads = Vec::new();
        for (to, to_port) in fed_from(site, id, port.id.as_str()) {
            let Some(dest) = site.instances.get(&to) else {
                continue;
            };
            let Some(in_spec) = power_of(ratings, dest, to_port) else {
                notes.push(Note {
                    severity: Severity::Warning,
                    message: format!(
                        "{}: no rating is known, so it is not in the load balance",
                        dest.name
                    ),
                });
                continue;
            };
            if is_board(site, ratings, to) {
                if path.contains(&to) {
                    notes.push(Note {
                        severity: Severity::Error,
                        message: format!("{} and {} feed each other", inst.name, dest.name),
                    });
                    continue;
                }
                let child = board(site, ratings, to, path, notes);
                let mut line = load_line(site, to, in_spec);
                line.rated_a = amps(spec.voltage_v, spec.phases, spec.current, child.demand_kva);
                line.demand_a = line.rated_a;
                line.simultaneity = 1.0;
                line.start_extra_a = child
                    .feeders
                    .iter()
                    .flat_map(|f| f.loads.iter())
                    .map(|l| l.start_extra_a)
                    .fold(0.0, f64::max);
                loads.push(line);
            } else {
                loads.push(load_line(site, to, in_spec));
            }
        }
        // Adding 0.0: an empty sum of floats is -0.0, which would print as "-0.0 A".
        let demand = loads.iter().map(|l| l.demand_a).sum::<f64>() + 0.0;
        let start = demand + loads.iter().map(|l| l.start_extra_a).fold(0.0, f64::max);
        feeders.push(Feeder {
            port: port.id.as_str().to_string(),
            name: port.name.clone(),
            voltage_v: spec.voltage_v,
            phases: spec.phases,
            current: spec.current,
            capacity_a: spec.rated_current_a,
            connected_a: loads.iter().map(|l| l.rated_a).sum::<f64>() + 0.0,
            demand_a: demand,
            start_a: start,
            loads,
        });
    }
    path.remove(&id);
    let demand_kva = feeders.iter().map(Feeder::demand_kva).sum::<f64>() + 0.0;
    let incomer_a = supply
        .as_ref()
        .map_or(0.0, |s| amps(s.voltage_v, s.phases, s.current, demand_kva));
    Board {
        instance: id,
        tag: tag(site, id),
        name: inst.name.clone(),
        feeders,
        demand_kva,
        incomer_a,
        incomer_rated_a: supply.map(|s| s.rated_current_a),
        fed_by: site
            .links
            .values()
            .find(|l| l.to.instance == id && is_board(site, ratings, l.from.instance))
            .map(|l| l.from.instance),
    }
}

/// The load balance of the whole site.
pub fn load_balance(site: &Site, ratings: &Ratings) -> LoadBalance {
    let mut out = LoadBalance::default();
    for inst in site.instances.values() {
        if is_board(site, ratings, inst.id) {
            let mut path = BTreeSet::new();
            // Notes of boards below are collected when their own root is walked.
            let mut scratch = Vec::new();
            let b = board(site, ratings, inst.id, &mut path, &mut scratch);
            out.boards.push(b);
            for n in scratch {
                if !out.notes.contains(&n) {
                    out.notes.push(n);
                }
            }
        }
        for (port, _) in power_ports(ratings, inst, Direction::In) {
            let fed = site
                .links
                .values()
                .any(|l| l.to.instance == inst.id && l.to.port == port.id.as_str());
            if !fed && !inst.fed_by_mains {
                out.unfed.push(inst.id);
                break;
            }
        }
        if !ratings.contains_key(&inst.snapshot.module_id) {
            out.notes.push(Note {
                severity: Severity::Warning,
                message: format!(
                    "{}: its module {} is not available, so it is not in the load balance",
                    inst.name, inst.snapshot.module_id
                ),
            });
        }
    }
    for b in &out.boards {
        if b.fed_by.is_none() {
            out.site_kva += b.demand_kva;
        }
        for f in &b.feeders {
            if f.demand_a > f.capacity_a {
                out.notes.push(Note {
                    severity: Severity::Warning,
                    message: format!(
                        "{}: {} is asked for {:.1} A and gives {:.1} A",
                        b.name, f.name, f.demand_a, f.capacity_a
                    ),
                });
            }
        }
        if let Some(rated) = b.incomer_rated_a
            && b.incomer_a > rated
        {
            out.notes.push(Note {
                severity: Severity::Warning,
                message: format!(
                    "{}: draws {:.0} A through a supply rated {:.0} A",
                    b.name, b.incomer_a, rated
                ),
            });
        }
    }
    let supply = &site.supply;
    let voltage = supply.voltage_v.value;
    out.site_a = amps(voltage, supply.phases, CurrentKind::Ac, out.site_kva);
    if let Some(t) = supply.transformer_kva
        && t.value > 0.0
    {
        let share = out.site_kva / t.value;
        out.transformer_share = Some(share);
        if share > 1.0 {
            out.notes.push(Note {
                severity: Severity::Warning,
                message: format!(
                    "The site needs {:.0} kVA and the transformer is {:.0} kVA",
                    out.site_kva, t.value
                ),
            });
        }
    }
    out
}

/// The load balance as CSV, one row per load.
pub fn to_csv(b: &LoadBalance) -> String {
    use super::csv_field as f;
    let mut out = String::from("board,feeder,load,rated A,simultaneity,demand A\n");
    for board in &b.boards {
        for feeder in &board.feeders {
            for l in &feeder.loads {
                out.push_str(&format!(
                    "{},{},{},{:.1},{:.2},{:.1}\n",
                    f(&format!("{} {}", board.tag, board.name)),
                    f(&feeder.name),
                    f(&format!("{} {}", l.tag, l.name)),
                    l.rated_a,
                    l.simultaneity,
                    l.demand_a
                ));
            }
        }
    }
    out
}
