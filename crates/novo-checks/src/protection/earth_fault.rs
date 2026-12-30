//! Earth faults on the drawing: the fault loop of every circuit behind a
//! protective device, and whether it is disconnected in time.
//!
//! [`study`] walks each circuit from the load side of its overcurrent device,
//! through wires, terminals, contactors and RCDs, up to the next overcurrent
//! device. The loop impedance is the supply plus the cable in front of the
//! device plus the line and protective conductor along the path to the
//! farthest point. A wire with no length between two switching devices is
//! taken as wiring inside the board. The same answer serves the Issues list, a building check,
//! the live view and scripts.
//!
//! | Key | On | Meaning |
//! | --- | --- | --- |
//! | `supply.ze_ohm` | project | loop impedance of the supply at the origin, ohm (else from the short-circuit current or transformer) |
//! | `plant.earthing` | project | `TN-S` (default), `TN-C-S`, `TN-C`, `TT`, `IT` |
//! | `plant.earth_electrode_ohm` | project | TT: resistance `RA` of the earth electrode and protective conductor, ohm |
//! | `plant.it_first_fault_ma` | project | IT: current of a first earth fault, mA |
//! | `plant.earth_loop_ohm` | project | TT: the whole loop through earth, used for `RA` when that is not stated |
//! | `circuit_length_m` | protective device | one-way length to the farthest point, instead of adding up the wires |
//!
//! Rules (NEN 1010:2020+C1:2024, from the reading notes): table 41.1 times
//! for final circuits (up to 32 A, or 63 A with sockets), 5 s (TN) or 1 s
//! (TT) for distribution circuits, `RA × IΔn ≤ 50 V` and `RA ≤ 166 Ω` for
//! TT with an RCD. IT: a first fault needs `RA × Id ≤ 50 V`; a second fault
//! is judged with the exposed parts joined by one protective conductor and
//! the other fault on a similar circuit, so half the loop current (neutral
//! distributed, the lower of the two cases) within the TN times. Parts
//! earthed in groups, the insulation monitor and the neutral's overcurrent
//! protection are not judged. Breaker trip bands are
//! from IEC 60898-1 and the breaker's data; RCD break times are estimates
//! (IEC 61008-1 and 61009-1 are not held).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

use novo_core::{
    DeviceId, Endpoint, Netlist, Potential, PotentialId, PotentialKind, Project, SymbolId,
    SymbolInstance, SymbolRole, Wire,
};

use super::model::{DeviceType, Study, number, text};
use super::rcd::{self, RcdSpec};
use crate::calc::circuit::Status;
use crate::calc::network::{Branch, Network, SourceModel};
use crate::calc::short_circuit::{C_MIN, Impedance, Trip, check_disconnection};
use crate::calc::{num, within};
use crate::calc_checks::{
    assumed_trip_note, device_number, device_trip, protective_section, supply_source,
    supply_voltage, wire_conductor, wire_insulation, wire_length, wire_section,
};

/// Project property: supply loop impedance at the origin, ohm.
pub const SUPPLY_ZE_OHM: &str = "supply.ze_ohm";
/// Project property: resistance of the earth electrode of a TT system, ohm.
pub const EARTH_ELECTRODE_OHM: &str = "plant.earth_electrode_ohm";
/// Project property: the current of a first earth fault in an IT system
/// (leakage and earthing impedance together), mA.
pub const IT_FIRST_FAULT_MA: &str = "plant.it_first_fault_ma";
/// Device property: length of the circuit to its farthest point, m.
pub const CIRCUIT_LENGTH_M: &str = "circuit_length_m";

/// The highest earth electrode resistance of a TT system (NEN 1010 411.5,
/// Dutch addition), ohm.
pub const MAX_ELECTRODE_OHM: f64 = 166.0;
/// The conventional touch voltage limit, V AC.
const TOUCH_LIMIT_V: f64 = 50.0;

/// The earthing arrangement, as far as disconnection is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Earthing {
    Tn,
    TnC,
    Tt,
    It,
}

impl Earthing {
    /// From `plant.earthing`; TN-S when not stated.
    pub fn of(project: &Project) -> Earthing {
        match text(&project.info().properties, crate::plant::EARTHING)
            .map(|t| t.to_ascii_uppercase())
            .as_deref()
        {
            Some("TT") => Earthing::Tt,
            Some("IT") => Earthing::It,
            Some("TN-C") => Earthing::TnC,
            _ => Earthing::Tn,
        }
    }
}

/// The longest disconnection time, s (NEN 1010 411.3.2, table 41.1), for a
/// nominal voltage to earth `u0`. `IT` uses the TN times (second fault).
pub fn max_disconnection_time(system: Earthing, u0: f64, final_circuit: bool) -> f64 {
    let tt = system == Earthing::Tt;
    if !final_circuit {
        return if tt { 1.0 } else { 5.0 };
    }
    match (tt, u0) {
        (false, u) => crate::calc::pe::max_disconnection_time(u),
        (true, u) if u <= 120.0 => 0.3,
        (true, u) if u <= 230.0 => 0.2,
        (true, u) if u <= 400.0 => 0.07,
        _ => 0.04,
    }
}

/// The table is by nominal voltage to earth: 231 V of a 400 V system is the
/// 230 V row.
fn nominal_u0(u0: f64) -> f64 {
    [120.0, 230.0, 277.0, 400.0, 580.0]
        .into_iter()
        .find(|n| (u0 - n).abs() <= 0.05 * n)
        .unwrap_or(u0)
}

/// One circuit behind an overcurrent protective device.
#[derive(Debug, Clone, PartialEq)]
pub struct EarthFault {
    pub device: DeviceId,
    pub tag: String,
    pub rated_a: f64,
    pub system: Earthing,
    /// Nominal voltage to earth, V.
    pub u0: f64,
    pub final_circuit: bool,
    pub has_sockets: bool,
    pub has_lamps: bool,
    /// Tags of socket outlets and lamps on the circuit, and every other load.
    pub loads: Vec<DeviceId>,
    /// RCDs in the path: in front of the device, the device itself, or in
    /// the circuit behind it.
    pub rcds: Vec<RcdSpec>,
    /// One-way length to the farthest point, m, when known.
    pub length_m: Option<f64>,
    /// Earth fault loop impedance at the farthest point, ohm.
    pub zs_ohm: Option<f64>,
    /// Smallest earth-fault current there, A.
    pub ik_a: Option<f64>,
    /// Longest time allowed, s.
    pub limit_s: f64,
    /// Time the device that disconnects takes, s (slow side).
    pub time_s: Option<f64>,
    /// The device that disconnects, when one is shown to.
    pub cleared_by: Option<String>,
    pub status: Status,
    /// One sentence with the numbers.
    pub text: String,
    /// The wire at the farthest point.
    pub far_wire: Option<novo_core::WireId>,
    /// Set when the numbers include the feeder in front of the device.
    pub includes_feeder: bool,
    /// Every wire of the circuit had the data the loop needs.
    pub complete: bool,
    /// The pins and junctions of the circuit, up to the next overcurrent
    /// device.
    pub points: Vec<Endpoint>,
}

impl EarthFault {
    /// Whether an RCD of at most `idn_ma` covers the circuit.
    pub fn protected_by_rcd(&self, idn_ma: f64) -> bool {
        self.rcds.iter().any(|r| within(r.idn_ma, idn_ma))
    }
}

/// A conductor step of a path: section, length, conductor, insulation.
#[derive(Debug, Clone, Copy)]
struct Step {
    wire: novo_core::WireId,
}

/// What a walk from a device's load side finds.
#[derive(Debug, Default)]
struct Walk {
    /// Wires of the circuit.
    wires: BTreeSet<novo_core::WireId>,
    /// Symbols reached (the walk stops at overcurrent devices).
    symbols: BTreeSet<SymbolId>,
    /// An overcurrent breaker or fuse is fed: a distribution circuit.
    feeds_protection: bool,
    /// Wire path to the farthest endpoint whose wires all have data.
    far: Vec<Step>,
    /// Some reachable wire lacks a length or section.
    incomplete: bool,
    /// Every endpoint reached.
    points: BTreeSet<Endpoint>,
}

/// Cost of a path: wires without data, then jumps between drawn pieces of a
/// net (a path along wires always wins over a jump that would skip them),
/// then ohms (line conductor, 20 °C).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cost(u32, u32, f64);

impl Eq for Cost {}

impl Ord for Cost {
    fn cmp(&self, other: &Cost) -> std::cmp::Ordering {
        self.0
            .cmp(&other.0)
            .then(self.1.cmp(&other.1))
            .then(self.2.total_cmp(&other.2))
    }
}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Cost) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Pins that carry a line: numbered ones (`1`, `2`) and `L`. Neutral and
/// earth are shared, so a walk through them would wander into other circuits.
pub(crate) fn line_pin(symbol: &SymbolInstance, pin: u16) -> bool {
    symbol.pins.get(usize::from(pin)).is_some_and(|p| {
        let n = p.name.trim();
        !(n.starts_with('N') || n.starts_with("PE"))
    })
}

pub(crate) fn load_pins(symbol: &SymbolInstance) -> impl Iterator<Item = u16> + '_ {
    symbol.pins.iter().enumerate().filter_map(|(i, p)| {
        let even = p.name.trim().parse::<u32>().is_ok_and(|n| n % 2 == 0);
        even.then(|| u16::try_from(i).ok()).flatten()
    })
}

/// Endpoints joined by wires, per net; a net can be drawn in several pieces
/// (interruption points), which are joined with no length.
pub(crate) fn pieces(project: &Project, netlist: &Netlist) -> HashMap<Endpoint, usize> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut ids: HashMap<Endpoint, usize> = HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    for net in netlist.nets() {
        for &e in &net.endpoints {
            ids.insert(e, parent.len());
            parent.push(parent.len());
        }
    }
    for w in project.wires() {
        if let (Some(&a), Some(&b)) = (ids.get(&w.from), ids.get(&w.to)) {
            let (a, b) = (root(&mut parent, a), root(&mut parent, b));
            parent[a] = b;
        }
    }
    let keys: Vec<Endpoint> = ids.keys().copied().collect();
    for e in keys {
        let i = ids[&e];
        let r = root(&mut parent, i);
        ids.insert(e, r);
    }
    ids
}

struct Drawing<'a> {
    project: &'a Project,
    netlist: &'a Netlist,
    piece: HashMap<Endpoint, usize>,
    /// Overcurrent devices with their kind: a walk stops there.
    stops: BTreeMap<DeviceId, DeviceType>,
    /// The points drawn from each line potential (its feed symbols).
    fed: HashMap<PotentialId, Vec<Endpoint>>,
}

fn is_extra_low(p: &Potential) -> bool {
    matches!(
        p.kind,
        PotentialKind::DcPositive | PotentialKind::DcNegative
    ) || p.voltage.is_some_and(|v| v > 0.0 && v <= 50.0)
}

/// Whether a device protects an extra-low voltage circuit. Either side of the
/// device may be the one that says so. Only the protective symbols: an
/// auxiliary contact switches its own circuit.
fn switches_extra_low(project: &Project, netlist: &Netlist, symbols: &[&SymbolInstance]) -> bool {
    symbols.iter().filter(|s| protective(s)).any(|s| {
        (0..s.pins.len())
            .filter_map(|p| u16::try_from(p).ok())
            .filter_map(|p| netlist.potential_of(Endpoint::pin(s.id, p)))
            .filter_map(|p| project.potential(p))
            .any(is_extra_low)
    })
}

/// The voltage a device's circuit carries, for checks that need to know why
/// the study left it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Supply {
    /// At most 120 V DC or 50 V AC: what SELV and PELV allow.
    ExtraLow,
    /// An extra-low side, but more than that on another.
    AboveExtraLow,
    Other,
}

/// [`Supply`] of a device. A stated voltage above the limit on any pin wins
/// over the kind, as L- of a direct current system often states none.
pub(crate) fn supply_of(project: &Project, netlist: &Netlist, device: DeviceId) -> Supply {
    let symbols: Vec<_> = project
        .symbols()
        .filter(|s| device_of(s) == Some(device))
        .collect();
    if !switches_extra_low(project, netlist, &symbols) {
        return Supply::Other;
    }
    let high = symbols.iter().filter(|s| protective(s)).any(|s| {
        (0..s.pins.len())
            .filter_map(|p| u16::try_from(p).ok())
            .filter_map(|p| netlist.potential_of(Endpoint::pin(s.id, p)))
            .filter_map(|p| project.potential(p))
            .any(|p| {
                let direct = matches!(
                    p.kind,
                    PotentialKind::DcPositive | PotentialKind::DcNegative
                );
                p.voltage
                    .is_some_and(|v| v.abs() > if direct { 120.0 } else { 50.0 })
            })
    });
    if high {
        Supply::AboveExtraLow
    } else {
        Supply::ExtraLow
    }
}

/// A symbol that protects its circuit against overcurrent.
fn protective(s: &SymbolInstance) -> bool {
    crate::checks::protects_against_overload(s)
        && crate::protection::live::is_protection_symbol(s)
            .is_none_or(|n| !n.starts_with("overload_relay") && !n.starts_with("rcd"))
}

/// Where each line potential is taken up again: the pins of its feed
/// symbols. Neutral and earth are shared, so they are left out.
fn fed_points(project: &Project) -> HashMap<PotentialId, Vec<Endpoint>> {
    let mut out: HashMap<PotentialId, Vec<Endpoint>> = HashMap::new();
    for s in project.symbols() {
        let SymbolRole::PotentialFeed { potential } = s.role else {
            continue;
        };
        if project.potential(potential).is_some_and(|p| {
            is_extra_low(p)
                || matches!(
                    p.kind,
                    PotentialKind::Neutral | PotentialKind::ProtectiveEarth
                )
        }) {
            continue;
        }
        out.entry(potential).or_default().extend(
            (0..s.pins.len())
                .filter_map(|p| u16::try_from(p).ok())
                .map(|p| Endpoint::pin(s.id, p)),
        );
    }
    out
}

fn device_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    match symbol.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

impl Drawing<'_> {
    /// Walks from the load pins of `device`'s protection symbols. Its auxiliary
    /// contacts switch other circuits, which the device does not protect.
    fn walk(&self, device: DeviceId, symbols: &[&SymbolInstance]) -> Walk {
        let symbols: &Vec<&SymbolInstance> = &symbols
            .iter()
            .copied()
            .filter(|s| s.symbol.0.contains("/protection/"))
            .collect();
        let mut out = Walk::default();
        let mut best: HashMap<Endpoint, Cost> = HashMap::new();
        let mut back: HashMap<Endpoint, (Endpoint, Option<novo_core::WireId>)> = HashMap::new();
        let mut heap: BinaryHeap<Reverse<(Cost, Endpoint)>> = BinaryHeap::new();
        for s in symbols {
            for pin in load_pins(s) {
                let e = Endpoint::pin(s.id, pin);
                best.insert(e, Cost(0, 0, 0.0));
                heap.push(Reverse((Cost(0, 0, 0.0), e)));
            }
        }
        // The potentials the device itself is fed from. A walk never goes
        // back to one of them: that would reach its siblings.
        let supplied: BTreeSet<PotentialId> = symbols
            .iter()
            .flat_map(|s| {
                let load: Vec<u16> = load_pins(s).collect();
                (0..s.pins.len())
                    .filter_map(|p| u16::try_from(p).ok())
                    .filter(move |p| !load.contains(p))
                    .map(|p| Endpoint::pin(s.id, p))
            })
            .filter_map(|e| self.netlist.net_of(e))
            .flat_map(|n| self.netlist.net(n).potentials.iter().copied())
            .collect();
        let mut far: Option<(Cost, Endpoint)> = None;
        while let Some(Reverse((cost, at))) = heap.pop() {
            if best.get(&at).is_some_and(|b| *b < cost) {
                continue;
            }
            out.points.insert(at);
            if cost.0 == 0 && far.is_none_or(|(f, _)| cost.2 > f.2) {
                far = Some((cost, at));
            }
            let mut next: Vec<(Endpoint, Cost, Option<novo_core::WireId>)> = Vec::new();
            for id in self.project.wires_at(at) {
                let Some(w) = self.project.wire(id) else {
                    continue;
                };
                out.wires.insert(id);
                let other = if w.from == at { w.to } else { w.from };
                let c = match self.ohm(w) {
                    Some(r) => Cost(cost.0, cost.1, cost.2 + r),
                    None => {
                        out.incomplete = true;
                        Cost(cost.0 + 1, cost.1, cost.2)
                    }
                };
                next.push((other, c, Some(id)));
            }
            // Other drawn pieces of the same net.
            if let Some(net) = self.netlist.net_of(at) {
                let here = self.piece.get(&at);
                for &e in &self.netlist.net(net).endpoints {
                    if self.piece.get(&e) != here {
                        next.push((e, Cost(cost.0, cost.1 + 1, cost.2), None));
                    }
                }
            }
            // Across a terminal: its sides on the same net are one point.
            if let Endpoint::Pin { symbol, .. } = at
                && let Some(s) = self.project.symbol(symbol)
                && matches!(s.role, SymbolRole::Terminal { .. })
            {
                let net = self.netlist.net_of(at);
                for pin in 0..s.pins.len() {
                    let Ok(pin) = u16::try_from(pin) else {
                        continue;
                    };
                    let e = Endpoint::pin(symbol, pin);
                    if e != at && self.netlist.net_of(e) == net {
                        next.push((e, cost, None));
                    }
                }
            }
            // A named potential carries on wherever it is drawn again.
            if let Some(net) = self.netlist.net_of(at) {
                for p in &self.netlist.net(net).defined {
                    if !supplied.contains(p) {
                        for &e in self.fed.get(p).into_iter().flatten() {
                            next.push((e, cost, None));
                        }
                    }
                }
            }
            // Through the symbol.
            if let Endpoint::Pin { symbol, pin } = at
                && let Some(s) = self.project.symbol(symbol)
                && device_of(s) != Some(device)
            {
                out.symbols.insert(symbol);
                match device_of(s).and_then(|d| self.stops.get(&d)) {
                    Some(DeviceType::Mcb | DeviceType::Fuse) => out.feeds_protection = true,
                    Some(DeviceType::MotorBreaker) => {}
                    _ => {
                        for group in &s.pass_through {
                            if group.contains(&pin) && line_pin(s, pin) {
                                for &p in group {
                                    if p != pin && line_pin(s, p) {
                                        next.push((Endpoint::pin(symbol, p), cost, None));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (e, c, via) in next {
                if best.get(&e).is_none_or(|b| c < *b) {
                    best.insert(e, c);
                    back.insert(e, (at, via));
                    heap.push(Reverse((c, e)));
                }
            }
        }
        if let Some((_, mut at)) = far {
            while let Some(&(from, via)) = back.get(&at) {
                if let Some(wire) = via {
                    out.far.push(Step { wire });
                }
                at = from;
            }
            out.far.reverse();
        }
        out
    }

    /// A wire with no length between two switching or protective devices:
    /// wiring inside the board, too short to count.
    fn panel_wire(&self, w: &Wire) -> bool {
        let device = |e: Endpoint| match e {
            Endpoint::Pin { symbol, .. } => self
                .project
                .symbol(symbol)
                .is_some_and(|s| !s.pass_through.is_empty()),
            _ => false,
        };
        wire_length(self.project, w).is_none() && device(w.from) && device(w.to)
    }

    fn ohm(&self, w: &Wire) -> Option<f64> {
        if self.panel_wire(w) {
            return Some(0.0);
        }
        let length = wire_length(self.project, w)?;
        let section = wire_section(self.project, w)?;
        Some(wire_conductor(self.project, w).resistivity(20.0) * length / section)
    }

    fn branch(&self, w: &Wire) -> Option<Branch> {
        let section = wire_section(self.project, w)?;
        Branch::cable_of(
            wire_conductor(self.project, w),
            section,
            wire_length(self.project, w)?,
            1,
            wire_insulation(self.project, w),
            Some(protective_section(self.project, w).unwrap_or(section)),
        )
    }
}

/// Every overcurrent device's circuit, in tag order.
pub fn study(project: &Project, netlist: &Netlist) -> Vec<EarthFault> {
    let protection = Study::read(project, netlist);
    let mut symbols_of: BTreeMap<DeviceId, Vec<&SymbolInstance>> = BTreeMap::new();
    for s in project.symbols() {
        if let Some(d) = device_of(s) {
            symbols_of.entry(d).or_default().push(s);
        }
    }
    let stops: BTreeMap<DeviceId, DeviceType> = protection
        .devices
        .iter()
        .filter(|d| d.kind != DeviceType::OverloadRelay)
        .map(|d| (d.id, d.kind))
        .collect();
    let drawing = Drawing {
        project,
        netlist,
        piece: pieces(project, netlist),
        stops,
        fed: fed_points(project),
    };

    // The RCDs and what lies behind each.
    let rcds: Vec<(RcdSpec, Walk)> = symbols_of
        .iter()
        .filter_map(|(&d, syms)| {
            let spec = syms.iter().find_map(|s| rcd::read(project, s, d))?;
            Some((spec, drawing.walk(d, syms)))
        })
        .collect();

    let props = &project.info().properties;
    let system = Earthing::of(project);
    let positive = |key: &str| number(props, key).filter(|v| *v > 0.0);
    let ze = positive(SUPPLY_ZE_OHM);
    let electrode = positive(EARTH_ELECTRODE_OHM).or_else(|| positive("plant.earth_loop_ohm"));
    let supply = supply_source(project);
    let line_voltage = supply_voltage(project);

    let mut out = Vec::new();
    for (&device, syms) in &symbols_of {
        if !syms.iter().any(|s| protective(s)) {
            continue;
        }
        let Some(rated_a) = device_number(project, device, "rated_current_a").filter(|a| *a > 0.0)
        else {
            continue;
        };
        // Alternating current only, above extra-low voltage.
        let potential = syms
            .iter()
            .flat_map(|s| load_pins(s).map(|p| Endpoint::pin(s.id, p)))
            .find_map(|e| netlist.potential_of(e))
            .and_then(|p| project.potential(p));
        let extra_low = switches_extra_low(project, netlist, syms);
        if extra_low {
            continue;
        }
        let volts = potential
            .and_then(|p| p.voltage)
            .filter(|v| *v > 0.0)
            .unwrap_or(line_voltage);
        let u0 = nominal_u0(if volts >= 380.0 {
            volts / 3.0_f64.sqrt()
        } else {
            volts
        });
        let walk = drawing.walk(device, syms);
        if walk.wires.is_empty() {
            continue;
        }

        let mut has_sockets = false;
        let mut has_lamps = false;
        let mut loads = Vec::new();
        for s in walk.symbols.iter().filter_map(|id| project.symbol(*id)) {
            let key = s.symbol.0.as_str();
            let name = key.rsplit('/').next().unwrap_or_default();
            let socket = key.contains("/terminals/socket") && name != "socket_contact";
            let lamp = key.contains("/signalling/lamp");
            has_sockets |= socket;
            has_lamps |= lamp;
            if let Some(d) = device_of(s)
                && !loads.contains(&d)
            {
                loads.push(d);
            }
        }
        let final_circuit =
            !walk.feeds_protection && (rated_a <= 32.0 || (has_sockets && rated_a <= 63.0));
        let limit_s = max_disconnection_time(system, u0, final_circuit);

        let mut covering: Vec<RcdSpec> = Vec::new();
        for (spec, behind) in &rcds {
            let itself = spec.device == device;
            let in_front = syms.iter().any(|s| behind.symbols.contains(&s.id));
            let behind_me = symbols_of
                .get(&spec.device)
                .is_some_and(|r| r.iter().any(|s| walk.symbols.contains(&s.id)));
            if itself || in_front || behind_me {
                covering.push(spec.clone());
            }
        }

        // The loop.
        let index = protection.devices.iter().position(|d| d.id == device);
        let feeder = match ze {
            Some(_) => None,
            None => index
                .filter(|i| protection.has_upstream(*i))
                .and_then(|i| protection.network_at(i)),
        };
        // A stated Ze covers all there is in front of a device on the supply itself.
        let includes_feeder = feeder.is_some()
            || (ze.is_some() && !index.is_some_and(|i| protection.has_upstream(i)));
        let start = feeder.or_else(|| {
            let source = match ze {
                Some(z) => {
                    let z = Impedance::new(z, 0.0);
                    SourceModel {
                        z1_max: z,
                        z1_min: z,
                        z0_max: Some(z),
                        z0_min: Some(z),
                        assumptions: Vec::new(),
                    }
                }
                None => supply.clone()?,
            };
            let n = Network::new(u0 * 3.0_f64.sqrt(), source);
            let root = n.root();
            Some((n, root))
        });
        let far_wire = walk.far.last().map(|s| s.wire);
        let typed = device_number(project, device, CIRCUIT_LENGTH_M).filter(|l| *l > 0.0);
        let (length_m, branches): (Option<f64>, Option<Vec<Branch>>) = match typed {
            Some(length) => {
                let thinnest = walk
                    .wires
                    .iter()
                    .filter_map(|id| project.wire(*id))
                    .filter_map(|w| Some((wire_section(project, w)?, w)))
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let branch = thinnest.and_then(|(section, w)| {
                    Branch::cable_of(
                        wire_conductor(project, w),
                        section,
                        length,
                        1,
                        wire_insulation(project, w),
                        Some(protective_section(project, w).unwrap_or(section)),
                    )
                });
                (Some(length), branch.map(|b| vec![b]))
            }
            None => {
                let wires: Vec<&Wire> = walk
                    .far
                    .iter()
                    .filter_map(|s| project.wire(s.wire))
                    .filter(|w| !drawing.panel_wire(w))
                    .collect();
                if wires.is_empty() {
                    (None, None)
                } else {
                    (
                        wires.iter().map(|w| wire_length(project, w)).sum(),
                        wires.iter().map(|w| drawing.branch(w)).collect(),
                    )
                }
            }
        };
        let ik_a = match (start, &branches) {
            (Some((mut net, from)), Some(branches)) => {
                let mut at = from;
                for b in branches {
                    at = net.add_node(at, "wire", *b);
                }
                net.fault(at).and_then(|f| f.ik1_min_a)
            }
            _ => None,
        };

        let tag = project
            .device(device)
            .map_or_else(String::new, |d| d.tag.to_string());
        let mut circuit = EarthFault {
            device,
            tag,
            rated_a,
            system,
            u0,
            final_circuit,
            has_sockets,
            has_lamps,
            loads,
            rcds: covering,
            length_m,
            zs_ohm: ik_a.map(|i| C_MIN * u0 / i),
            ik_a,
            limit_s,
            time_s: None,
            cleared_by: None,
            status: Status::Unknown,
            text: String::new(),
            far_wire,
            includes_feeder,
            complete: typed.is_some() || !walk.incomplete,
            points: walk.points.iter().copied().collect(),
        };
        // A walk that skipped wires without data cannot prove a pass.
        let trip = device_trip(project, device);
        judge(&mut circuit, &protection, index, trip, electrode);
        if circuit.system == Earthing::It {
            judge_it_first_fault(&mut circuit, electrode, positive(IT_FIRST_FAULT_MA));
        }
        if circuit.status == Status::Pass && !circuit.complete {
            circuit.status = Status::Unknown;
            circuit.text = format!(
                "{} (some wires of the circuit have no length or cross-section, so a farther point may exist)",
                circuit.text
            );
        }
        out.push(circuit);
    }
    out.sort_by(|a, b| novo_core::natural_cmp(&a.tag, &b.tag));
    out
}

fn set(c: &mut EarthFault, status: Status, text: String) {
    c.status = status;
    c.text = text;
}

/// Decides the verdict of one circuit.
fn judge(
    c: &mut EarthFault,
    study: &Study,
    index: Option<usize>,
    trip: (Option<Trip>, bool),
    electrode: Option<f64>,
) {
    match c.system {
        Earthing::It => judge_it_second_fault(c, study, index, trip),
        Earthing::Tt => judge_tt(c, study, index, trip, electrode),
        Earthing::Tn | Earthing::TnC => judge_tn(c, study, index, trip),
    }
}

/// The second fault of an IT system: two faults in series through twice the
/// loop, disconnected within the TN time.
fn judge_it_second_fault(
    c: &mut EarthFault,
    study: &Study,
    index: Option<usize>,
    trip: (Option<Trip>, bool),
) {
    let Some(ik) = c.ik_a.map(|i| i / 2.0) else {
        set(
            c,
            Status::Unknown,
            "IT system, second fault: the fault loop is unknown: give the supply and the length and cross-section of the circuit's wires".to_owned(),
        );
        return;
    };
    c.ik_a = Some(ik);
    c.zs_ohm = c.zs_ohm.map(|z| 2.0 * z);
    let lead = format!("IT system, second fault, {} A", num(ik));
    if let Some((tag, t)) = rcd_clears(c, ik) {
        c.time_s = Some(t);
        c.cleared_by = Some(tag.clone());
        set(
            c,
            Status::Pass,
            format!("{lead}: {tag} disconnects within {} s (estimate)", num(t)),
        );
        return;
    }
    let tag = c.tag.clone();
    match overcurrent(c, study, index, trip, ik) {
        Some(Ok(t)) => {
            c.time_s = Some(t);
            c.cleared_by = Some(tag.clone());
            set(
                c,
                Status::Pass,
                format!(
                    "{lead}: {tag} disconnects within {} s, {} s allowed (estimate)",
                    num(t),
                    num(c.limit_s)
                ),
            );
        }
        Some(Err((t, why))) => {
            c.time_s = t;
            set(
                c,
                Status::Fail,
                format!("IT system, second fault (twice the loop): {why}"),
            );
        }
        None => set(
            c,
            Status::Unknown,
            format!("{lead}: the trip behaviour of {tag} is not known"),
        ),
    }
}

/// The first fault of an IT system stays on: the exposed parts may not rise
/// above 50 V. Adds its sentence to the second-fault verdict.
fn judge_it_first_fault(c: &mut EarthFault, electrode: Option<f64>, first_ma: Option<f64>) {
    let (Some(ra), Some(id)) = (electrode, first_ma) else {
        c.text = format!(
            "{}. First fault not judged: state the earth electrode resistance and the first-fault current",
            c.text
        );
        if c.status == Status::Pass {
            c.status = Status::Unknown;
        }
        return;
    };
    let volts = ra * id / 1000.0;
    if within(volts, TOUCH_LIMIT_V) {
        c.text = format!(
            "{}. First fault: {} V, at most 50 V; an insulation monitor with an alarm is required (not checked)",
            c.text,
            num(volts)
        );
    } else {
        c.status = Status::Fail;
        c.text = format!(
            "IT system, first fault: {} Ω × {} mA = {} V on the exposed parts, above 50 V",
            num(ra),
            num(id),
            num(volts)
        );
    }
}

/// The fastest RCD that disconnects a fault of `ik_a` in time.
fn rcd_clears(c: &EarthFault, ik_a: f64) -> Option<(String, f64)> {
    c.rcds
        .iter()
        .filter(|r| ik_a >= r.idn_ma / 1000.0)
        .map(|r| (r.tag.clone(), r.max_break_s(ik_a)))
        .filter(|(_, t)| within(*t, c.limit_s))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Whether the overcurrent device itself disconnects at `ik_a`: the slow
/// side of its trip band, else its stated instantaneous trip.
fn overcurrent(
    c: &EarthFault,
    study: &Study,
    index: Option<usize>,
    (trip, trip_assumed): (Option<Trip>, bool),
    ik_a: f64,
) -> Option<Result<f64, (Option<f64>, String)>> {
    let Some(curve) = index
        .and_then(|i| study.devices.get(i))
        .map(|d| &d.device.curve)
    else {
        // No curve: a stated instantaneous trip clears within 0.1 s.
        let trip = trip?;
        return Some(match check_disconnection(ik_a, c.rated_a, trip) {
            None => Ok(0.1),
            Some(f) => Err((None, assumed_trip_note(f.message, trip_assumed))),
        });
    };
    let d = {
        let (fastest, slowest, ok) = match curve.trip_time_range(ik_a) {
            None => (f64::INFINITY, f64::INFINITY, false),
            Some((lo, hi)) => (lo, hi, within(hi, c.limit_s)),
        };
        super::feeder::Disconnection {
            ik_a,
            fastest_s: fastest,
            slowest_s: slowest,
            limit_s: c.limit_s,
            ok,
            certain_a: curve.certain_current_for(c.limit_s),
        }
    };
    Some(if d.ok {
        Ok(d.slowest_s)
    } else {
        Err((Some(d.slowest_s), d.message()))
    })
}

fn judge_tn(c: &mut EarthFault, study: &Study, index: Option<usize>, trip: (Option<Trip>, bool)) {
    if c.system == Earthing::TnC && !c.rcds.is_empty() {
        let tags: Vec<&str> = c.rcds.iter().map(|r| r.tag.as_str()).collect();
        set(
            c,
            Status::Fail,
            format!(
                "{}: an RCD cannot be used in a TN-C system",
                tags.join(", ")
            ),
        );
        return;
    }
    let Some(ik) = c.ik_a else {
        set(
            c,
            Status::Unknown,
            "the fault loop is unknown: give the supply (short-circuit current, transformer or loop impedance Ze in Check > Electrical inputs) and the length and cross-section of the circuit's wires".to_owned(),
        );
        return;
    };
    let zs = c.zs_ohm.unwrap_or_default();
    if let Some((tag, t)) = rcd_clears(c, ik) {
        c.time_s = Some(t);
        c.cleared_by = Some(tag.clone());
        set(
            c,
            Status::Pass,
            format!(
                "Zs {} Ω, earth-fault current {} A: {tag} disconnects within {} s, {} s allowed (RCD time is an estimate)",
                num(zs),
                num(ik),
                num(t),
                num(c.limit_s)
            ),
        );
        return;
    }
    let tag = c.tag.clone();
    match overcurrent(c, study, index, trip, ik) {
        Some(Ok(t)) => {
            c.time_s = Some(t);
            c.cleared_by = Some(tag.clone());
            set(
                c,
                Status::Pass,
                format!(
                    "Zs {} Ω, earth-fault current {} A: {tag} disconnects within {} s, {} s allowed",
                    num(zs),
                    num(ik),
                    num(t),
                    num(c.limit_s)
                ),
            );
        }
        Some(Err((t, why))) => {
            c.time_s = t;
            set(c, Status::Fail, why);
        }
        None => set(
            c,
            Status::Unknown,
            format!(
                "earth-fault current {} A; the trip behaviour of {tag} is not known",
                num(ik)
            ),
        ),
    }
}

fn judge_tt(
    c: &mut EarthFault,
    study: &Study,
    index: Option<usize>,
    trip: (Option<Trip>, bool),
    electrode: Option<f64>,
) {
    let Some(ra) = electrode else {
        set(
            c,
            Status::Unknown,
            "TT system: state the earth electrode resistance in Check > Electrical inputs"
                .to_owned(),
        );
        return;
    };
    let ik = c.u0 / ra;
    c.zs_ohm = Some(ra);
    c.ik_a = Some(ik);
    let safe = c
        .rcds
        .iter()
        .filter(|r| within(ra * r.idn_ma / 1000.0, TOUCH_LIMIT_V))
        .count();
    if !c.rcds.is_empty() {
        if !within(ra, MAX_ELECTRODE_OHM) {
            set(
                c,
                Status::Fail,
                format!(
                    "TT system: the earth electrode is {} Ω, at most {MAX_ELECTRODE_OHM} Ω is allowed",
                    num(ra)
                ),
            );
            return;
        }
        if safe == 0 {
            let smallest = c.rcds.iter().map(|r| r.idn_ma).fold(f64::MAX, f64::min);
            set(
                c,
                Status::Fail,
                format!(
                    "TT system: RA × IΔn = {} Ω × {} mA = {} V, above 50 V; use a more sensitive RCD or a better earth electrode",
                    num(ra),
                    num(smallest),
                    num(ra * smallest / 1000.0)
                ),
            );
            return;
        }
        match rcd_clears(c, ik) {
            Some((tag, t)) => {
                c.time_s = Some(t);
                c.cleared_by = Some(tag.clone());
                set(
                    c,
                    Status::Pass,
                    format!(
                        "TT system, RA {} Ω, earth-fault current {} A: {tag} disconnects within {} s, {} s allowed (RCD time is an estimate)",
                        num(ra),
                        num(ik),
                        num(t),
                        num(c.limit_s)
                    ),
                );
            }
            None => set(
                c,
                Status::Fail,
                format!(
                    "TT system, earth-fault current {} A: no RCD in the circuit disconnects within {} s (a selective type is slower; estimate)",
                    num(ik),
                    num(c.limit_s)
                ),
            ),
        }
        return;
    }
    match overcurrent(c, study, index, trip, ik) {
        Some(Ok(t)) => {
            c.time_s = Some(t);
            c.cleared_by = Some(c.tag.clone());
            let text = format!(
                "TT system, earth-fault current {} A: {} disconnects within {} s",
                num(ik),
                c.tag,
                num(t)
            );
            set(c, Status::Pass, text);
        }
        _ => set(
            c,
            Status::Fail,
            format!(
                "TT system: through an earth electrode of {} Ω only {} A flows, which the device does not disconnect within {} s; put an RCD in front",
                num(ra),
                num(ik),
                num(c.limit_s)
            ),
        ),
    }
}

/// Project property: what the installation is for (`dwelling`, `office`,
/// `shop`, `other`). Building rules are only judged when it is stated.
pub const BUILDING_FUNCTION: &str = "building.function";
/// The values [`BUILDING_FUNCTION`] takes.
pub const BUILDING_FUNCTIONS: [&str; 4] = ["dwelling", "office", "shop", "other"];
/// The share of `IΔn` the standing leakage behind an RCD should stay under
/// (NEN 1010 531.3.2).
const LEAKAGE_SHARE: f64 = 0.3;

/// Something to tell the designer about a residual current device or a
/// circuit that needs one.
#[derive(Debug, Clone, PartialEq)]
pub struct RcdFinding {
    /// The protective device or RCD it is about.
    pub device: DeviceId,
    /// A rule is broken, not only worth a look.
    pub error: bool,
    pub text: String,
}

/// The residual current rules over the circuits of [`study`]: additional
/// protection where a building needs it, standing leakage, and selectivity
/// of RCDs in series.
pub fn rcd_findings(project: &Project, circuits: &[EarthFault]) -> Vec<RcdFinding> {
    let function =
        text(&project.info().properties, BUILDING_FUNCTION).map(|f| f.to_ascii_lowercase());
    let mut out = Vec::new();
    let mut rcds: BTreeMap<DeviceId, (&RcdSpec, BTreeSet<DeviceId>)> = BTreeMap::new();
    let mut pairs: BTreeSet<(DeviceId, DeviceId)> = BTreeSet::new();
    for c in circuits {
        for r in &c.rcds {
            rcds.entry(r.device)
                .or_insert_with(|| (r, BTreeSet::new()))
                .1
                .extend(c.loads.iter().copied());
        }
        for (i, a) in c.rcds.iter().enumerate() {
            for b in &c.rcds[i + 1..] {
                let (small, large) = if a.idn_ma <= b.idn_ma { (a, b) } else { (b, a) };
                let selective = large.selective && within(3.0 * small.idn_ma, large.idn_ma);
                if !selective && pairs.insert((small.device, large.device)) {
                    out.push(RcdFinding {
                        device: large.device,
                        error: false,
                        text: format!(
                            "{} and {} are in series and not selective: the one in front should be a selective (S) type with at least 3 times the rated residual current",
                            large.tag, small.tag
                        ),
                    });
                }
            }
        }
        let Some(function) = function.as_deref() else {
            continue;
        };
        if !c.final_circuit || c.protected_by_rcd(rcd::ADDITIONAL_PROTECTION_MA) {
            continue;
        }
        let why = if c.has_sockets && c.rated_a <= 32.0 {
            "socket outlets for general use"
        } else if c.has_lamps && function == "dwelling" {
            "lighting in a dwelling"
        } else {
            continue;
        };
        out.push(RcdFinding {
            device: c.device,
            error: true,
            text: format!("{}: {why} need an RCD of at most 30 mA", c.tag),
        });
    }
    for (device, (spec, loads)) in rcds {
        let leakage: f64 = loads
            .iter()
            .filter_map(|d| device_number(project, *d, rcd::LEAKAGE_MA))
            .filter(|l| *l > 0.0)
            .sum();
        if !within(leakage, LEAKAGE_SHARE * spec.idn_ma) {
            out.push(RcdFinding {
                device,
                error: false,
                text: format!(
                    "{}: the loads behind it leak {} mA in normal operation, more than 0.3 of its {} mA; it may trip without a fault, so split the circuits",
                    spec.tag,
                    num(leakage),
                    num(spec.idn_ma)
                ),
            });
        }
        if function.is_some() && spec.kind == super::live::RcdType::Ac {
            out.push(RcdFinding {
                device,
                error: false,
                text: format!(
                    "{}: type AC is not allowed in the Netherlands; use type A or better",
                    spec.tag
                ),
            });
        }
    }
    out
}

/// The impedance, ohm, an earth fault at each pin of a TN or TT drawing
/// drives its current through: the circuit's loop to its farthest point, so
/// the live view trips with the current the check states. Circuits whose loop
/// is not fully known are left out, and so is an IT system, where a first
/// fault does not flow through the loop.
pub fn loops(project: &Project, netlist: &Netlist) -> BTreeMap<Endpoint, f64> {
    if Earthing::of(project) == Earthing::It {
        return BTreeMap::new();
    }
    let mut out = BTreeMap::new();
    for c in study(project, netlist) {
        let Some(ik) = c.ik_a.filter(|i| c.complete && *i > 0.0) else {
            continue;
        };
        for point in c.points {
            // `U0 / Ik`: the current the check states, at the drawn voltage.
            out.insert(point, c.u0 / ik);
        }
    }
    out
}
