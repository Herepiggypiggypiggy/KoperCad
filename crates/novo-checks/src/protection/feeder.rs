//! The prospective short-circuit current at each protective device: the
//! supply's impedance plus the feeder segments between the devices, in
//! series (IEC 60909-0 in its low-voltage simplification, the same
//! [`Network`] the Calculations window uses).
//!
//! The study reads the cable data once ([`Segment`], per neighbouring pair);
//! [`Study::points`](super::model::Study::points) then computes every device's
//! current from the supply value at hand, so a supply value typed in the
//! protection window moves every device with it.
//!
//! What is in it, and what is not (all values are estimates):
//!
//! * Maximum current: strongest source (`c_max`), conductors at 20 °C.
//! * Minimum current: the weakest source when `supply.min_short_circuit_ka`
//!   is given (else the maximum, so the minimum is optimistic and says so),
//!   `c_min`, conductors at their operating temperature, three-phase and
//!   phase-to-phase, no motor contribution (IEC 60909-0 3.8: motors only
//!   raise the maximum).
//! * Motors: induction motors behind a device (through contactors and
//!   terminals) feed back `c * ILR` each, added when their rated current is
//!   over 1 % of Ik without motors. Rated current from the motor
//!   (`rated_current_a`), ratio `starting_current_ratio` or
//!   `locked_rotor_ratio` (7 when not stated). Motors on other branches below
//!   a device count at that device with no cable between (high side).
//! * Segments: copper or aluminium conductors (wire or cable property
//!   `conductor_material`, `Cu` by default) of the wires between two devices
//!   (length, section, insulation); parallel cables (`parallel`) and busbars
//!   (`busbar_r_mohm`/`busbar_x_mohm` totals, or per-metre catalogue data and
//!   `busbar_length_m`) are in it. Terminals and switchgear impedance are
//!   not; a pair with no usable wire keeps the upstream value and is listed.
//! * Disconnection: [`Study::disconnection`] takes the slow side of the
//!   device's trip band at the smallest earth-fault current against the
//!   time of IEC 60364-4-41 (Table 41.1 up to 32 A, 5 s above).
//! * A device with a typed `ik_ka` keeps it, and the feeder below it starts
//!   from it.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{Endpoint, NetId, Netlist, Project, SymbolId, Wire};

use crate::calc::network::{Branch, Motor, Network, NodeId, SourceModel};
use crate::calc::short_circuit::Impedance;

use super::model::Study;

/// The impedance of the cable between a device and one behind it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Segment {
    /// Phase impedance with the strongest wire, resistance at 20 °C (for
    /// the maximum current). `None` when no wire between the two has both a
    /// length and a cross-section.
    pub cold: Option<Impedance>,
    /// Phase impedance with the weakest wire at operating temperature (for
    /// the minimum current).
    pub hot: Option<Impedance>,
    /// Protective conductor of the same run (cold, hot): the cable's PE core
    /// when it has one, else a conductor of the phase section (said so).
    pub pe: Option<(Impedance, Impedance)>,
}

impl Segment {
    /// A segment of one conductor type, for tests and callers that know it.
    pub fn of(cold: Impedance, hot: Impedance) -> Segment {
        Segment {
            cold: Some(cold),
            hot: Some(hot),
            pe: None,
        }
    }

    /// Adds a series impedance (a busbar, a reactor) to the phase path.
    pub fn with_series(self, z: Impedance) -> Segment {
        Segment {
            cold: Some(self.cold.unwrap_or_default() + z),
            hot: Some(self.hot.unwrap_or_default() + z),
            pe: self.pe,
        }
    }
}

/// Where a device's value comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// The device's own `ik_ka`, typed by the user.
    Typed,
    /// The supply value: no cable data upstream, so the highest value in
    /// the system, the safe side for breaking capacity.
    Supply,
    /// Calculated from the supply and the segments upstream.
    Calculated {
        /// Pairs on the path without cable data (the value there is the
        /// upstream one, which is on the high side).
        gaps: Vec<String>,
        /// The minimum current used a stated minimum supply.
        min_from_supply_min: bool,
    },
    /// No supply value, no typed value.
    Unknown,
}

/// The prospective current at one device.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Maximum three-phase current, kA.
    pub max_ka: Option<f64>,
    /// Minimum current (phase to phase, weakest source, hot conductors), kA.
    pub min_ka: Option<f64>,
    /// Smallest single-phase earth-fault current (weakest source, hot
    /// conductors, protective conductors on the way), kA. `None` when a
    /// run on the way has no protective-conductor data.
    pub earth_min_ka: Option<f64>,
    /// Earth-fault loop impedance at the device (hot), ohm.
    pub loop_ohm: Option<f64>,
    /// The part of `max_ka` that motors behind the device feed back, kA
    /// (IEC 60909-0 3.8; counted only when it matters).
    pub motor_ka: Option<f64>,
    pub origin: Origin,
}

impl Point {
    fn unknown() -> Point {
        Point {
            max_ka: None,
            min_ka: None,
            earth_min_ka: None,
            loop_ohm: None,
            motor_ka: None,
            origin: Origin::Unknown,
        }
    }

    /// Whether the value is the supply's rather than the device's own.
    pub fn at_supply(&self) -> bool {
        matches!(self.origin, Origin::Supply)
    }
}

/// One wire's phase and protective impedance.
#[derive(Debug, Clone, Copy)]
struct Zw {
    cold: Impedance,
    hot: Impedance,
    pe: Option<(Impedance, Impedance)>,
}

impl std::ops::Add for Zw {
    type Output = Zw;
    fn add(self, o: Zw) -> Zw {
        Zw {
            cold: self.cold + o.cold,
            hot: self.hot + o.hot,
            pe: self.pe.zip(o.pe).map(|(a, b)| (a.0 + b.0, a.1 + b.1)),
        }
    }
}

/// The wire's impedance. A wire property `parallel` (2 for a doubled cable)
/// divides the phase impedance; the protective conductor is not doubled. The
/// protective conductor is the cable's PE core when the wire is a core of a
/// cable that has one, else as thick as the phase conductor.
fn wire_z(project: &Project, wire: &Wire) -> Option<Zw> {
    let length = crate::calc_checks::wire_length(project, wire)?;
    let section = crate::calc_checks::wire_section(project, wire)?;
    let parallel = super::model::number(&wire.properties, "parallel")
        .filter(|p| *p >= 1.0)
        .map_or(1, |p| p as u32);
    let pe_mm2 = crate::calc_checks::protective_section(project, wire).unwrap_or(section);
    let b = Branch::cable_of(
        crate::calc_checks::wire_conductor(project, wire),
        section,
        length,
        parallel,
        crate::calc_checks::wire_insulation(project, wire),
        Some(pe_mm2),
    )?;
    Some(Zw {
        cold: b.cold,
        hot: b.hot,
        pe: b.pe,
    })
}

fn touches(wire: &Wire, symbol: SymbolId) -> bool {
    [wire.from, wire.to]
        .iter()
        .any(|e| matches!(e, Endpoint::Pin { symbol: s, .. } if *s == symbol))
}

/// One hop of a feeder: a net and the two symbols it joins (a protective
/// device, a contactor or other pass-through part).
pub(super) type Hop = (u32, SymbolId, SymbolId);

/// The impedance of one hop as (strongest wire, weakest wire): the wire at
/// each end of the net (one wire when the same wire touches both; two in
/// series when a terminal sits between).
fn hop_z(project: &Project, netlist: &Netlist, hop: Hop) -> Option<(Zw, Zw)> {
    let (n, from, to) = hop;
    let wires: Vec<&Wire> = project
        .wires()
        .filter(|w| netlist.net_of_wire(w) == Some(NetId(n)))
        .collect();
    let data = |pred: &dyn Fn(&Wire) -> bool| -> Vec<Zw> {
        wires
            .iter()
            .filter(|w| pred(w))
            .filter_map(|w| wire_z(project, w))
            .collect()
    };
    let best = |v: &[Zw]| {
        v.iter()
            .copied()
            .min_by(|a, b| a.cold.magnitude().total_cmp(&b.cold.magnitude()))
    };
    let worst = |v: &[Zw]| {
        v.iter()
            .copied()
            .max_by(|a, b| a.hot.magnitude().total_cmp(&b.hot.magnitude()))
    };
    let direct = data(&|w| touches(w, from) && touches(w, to));
    if !direct.is_empty() {
        return best(&direct).zip(worst(&direct));
    }
    let (u, d) = (data(&|w| touches(w, from)), data(&|w| touches(w, to)));
    match (u.is_empty(), d.is_empty()) {
        (true, true) => None,
        (false, true) => best(&u).zip(worst(&u)),
        (true, false) => best(&d).zip(worst(&d)),
        (false, false) => Some((best(&u)? + best(&d)?, worst(&u)? + worst(&d)?)),
    }
}

/// The cable down a feeder path, one `Vec<Hop>` per phase net the path was
/// found on. Hops are in series; over the phases the strongest path counts
/// for the maximum current and the weakest for the minimum. A hop without
/// usable wire data counts as zero, a path with no data at all is no segment.
pub(super) fn segment(project: &Project, netlist: &Netlist, paths: &[Vec<Hop>]) -> Segment {
    let mut cold: Option<Impedance> = None;
    let mut hot: Option<(Impedance, Option<(Impedance, Impedance)>)> = None;
    let mut pe_ok = true;
    for path in paths {
        let mut c = Impedance::default();
        let mut h = Impedance::default();
        let mut pe = (Impedance::default(), Impedance::default());
        let mut pe_known = true;
        let mut any = false;
        for &hop in path {
            if let Some((lo, hi)) = hop_z(project, netlist, hop) {
                c = c + lo.cold;
                h = h + hi.hot;
                match hi.pe {
                    Some(p) => pe = (pe.0 + p.0, pe.1 + p.1),
                    None => pe_known = false,
                }
                any = true;
            }
        }
        if !any {
            continue;
        }
        if cold.is_none_or(|k| c.magnitude() < k.magnitude()) {
            cold = Some(c);
        }
        if hot.is_none_or(|(k, _)| h.magnitude() > k.magnitude()) {
            hot = Some((h, pe_known.then_some(pe)));
        }
        pe_ok &= pe_known;
    }
    let _ = pe_ok;
    Segment {
        cold,
        hot: hot.map(|(h, _)| h),
        pe: hot.and_then(|(_, p)| p),
    }
}

/// The time a protective device needs to clear the smallest earth-fault
/// current against the time the standard allows (IEC 60364-4-41 411.3.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disconnection {
    /// The earth-fault current, A.
    pub ik_a: f64,
    /// Fastest the device can clear it, s (the band's fast side).
    pub fastest_s: f64,
    /// Slowest the device is allowed to take, s; infinite when the device
    /// is not guaranteed to trip at this current at all.
    pub slowest_s: f64,
    /// Longest disconnection time allowed, s.
    pub limit_s: f64,
    /// Whether the slow side of the band is within the limit.
    pub ok: bool,
    /// The lowest current that clears within the limit with certainty, A.
    pub certain_a: Option<f64>,
}

/// The table is by nominal line-to-earth voltage: 231 V of a 400 V system
/// is the 230 V row, 398 V of 690 V the 400 V row.
fn nominal_u0(u0: f64) -> f64 {
    [120.0, 230.0, 277.0, 400.0, 580.0]
        .into_iter()
        .find(|n| (u0 - n).abs() <= 0.05 * n)
        .unwrap_or(u0)
}

/// The longest disconnection time in a TN system: circuits with a rated
/// current up to 32 A by `u0` (IEC 60364-4-41 Table 41.1), 5 s above that
/// (411.3.2.3, distribution circuits).
pub fn disconnection_limit_s(rated_a: f64, voltage_ll: f64) -> f64 {
    if rated_a <= 32.0 {
        crate::calc::pe::max_disconnection_time(nominal_u0(voltage_ll / 3.0_f64.sqrt()))
    } else {
        5.0
    }
}

impl Disconnection {
    /// The finding text.
    pub fn message(&self) -> String {
        use crate::calc::num;
        let took = if self.slowest_s.is_finite() {
            format!("clears it within {} s", num(self.slowest_s))
        } else if self.fastest_s.is_finite() {
            "is not certain to clear it".to_owned()
        } else {
            "does not trip".to_owned()
        };
        let needs = self.certain_a.map_or(String::new(), |a| {
            format!(
                "; it clears within {} s from {} A",
                num(self.limit_s),
                num(a)
            )
        });
        format!(
            "the smallest earth-fault current at the end of the cable is {} A, where the device {took}, at most {} s allowed{needs} (estimate, from the device's trip band)",
            num(self.ik_a),
            num(self.limit_s)
        )
    }
}

impl Study {
    /// Disconnection time of device `i` at the earth-fault current `ik_a`
    /// (from its trip band). `None` when the device has no curve rating.
    pub fn disconnection(&self, i: usize, ik_a: f64) -> Option<Disconnection> {
        let d = self.devices.get(i)?;
        // An overload relay does not clear a short circuit.
        if d.kind == super::model::DeviceType::OverloadRelay {
            return None;
        }
        let curve = &d.device.curve;
        let limit = disconnection_limit_s(curve.rated_a, self.voltage_ll_for_limit());
        let (fastest, slowest, ok) = match curve.trip_time_range(ik_a) {
            None => (f64::INFINITY, f64::INFINITY, false),
            Some((lo, hi)) => (lo, hi, hi <= limit),
        };
        Some(Disconnection {
            ik_a,
            fastest_s: fastest,
            slowest_s: slowest,
            limit_s: limit,
            ok,
            certain_a: curve.certain_current_for(limit),
        })
    }

    fn voltage_ll_for_limit(&self) -> f64 {
        self.voltage_v
    }

    /// The prospective current at every device, in [`Study::devices`] order.
    ///
    /// A device behind several upstream devices takes the highest maximum
    /// and the lowest minimum over its paths.
    pub fn points(&self) -> Vec<Point> {
        let mut out: Vec<Point> = vec![Point::unknown(); self.devices.len()];
        let supply = self.supply_ka;
        for (i, d) in self.devices.iter().enumerate() {
            if let Some(k) = d.typed_ik_ka {
                out[i] = Point {
                    max_ka: Some(k),
                    min_ka: None,
                    earth_min_ka: None,
                    loop_ohm: None,
                    motor_ka: None,
                    origin: Origin::Typed,
                };
            } else if supply.is_some() && !self.has_upstream(i) {
                // Nothing upstream: the supply's own terminals.
                out[i] = Point {
                    max_ka: supply,
                    min_ka: self.supply_min_ka.or(supply),
                    earth_min_ka: None,
                    loop_ohm: None,
                    motor_ka: None,
                    origin: Origin::Supply,
                };
            }
        }
        let Some(supply) = supply else {
            return out;
        };
        let Some(source) =
            SourceModel::from_short_circuit(supply, self.supply_min_ka, self.voltage_v)
        else {
            return out;
        };
        let mut calc: BTreeMap<usize, Point> = BTreeMap::new();
        for path in self.chains() {
            // First pass: the network down the path (a typed device starts a
            // new one), then the motors on it, then the faults.
            let mut nets: Vec<Network> = vec![Network::new(self.voltage_v, source.clone())];
            let mut at_of: Vec<(usize, NodeId)> = Vec::new();
            let mut gaps_of: Vec<Vec<String>> = Vec::new();
            let mut gaps: Vec<String> = Vec::new();
            for (pos, &i) in path.iter().enumerate() {
                if pos > 0 {
                    let up = path[pos - 1];
                    let seg = self.devices[up]
                        .downstream
                        .iter()
                        .position(|&d| d == i)
                        .and_then(|k| self.devices[up].feeds.get(k))
                        .copied()
                        .unwrap_or_default();
                    let branch = match (seg.cold, seg.hot) {
                        (Some(c), Some(h)) => Branch {
                            cold: c,
                            hot: h,
                            pe: seg.pe,
                        },
                        _ => {
                            gaps.push(format!(
                                "{} to {}",
                                self.devices[up].tag, self.devices[i].tag
                            ));
                            Branch::impedance(Impedance::default())
                        }
                    };
                    let last = nets.len() - 1;
                    let parent = at_of[pos - 1].1;
                    let node = nets[last].add_node(parent, &self.devices[i].tag, branch);
                    at_of.push((last, node));
                } else {
                    at_of.push((0, nets[0].root()));
                }
                if let Some(k) = self.devices[i].typed_ik_ka {
                    // The user's figure here; the feeder below starts from it.
                    if let Some(s) = SourceModel::from_short_circuit(k, None, self.voltage_v) {
                        let net = Network::new(self.voltage_v, s);
                        let root = net.root();
                        nets.push(net);
                        *at_of.last_mut().unwrap_or(&mut (0, root)) = (nets.len() - 1, root);
                        gaps.clear();
                    }
                }
                gaps_of.push(gaps.clone());
            }
            // Motors: each device's own at its node; those of devices on
            // other branches at the deepest path node above them (their
            // cable is not in the path, so no impedance is counted: the
            // high side).
            let mut attach: Vec<Vec<usize>> = path.iter().map(|&i| vec![i]).collect();
            let below_root: BTreeSet<usize> = self.descendants(path[0]).into_iter().collect();
            for d in below_root.into_iter().filter(|d| !path.contains(d)) {
                let deepest = (0..path.len())
                    .rev()
                    .find(|&p| self.descendants(path[p]).contains(&d));
                if let Some(p) = deepest {
                    attach[p].push(d);
                }
            }
            for (pos, group) in attach.iter().enumerate() {
                let (ni, node) = at_of[pos];
                for &d in group {
                    for m in &self.devices[d].motors {
                        if let Some(rated) = m.rated_a {
                            nets[ni].add_motors(
                                node,
                                Motor {
                                    rated_current_a: rated,
                                    locked_rotor_ratio: m.ratio,
                                    count: 1,
                                },
                            );
                        }
                    }
                }
            }
            for (pos, &i) in path.iter().enumerate() {
                let (ni, at) = at_of[pos];
                let gaps = &gaps_of[pos];
                let net = &nets[ni];
                let typed = self.devices[i].typed_ik_ka;
                if typed.is_some() {
                    continue;
                }
                let Some(f) = net.fault(at) else { continue };
                let motor_ka = f.ik3_max_a * f.motor_share / 1000.0;
                if pos == 0 {
                    if motor_ka > 0.0
                        && let Some(pt) = out.get_mut(i)
                    {
                        pt.max_ka = pt.max_ka.map(|m| m + motor_ka);
                        pt.motor_ka = Some(motor_ka);
                    }
                    continue;
                }
                let p = Point {
                    max_ka: Some(if gaps.len() == pos {
                        supply + motor_ka
                    } else {
                        f.ik3_max_a / 1000.0
                    }),
                    min_ka: Some(f.ik2_min_a / 1000.0),
                    earth_min_ka: f.ik1_min_a.map(|a| a / 1000.0),
                    loop_ohm: f.loop_min.map(|z| z.magnitude()),
                    motor_ka: (motor_ka > 0.0).then_some(motor_ka),
                    origin: if gaps.len() == pos {
                        // No cable data on the way down: the supply value.
                        Origin::Supply
                    } else {
                        Origin::Calculated {
                            gaps: gaps.clone(),
                            min_from_supply_min: self.supply_min_ka.is_some(),
                        }
                    },
                };
                calc.entry(i)
                    .and_modify(|old| {
                        old.max_ka = match (old.max_ka, p.max_ka) {
                            (Some(a), Some(b)) => Some(a.max(b)),
                            (a, b) => a.or(b),
                        };
                        old.min_ka = match (old.min_ka, p.min_ka) {
                            (Some(a), Some(b)) => Some(a.min(b)),
                            (a, b) => a.or(b),
                        };
                        old.motor_ka = match (old.motor_ka, p.motor_ka) {
                            (Some(a), Some(b)) => Some(a.max(b)),
                            (a, b) => a.or(b),
                        };
                        // The loop of the weakest path counts.
                        if let (Some(a), Some(b)) = (old.earth_min_ka, p.earth_min_ka) {
                            if b < a {
                                old.earth_min_ka = Some(b);
                                old.loop_ohm = p.loop_ohm;
                            }
                        } else {
                            old.earth_min_ka = None;
                            old.loop_ohm = None;
                        }
                        if let (
                            Origin::Calculated { gaps: g, .. },
                            Origin::Calculated { gaps: n, .. },
                        ) = (&mut old.origin, &p.origin)
                        {
                            g.retain(|x| n.contains(x));
                        }
                    })
                    .or_insert(p);
            }
        }
        for (i, p) in calc {
            out[i] = p;
        }
        out
    }

    /// Every device behind device `i`, at any depth.
    pub fn descendants(&self, i: usize) -> Vec<usize> {
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut stack = vec![i];
        while let Some(at) = stack.pop() {
            for &d in &self.devices[at].downstream {
                if d != i && seen.insert(d) {
                    stack.push(d);
                }
            }
        }
        seen.into_iter().collect()
    }

    /// Motors behind a device that have no rated current (left out of the
    /// fault current, listed so the user can enter it).
    pub fn motors_without_current(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .devices
            .iter()
            .flat_map(|d| d.motors.iter())
            .filter(|m| m.rated_a.is_none())
            .map(|m| m.tag.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The feeder down to device `i` as a network and the node of the
    /// device, for faults behind it (the circuit the device protects). With
    /// several paths the one with the smallest earth-fault current. `None`
    /// without a supply value. A typed `ik_ka` at an upstream device starts
    /// the feeder below it, as in [`Study::points`].
    pub fn network_at(&self, i: usize) -> Option<(Network, NodeId)> {
        let supply = self.supply_ka?;
        let source = SourceModel::from_short_circuit(supply, self.supply_min_ka, self.voltage_v)?;
        let mut best: Option<(f64, Network, NodeId)> = None;
        for path in self.chains() {
            let Some(end) = path.iter().position(|&d| d == i) else {
                continue;
            };
            let mut net = Network::new(self.voltage_v, source.clone());
            let mut at = net.root();
            for pos in 0..=end {
                let d = path[pos];
                if pos > 0 {
                    let up = path[pos - 1];
                    let seg = self.devices[up]
                        .downstream
                        .iter()
                        .position(|&x| x == d)
                        .and_then(|k| self.devices[up].feeds.get(k))
                        .copied()
                        .unwrap_or_default();
                    let branch = match (seg.cold, seg.hot) {
                        (Some(c), Some(h)) => Branch {
                            cold: c,
                            hot: h,
                            pe: seg.pe,
                        },
                        _ => Branch::impedance(Impedance::default()),
                    };
                    at = net.add_node(at, &self.devices[d].tag, branch);
                }
                if let Some(k) = self.devices[d].typed_ik_ka
                    && let Some(s) = SourceModel::from_short_circuit(k, None, self.voltage_v)
                {
                    net = Network::new(self.voltage_v, s);
                    at = net.root();
                }
            }
            let score = net
                .fault(at)
                .and_then(|f| f.ik1_min_a.or(Some(f.ik2_min_a)))
                .unwrap_or(f64::MAX);
            if best.as_ref().is_none_or(|(b, _, _)| score < *b) {
                best = Some((score, net, at));
            }
        }
        best.map(|(_, n, a)| (n, a))
    }
}
