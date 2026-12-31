//! Energy use of the site: per machine, per day and year, and per item or cubic metre made.
//!
//! The input power of a load is what its rated current draws from the supply, with a typical
//! power factor (0.80 for motors, 0.95 for other AC loads, 1 for DC). A machine on the process
//! path runs as the throughput run says: full while it works, [`IDLE_SHARE`] while it waits, off
//! while it is broken. Other machines run the whole working day unless the engineer sets their
//! running share. Control supplies (DC) stay on day and night. This is a planning estimate, not
//! a meter reading.

use std::collections::BTreeMap;

use super::throughput::{Throughput, Unit};
use super::{Ratings, power_ports, tag};
use crate::interface::{CurrentKind, Direction};
use crate::model::{InstanceId, Site};

/// Share of its input power a process machine draws while it waits for product.
pub const IDLE_SHARE: f64 = 0.3;
/// Instance setting: share of the working day the machine runs, percent.
pub const RUN_PERCENT: &str = "sim.run_percent";

const PF_MOTOR: f64 = 0.80;
const PF_OTHER: f64 = 0.95;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub instance: InstanceId,
    pub tag: String,
    pub name: String,
    /// Power drawn while running, kW.
    pub input_kw: f64,
    /// Share of its hours at full power.
    pub full_share: f64,
    /// Share of its hours at idle power.
    pub idle_share: f64,
    pub hours_per_day: f64,
    pub kwh_per_day: f64,
    /// True when the share comes from the throughput run and cannot be edited.
    pub from_throughput: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Energy {
    pub rows: Vec<Row>,
    pub kwh_per_day: f64,
    pub kwh_per_year: f64,
    pub cost_per_year: f64,
    /// kWh for 1000 items, or for one cubic metre.
    pub per_unit: BTreeMap<Unit, f64>,
}

/// True for modules that drive a motor, which decides their power factor.
pub(crate) fn is_motor(module_id: &str) -> bool {
    ["motor", "pump", "belt", "conveyor", "fan", "crane"]
        .iter()
        .any(|w| module_id.contains(w))
}

/// The energy use of the site. `run` is the throughput of one working day.
pub fn energy(site: &Site, ratings: &Ratings, run: &Throughput) -> Energy {
    let day = site.economics.hours_per_day.clamp(0.0, 24.0);
    let mut out = Energy::default();
    for inst in site.instances.values() {
        // A board passes power on; counting it would count its loads twice.
        if !power_ports(ratings, inst, Direction::Out).is_empty() {
            continue;
        }
        let loads = power_ports(ratings, inst, Direction::In);
        if loads.is_empty() {
            continue;
        }
        let motor = is_motor(&inst.snapshot.module_id);
        let mut kw = 0.0;
        let mut dc_only = true;
        for (_, p) in &loads {
            let k = if p.current == CurrentKind::Dc {
                1.0
            } else {
                dc_only = false;
                let pf = if motor { PF_MOTOR } else { PF_OTHER };
                pf * if p.phases == 3 { 3f64.sqrt() } else { 1.0 }
            };
            kw += k * p.voltage_v * p.rated_current_a / 1000.0;
        }
        let station = run.stations.iter().find(|s| s.instance == inst.id);
        let (full, idle, from_run) = match station {
            Some(s) => (s.shares.working, s.shares.starved + s.shares.blocked, true),
            None => {
                let share = inst
                    .wizard
                    .get(RUN_PERCENT)
                    .and_then(|v| v.parse::<f64>().ok())
                    .map_or(100.0, |v| v.clamp(0.0, 100.0));
                (share / 100.0, 0.0, false)
            }
        };
        let hours = if dc_only { 24.0 } else { day };
        let kwh = kw * hours * (full + IDLE_SHARE * idle);
        out.rows.push(Row {
            instance: inst.id,
            tag: tag(site, inst.id),
            name: inst.name.clone(),
            input_kw: kw,
            full_share: full,
            idle_share: idle,
            hours_per_day: hours,
            kwh_per_day: kwh,
            from_throughput: from_run,
        });
    }
    out.rows.sort_by(|a, b| {
        b.kwh_per_day
            .total_cmp(&a.kwh_per_day)
            .then(a.instance.cmp(&b.instance))
    });
    out.kwh_per_day = out.rows.iter().map(|r| r.kwh_per_day).sum();
    // Control supplies run on days without production too.
    let always: f64 = out
        .rows
        .iter()
        .filter(|r| r.hours_per_day >= 24.0 && day < 24.0)
        .map(|r| r.kwh_per_day)
        .sum();
    let days = site.economics.days_per_year.clamp(0.0, 366.0);
    out.kwh_per_year = out.kwh_per_day * days + always * (365.0 - days).max(0.0);
    out.cost_per_year = out.kwh_per_year * site.economics.price_per_kwh;
    for (unit, made) in &run.delivered {
        // The run is one working day, so what it made is what a day makes.
        // Per 1000 items, and per cubic metre (1000 litres).
        let amount = made / 1000.0;
        if amount > 0.0 {
            out.per_unit.insert(*unit, out.kwh_per_day / amount);
        }
    }
    out
}

/// The energy table as CSV.
pub fn to_csv(site: &Site, e: &Energy) -> String {
    use super::csv_field as f;
    let mut out = String::from("machine,input kW,full %,idle %,hours/day,kWh/day\n");
    for r in &e.rows {
        out.push_str(&format!(
            "{},{:.2},{:.0},{:.0},{:.1},{:.1}\n",
            f(&format!("{} {}", r.tag, r.name)),
            r.input_kw,
            r.full_share * 100.0,
            r.idle_share * 100.0,
            r.hours_per_day,
            r.kwh_per_day
        ));
    }
    out.push_str(&format!(
        "total per day,,,,,{:.1}\nper year kWh,,,,,{:.0}\nper year {},,,,,{:.0}\n",
        e.kwh_per_day,
        e.kwh_per_year,
        f(&site.economics.currency),
        e.cost_per_year
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::testing::{add, connect, ratings};
    use crate::report::throughput::throughput;

    #[test]
    fn a_pump_uses_what_its_current_draws_for_the_hours_it_runs() {
        let mut site = Site::new("E");
        let p = add(&mut site, "core.pump", "Pump", 0.0);
        let r = ratings();
        let run = throughput(&site, &r, 16.0 * 60.0);
        let e = energy(&site, &r, &run);
        let kw = 3f64.sqrt() * 400.0 * 4.56 * 0.8 / 1000.0;
        assert!((e.rows[0].input_kw - kw).abs() < 1e-9);
        assert!((e.kwh_per_day - kw * 16.0).abs() < 1e-6);
        assert!((e.kwh_per_year - kw * 16.0 * 250.0).abs() < 1e-3);
        site.instance_mut(p)
            .unwrap()
            .wizard
            .insert(RUN_PERCENT.into(), "50".into());
        let half = energy(&site, &r, &run);
        assert!((half.kwh_per_day - kw * 8.0).abs() < 1e-6);
    }

    #[test]
    fn a_belt_line_reports_energy_per_thousand_items_and_the_board_is_not_counted() {
        let mut site = Site::new("E");
        let board = add(&mut site, "core.board", "Board", 0.0);
        let a = add(&mut site, "core.belt", "A", 5000.0);
        let b = add(&mut site, "core.belt", "B", 10_000.0);
        connect(&mut site, board, "out400", a, "supply");
        connect(&mut site, a, "discharge", b, "inlet");
        let r = ratings();
        let run = throughput(&site, &r, 16.0 * 60.0);
        let e = energy(&site, &r, &run);
        assert_eq!(e.rows.len(), 2);
        assert!(e.rows.iter().all(|row| row.from_throughput));
        assert!(e.per_unit[&Unit::Items] > 0.0);
        assert!(to_csv(&site, &e).contains("per year EUR"));
    }
}
