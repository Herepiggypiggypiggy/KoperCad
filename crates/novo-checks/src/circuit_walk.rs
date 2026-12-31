//! Every conductor a protective device protects, and what each one carries.
//!
//! The walk starts at the load pins of the device and goes along the wires,
//! between the drawn pieces of a net and through the line poles of switching
//! devices and terminals, until the next short-circuit protective device or a
//! load. A wire behind a contactor, in a star-delta run or in a branch is a
//! conductor of the circuit like the first one.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

use novo_core::{
    DeviceId, Endpoint, NetId, Netlist, PotentialKind, Project, SymbolInstance, SymbolRole, WireId,
};

use crate::calc::starter::{MotorSpec, motor_current};
use crate::calc_checks::{LOAD_CURRENT_A, device_number, number, supply_voltage};
use crate::checks::protects_against_overload;
use crate::protection::earth_fault::{line_pin, load_pins};
use crate::standards::keys;

/// One conductor of a circuit.
#[derive(Debug, Clone)]
pub(crate) struct Conductor {
    pub wire: WireId,
    /// What it carries, A; `None` when it is not known.
    pub load_a: Option<f64>,
    /// The part of the line current in it: 1/√3 for a lead of one winding end
    /// of a star-delta motor.
    pub share: f64,
    /// The setting of an overload relay the current passes through before it.
    pub relay_setting_a: Option<f64>,
    /// The overload relays on the way.
    pub relays: Vec<DeviceId>,
    /// An overload relay is on the way and states no setting.
    pub relay_unset: bool,
    /// How the current was found, when it is not simply stated.
    pub note: Option<String>,
    /// Whether a motor is fed through it.
    pub feeds_motor: bool,
}

fn device_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    match symbol.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

/// A fuse or breaker: the circuit ends at its line pins.
pub(crate) fn breaks_short_circuits(symbol: &SymbolInstance) -> bool {
    protects_against_overload(symbol) && !overload_relay(symbol)
}

fn overload_relay(symbol: &SymbolInstance) -> bool {
    symbol
        .symbol
        .0
        .rsplit('/')
        .next()
        .is_some_and(|n| n.starts_with("overload_relay"))
}

/// What a load pin belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    Motor,
    /// A coil: its device's rating is that of the contacts, not of the coil.
    Coil,
    Other,
}

fn kind_of(symbol: &SymbolInstance) -> Load {
    let key = symbol.symbol.0.as_str();
    if key.contains("/motors/") {
        Load::Motor
    } else if key.contains("/coils/") || key.contains("/contacts/") {
        Load::Coil
    } else {
        Load::Other
    }
}

/// The current a load device draws: its plate or full-load current, or for a
/// motor the estimate from its power.
fn load_current(project: &Project, device: DeviceId, kind: Load) -> Option<f64> {
    let stated = |key| device_number(project, device, key).filter(|a| *a > 0.0);
    match kind {
        // A device's rating is not what a coil, a supply unit or a relay draws:
        // only a stated full-load current counts.
        Load::Coil => None,
        Load::Other => stated(keys::FLC_A),
        Load::Motor => crate::calc_checks::rating_a(project, device)
            .filter(|a| *a > 0.0)
            .or_else(|| stated(keys::FLC_A))
            .or_else(|| {
                let power_kw = stated("power_kw")?;
                motor_current(&MotorSpec {
                    power_kw,
                    voltage: supply_voltage(project),
                    rated_current_a: None,
                    efficiency: None,
                    cos_phi: None,
                    start_time_s: None,
                })
                .map(|(a, _)| a)
            }),
    }
}

/// The conductors of the circuit of `device`, whose symbols are `symbols`.
pub(crate) fn conductors(
    project: &Project,
    netlist: &Netlist,
    piece: &HashMap<Endpoint, usize>,
    device: DeviceId,
    symbols: &[&SymbolInstance],
) -> Vec<Conductor> {
    walk(project, netlist, piece, device, symbols, None)
}

/// The conductors on the output side of a frequency converter: the walk starts
/// at its motor terminals `U V W` and takes none of its supply wiring.
pub(crate) fn drive_output_conductors(
    project: &Project,
    netlist: &Netlist,
    piece: &HashMap<Endpoint, usize>,
    device: DeviceId,
    symbols: &[&SymbolInstance],
) -> Vec<Conductor> {
    fn output(s: &SymbolInstance) -> Vec<u16> {
        (0u16..)
            .zip(&s.pins)
            .filter(|(_, p)| matches!(p.name.trim(), "U" | "V" | "W"))
            .map(|(i, _)| i)
            .collect()
    }
    walk(project, netlist, piece, device, symbols, Some(output))
}

/// The pins of a symbol to start a walk at.
type StartPins = fn(&SymbolInstance) -> Vec<u16>;

/// `from`: the pins to start at; `None` starts at the load side of a protective
/// device and takes every wire that lands on it.
fn walk(
    project: &Project,
    netlist: &Netlist,
    piece: &HashMap<Endpoint, usize>,
    device: DeviceId,
    symbols: &[&SymbolInstance],
    from: Option<StartPins>,
) -> Vec<Conductor> {
    // The piece each net was first jumped from: a jump from a second piece
    // reaches what is left, further ones add nothing (a big net would
    // otherwise cost the square of its size).
    let mut jumped: HashMap<NetId, Vec<Option<usize>>> = HashMap::new();
    // How many gaps between drawn pieces of a net a point lies behind: a way
    // along the wires always wins over one that jumps.
    let mut best: HashMap<Endpoint, (usize, usize)> = HashMap::new();
    let mut back: HashMap<Endpoint, (Endpoint, Option<WireId>)> = HashMap::new();
    let mut queue: BinaryHeap<Reverse<((usize, usize), Endpoint)>> = BinaryHeap::new();
    let mut wires: BTreeSet<WireId> = BTreeSet::new();
    // A device's auxiliary contacts switch control wiring: they are not its
    // power path.
    for s in symbols
        .iter()
        .filter(|s| !s.symbol.0.contains("/contacts/"))
    {
        for (index, _) in s.pins.iter().enumerate() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            // The wire landing on any pin of the device is its own.
            if from.is_none() {
                wires.extend(project.wires_at(Endpoint::pin(s.id, index)));
            }
        }
        let start = from.map_or_else(|| load_pins(s).collect(), |f| f(s));
        for pin in start {
            let e = Endpoint::pin(s.id, pin);
            best.insert(e, (0, 0));
            queue.push(Reverse(((0, 0), e)));
        }
    }
    // Pins of load devices reached, per device.
    let mut loads: Vec<(Endpoint, DeviceId, Load)> = Vec::new();
    let mut done: BTreeSet<Endpoint> = BTreeSet::new();
    while let Some(Reverse((_, at))) = queue.pop() {
        if !done.insert(at) {
            continue;
        }
        let cost = best[&at];
        let mut next: Vec<(Endpoint, Option<WireId>, usize)> = Vec::new();
        // Neutral and earth carry no load of their own: not followed.
        if netlist
            .net_of(at)
            .and_then(|n| netlist.net(n).potential())
            .and_then(|p| project.potential(p))
            .is_some_and(|p| {
                matches!(
                    p.kind,
                    PotentialKind::Neutral | PotentialKind::ProtectiveEarth
                )
            })
        {
            continue;
        }
        for id in project.wires_at(at) {
            let Some(w) = project.wire(id) else {
                continue;
            };
            wires.insert(id);
            next.push((if w.from == at { w.to } else { w.from }, Some(id), 0));
        }
        if let Some(net) = netlist.net_of(at) {
            let here = piece.get(&at).copied();
            let from = jumped.entry(net).or_default();
            if from.len() < 2 && !from.contains(&here) {
                from.push(here);
                for &e in &netlist.net(net).endpoints {
                    if piece.get(&e).copied() != here {
                        next.push((e, None, 1));
                    }
                }
            }
        }
        if let Endpoint::Pin { symbol, pin } = at
            && let Some(s) = project.symbol(symbol)
        {
            // Pins of one symbol that are one net: a terminal's two sides.
            let net = netlist.net_of(at);
            for index in 0..s.pins.len() {
                let Ok(other) = u16::try_from(index) else {
                    break;
                };
                let e = Endpoint::pin(symbol, other);
                if other != pin && net.is_some() && netlist.net_of(e) == net {
                    next.push((e, None, 0));
                }
            }
        }
        if let Endpoint::Pin { symbol, pin } = at
            && let Some(s) = project.symbol(symbol)
            && let Some(d) = device_of(s)
            && d != device
            && !breaks_short_circuits(s)
        {
            let poles: Vec<u16> = s
                .pass_through
                .iter()
                .filter(|g| g.contains(&pin) && line_pin(s, pin))
                .flat_map(|g| g.iter().copied())
                .filter(|&p| p != pin && line_pin(s, p))
                .collect();
            let joined = s
                .pass_through
                .iter()
                .chain(&s.bridges)
                .any(|g| g.contains(&pin));
            if poles.is_empty() && line_pin(s, pin) && !joined {
                loads.push((at, d, kind_of(s)));
            }
            next.extend(
                poles
                    .into_iter()
                    .map(|p| (Endpoint::pin(symbol, p), None, 0)),
            );
        }
        for (e, via, jump) in next {
            let new = (cost.0 + jump, cost.1 + 1);
            if best.get(&e).is_none_or(|&b| new < b) {
                best.insert(e, new);
                back.insert(e, (at, via));
                queue.push(Reverse((new, e)));
            }
        }
    }

    // Which load pins each wire feeds, and the overload relay before it.
    let mut feeds: BTreeMap<WireId, Vec<(Endpoint, DeviceId, Load)>> = BTreeMap::new();
    for &load in &loads {
        let mut at = load.0;
        while let Some(&(from, via)) = back.get(&at) {
            if let Some(wire) = via {
                feeds.entry(wire).or_default().push(load);
            }
            at = from;
        }
    }
    // The overload relays on the way from the device to a point: their setting
    // and whether one states none.
    let relays_before = |mut at: Endpoint| {
        let mut found: BTreeMap<DeviceId, Option<f64>> = BTreeMap::new();
        loop {
            if let Endpoint::Pin { symbol, .. } = at
                && let Some(s) = project.symbol(symbol)
                && overload_relay(s)
                && let Some(d) = device_of(s)
                && d != device
            {
                let a = device_number(project, d, "rated_current_a").filter(|a| *a > 0.0);
                found.insert(d, a);
            }
            let Some(&(from, _)) = back.get(&at) else {
                return found;
            };
            at = from;
        }
    };

    // Motors with six winding ends that this circuit reaches on all of them.
    let six: BTreeSet<DeviceId> = {
        let mut by_motor: BTreeMap<DeviceId, BTreeSet<(novo_core::SymbolId, u16)>> =
            BTreeMap::new();
        for &(e, d, motor) in &loads {
            if motor == Load::Motor
                && let Endpoint::Pin { symbol, pin } = e
            {
                by_motor.entry(d).or_default().insert((symbol, pin));
            }
        }
        by_motor
            .into_iter()
            .filter(|(_, pins)| pins.len() == 6)
            .map(|(d, _)| d)
            .collect()
    };

    wires
        .into_iter()
        .filter_map(|id| {
            let wire = project.wire(id)?;
            let fed = feeds.get(&id).map(Vec::as_slice).unwrap_or_default();
            // Overload protection may sit further along the wire when everything
            // the wire feeds passes it (IEC 60364-4-43 §433.2.2), so a relay
            // counts when each load behind the wire has one on its way, before
            // or after. A wire that feeds no load takes those passed to reach it.
            let upstream = if back.get(&wire.from).is_some_and(|&(_, via)| via == Some(id)) {
                wire.to
            } else {
                wire.from
            };
            let mut relays = BTreeMap::new();
            if fed.is_empty() {
                relays = relays_before(upstream);
            } else {
                for &(load, ..) in fed {
                    let on_way = relays_before(load);
                    if on_way.is_empty() {
                        relays.clear();
                        break;
                    }
                    relays.extend(on_way);
                }
            }
            let relay_unset = relays.values().any(Option::is_none);
            let relay_setting_a = (!relays.is_empty() && !relay_unset)
                .then(|| relays.values().flatten().sum::<f64>());
            let (mut share, mut note) = (1.0, None);
            let third = 1.0 / 3.0_f64.sqrt();
            // The star side of a star-delta feeds no load terminal: its wires lie
            // on a winding's net or join the poles of one contactor.
            let star_side = !six.is_empty() && fed.is_empty() && {
                let ends = netlist
                    .net_of_wire(wire)
                    .map(|n| netlist.net(n).endpoints.as_slice())
                    .unwrap_or_default();
                let mut owners = BTreeSet::new();
                let mut winding = false;
                for e in ends {
                    if let Endpoint::Pin { symbol, .. } = e
                        && let Some(s) = project.symbol(*symbol)
                    {
                        winding |= device_of(s).is_some_and(|d| six.contains(&d));
                        owners.insert(*symbol);
                    }
                }
                winding || owners.len() == 1
            };
            let mut current: Option<f64> = None;
            let mut by_device: BTreeMap<DeviceId, (usize, Load)> = BTreeMap::new();
            for &(_, d, motor) in fed {
                let e = by_device.entry(d).or_insert((0, motor));
                e.0 += 1;
            }
            if !by_device.is_empty() {
                let mut sum = Some(0.0);
                let mut lead = false;
                for (&d, &(pins, motor)) in &by_device {
                    let delta = pins == 1 && six.contains(&d);
                    lead |= delta;
                    let factor = if delta { third } else { 1.0 };
                    sum = sum
                        .and_then(|t| load_current(project, d, motor).map(|a| t + a * factor));
                }
                current = sum;
                if lead && by_device.len() == 1 {
                    share = third;
                    note = Some(
                        "a lead of one winding end of a star-delta motor: it carries the phase current, 1/√3 of the line current"
                            .to_owned(),
                    );
                }
            } else if star_side {
                share = third;
                current = six
                    .first()
                    .and_then(|&d| load_current(project, d, Load::Motor))
                    .map(|a| a * third);
                note = Some(
                    "the star side of a star-delta motor: judged like the motor's leads".to_owned(),
                );
            }
            let stated = number(&wire.properties, LOAD_CURRENT_A).filter(|a| *a > 0.0);
            if stated.is_none() && current.is_some() && note.is_none() {
                note = Some("the current of the motors fed through this wire is used".to_owned());
            }
            Some(Conductor {
                wire: id,
                load_a: stated.or(current),
                share,
                relay_setting_a,
                relays: relays.keys().copied().collect(),
                relay_unset,
                note,
                feeds_motor: fed.iter().any(|&(_, _, k)| k == Load::Motor) || star_side,
            })
        })
        .collect()
}
