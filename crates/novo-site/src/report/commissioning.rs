//! The commissioning plan of a site: what to check, in what order, with the expected result, made
//! from the machines, the I/O, the bus and the safety functions of the site.
//!
//! The plan is a starting point. It does not replace the inspection and test regime of the
//! installation standard that applies, and ticking it off certifies nothing.

use super::causes::Matrix;
use super::io::IoReport;
use super::{Ratings, csv_field, power_of, tag};
use crate::interface::{CurrentKind, Direction};
use crate::model::{LinkKind, Site};

/// The phases, in the order they are done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    BeforePower,
    PowerOn,
    Signals,
    Safety,
    Machines,
    Together,
}

pub const PHASES: [Phase; 6] = [
    Phase::BeforePower,
    Phase::PowerOn,
    Phase::Signals,
    Phase::Safety,
    Phase::Machines,
    Phase::Together,
];

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::BeforePower => "Before power",
            Phase::PowerOn => "Power on",
            Phase::Signals => "Signals and bus",
            Phase::Safety => "Safety functions",
            Phase::Machines => "Machines one at a time",
            Phase::Together => "Running together",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Stable across edits that do not touch what is checked.
    pub key: String,
    pub phase: Phase,
    pub tag: String,
    pub what: String,
    pub expected: String,
}

fn check(
    list: &mut Vec<Check>,
    phase: Phase,
    key: String,
    tag: &str,
    what: String,
    expected: &str,
) {
    list.push(Check {
        key,
        phase,
        tag: tag.to_string(),
        what,
        expected: expected.to_string(),
    });
}

/// The whole plan, in the order it is carried out.
pub fn plan(site: &Site, ratings: &Ratings, io: &IoReport, causes: &Matrix) -> Vec<Check> {
    let mut out = Vec::new();
    let order = |module: &str| ratings.get(module).map_or(100, |d| d.sim.startup_order);
    let mut machines: Vec<_> = site.instances.values().collect();
    machines.sort_by_key(|i| (order(&i.snapshot.module_id), i.id));
    for i in &machines {
        let t = tag(site, i.id);
        let id = i.id.0;
        check(
            &mut out,
            Phase::BeforePower,
            format!("mech.{id}"),
            &t,
            format!(
                "{} is fixed, guards are on and connections are torqued",
                i.name
            ),
            "Matches the drawings",
        );
        let supplied = ratings.get(&i.snapshot.module_id).and_then(|d| {
            d.ports
                .iter()
                .filter(|p| p.direction == Direction::In)
                .find_map(|p| power_of(ratings, i, p.id.as_str()))
        });
        let Some(p) = supplied else { continue };
        check(
            &mut out,
            Phase::BeforePower,
            format!("pe.{id}"),
            &t,
            "Protective conductor continuity and insulation resistance".into(),
            "Within the values of the installation standard",
        );
        let kind = match p.current {
            CurrentKind::Dc => "DC",
            _ => "AC",
        };
        check(
            &mut out,
            Phase::PowerOn,
            format!("supply.{id}"),
            &t,
            "Measure the supply at the incoming terminals".into(),
            &format!("{:.0} V {kind}, {} phase", p.voltage_v, p.phases),
        );
    }
    for p in &io.points {
        if p.wired_to.is_none() {
            continue;
        }
        check(
            &mut out,
            Phase::Signals,
            format!("io.{}.{}", p.station.0, p.port),
            &p.station_tag,
            format!("Loop check {} {}", p.address, p.signal),
            "The channel follows the field device, and nothing else moves",
        );
    }
    for s in io.stations.iter().filter(|s| !s.master) {
        check(
            &mut out,
            Phase::Signals,
            format!("bus.{}", s.instance.0),
            &s.tag,
            format!("Station {} answers on {}", s.number, s.network),
            "No bus faults for 10 minutes",
        );
    }
    for (row, c) in causes.causes.iter().enumerate() {
        for (col, (id, t, name)) in causes.effects.iter().enumerate() {
            let cell = causes.cell(row, col);
            if cell.is_empty() {
                continue;
            }
            check(
                &mut out,
                Phase::Safety,
                format!("safe.{}.{}", c.name, id.0),
                t,
                format!("Trip \"{}\" and watch {name}", c.name),
                cell,
            );
        }
    }
    for i in &machines {
        let runs = site
            .links
            .values()
            .any(|l| l.to.instance == i.id && matches!(l.kind, LinkKind::Signal | LinkKind::Bus));
        if !runs || ratings.get(&i.snapshot.module_id).is_none() {
            continue;
        }
        check(
            &mut out,
            Phase::Machines,
            format!("run.{}", i.id.0),
            &tag(site, i.id),
            format!(
                "Start and stop {} alone, check direction and current",
                i.name
            ),
            "Right direction, current within the rating, stops when told",
        );
    }
    if !machines.is_empty() {
        check(
            &mut out,
            Phase::Together,
            "together.sequence".into(),
            "Site",
            "Run the start-up and shut-down sequence of the whole site".into(),
            "Machines start and stop in order without faults",
        );
        check(
            &mut out,
            Phase::Together,
            "together.power".into(),
            "Site",
            "Measure the incoming current at full load".into(),
            "Within the load balance",
        );
    }
    out.sort_by_key(|c| c.phase);
    out
}

/// The plan as CSV, with the ticked checks marked.
pub fn to_csv(site: &Site, list: &[Check]) -> String {
    let mut out = String::from("phase,tag,check,expected,done\n");
    for c in list {
        let done = if site.commissioned.contains(&c.key) {
            "yes"
        } else {
            ""
        };
        let row = [c.phase.label(), &c.tag, &c.what, &c.expected, done];
        out.push_str(&row.map(csv_field).join(","));
        out.push('\n');
    }
    out
}

/// Printable test sheets: a table for each phase with a box to tick, a result and a signature.
pub fn to_html(site: &Site, list: &[Check]) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut out = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Test sheets: {0}</title>\
         <style>body{{font:12px sans-serif}}table{{border-collapse:collapse;width:100%}}\
         td,th{{border:1px solid #444;padding:4px;text-align:left}}h2{{break-after:avoid}}</style>\
         </head><body><h1>Test sheets: {0}</h1>",
        esc(&site.name)
    );
    for phase in PHASES {
        let rows: Vec<&Check> = list.iter().filter(|c| c.phase == phase).collect();
        if rows.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "<h2>{}</h2><table><tr><th>Done</th><th>Tag</th><th>Check</th><th>Expected</th>\
             <th>Result</th><th>Initials and date</th></tr>",
            phase.label()
        ));
        for c in rows {
            let tick = if site.commissioned.contains(&c.key) {
                "&#9746;"
            } else {
                "&#9744;"
            };
            out.push_str(&format!(
                "<tr><td>{tick}</td><td>{}</td><td>{}</td><td>{}</td><td></td><td></td></tr>",
                esc(&c.tag),
                esc(&c.what),
                esc(&c.expected)
            ));
        }
        out.push_str("</table>");
    }
    out.push_str("</body></html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanData;
    use crate::report::cables::schedule;
    use crate::report::causes::matrix;
    use crate::report::io::io_report;
    use crate::report::load::load_balance;
    use crate::report::testing::{add, connect, ratings};

    #[test]
    fn the_plan_goes_from_checks_without_power_to_the_whole_site() {
        let mut site = Site::new("A <b> plant");
        let plc = add(&mut site, "core.plc", "PLC", 0.0);
        let pump = add(&mut site, "core.pump", "P1", 3000.0);
        connect(&mut site, plc, "do0", pump, "run_cmd");
        let r = ratings();
        let balance = load_balance(&site, &r);
        let io = io_report(
            &site,
            &r,
            &schedule(&site, &PlanData::default(), &r, &balance),
        );
        let list = plan(&site, &r, &io, &matrix(&site));
        let phases: Vec<Phase> = list.iter().map(|c| c.phase).collect();
        assert!(phases.windows(2).all(|p| p[0] <= p[1]));
        assert!(list.iter().any(|c| c.what.contains("%Q0.0")));
        assert!(list.iter().any(|c| c.key == format!("run.{}", pump.0)));
        let keys: std::collections::BTreeSet<&str> = list.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys.len(), list.len(), "keys are unique");
        site.commissioned.insert(list[0].key.clone());
        assert!(
            to_csv(&site, &list)
                .lines()
                .nth(1)
                .is_some_and(|l| l.ends_with(",yes"))
        );
        let html = to_html(&site, &list);
        assert!(html.contains("A &lt;b&gt; plant") && html.contains("&#9746;"));
    }
}
