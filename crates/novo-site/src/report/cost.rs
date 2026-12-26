//! A cost estimate of the site, with every assumption beside the line it produces.
//!
//! The quantities come from the site itself (machines, the cable schedule, the pipe list); the
//! prices are the [`RATES`], planning figures the engineer replaces with their own quotes. It is
//! a budget figure for comparing layouts and choices, not a tender.

use std::collections::BTreeMap;

use super::cables::{Purpose, Schedule};
use crate::model::{Economics, Site};

/// One price or effort figure the estimate counts with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rate {
    pub key: &'static str,
    pub label: &'static str,
    /// The unit behind the number; `money` is the site's currency.
    pub unit: &'static str,
    pub default: f64,
}

const fn rate(key: &'static str, label: &'static str, unit: &'static str, default: f64) -> Rate {
    Rate {
        key,
        label,
        unit,
        default,
    }
}

pub const RATES: [Rate; 20] = [
    rate(
        "machine.board",
        "Distribution board, supplied",
        "money",
        4000.0,
    ),
    rate("machine.pump", "Pump set, supplied", "money", 2500.0),
    rate("machine.tank", "Tank, supplied", "money", 6000.0),
    rate(
        "machine.belt",
        "Conveyor section, supplied",
        "money",
        5000.0,
    ),
    rate("machine.plc", "PLC with I/O, supplied", "money", 3000.0),
    rate("machine.estop", "Emergency stop chain", "money", 400.0),
    rate("machine.other", "Other machine, supplied", "money", 5000.0),
    rate("cable.base", "Cable, per metre, fixed part", "money/m", 0.8),
    rate(
        "cable.mm2",
        "Cable, per metre and conductor mm2",
        "money/m",
        0.22,
    ),
    rate("cable.bus", "Bus cable", "money/m", 1.8),
    rate("pipe.dn", "Pipe, per metre and mm of DN", "money/m", 1.2),
    rate(
        "protection",
        "Protective device per power feeder",
        "money",
        45.0,
    ),
    rate("install.pull", "Pulling cable, per metre", "h/m", 0.05),
    rate("install.end", "Terminating one cable end", "h", 0.5),
    rate("install.core", "Terminating one core", "h", 0.05),
    rate("install.rate", "Installation labour", "money/h", 65.0),
    rate("eng.machine", "Engineering per machine", "h", 8.0),
    rate("eng.commission", "Commissioning per machine", "h", 4.0),
    rate(
        "eng.rate",
        "Engineering and commissioning labour",
        "money/h",
        90.0,
    ),
    rate("contingency", "Contingency", "%", 10.0),
];

/// The value of a rate on this site: the engineer's, or the default.
pub fn value(economics: &Economics, key: &str) -> f64 {
    economics
        .rates
        .get(key)
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .or_else(|| RATES.iter().find(|r| r.key == key).map(|r| r.default))
        .unwrap_or(0.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Machines,
    Cables,
    Pipes,
    Protection,
    Installation,
    Engineering,
    Commissioning,
    Contingency,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Machines => "Machines",
            Group::Cables => "Cables",
            Group::Pipes => "Pipes",
            Group::Protection => "Protection",
            Group::Installation => "Installation",
            Group::Engineering => "Engineering",
            Group::Commissioning => "Commissioning",
            Group::Contingency => "Contingency",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub group: Group,
    pub description: String,
    pub quantity: f64,
    pub unit: &'static str,
    pub unit_price: f64,
    /// Where the quantity and price come from.
    pub assumption: String,
}

impl Line {
    pub fn amount(&self) -> f64 {
        self.quantity * self.unit_price
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estimate {
    pub lines: Vec<Line>,
    pub by_group: BTreeMap<Group, f64>,
    pub total: f64,
}

fn machine_key(module_id: &str) -> &'static str {
    let has = |w: &str| module_id.contains(w);
    if has("board") {
        "machine.board"
    } else if has("pump") {
        "machine.pump"
    } else if has("tank") {
        "machine.tank"
    } else if has("belt") || has("conveyor") {
        "machine.belt"
    } else if has("plc") {
        "machine.plc"
    } else if has("e-stop") || has("estop") {
        "machine.estop"
    } else {
        "machine.other"
    }
}

/// The estimate for `site`, whose cables and pipes are in `schedule`.
pub fn estimate(site: &Site, schedule: &Schedule) -> Estimate {
    let eco = &site.economics;
    let v = |key: &str| value(eco, key);
    let mut lines: Vec<Line> = Vec::new();
    let mut push =
        |group, description: String, quantity: f64, unit, unit_price: f64, assumption: String| {
            if quantity > 0.0 {
                lines.push(Line {
                    group,
                    description,
                    quantity,
                    unit,
                    unit_price,
                    assumption,
                });
            }
        };
    // One line per module type, named by the machines of that type as the user named them.
    let mut machines: BTreeMap<(String, &'static str), Vec<&str>> = BTreeMap::new();
    for i in site.instances.values() {
        let kind = machine_key(&i.snapshot.module_id);
        machines
            .entry((i.snapshot.module_id.clone(), kind))
            .or_default()
            .push(&i.name);
    }
    for ((_, key), names) in machines {
        let n = names.len() as f64;
        let mut name = names[..names.len().min(3)].join(", ");
        if names.len() > 3 {
            name.push_str(&format!(" and {} more", names.len() - 3));
        }
        let label = RATES.iter().find(|r| r.key == key).map_or("", |r| r.label);
        push(
            Group::Machines,
            name,
            n,
            "pcs",
            v(key),
            format!("{label}, a planning figure"),
        );
    }
    let mut sizes: BTreeMap<(Purpose, String), (f64, f64)> = BTreeMap::new();
    let mut unmeasured = 0;
    for c in &schedule.cables {
        let Some(m) = c.length_m else {
            unmeasured += 1;
            continue;
        };
        let price = match c.section_mm2 {
            Some(s) => v("cable.base") + v("cable.mm2") * f64::from(c.cores) * s,
            None if c.purpose == Purpose::Bus => v("cable.bus"),
            None => v("cable.base"),
        };
        let e = sizes.entry((c.purpose, c.size())).or_insert((0.0, price));
        e.0 += m;
    }
    for ((purpose, size), (m, price)) in sizes {
        push(
            Group::Cables,
            format!("{} cable {size}", purpose.label()),
            m,
            "m",
            price,
            "Route length from the cable schedule, price from cores and section".into(),
        );
    }
    let mut pipes: BTreeMap<u32, f64> = BTreeMap::new();
    for p in &schedule.pipes {
        if let (Some(dn), Some(m)) = (p.dn_mm, p.length_m) {
            *pipes.entry(dn.round() as u32).or_insert(0.0) += m;
        }
    }
    for (dn, m) in pipes {
        push(
            Group::Pipes,
            format!("Pipe DN{dn}"),
            m,
            "m",
            v("pipe.dn") * f64::from(dn),
            "Route length, price by diameter; fittings not counted".into(),
        );
    }
    let feeders = schedule
        .cables
        .iter()
        .filter(|c| c.device_a.is_some())
        .count() as f64;
    push(
        Group::Protection,
        "Protective devices".into(),
        feeders,
        "pcs",
        v("protection"),
        "One per power cable in the schedule".into(),
    );
    let metres = schedule.total_m();
    let cable_hours: f64 = metres * v("install.pull")
        + schedule
            .cables
            .iter()
            .map(|c| 2.0 * (v("install.end") + v("install.core") * f64::from(c.cores)))
            .sum::<f64>();
    push(
        Group::Installation,
        "Pull and terminate cables".into(),
        cable_hours,
        "h",
        v("install.rate"),
        format!(
            "{metres:.0} m pulled, {} cables terminated at both ends{}",
            schedule.cables.len(),
            if unmeasured > 0 {
                format!("; {unmeasured} without a length")
            } else {
                String::new()
            }
        ),
    );
    let n = site.instances.len() as f64;
    push(
        Group::Engineering,
        "Design and drawings".into(),
        n * v("eng.machine"),
        "h",
        v("eng.rate"),
        format!("{:.0} h per machine", v("eng.machine")),
    );
    push(
        Group::Commissioning,
        "Testing and commissioning".into(),
        n * v("eng.commission"),
        "h",
        v("eng.rate"),
        format!("{:.0} h per machine", v("eng.commission")),
    );
    let subtotal: f64 = lines.iter().map(Line::amount).sum();
    let share = v("contingency");
    if subtotal > 0.0 && share > 0.0 {
        lines.push(Line {
            group: Group::Contingency,
            description: "Contingency".into(),
            quantity: share,
            unit: "%",
            unit_price: subtotal / 100.0,
            assumption: "Share of everything above".into(),
        });
    }
    let mut by_group = BTreeMap::new();
    for l in &lines {
        *by_group.entry(l.group).or_insert(0.0) += l.amount();
    }
    let total = lines.iter().map(Line::amount).sum();
    Estimate {
        lines,
        by_group,
        total,
    }
}

/// The estimate as CSV.
pub fn to_csv(site: &Site, e: &Estimate) -> String {
    use super::csv_field as f;
    let mut out = format!(
        "group,description,quantity,unit,unit price {c},amount {c},assumption\n",
        c = site.economics.currency
    );
    for l in &e.lines {
        out.push_str(&format!(
            "{},{},{:.1},{},{:.2},{:.2},{}\n",
            l.group.label(),
            f(&l.description),
            l.quantity,
            l.unit,
            l.unit_price,
            l.amount(),
            f(&l.assumption)
        ));
    }
    out.push_str(&format!("total,,,,,{:.2},\n", e.total));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanData;
    use crate::report::cables::schedule;
    use crate::report::load::load_balance;
    use crate::report::testing::{add, connect, ratings};

    fn small() -> (Site, Schedule) {
        let mut site = Site::new("Cost");
        let board = add(&mut site, "core.board", "Board", 0.0);
        let pump = add(&mut site, "core.pump", "Pump", 10_000.0);
        connect(&mut site, board, "out400", pump, "supply");
        let r = ratings();
        let balance = load_balance(&site, &r);
        let s = schedule(&site, &PlanData::default(), &r, &balance);
        (site, s)
    }

    #[test]
    fn the_total_is_the_sum_of_the_lines_and_contingency_sits_on_top() {
        let (site, s) = small();
        let e = estimate(&site, &s);
        let sum: f64 = e.lines.iter().map(Line::amount).sum();
        assert!((e.total - sum).abs() < 1e-6);
        let contingency = e.by_group[&Group::Contingency];
        assert!((contingency - (e.total - contingency) * 0.10).abs() < 1e-6);
        assert!((e.by_group[&Group::Machines] - 6500.0).abs() < 1e-6);
        assert!((e.by_group[&Group::Protection] - 45.0).abs() < 1e-6);
        assert!(e.lines.iter().all(|l| !l.assumption.is_empty()));
        assert!(to_csv(&site, &e).contains("total,"));
    }

    #[test]
    fn a_changed_rate_changes_only_what_it_prices_and_a_negative_one_is_ignored() {
        let (mut site, s) = small();
        let before = estimate(&site, &s);
        site.economics.rates.insert("machine.pump".into(), 3500.0);
        let after = estimate(&site, &s);
        assert!(
            (after.by_group[&Group::Machines] - before.by_group[&Group::Machines] - 1000.0).abs()
                < 1e-6
        );
        assert!((after.by_group[&Group::Cables] - before.by_group[&Group::Cables]).abs() < 1e-6);
        site.economics.rates.insert("machine.pump".into(), -1.0);
        assert!((value(&site.economics, "machine.pump") - 2500.0).abs() < 1e-9);
    }
}
