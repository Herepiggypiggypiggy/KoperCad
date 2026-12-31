//! Comparing variants of a site: the key figures of the site as it is now beside figures the user
//! kept from earlier states.

use std::collections::BTreeMap;

use super::cables::Schedule;
use super::cost;
use super::csv_field;
use super::energy;
use super::io::io_report;
use super::load::LoadBalance;
use super::throughput::{Throughput, Unit};
use super::{Ratings, faults};
use crate::model::{Site, SiteVariant};

/// Whether a lower or higher value is the better one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Better {
    Lower,
    Higher,
    Neither,
}

/// The figures compared, in the order shown: (key, unit, which way is better).
pub const FIGURES: [(&str, &str, Better); 10] = [
    ("Machines", "", Better::Neither),
    ("Demand", "kVA", Better::Lower),
    ("Cable length", "m", Better::Lower),
    ("Investment", "money", Better::Lower),
    ("Energy a year", "kWh", Better::Lower),
    ("Items delivered a day", "items", Better::Higher),
    ("Litres delivered a day", "l", Better::Higher),
    ("Spare I/O channels", "", Better::Neither),
    ("Stations on the bus", "", Better::Neither),
    ("Worst single failure stops", "machines", Better::Lower),
];

/// The figures of the site as it is now.
pub fn figures(
    site: &Site,
    ratings: &Ratings,
    balance: &LoadBalance,
    schedule: &Schedule,
    run: &Throughput,
) -> BTreeMap<String, f64> {
    let io = io_report(site, ratings, schedule);
    let spare = io.points.iter().filter(|p| p.wired_to.is_none()).count();
    let delivered = |u: Unit| run.delivered.get(&u).copied().unwrap_or(0.0);
    let worst = faults::ranking(site).first().map_or(0, |r| r.3);
    let values = [
        site.instances.len() as f64,
        balance.site_kva,
        schedule.total_m(),
        cost::estimate(site, schedule).total,
        energy::energy(site, ratings, run).kwh_per_year,
        delivered(Unit::Items),
        delivered(Unit::Litres),
        spare as f64,
        io.stations.iter().filter(|s| !s.master).count() as f64,
        worst as f64,
    ];
    FIGURES
        .iter()
        .zip(values)
        .map(|((key, ..), v)| ((*key).to_string(), v))
        .collect()
}

/// How `now` differs from `then`: `None` when equal to what is shown, else whether it is better.
pub fn judge(better: Better, now: f64, then: f64) -> Option<bool> {
    if (now - then).abs() < 0.05 {
        return None;
    }
    match better {
        Better::Lower => Some(now < then),
        Better::Higher => Some(now > then),
        Better::Neither => None,
    }
}

/// The comparison as CSV: a figure per row, the present site first.
pub fn to_csv(now: &BTreeMap<String, f64>, variants: &[SiteVariant]) -> String {
    let mut out = String::from("figure,unit,now");
    for v in variants {
        out.push(',');
        out.push_str(&csv_field(&v.name));
    }
    out.push('\n');
    for (key, unit, _) in FIGURES {
        out.push_str(&format!("{},{unit}", csv_field(key)));
        for f in std::iter::once(now).chain(variants.iter().map(|v| &v.figures)) {
            match f.get(key) {
                Some(v) => out.push_str(&format!(",{v:.1}")),
                None => out.push(','),
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PlanData;
    use crate::report::cables::schedule;
    use crate::report::load::load_balance;
    use crate::report::testing::{add, connect, ratings};
    use crate::report::throughput::throughput;

    fn now(site: &Site) -> BTreeMap<String, f64> {
        let r = ratings();
        let b = load_balance(site, &r);
        let s = schedule(site, &PlanData::default(), &r, &b);
        figures(site, &r, &b, &s, &throughput(site, &r, 480.0))
    }

    #[test]
    fn adding_a_machine_costs_more_and_the_csv_has_both() {
        let mut site = Site::new("v");
        let board = add(&mut site, "core.board", "B1", 0.0);
        let pump = add(&mut site, "core.pump", "P1", 3000.0);
        connect(&mut site, board, "out400", pump, "supply");
        let before = now(&site);
        add(&mut site, "core.pump", "P2", 6000.0);
        let after = now(&site);
        assert_eq!(before.len(), FIGURES.len());
        assert!(after["Investment"] > before["Investment"]);
        assert_eq!(
            judge(Better::Lower, after["Investment"], before["Investment"]),
            Some(false)
        );
        assert_eq!(judge(Better::Lower, 1.0, 1.0), None);
        let kept = [SiteVariant {
            name: "one, pump".into(),
            figures: before,
        }];
        let csv = to_csv(&after, &kept);
        assert!(csv.starts_with("figure,unit,now,\"one, pump\"\n"), "{csv}");
    }
}
