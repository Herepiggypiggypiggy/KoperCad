//! Part of the former single-file `single_line.rs`; no behaviour change.

use super::*;

/// A switching or load device with the nets on its two sides.
pub(super) struct Item {
    pub(super) device: DeviceId,
    pub(super) kind: Kind,
    pub(super) symbols: Vec<SymbolId>,
    pub(super) line: BTreeMap<NetId, Vec<Endpoint>>,
    pub(super) load: BTreeMap<NetId, Vec<Endpoint>>,
    pub(super) line_dist: u32,
}

pub(super) fn is_ground_pin(name: &str) -> bool {
    matches!(
        name.to_ascii_uppercase().as_str(),
        "PE" | "PEN" | "N" | "GND" | "EARTH"
    )
}

pub(super) fn is_live(nets: &Nets<'_>, signal: &BTreeSet<NetId>, net: NetId) -> bool {
    signal.contains(&net)
        || !matches!(
            nets.circuit(net),
            NetCircuit::ProtectiveEarth | NetCircuit::Neutral | NetCircuit::Control
        )
}

/// Below this a Line potential is extra-low voltage, not mains.
pub(super) const MAINS_MIN_V: f64 = 100.0;

/// Nets a stated AC line voltage of mains level reaches over the switched
/// poles of the drawing (a converter output is not reached: its pins are not
/// switched poles).
pub(super) fn mains_reach(project: &Project, netlist: &Netlist) -> BTreeSet<NetId> {
    let mut reached: BTreeSet<NetId> = netlist
        .nets()
        .iter()
        .filter(|net| {
            net.potentials
                .iter()
                .filter_map(|p| project.potential(*p))
                .any(|p| {
                    p.kind == PotentialKind::Line && p.voltage.is_some_and(|v| v >= MAINS_MIN_V)
                })
        })
        .map(|net| net.id)
        .collect();
    let mut edges: Vec<(NetId, NetId)> = Vec::new();
    for symbol in project.symbols() {
        for group in &symbol.pass_through {
            let nets: Vec<NetId> = group
                .iter()
                .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                .collect();
            for pair in nets.windows(2) {
                if pair[0] != pair[1] {
                    edges.push((pair[0], pair[1]));
                }
            }
        }
    }
    loop {
        let before = reached.len();
        for (a, b) in &edges {
            if reached.contains(a) {
                reached.insert(*b);
            }
            if reached.contains(b) {
                reached.insert(*a);
            }
        }
        if reached.len() == before {
            return reached;
        }
    }
}

/// The nets that supply a generic consumer (`loads/load_*`): from its pins back through the
/// switched poles, and across potential symbols that carry the same line potential. A one-phase
/// circuit with such a load has no power load class and fewer than three poles, so nothing else
/// says it is a power circuit. A drawing without these symbols gets an empty set and is read as
/// before (PW-A-065).
pub(super) fn consumer_reach(project: &Project, netlist: &Netlist) -> BTreeSet<NetId> {
    let mut reached: BTreeSet<NetId> = BTreeSet::new();
    for symbol in project.symbols() {
        if Kind::of_load_symbol(class_of(symbol), &symbol.symbol.0) != Some(Kind::Load) {
            continue;
        }
        for p in 0..symbol.pins.len() {
            let net = u16::try_from(p)
                .ok()
                .and_then(|p| netlist.net_of(Endpoint::pin(symbol.id, p)));
            reached.extend(net);
        }
    }
    if reached.is_empty() {
        return reached;
    }
    let lines = |n: NetId| {
        netlist.net(n).potentials.iter().copied().filter(|p| {
            project
                .potential(*p)
                .is_some_and(|p| p.kind == PotentialKind::Line)
        })
    };
    loop {
        let before = reached.len();
        for symbol in project.symbols() {
            for group in &symbol.pass_through {
                let nets: Vec<NetId> = group
                    .iter()
                    .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                    .collect();
                if nets.iter().any(|n| reached.contains(n)) {
                    reached.extend(nets);
                }
            }
        }
        let potentials: BTreeSet<PotentialId> = reached.iter().flat_map(|n| lines(*n)).collect();
        for net in netlist.nets() {
            if lines(net.id).any(|p| potentials.contains(&p)) {
                reached.insert(net.id);
            }
        }
        if reached.len() == before {
            return reached;
        }
    }
}

/// Control-class nets with a lamp or sounder on them that mains reaches. A
/// lamp or sounder on any other net (24 V, or no mains voltage stated
/// upstream) is a control device and stays off the distribution diagram.
/// Contactor and relay coils are never drawn, wherever they hang.
pub(super) fn mains_signal_nets(
    project: &Project,
    netlist: &Netlist,
    nets: &Nets<'_>,
) -> BTreeSet<NetId> {
    let mains = mains_reach(project, netlist);
    let mut out = BTreeSet::new();
    for net in netlist.nets() {
        if nets.circuit(net.id) != NetCircuit::Control || !mains.contains(&net.id) {
            continue;
        }
        let signal = net.endpoints.iter().any(|e| {
            let Endpoint::Pin { symbol, .. } = e else {
                return false;
            };
            project
                .symbol(*symbol)
                .is_some_and(|s| Kind::of_load(class_of(s)).is_some_and(Kind::is_signal))
        });
        if signal {
            out.insert(net.id);
        }
    }
    out
}

/// The device a power symbol belongs to.
pub(super) fn device_of(symbol: &SymbolInstance) -> Option<DeviceId> {
    match symbol.role {
        SymbolRole::Device { device, .. } => Some(device),
        _ => None,
    }
}

pub(super) fn tag_of(project: &Project, device: DeviceId) -> String {
    project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default()
}

pub(super) fn live_pins(
    netlist: &Netlist,
    nets: &Nets<'_>,
    signal: &BTreeSet<NetId>,
    symbol: &SymbolInstance,
) -> Vec<(NetId, Endpoint)> {
    let mut out = Vec::new();
    for (i, pin) in symbol.pins.iter().enumerate() {
        let Ok(i) = u16::try_from(i) else { break };
        if is_ground_pin(&pin.name) {
            continue;
        }
        let end = Endpoint::pin(symbol.id, i);
        let Some(net) = netlist.net_of(end) else {
            continue;
        };
        if is_live(nets, signal, net) {
            out.push((net, end));
        }
    }
    out
}

pub(super) fn push_unique(map: &mut BTreeMap<NetId, Vec<Endpoint>>, net: NetId, end: Endpoint) {
    let list = map.entry(net).or_default();
    if !list.contains(&end) {
        list.push(end);
    }
}

/// Everything the tree is assembled from.
pub(super) struct Collected {
    pub(super) items: Vec<Item>,
    /// Devices wired into a run, by symbol.
    pub(super) inline: HashMap<SymbolId, (DeviceId, Kind)>,
    pub(super) unfed: BTreeSet<DeviceId>,
    /// Lamps and sounders on a control circuit: not part of the diagram.
    pub(super) signals_left_out: BTreeSet<DeviceId>,
}

pub(super) fn collect(
    project: &Project,
    netlist: &Netlist,
    nets: &Nets<'_>,
    consumers: &BTreeSet<NetId>,
) -> Collected {
    let n = netlist.nets().len();
    let signal = mains_signal_nets(project, netlist, nets);
    let mut signals_left_out: BTreeSet<DeviceId> = BTreeSet::new();
    let basic: Vec<Option<u32>> = (0..n).map(|i| nets.distance(NetId(i as u32))).collect();
    let mut dist = basic.clone();
    let dist_of = |dist: &[Option<u32>], net: NetId| dist[net.0 as usize];

    let mut items: BTreeMap<DeviceId, Item> = BTreeMap::new();
    let mut loads_seen: BTreeSet<DeviceId> = BTreeSet::new();
    let mut unfed: BTreeSet<DeviceId> = BTreeSet::new();

    // Loads. Converters first as their output extends the distances.
    let mut pending: Vec<(&SymbolInstance, DeviceId, Kind)> = project
        .symbols()
        .filter_map(|s| {
            let kind = Kind::of_load_symbol(class_of(s), &s.symbol.0)?;
            if kind == Kind::Load && consumers.is_empty() {
                return None;
            }
            let device = device_of(s)?;
            if kind.is_signal() {
                let on_mains = s.pins.iter().enumerate().any(|(i, _)| {
                    u16::try_from(i)
                        .ok()
                        .and_then(|i| netlist.net_of(Endpoint::pin(s.id, i)))
                        .is_some_and(|n| signal.contains(&n) || is_live(nets, &signal, n))
                });
                if !on_mains {
                    signals_left_out.insert(device);
                    return None;
                }
            }
            Some((s, device, kind))
        })
        .collect();
    pending.sort_by_key(|(s, d, _)| (*d, s.id));
    // A converter's input is the pins the supply reaches; rounds let a drive
    // behind a transformer find its input once the transformer's output is
    // known.
    for _round in 0..4 {
        let mut extra: Vec<(NetId, u32)> = Vec::new();
        let mut progressed = false;
        for (symbol, device, kind) in &pending {
            if !kind.is_converter() {
                continue;
            }
            let live = live_pins(netlist, nets, &signal, symbol);
            let fed: Vec<(NetId, Endpoint, u32)> = live
                .iter()
                .filter_map(|(net, end)| Some((*net, *end, dist_of(&dist, *net)?)))
                .collect();
            let Some(line_dist) = fed.iter().map(|(_, _, d)| *d).max() else {
                continue;
            };
            let item = items.entry(*device).or_insert_with(|| Item {
                device: *device,
                kind: *kind,
                symbols: Vec::new(),
                line: BTreeMap::new(),
                load: BTreeMap::new(),
                line_dist,
            });
            if item.symbols.contains(&symbol.id) {
                continue;
            }
            item.symbols.push(symbol.id);
            item.line_dist = item.line_dist.max(line_dist);
            for (net, end, d) in &fed {
                if *d == line_dist {
                    push_unique(&mut item.line, *net, *end);
                }
            }
            for (net, end) in &live {
                if !item.line.contains_key(net) {
                    push_unique(&mut item.load, *net, *end);
                    if dist_of(&dist, *net).is_none() {
                        extra.push((*net, line_dist + 1));
                    }
                }
            }
            progressed = true;
        }
        if !progressed {
            break;
        }
        dist = nets.distances_with(&extra);
        // `distances_with` starts from the basic distances: keep earlier
        // extensions.
        for (i, d) in basic.iter().enumerate() {
            if dist[i].is_none() {
                dist[i] = *d;
            }
        }
    }

    // Plain loads, with the extended distances.
    for (symbol, device, kind) in &pending {
        if kind.is_converter() {
            continue;
        }
        let live = live_pins(netlist, nets, &signal, symbol);
        let fed: Vec<(NetId, Endpoint, u32)> = live
            .iter()
            .filter_map(|(net, end)| Some((*net, *end, dist_of(&dist, *net)?)))
            .collect();
        let Some(line_dist) = fed.iter().map(|(_, _, d)| *d).max() else {
            unfed.insert(*device);
            continue;
        };
        let item = items.entry(*device).or_insert_with(|| Item {
            device: *device,
            kind: *kind,
            symbols: Vec::new(),
            line: BTreeMap::new(),
            load: BTreeMap::new(),
            line_dist,
        });
        item.symbols.push(symbol.id);
        item.line_dist = item.line_dist.max(line_dist);
        for (net, end, d) in &fed {
            if *d == line_dist {
                push_unique(&mut item.line, *net, *end);
            }
        }
        loads_seen.insert(*device);
    }

    // Switching devices.
    let on_power = |n: NetId, kind: Kind| match nets.circuit(n) {
        NetCircuit::Power => true,
        NetCircuit::Unknown => {
            (kind.is_protective() || kind == Kind::Rcd) && consumers.contains(&n)
        }
        _ => false,
    };
    let mut inline: HashMap<SymbolId, (DeviceId, Kind)> = HashMap::new();
    for symbol in project.symbols() {
        let Some(device) = device_of(symbol) else {
            continue;
        };
        let Some(kind) = Kind::of_switching(class_of(symbol)) else {
            continue;
        };
        let mut any_power = false;
        let mut line: BTreeMap<NetId, Vec<Endpoint>> = BTreeMap::new();
        let mut load: BTreeMap<NetId, Vec<Endpoint>> = BTreeMap::new();
        let mut line_dist: Option<u32> = None;
        let mut inline_here = false;
        for group in &symbol.pass_through {
            let pins: Vec<(NetId, Endpoint)> = group
                .iter()
                .filter_map(|&p| {
                    let end = Endpoint::pin(symbol.id, p);
                    Some((netlist.net_of(end)?, end))
                })
                .filter(|(net, _)| is_live(nets, &signal, *net))
                .collect();
            let distinct: BTreeSet<NetId> = pins.iter().map(|(n, _)| *n).collect();
            if distinct.is_empty() {
                continue;
            }
            // A switching device on a control circuit is not on the diagram.
            if !pins.iter().any(|(n, _)| on_power(*n, kind)) {
                continue;
            }
            any_power = true;
            if distinct.len() == 1 {
                inline_here = true;
                continue;
            }
            let Some(min) = pins.iter().filter_map(|(n, _)| dist_of(&dist, *n)).min() else {
                continue;
            };
            line_dist = Some(line_dist.map_or(min, |d| d.min(min)));
            // Both sides of a pole can be named potentials (a board's RCD output carries its
            // own). The side a potential symbol feeds is then the line side (PW-A-065).
            let fed_in = |net: NetId| {
                netlist.net(net).endpoints.iter().any(|e| {
                    matches!(e, Endpoint::Pin { symbol, .. } if project
                        .symbol(*symbol)
                        .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. })))
                })
            };
            let tied = |n: NetId| dist_of(&dist, n) == Some(min);
            let by_feed = pins
                .iter()
                .any(|(n, _)| tied(*n) && fed_in(*n) && consumers.contains(n));
            for (net, end) in pins {
                if tied(net) && (!by_feed || fed_in(net)) {
                    push_unique(&mut line, net, end);
                } else {
                    push_unique(&mut load, net, end);
                }
            }
        }
        if symbol.pass_through.is_empty() {
            // Poles joined by bridges only: the device sits in a run.
            let bridged_on_power = (0..symbol.pins.len()).any(|p| {
                u16::try_from(p)
                    .ok()
                    .and_then(|p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                    .is_some_and(|n| on_power(n, kind))
            });
            if bridged_on_power {
                inline.insert(symbol.id, (device, kind));
            }
            continue;
        }
        if !any_power {
            continue;
        }
        if line.is_empty() {
            if inline_here {
                inline.insert(symbol.id, (device, kind));
            } else {
                unfed.insert(device);
            }
            continue;
        }
        let item = items.entry(device).or_insert_with(|| Item {
            device,
            kind,
            symbols: Vec::new(),
            line: BTreeMap::new(),
            load: BTreeMap::new(),
            line_dist: line_dist.unwrap_or(0),
        });
        item.symbols.push(symbol.id);
        item.line_dist = item.line_dist.min(line_dist.unwrap_or(0));
        for (net, ends) in line {
            for end in ends {
                push_unique(&mut item.line, net, end);
            }
        }
        for (net, ends) in load {
            for end in ends {
                push_unique(&mut item.load, net, end);
            }
        }
    }
    for item in items.values() {
        unfed.remove(&item.device);
    }
    Collected {
        items: items.into_values().collect(),
        inline,
        unfed,
        signals_left_out,
    }
}

// ---------------------------------------------------------------------------
// Runs between boxes
