//! Throughput of the site: what the product and fluid path delivers over a shift, and which
//! machine limits it.
//!
//! Every machine with a product or fluid port is a station. At full speed it takes its inlet
//! rate from the buffers in front of it and puts its outlet rate into the buffers behind it, so a
//! filler may take litres and give bottles. A station is starved when its inlet buffers are
//! empty, blocked when its outlet buffers are full, and down while it is being repaired. The
//! bottleneck is the station that spends the most time working or broken, the usual "active
//! period" reading; the gain figures come from running the same shift again with that one
//! station ten per cent faster.
//!
//! Stoppages are drawn from a fixed seed, so the same site always gives the same answer.

use std::collections::{BTreeMap, BTreeSet};

use super::{Ratings, tag};
use crate::interface::{Direction, PortSpec};
use crate::model::{InstanceId, LinkKind, Site};

/// Instance setting keys (stored with the machine).
pub const RATE_SCALE: &str = "sim.speed_percent";
pub const AVAILABILITY: &str = "sim.availability_percent";
pub const REPAIR: &str = "sim.repair_min";
pub const BUFFER: &str = "sim.buffer_min";

/// Settings of one station.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// Speed against the nameplate, percent.
    pub speed_percent: f64,
    /// Share of the time the machine is not broken, percent.
    pub availability_percent: f64,
    /// Mean time to repair one stoppage, minutes.
    pub repair_min: f64,
    /// Buffer on each outlet, in minutes of the machine's own output.
    pub buffer_min: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            speed_percent: 100.0,
            availability_percent: 95.0,
            repair_min: 5.0,
            buffer_min: 1.0,
        }
    }
}

impl Settings {
    pub fn of(site: &Site, id: InstanceId) -> Self {
        let mut s = Self::default();
        let Some(i) = site.instances.get(&id) else {
            return s;
        };
        let read = |key: &str, to: &mut f64, lo: f64, hi: f64| {
            if let Some(v) = i.wizard.get(key).and_then(|v| v.parse::<f64>().ok())
                && v.is_finite()
            {
                *to = v.clamp(lo, hi);
            }
        };
        read(RATE_SCALE, &mut s.speed_percent, 0.0, 300.0);
        read(AVAILABILITY, &mut s.availability_percent, 1.0, 100.0);
        read(REPAIR, &mut s.repair_min, 0.1, 600.0);
        read(BUFFER, &mut s.buffer_min, 0.05, 600.0);
        s
    }
}

/// What a link carries, for the unit of the figures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unit {
    Items,
    Litres,
}

impl Unit {
    pub fn per_min(self) -> &'static str {
        match self {
            Unit::Items => "items/min",
            Unit::Litres => "l/min",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Station {
    id: InstanceId,
    /// Per inlet link: (link index, rate per minute at full speed).
    inlets: Vec<usize>,
    outlets: Vec<usize>,
    in_rate: f64,
    out_rate: f64,
    unit: Unit,
    settings: Settings,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Edge {
    capacity: f64,
}

/// Where a station spent its time, shares that add up to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Shares {
    pub working: f64,
    pub starved: f64,
    pub blocked: f64,
    pub down: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StationResult {
    pub instance: InstanceId,
    pub tag: String,
    pub name: String,
    pub unit: Unit,
    /// Nameplate output times the speed setting, per minute.
    pub rate: f64,
    /// What it actually gave per minute over the shift.
    pub output: f64,
    pub shares: Shares,
    /// True for the last station of a line: its output leaves the site.
    pub is_end: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gain {
    pub instance: InstanceId,
    /// Extra output of the whole line with this station 10 % faster, percent.
    pub percent: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Throughput {
    pub stations: Vec<StationResult>,
    /// The limiting station of each separate line.
    pub bottlenecks: Vec<InstanceId>,
    /// Output of the end stations over the shift, per unit.
    pub delivered: BTreeMap<Unit, f64>,
    pub gains: Vec<Gain>,
    pub shift_min: f64,
    /// Machines on a process path for which no rate is known.
    pub unrated: Vec<InstanceId>,
}

fn rate_of(spec: &PortSpec) -> Option<(Unit, f64)> {
    match spec {
        PortSpec::Product(p) if p.rate_per_min > 0.0 => Some((Unit::Items, p.rate_per_min)),
        PortSpec::Fluid(f) => f
            .flow_m3h
            .filter(|v| *v > 0.0)
            .map(|v| (Unit::Litres, v * 1000.0 / 60.0)),
        _ => None,
    }
}

struct Plant {
    stations: Vec<Station>,
    edges: Vec<Edge>,
    unrated: Vec<InstanceId>,
    /// Station order, upstream first.
    order: Vec<usize>,
}

fn build(site: &Site, ratings: &Ratings) -> Plant {
    let links: Vec<_> = site
        .links
        .values()
        .filter(|l| l.kind == LinkKind::Process)
        .collect();
    let ids: BTreeSet<InstanceId> = links
        .iter()
        .flat_map(|l| [l.from.instance, l.to.instance])
        .collect();
    let mut stations = Vec::new();
    let mut unrated = Vec::new();
    for id in ids {
        let Some(inst) = site.instances.get(&id) else {
            continue;
        };
        let used_in: Vec<&str> = links
            .iter()
            .filter(|l| l.to.instance == id)
            .map(|l| l.to.port.as_str())
            .collect();
        let used_out: Vec<&str> = links
            .iter()
            .filter(|l| l.from.instance == id)
            .map(|l| l.from.port.as_str())
            .collect();
        let descriptor = ratings.get(&inst.snapshot.module_id);
        // The rate of the ports in use on one side; several outlets share one machine, so the
        // largest of them is the machine's rate, not their sum.
        let side = |dir: Direction, used: &[&str]| {
            descriptor.and_then(|d| {
                d.ports
                    .iter()
                    .filter(|p| p.direction == dir)
                    .filter(|p| used.is_empty() || used.contains(&p.id.as_str()))
                    .filter_map(|p| rate_of(&p.spec))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
            })
        };
        let inlet = side(Direction::In, &used_in);
        let outlet = side(Direction::Out, &used_out);
        let Some((unit, out)) = outlet.or(inlet) else {
            unrated.push(id);
            continue;
        };
        stations.push(Station {
            id,
            inlets: Vec::new(),
            outlets: Vec::new(),
            in_rate: inlet.map_or(out, |i| i.1),
            out_rate: out,
            unit,
            settings: Settings::of(site, id),
        });
    }
    let index: BTreeMap<InstanceId, usize> = stations
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id, i))
        .collect();
    let mut edges = Vec::new();
    let mut downstream: Vec<Vec<usize>> = vec![Vec::new(); stations.len()];
    let mut incoming = vec![0usize; stations.len()];
    for l in &links {
        let (Some(&a), Some(&b)) = (index.get(&l.from.instance), index.get(&l.to.instance)) else {
            continue;
        };
        let s = &stations[a];
        let capacity = s.out_rate * s.settings.speed_percent / 100.0 * s.settings.buffer_min;
        let e = edges.len();
        edges.push(Edge {
            capacity: capacity.max(1.0),
        });
        stations[a].outlets.push(e);
        stations[b].inlets.push(e);
        downstream[a].push(b);
        incoming[b] += 1;
    }
    // Upstream first; a loop is broken at the station with the lowest number.
    let mut order = Vec::new();
    let mut done = vec![false; stations.len()];
    while order.len() < stations.len() {
        let next = (0..stations.len())
            .find(|&i| !done[i] && incoming[i] == 0)
            .or_else(|| (0..stations.len()).find(|&i| !done[i]));
        let Some(i) = next else {
            break;
        };
        done[i] = true;
        order.push(i);
        for &d in &downstream[i] {
            incoming[d] = incoming[d].saturating_sub(1);
        }
    }
    Plant {
        stations,
        edges,
        unrated,
        order,
    }
}

/// A small fixed-seed generator (SplitMix64), so results never change between runs.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn exponential(&mut self, mean: f64) -> f64 {
        -mean * (1.0 - self.next()).ln()
    }
}

struct Run {
    shares: Vec<Shares>,
    made: Vec<f64>,
}

const STEP_MIN: f64 = 1.0 / 60.0;

fn simulate(plant: &Plant, shift_min: f64, faster: Option<usize>) -> Run {
    let n = plant.stations.len();
    let steps = (shift_min / STEP_MIN).round() as usize;
    let mut level = vec![0.0f64; plant.edges.len()];
    let mut shares = vec![Shares::default(); n];
    let mut made = vec![0.0; n];
    // One stoppage clock per station, so a change to one station does not move the others.
    let mut rng: Vec<Rng> = plant
        .stations
        .iter()
        .map(|s| Rng(0x5eed_0000 + u64::from(s.id.0)))
        .collect();
    let failing: Vec<Option<(f64, f64)>> = plant
        .stations
        .iter()
        .map(|s| {
            let a = s.settings.availability_percent / 100.0;
            (a < 1.0).then_some((s.settings.repair_min * a / (1.0 - a), s.settings.repair_min))
        })
        .collect();
    let mut up = vec![true; n];
    let mut left: Vec<f64> = (0..n)
        .map(|i| failing[i].map_or(f64::INFINITY, |f| rng[i].exponential(f.0)))
        .collect();
    for _ in 0..steps {
        // Downstream stations first, so a buffer emptied now can be filled in the same step.
        for &i in plant.order.iter().rev() {
            let s = &plant.stations[i];
            left[i] -= STEP_MIN;
            if left[i] <= 0.0
                && let Some((mtbf, mttr)) = failing[i]
            {
                up[i] = !up[i];
                left[i] = rng[i].exponential(if up[i] { mtbf } else { mttr });
            }
            if !up[i] {
                shares[i].down += STEP_MIN;
                continue;
            }
            let speed =
                s.settings.speed_percent / 100.0 * if faster == Some(i) { 1.1 } else { 1.0 };
            let want_in = s.in_rate * speed * STEP_MIN;
            let want_out = s.out_rate * speed * STEP_MIN;
            if want_out <= 0.0 {
                shares[i].blocked += STEP_MIN;
                continue;
            }
            let have: f64 = s.inlets.iter().map(|&e| level[e]).sum();
            let room: f64 = s
                .outlets
                .iter()
                .map(|&e| (plant.edges[e].capacity - level[e]).max(0.0))
                .sum();
            let from_in = if s.inlets.is_empty() {
                1.0
            } else {
                (have / want_in).min(1.0)
            };
            let into_out = if s.outlets.is_empty() {
                1.0
            } else {
                (room / want_out).min(1.0)
            };
            let f = from_in.min(into_out);
            if !s.inlets.is_empty() && have > 0.0 {
                let take = want_in * f;
                for &e in &s.inlets {
                    level[e] -= take * level[e] / have;
                }
            }
            if !s.outlets.is_empty() && room > 0.0 {
                let give = want_out * f;
                for &e in &s.outlets {
                    let free = (plant.edges[e].capacity - level[e]).max(0.0);
                    level[e] += give * free / room;
                }
            }
            made[i] += want_out * f;
            shares[i].working += STEP_MIN * f;
            if from_in < into_out {
                shares[i].starved += STEP_MIN * (1.0 - f);
            } else {
                shares[i].blocked += STEP_MIN * (1.0 - f);
            }
        }
    }
    let total = steps as f64 * STEP_MIN;
    for s in &mut shares {
        s.working /= total;
        s.starved /= total;
        s.blocked /= total;
        s.down /= total;
    }
    Run { shares, made }
}

/// The lines: sets of stations joined by process links.
fn lines(plant: &Plant) -> Vec<Vec<usize>> {
    let mut group: Vec<usize> = (0..plant.stations.len()).collect();
    for e in 0..plant.edges.len() {
        let ends: Vec<usize> = (0..plant.stations.len())
            .filter(|&i| {
                plant.stations[i].inlets.contains(&e) || plant.stations[i].outlets.contains(&e)
            })
            .collect();
        if let [a, b] = ends[..] {
            let (from, to) = (group[b], group[a]);
            for g in &mut group {
                if *g == from {
                    *g = to;
                }
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, g) in group.iter().enumerate() {
        out.entry(*g).or_default().push(i);
    }
    out.into_values().collect()
}

fn end_output(plant: &Plant, run: &Run, line: &[usize]) -> f64 {
    line.iter()
        .filter(|&&i| plant.stations[i].outlets.is_empty())
        .map(|&i| run.made[i])
        .sum()
}

/// Runs a shift of `shift_min` minutes over the site.
pub fn throughput(site: &Site, ratings: &Ratings, shift_min: f64) -> Throughput {
    let plant = build(site, ratings);
    let base = simulate(&plant, shift_min, None);
    let mut out = Throughput {
        shift_min,
        unrated: plant.unrated.clone(),
        ..Throughput::default()
    };
    for &i in &plant.order {
        let s = &plant.stations[i];
        let is_end = s.outlets.is_empty();
        out.stations.push(StationResult {
            instance: s.id,
            tag: tag(site, s.id),
            name: site.instances[&s.id].name.clone(),
            unit: s.unit,
            rate: s.out_rate * s.settings.speed_percent / 100.0,
            output: base.made[i] / shift_min.max(STEP_MIN),
            shares: base.shares[i],
            is_end,
        });
        if is_end {
            *out.delivered.entry(s.unit).or_insert(0.0) += base.made[i];
        }
    }
    for line in lines(&plant) {
        let busiest = line.iter().copied().max_by(|&a, &b| {
            let active = |i: usize| base.shares[i].working + base.shares[i].down;
            active(a).total_cmp(&active(b))
        });
        if let Some(b) = busiest {
            out.bottlenecks.push(plant.stations[b].id);
        }
        let before = end_output(&plant, &base, &line);
        if before <= 0.0 {
            continue;
        }
        for &i in &line {
            let after = end_output(&plant, &simulate(&plant, shift_min, Some(i)), &line);
            out.gains.push(Gain {
                instance: plant.stations[i].id,
                percent: tidy(100.0 * (after - before) / before),
            });
        }
    }
    out.gains.sort_by(|a, b| {
        b.percent
            .total_cmp(&a.percent)
            .then(a.instance.cmp(&b.instance))
    });
    out
}

/// A gain that would print as "-0.0 %" is zero.
fn tidy(percent: f64) -> f64 {
    if percent.abs() < 0.05 { 0.0 } else { percent }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::testing::{add, connect, ratings};

    fn set(site: &mut Site, id: InstanceId, key: &str, value: &str) {
        site.instance_mut(id)
            .unwrap()
            .wizard
            .insert(key.into(), value.into());
    }

    /// Three belts in a row, none of which ever breaks.
    fn line() -> (Site, [InstanceId; 3]) {
        let mut site = Site::new("Line");
        let a = add(&mut site, "core.belt", "A", 0.0);
        let b = add(&mut site, "core.belt", "B", 10_000.0);
        let c = add(&mut site, "core.belt", "C", 20_000.0);
        connect(&mut site, a, "discharge", b, "inlet");
        connect(&mut site, b, "discharge", c, "inlet");
        for id in [a, b, c] {
            set(&mut site, id, AVAILABILITY, "100");
        }
        (site, [a, b, c])
    }

    #[test]
    fn the_slowest_station_sets_the_output_and_is_named() {
        let (mut site, [_, b, c]) = line();
        set(&mut site, b, RATE_SCALE, "50");
        let t = throughput(&site, &ratings(), 60.0);
        // 75 items per minute at half speed for an hour, less the first fill.
        let got = t.delivered[&Unit::Items];
        assert!((got - 2250.0).abs() < 60.0, "{got}");
        assert_eq!(t.bottlenecks, vec![b]);
        assert_eq!(t.gains[0].instance, b);
        assert!(t.gains[0].percent > 8.0);
        let last = t.stations.iter().find(|s| s.instance == c).unwrap();
        assert!(last.shares.starved > 0.4 && last.is_end);
    }

    #[test]
    fn breakdowns_cost_output_and_a_bigger_buffer_wins_some_back() {
        let (mut site, ids) = line();
        let full = throughput(&site, &ratings(), 480.0).delivered[&Unit::Items];
        for id in ids {
            set(&mut site, id, AVAILABILITY, "85");
        }
        let broken = throughput(&site, &ratings(), 480.0).delivered[&Unit::Items];
        for id in ids {
            set(&mut site, id, BUFFER, "20");
        }
        let buffered = throughput(&site, &ratings(), 480.0).delivered[&Unit::Items];
        assert!(broken < full * 0.85, "{broken} of {full}");
        assert!(buffered > broken * 1.05, "{buffered} of {broken}");
        assert_eq!(
            throughput(&site, &ratings(), 480.0).delivered[&Unit::Items],
            buffered,
            "same answer every run"
        );
    }

    #[test]
    fn a_site_without_a_process_path_has_no_stations() {
        let mut site = Site::new("Empty");
        add(&mut site, "core.pump", "P", 0.0);
        let t = throughput(&site, &ratings(), 60.0);
        assert!(t.stations.is_empty() && t.bottlenecks.is_empty());
    }
}
