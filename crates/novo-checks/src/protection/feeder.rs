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
//!   phase-to-phase, no motor contribution.
//! * Segments: copper conductors of the wires between two devices (length,
//!   section, insulation). Cores in parallel, busbars, terminals and
//!   switchgear impedance are not in it; a pair with no usable wire keeps the
//!   upstream value and is listed.
//! * A device with a typed `ik_ka` keeps it, and the feeder below it starts
//!   from it.

use std::collections::BTreeMap;

use novo_core::{Endpoint, NetId, Netlist, Project, SymbolId, Wire};

use crate::calc::network::{Branch, Network, NodeId, SourceModel};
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
}

impl Segment {
    /// A segment of one conductor type, for tests and callers that know it.
    pub fn of(cold: Impedance, hot: Impedance) -> Segment {
        Segment {
            cold: Some(cold),
            hot: Some(hot),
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
    pub origin: Origin,
}

impl Point {
    fn unknown() -> Point {
        Point {
            max_ka: None,
            min_ka: None,
            origin: Origin::Unknown,
        }
    }

    /// Whether the value is the supply's rather than the device's own.
    pub fn at_supply(&self) -> bool {
        matches!(self.origin, Origin::Supply)
    }
}

/// The best wire touching `symbol` in the nets, as (cold, hot) impedance.
fn wire_z(project: &Project, wire: &Wire) -> Option<(Impedance, Impedance)> {
    let length = crate::calc_checks::wire_length(project, wire)?;
    let section = crate::calc_checks::wire_section(project, wire)?;
    let b = Branch::cable(
        section,
        length,
        1,
        crate::calc_checks::wire_insulation(project, wire),
        None,
    )?;
    Some((b.cold, b.hot))
}

fn touches(wire: &Wire, symbol: SymbolId) -> bool {
    [wire.from, wire.to]
        .iter()
        .any(|e| matches!(e, Endpoint::Pin { symbol: s, .. } if *s == symbol))
}

/// One hop of a feeder: a net and the two symbols it joins (a protective
/// device, a contactor or other pass-through part).
pub(super) type Hop = (u32, SymbolId, SymbolId);

/// The impedance of one hop: the wire at each end of the net (one wire when
/// the same wire touches both; two in series when a terminal sits between).
fn hop_z(
    project: &Project,
    netlist: &Netlist,
    hop: Hop,
) -> Option<((Impedance, Impedance), (Impedance, Impedance))> {
    let (n, from, to) = hop;
    let wires: Vec<&Wire> = project
        .wires()
        .filter(|w| netlist.net_of_wire(w) == Some(NetId(n)))
        .collect();
    let data = |pred: &dyn Fn(&Wire) -> bool| -> Vec<(Impedance, Impedance)> {
        wires
            .iter()
            .filter(|w| pred(w))
            .filter_map(|w| wire_z(project, w))
            .collect()
    };
    let best = |v: &[(Impedance, Impedance)]| {
        v.iter()
            .copied()
            .min_by(|a, b| a.0.magnitude().total_cmp(&b.0.magnitude()))
    };
    let worst = |v: &[(Impedance, Impedance)]| {
        v.iter()
            .copied()
            .max_by(|a, b| a.1.magnitude().total_cmp(&b.1.magnitude()))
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
        (false, false) => {
            let add = |a: (Impedance, Impedance), b: (Impedance, Impedance)| (a.0 + b.0, a.1 + b.1);
            let lo = add(best(&u)?, best(&d)?);
            let hi = add(worst(&u)?, worst(&d)?);
            Some((lo, hi))
        }
    }
}

/// The cable down a feeder path, one `Vec<Hop>` per phase net the path was
/// found on. Hops are in series; over the phases the strongest path counts
/// for the maximum current and the weakest for the minimum. A hop without
/// usable wire data counts as zero, a path with no data at all is no segment.
pub(super) fn segment(project: &Project, netlist: &Netlist, paths: &[Vec<Hop>]) -> Segment {
    let mut cold: Option<Impedance> = None;
    let mut hot: Option<Impedance> = None;
    for path in paths {
        let mut c = Impedance::default();
        let mut h = Impedance::default();
        let mut any = false;
        for &hop in path {
            if let Some((lo, hi)) = hop_z(project, netlist, hop) {
                c = c + lo.0;
                h = h + hi.1;
                any = true;
            }
        }
        if !any {
            continue;
        }
        if cold.is_none_or(|k| c.magnitude() < k.magnitude()) {
            cold = Some(c);
        }
        if hot.is_none_or(|k| h.magnitude() > k.magnitude()) {
            hot = Some(h);
        }
    }
    Segment { cold, hot }
}

impl Study {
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
                    origin: Origin::Typed,
                };
            } else if supply.is_some() && !self.has_upstream(i) {
                // Nothing upstream: the supply's own terminals.
                out[i] = Point {
                    max_ka: supply,
                    min_ka: self.supply_min_ka.or(supply),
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
            let mut net = Network::new(self.voltage_v, source.clone());
            let mut at: NodeId = net.root();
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
                            pe: None,
                        },
                        _ => {
                            gaps.push(format!(
                                "{} to {}",
                                self.devices[up].tag, self.devices[i].tag
                            ));
                            Branch::impedance(Impedance::default())
                        }
                    };
                    at = net.add_node(at, &self.devices[i].tag, branch);
                }
                let typed = self.devices[i].typed_ik_ka;
                if let Some(k) = typed {
                    // The user's figure here; the feeder below starts from it.
                    if let Some(s) = SourceModel::from_short_circuit(k, None, self.voltage_v) {
                        net = Network::new(self.voltage_v, s);
                        at = net.root();
                        gaps.clear();
                    }
                    continue;
                }
                if pos == 0 {
                    continue;
                }
                let Some(f) = net.fault(at) else { continue };
                let p = Point {
                    max_ka: Some(if gaps.len() == pos {
                        supply
                    } else {
                        f.ik3_max_a / 1000.0
                    }),
                    min_ka: Some(f.ik2_min_a / 1000.0),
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
}
