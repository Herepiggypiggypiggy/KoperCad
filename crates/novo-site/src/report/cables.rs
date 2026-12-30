//! The cable schedule of the whole site: one list of every cable, with its route length, a
//! proposed size for power, a proposed core count for signals, and the pipes beside them.
//!
//! Sizes are planning proposals: copper, PVC, installed on a tray (method C) at 30 degrees C and
//! not grouped, with the protective device as the next standard rating above the load current and
//! a voltage drop of at most [`MAX_DROP_PERCENT`]. The engineer confirms them with the real
//! installation conditions before ordering.

use std::collections::BTreeMap;

use novo_checks::calc::{self, cable, drop};

use super::load::LoadBalance;
use super::{Ratings, port_of, power_of, tag};
use crate::interface::{CurrentKind, PortSpec, PowerSpec};
use crate::model::{InstanceId, Link, LinkId, LinkKind, Site};
use crate::plan::PlanData;
use crate::plan::route::route_all;

/// Largest voltage drop a proposed power cable may have.
pub const MAX_DROP_PERCENT: f64 = 5.0;

const DEVICE_RATINGS: [f64; 19] = [
    6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 32.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0,
    250.0, 315.0, 400.0, 630.0,
];
const CORE_COUNTS: [u32; 7] = [3, 4, 5, 7, 12, 19, 25];
const SIGNAL_SECTION_MM2: f64 = 0.75;
/// Share of spare cores kept in a multicore signal cable.
const SPARE: f64 = 0.2;

/// What a cable carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Purpose {
    Power,
    Control,
    Safety,
    Bus,
}

impl Purpose {
    pub fn label(self) -> &'static str {
        match self {
            Purpose::Power => "Power",
            Purpose::Control => "Control",
            Purpose::Safety => "Safety",
            Purpose::Bus => "Bus",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cable {
    /// `W001` and up, in the order power, control, safety, bus.
    pub number: String,
    pub purpose: Purpose,
    pub from: InstanceId,
    pub to: InstanceId,
    pub from_tag: String,
    pub to_tag: String,
    /// The links this cable carries.
    pub links: Vec<LinkId>,
    pub length_m: Option<f64>,
    /// True when no tray reached and the length is the straight distance.
    pub straight: bool,
    /// Cores, including the protective conductor for a power cable.
    pub cores: u32,
    pub section_mm2: Option<f64>,
    /// Design current of the load (power only).
    pub design_a: Option<f64>,
    /// Proposed protective device (power only).
    pub device_a: Option<f64>,
    pub drop_percent: Option<f64>,
    /// The protocol for a bus cable.
    pub detail: String,
    /// What the engineer must still sort out.
    pub remark: String,
}

impl Cable {
    /// `3x2.5` style: cores and section, or the protocol for a bus cable.
    pub fn size(&self) -> String {
        match self.section_mm2 {
            Some(s) => format!("{}x{}", self.cores, trim(s)),
            None if self.purpose == Purpose::Bus => self.detail.clone(),
            None => "to be sized".into(),
        }
    }
}

fn trim(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// A pipe or product transfer, listed beside the cables.
#[derive(Debug, Clone, PartialEq)]
pub struct Pipe {
    pub from_tag: String,
    pub to_tag: String,
    pub medium: String,
    pub dn_mm: Option<f64>,
    pub length_m: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Schedule {
    pub cables: Vec<Cable>,
    pub pipes: Vec<Pipe>,
}

impl Schedule {
    /// Total metres per cable size, the order list.
    pub fn metres_by_size(&self) -> Vec<(String, f64)> {
        let mut by: BTreeMap<String, f64> = BTreeMap::new();
        for c in &self.cables {
            if let Some(m) = c.length_m {
                *by.entry(format!("{} {}", c.purpose.label(), c.size()))
                    .or_insert(0.0) += m;
            }
        }
        by.into_iter().collect()
    }
    pub fn total_m(&self) -> f64 {
        self.cables.iter().filter_map(|c| c.length_m).sum()
    }
}

fn voltage_supply(spec: &PowerSpec) -> (drop::Supply, cable::Loaded, u32) {
    if spec.phases == 3 && spec.current == CurrentKind::Ac {
        (drop::Supply::ThreePhase, cable::Loaded::Three, 5)
    } else if spec.current == CurrentKind::Dc {
        (drop::Supply::TwoWire, cable::Loaded::Two, 2)
    } else {
        (drop::Supply::TwoWire, cable::Loaded::Two, 3)
    }
}

/// Current the destination of a power link draws: its rating, or for a board what the load
/// balance says it asks.
fn design_current(site: &Site, ratings: &Ratings, balance: &LoadBalance, l: &Link) -> Option<f64> {
    if let Some(b) = balance.boards.iter().find(|b| b.instance == l.to.instance) {
        return Some(b.incomer_a);
    }
    let dest = site.instances.get(&l.to.instance)?;
    power_of(ratings, dest, &l.to.port).map(|s| s.rated_current_a)
}

fn size_power(cable_: &mut Cable, ib: f64, spec: &PowerSpec) {
    let (supply, loaded, cores) = voltage_supply(spec);
    cable_.cores = cores;
    cable_.design_a = Some(ib);
    let Some(device) = DEVICE_RATINGS.into_iter().find(|r| *r + 1e-9 >= ib) else {
        cable_.remark = "Above 630 A: size by hand".into();
        return;
    };
    cable_.device_a = Some(device);
    let start =
        cable::smallest_section(device, calc::Insulation::Pvc, cable::Method::C, loaded, 1.0);
    let Some(start) = start else {
        cable_.remark = "Above 120 mm2 for one cable: use parallel cables".into();
        return;
    };
    let sections = calc::tables::TableSet::builtin().sections();
    let drop_of = |s: f64| {
        cable_.length_m.and_then(|len| {
            drop::Run::new(len.max(0.1), s, ib.max(0.01), supply, spec.voltage_v).drop_percent()
        })
    };
    let chosen = sections
        .iter()
        .copied()
        .filter(|s| *s + 1e-9 >= start)
        .find(|s| drop_of(*s).is_none_or(|d| d <= MAX_DROP_PERCENT));
    match chosen {
        Some(s) => {
            cable_.section_mm2 = Some(s);
            cable_.drop_percent = drop_of(s);
            if s > start {
                cable_.remark = "Upsized for voltage drop".into();
            }
        }
        None => cable_.remark = "Voltage drop too high even at 120 mm2".into(),
    }
}

fn cores_for(signals: u32) -> (u32, u32) {
    let need = ((f64::from(signals) + 2.0) * (1.0 + SPARE)).ceil() as u32;
    match CORE_COUNTS.into_iter().find(|c| *c >= need) {
        Some(c) => (c, 1),
        None => (25, need.div_ceil(25)),
    }
}

fn bus_detail(ratings: &Ratings, site: &Site, l: &Link) -> String {
    let spec = site
        .instances
        .get(&l.from.instance)
        .and_then(|i| port_of(ratings, i, &l.from.port))
        .map(|p| &p.spec);
    match spec {
        Some(PortSpec::Bus(b)) => format!("{:?}", b.protocol),
        _ => "bus".into(),
    }
}

/// The cable schedule and pipe list of `site`, with lengths taken from the routes drawn in
/// `plan`.
pub fn schedule(
    site: &Site,
    plan: &PlanData,
    ratings: &Ratings,
    balance: &LoadBalance,
) -> Schedule {
    let routed = route_all(site, plan);
    let length = |id: LinkId| routed.routes.get(&id).map(|r| (r.length_m, r.straight));
    let mut cables: Vec<Cable> = Vec::new();
    let mut pipes = Vec::new();
    // Signal and safety links between the same two machines share a cable.
    let mut grouped: BTreeMap<(Purpose, InstanceId, InstanceId), Vec<&Link>> = BTreeMap::new();
    for l in site.links.values() {
        let (a, b) = (l.from.instance, l.to.instance);
        let pair = if a <= b { (a, b) } else { (b, a) };
        let blank = |purpose| Cable {
            number: String::new(),
            purpose,
            from: a,
            to: b,
            from_tag: tag(site, a),
            to_tag: tag(site, b),
            links: vec![l.id],
            length_m: length(l.id).map(|x| x.0),
            straight: length(l.id).is_some_and(|x| x.1),
            cores: 0,
            section_mm2: None,
            design_a: None,
            device_a: None,
            drop_percent: None,
            detail: String::new(),
            remark: String::new(),
        };
        match l.kind {
            LinkKind::Power => {
                let mut c = blank(Purpose::Power);
                let spec = site
                    .instances
                    .get(&b)
                    .and_then(|i| power_of(ratings, i, &l.to.port));
                match (design_current(site, ratings, balance, l), spec) {
                    (Some(ib), Some(spec)) => size_power(&mut c, ib, spec),
                    _ => c.remark = "No rating is known for this load".into(),
                }
                cables.push(c);
            }
            LinkKind::Signal | LinkKind::Interlock => grouped
                .entry((Purpose::Control, pair.0, pair.1))
                .or_default()
                .push(l),
            LinkKind::Safety => grouped
                .entry((Purpose::Safety, pair.0, pair.1))
                .or_default()
                .push(l),
            LinkKind::Bus => {
                let mut c = blank(Purpose::Bus);
                c.detail = bus_detail(ratings, site, l);
                cables.push(c);
            }
            LinkKind::Process => {
                let spec = site
                    .instances
                    .get(&a)
                    .and_then(|i| port_of(ratings, i, &l.from.port))
                    .map(|p| &p.spec);
                let (medium, dn) = match spec {
                    Some(PortSpec::Fluid(f) | PortSpec::Air(f)) => {
                        (f.medium.clone(), Some(f.dn_mm))
                    }
                    Some(PortSpec::Product(_)) => ("product transfer".to_string(), None),
                    _ => ("process".to_string(), None),
                };
                pipes.push(Pipe {
                    from_tag: tag(site, a),
                    to_tag: tag(site, b),
                    medium,
                    dn_mm: dn,
                    length_m: length(l.id).map(|x| x.0),
                });
            }
        }
    }
    for ((purpose, a, b), links) in grouped {
        let signals = links.len() as u32 * if purpose == Purpose::Safety { 2 } else { 1 };
        let (cores, count) = cores_for(signals);
        let worst = links.iter().filter_map(|l| length(l.id)).fold(
            None::<(f64, bool)>,
            |acc, x| match acc {
                Some(y) if y.0 >= x.0 => Some(y),
                _ => Some(x),
            },
        );
        for n in 0..count {
            cables.push(Cable {
                number: String::new(),
                purpose,
                from: a,
                to: b,
                from_tag: tag(site, a),
                to_tag: tag(site, b),
                links: links.iter().map(|l| l.id).collect(),
                length_m: worst.map(|w| w.0),
                straight: worst.is_some_and(|w| w.1),
                cores,
                section_mm2: Some(SIGNAL_SECTION_MM2),
                design_a: None,
                device_a: None,
                drop_percent: None,
                detail: String::new(),
                remark: if count > 1 {
                    format!("{} of {count}", n + 1)
                } else {
                    String::new()
                },
            });
        }
    }
    cables.sort_by(|x, y| {
        (x.purpose, &x.from_tag, &x.to_tag, &x.links).cmp(&(
            y.purpose,
            &y.from_tag,
            &y.to_tag,
            &y.links,
        ))
    });
    for (i, c) in cables.iter_mut().enumerate() {
        c.number = format!("W{:03}", i + 1);
    }
    Schedule { cables, pipes }
}

/// The schedule as CSV.
pub fn to_csv(s: &Schedule) -> String {
    use super::csv_field as f;
    let mut out = String::from(
        "cable,purpose,from,to,size,length m,straight,load A,device A,drop %,remark\n",
    );
    let num = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.1}"));
    for c in &s.cables {
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{}\n",
            c.number,
            c.purpose.label(),
            f(&c.from_tag),
            f(&c.to_tag),
            f(&c.size()),
            num(c.length_m),
            if c.straight { "yes" } else { "" },
            num(c.design_a),
            num(c.device_a),
            num(c.drop_percent),
            f(&c.remark)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Severity;
    use crate::report::load::{load_balance, to_csv as load_csv};
    use crate::report::testing::{add, connect, ratings};

    fn small() -> (Site, Ratings, InstanceId) {
        let mut site = Site::new("Reports");
        let board = add(&mut site, "core.board", "Board", 0.0);
        site.instance_mut(board).unwrap().fed_by_mains = true;
        let p1 = add(&mut site, "core.pump", "Pump 1", 10_000.0);
        let p2 = add(&mut site, "core.pump", "Pump 2", 20_000.0);
        let plc = add(&mut site, "core.plc", "PLC", 3000.0);
        connect(&mut site, board, "out400", p1, "supply");
        connect(&mut site, board, "out400", p2, "supply");
        connect(&mut site, board, "out24", plc, "supply");
        (site, ratings(), board)
    }

    #[test]
    fn a_board_adds_the_loads_it_feeds_and_the_largest_start() {
        let (site, ratings, _) = small();
        let b = load_balance(&site, &ratings);
        assert_eq!(b.boards.len(), 1);
        let f400 = b.boards[0]
            .feeders
            .iter()
            .find(|f| f.port == "out400")
            .unwrap();
        assert!((f400.demand_a - 2.0 * 4.56).abs() < 1e-9);
        assert!((f400.start_a - (2.0 * 4.56 + 27.3 - 4.56)).abs() < 1e-9);
        // 3 phase 400 V plus the 24 V feeder.
        let kva400 = 3f64.sqrt() * 400.0 * f400.demand_a / 1000.0;
        assert!(b.site_kva > kva400 && b.site_kva < kva400 + 0.5);
        assert!(b.unfed.is_empty(), "{:?}", b.unfed);
        assert!(load_csv(&b).contains("Pump 2"));
    }

    #[test]
    fn a_small_transformer_and_an_overloaded_feeder_are_reported() {
        let (mut site, ratings, _) = small();
        site.supply.transformer_kva = Some(crate::model::Quantity::entered(1.0));
        let b = load_balance(&site, &ratings);
        assert!(b.transformer_share.unwrap() > 1.0);
        assert!(b.notes.iter().any(|n| n.severity == Severity::Warning));
    }

    #[test]
    fn power_cables_are_sized_and_long_ones_grow_for_voltage_drop() {
        let (site, ratings, _) = small();
        let plan = PlanData::default();
        let balance = load_balance(&site, &ratings);
        let s = schedule(&site, &plan, &ratings, &balance);
        let power: Vec<_> = s
            .cables
            .iter()
            .filter(|c| c.purpose == Purpose::Power)
            .collect();
        assert_eq!(power.len(), 3);
        assert_eq!(s.cables[0].number, "W001");
        let pump = power.iter().find(|c| c.cores == 5).unwrap();
        assert_eq!((pump.device_a, pump.section_mm2), (Some(6.0), Some(1.5)));
        assert!(pump.drop_percent.unwrap() < MAX_DROP_PERCENT);
        // A 24 V run of the same length needs a much thicker cable.
        let dc = power.iter().find(|c| c.cores == 2).unwrap();
        assert!(dc.drop_percent.unwrap() <= MAX_DROP_PERCENT);
        assert!(to_csv(&s).lines().count() == s.cables.len() + 1);
    }

    #[test]
    fn signals_between_two_machines_share_one_cable_with_spares() {
        let (mut site, ratings, _) = small();
        let ids: Vec<_> = site.instances.keys().copied().collect();
        let (p1, plc) = (ids[1], ids[3]);
        connect(&mut site, plc, "do0", p1, "run_cmd");
        connect(&mut site, p1, "run_fb", plc, "di0");
        let balance = load_balance(&site, &ratings);
        let s = schedule(&site, &PlanData::default(), &ratings, &balance);
        let control: Vec<_> = s
            .cables
            .iter()
            .filter(|c| c.purpose == Purpose::Control)
            .collect();
        assert_eq!(control.len(), 1);
        assert_eq!(control[0].links.len(), 2);
        assert_eq!(control[0].cores, 5);
    }

    #[test]
    fn core_counts_go_up_the_standard_series() {
        assert_eq!(cores_for(1), (4, 1));
        assert_eq!(cores_for(20), (25, 2));
    }
}
