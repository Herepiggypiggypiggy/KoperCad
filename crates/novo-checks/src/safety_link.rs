//! Safety functions proposed from the drawing: which devices are the input,
//! logic and output of a safety relay circuit, found by following the wires
//! from the relay's pins.
//!
//! **Drawing aid, not a certification.** A proposal fills in the device
//! bindings, the category and the diagnostic coverage the wiring shows. It
//! does not know a part's certified data (B10d or MTTFd is read from the
//! bound devices as before, and a part without it is reported by the
//! rating), the risk graph (S, F, P stay at their defaults) or what the
//! relay does inside. Diagnostic coverage is the cautious value: raise it
//! from the relay data sheet when the relay tests its inputs.
//!
//! What is followed: a safety relay symbol (`safety/relay`, `relay_expander`),
//! the stop devices wired directly to its channel 1 pins (`S1x`) and channel 2
//! pins (`S2x`), and the contactor or relay coils reached from its output
//! pins (`13`, `14`, `23`, ...) over series contacts, fuses and terminals. A
//! connection through anything else (a PLC input, a second relay) is not
//! followed and is said in the notes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use novo_core::{DeviceId, Endpoint, NetId, Netlist, Project, SymbolInstance};

use crate::safety::{Basis, Block, PartRef, Role, SafetyFunction, device_number};
use crate::standards::symbols::{Class, class_of, is_break_contact};

/// DCavg for inputs wired on two separate relay inputs: the cautious value.
pub const DC_TWO_CHANNEL_INPUT: f64 = 60.0;
/// DCavg of an output stage whose contactors feed their break contacts back
/// into the relay's reset path (ISO 13849-1 table E.1, monitoring of
/// contactors by a break contact).
pub const DC_MONITORED_OUTPUT: f64 = 99.0;

/// Relay part or device property: DCavg in percent that the relay's own input
/// diagnostics reach (cross-circuit detection, pulsed outputs), from its data sheet.
pub const RELAY_DC_INPUT: &str = "dc_input_percent";
/// Relay part or device property: the largest fuse in amperes the data sheet
/// allows in front of the safety contacts (welding protection).
pub const RELAY_MAX_FUSE_A: &str = "max_fuse_a";

/// Device or part property marking a PLC input or output as fail-safe (an F-DI or F-DO).
pub const FAILSAFE: &str = "failsafe";

/// One proposed safety function and what it is based on.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub function: SafetyFunction,
    /// The relay the function was found around.
    pub relay: String,
    /// What was assumed or not followed, one sentence each.
    pub notes: Vec<String>,
}

pub(crate) fn key_name(symbol: &SymbolInstance) -> &str {
    symbol.symbol.0.rsplit('/').next().unwrap_or_default()
}

/// A break contact: the library's `nc` and `*_nc` keys.
fn is_break(symbol: &SymbolInstance) -> bool {
    let name = key_name(symbol);
    name == "nc" || name.starts_with("nc_") || is_break_contact(&symbol.symbol.0) == Some(true)
}

pub(crate) fn is_relay(symbol: &SymbolInstance) -> bool {
    let mut parts = symbol.symbol.0.rsplit('/');
    let name = parts.next().unwrap_or_default();
    parts.next() == Some("safety") && name.starts_with("relay")
}

pub(crate) fn tag_of(project: &Project, id: DeviceId) -> String {
    project
        .device(id)
        .map(|d| d.tag.to_string())
        .unwrap_or_default()
}

/// Pin names grouped by what they are for.
pub(crate) fn pin_group(name: &str) -> PinGroup {
    let n = name.to_ascii_uppercase();
    match n.as_str() {
        "S34" | "S33" | "S35" => PinGroup::Reset,
        _ if n.starts_with("S1") => PinGroup::Channel(1),
        _ if n.starts_with("S2") => PinGroup::Channel(2),
        _ if n.starts_with('Y') || n.starts_with('X') => PinGroup::Reset,
        _ if n.len() == 2 && n.chars().all(|c| c.is_ascii_digit()) => PinGroup::Output,
        _ => PinGroup::Other,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinGroup {
    Channel(u8),
    Output,
    Reset,
    Other,
}

/// The other devices with a pin on `net`, apart from `own`.
pub(crate) fn devices_on(
    project: &Project,
    netlist: &Netlist,
    net: NetId,
    own: DeviceId,
) -> Vec<(DeviceId, SymbolInstance)> {
    netlist
        .net(net)
        .endpoints
        .iter()
        .filter_map(|e| match e {
            Endpoint::Pin { symbol, .. } => project.symbol(*symbol),
            _ => None,
        })
        .filter_map(|s| s.device().map(|d| (d, s.clone())))
        .filter(|(d, _)| *d != own)
        .collect()
}

pub(crate) fn net_of_pin(
    netlist: &Netlist,
    symbol: &SymbolInstance,
    index: usize,
) -> Option<NetId> {
    netlist.net_of(Endpoint::pin(symbol.id, u16::try_from(index).ok()?))
}

fn is_sensor(class: Class, symbol: &SymbolInstance) -> bool {
    matches!(
        class,
        Class::EmergencyStop | Class::PullCord | Class::KeySwitch | Class::Selector
    ) || matches!(key_name(symbol), n if n.starts_with("door_switch") || n.starts_with("light_curtain"))
}

/// Devices reached from `start` nets over series two-pin contacts, fuses and
/// terminals, breadth first, up to `depth` hops; the coil devices found.
pub(crate) fn coils_from(
    project: &Project,
    netlist: &Netlist,
    relay: DeviceId,
    start: &BTreeSet<NetId>,
    depth: usize,
) -> BTreeSet<DeviceId> {
    let mut seen: BTreeSet<NetId> = start.clone();
    let mut queue: VecDeque<(NetId, usize)> = start.iter().map(|n| (*n, 0)).collect();
    let mut coils = BTreeSet::new();
    while let Some((net, hops)) = queue.pop_front() {
        for (device, sym) in devices_on(project, netlist, net, relay) {
            match class_of(&sym) {
                Class::Coil => {
                    coils.insert(device);
                }
                Class::Contact | Class::Fuse | Class::Terminal if hops < depth => {
                    for i in 0..sym.pins.len() {
                        if let Some(next) = net_of_pin(netlist, &sym, i)
                            && seen.insert(next)
                        {
                            queue.push_back((next, hops + 1));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    coils
}

fn part(project: &Project, device: DeviceId) -> PartRef {
    let tag = tag_of(project, device);
    PartRef {
        name: tag.clone(),
        device: Some(tag),
        basis: Basis::B10d,
        value: None,
        response_ms: None,
    }
}

fn push_unique(list: &mut Vec<PartRef>, p: PartRef) {
    if !list.iter().any(|q| q.device == p.device) {
        list.push(p);
    }
}

/// The reset nets and the nets behind them over series contacts and
/// terminals: the feedback loop is a chain of break contacts.
fn loop_nets(
    project: &Project,
    netlist: &Netlist,
    relay: DeviceId,
    start: &BTreeSet<NetId>,
) -> BTreeSet<NetId> {
    let mut seen = start.clone();
    let mut queue: VecDeque<(NetId, usize)> = start.iter().map(|n| (*n, 0)).collect();
    while let Some((net, hops)) = queue.pop_front() {
        for (_, sym) in devices_on(project, netlist, net, relay) {
            if hops < 6
                && sym.pins.len() == 2
                && matches!(class_of(&sym), Class::Contact | Class::Terminal)
            {
                for i in 0..2 {
                    if let Some(next) = net_of_pin(netlist, &sym, i)
                        && seen.insert(next)
                    {
                        queue.push_back((next, hops + 1));
                    }
                }
            }
        }
    }
    seen
}

/// Whether `actuator` has a break contact drawn on a net of the relay's
/// reset pins: the feedback loop.
fn has_feedback(
    project: &Project,
    netlist: &Netlist,
    actuator: DeviceId,
    reset_nets: &BTreeSet<NetId>,
) -> bool {
    project.symbols_of_device(actuator).iter().any(|s| {
        class_of(s) == Class::Contact
            && is_break(s)
            && (0..s.pins.len())
                .any(|i| net_of_pin(netlist, s, i).is_some_and(|n| reset_nets.contains(&n)))
    })
}

/// The safety functions the drawing shows, one per safety relay with a
/// recognised input. Empty when the project has no safety relay.
pub fn propose(project: &Project) -> Vec<Proposal> {
    let netlist = project.netlist();
    let mut by_relay: BTreeMap<DeviceId, Vec<&SymbolInstance>> = BTreeMap::new();
    for s in project.symbols().filter(|s| is_relay(s)) {
        if let Some(d) = s.device() {
            by_relay.entry(d).or_default().push(s);
        }
    }
    let mut out = Vec::new();
    for (relay, symbols) in by_relay {
        let mut notes = Vec::new();
        let relay_tag = tag_of(project, relay);
        let mut channels: [Vec<PartRef>; 2] = [Vec::new(), Vec::new()];
        let mut outputs: BTreeSet<NetId> = BTreeSet::new();
        let mut reset_nets: BTreeSet<NetId> = BTreeSet::new();
        let mut protective = false;
        let mut estop = false;
        for sym in &symbols {
            for (i, pin) in sym.pins.iter().enumerate() {
                let Some(net) = net_of_pin(&netlist, sym, i) else {
                    continue;
                };
                match pin_group(&pin.name) {
                    PinGroup::Channel(c) => {
                        for (device, other) in devices_on(project, &netlist, net, relay) {
                            let class = class_of(&other);
                            if is_relay(&other) {
                                notes.push(format!(
                                    "{} feeds an input of {relay_tag}: cascaded relays, the function stops when {} drops out; the cascade is one input device here",
                                    tag_of(project, device),
                                    tag_of(project, device)
                                ));
                                push_unique(
                                    &mut channels[usize::from(c) - 1],
                                    part(project, device),
                                );
                                protective = true;
                                continue;
                            }
                            if !is_sensor(class, &other) {
                                notes.push(format!(
                                    "{} on {} is wired to the input but is not a stop device, so it is not taken as an input",
                                    tag_of(project, device),
                                    pin.name
                                ));
                                continue;
                            }
                            match class {
                                Class::EmergencyStop | Class::PullCord => estop = true,
                                _ => protective = true,
                            }
                            push_unique(&mut channels[usize::from(c) - 1], part(project, device));
                        }
                    }
                    PinGroup::Output => {
                        outputs.insert(net);
                    }
                    PinGroup::Reset => {
                        reset_nets.insert(net);
                    }
                    PinGroup::Other => {}
                }
            }
        }
        let reset_nets = loop_nets(project, &netlist, relay, &reset_nets);
        if channels.iter().all(Vec::is_empty) {
            continue;
        }
        let two_channel = !channels[0].is_empty() && !channels[1].is_empty();
        // One device on both channels (a two-channel e-stop) is one sensor
        // with two contacts; a different device on each is two sensors.
        let mut sensor = Block::new(Role::Sensor, "Input devices");
        let (mut ch1, mut ch2) = (channels[0].clone(), channels[1].clone());
        if ch1.is_empty() {
            ch1 = std::mem::take(&mut ch2);
        }
        sensor.channel1 = ch1;
        sensor.channel2 = if two_channel { ch2 } else { Vec::new() };
        sensor.category = if two_channel { "3" } else { "1" }.into();
        sensor.dc_percent = if two_channel {
            DC_TWO_CHANNEL_INPUT
        } else {
            0.0
        };
        if !two_channel {
            notes.push(
                "Only one input channel is wired: one channel, category 1, no diagnostics".into(),
            );
        }
        if two_channel
            && let Some(dc) = device_number(project, relay, RELAY_DC_INPUT).filter(|d| *d <= 99.9)
        {
            sensor.dc_percent = dc;
            notes.push(format!(
                "DCavg of the inputs is {dc} % from the data of {relay_tag}"
            ));
        }
        let mut logic = Block::new(Role::Logic, "Safety relay");
        logic.channel1 = vec![part(project, relay)];
        logic.category = sensor.category.clone();
        logic.dc_percent = sensor.dc_percent.max(60.0);
        for net in &outputs {
            for (device, other) in devices_on(project, &netlist, *net, relay) {
                if class_of(&other) == Class::PlcIo {
                    notes.push(format!(
                        "A safety contact of {relay_tag} also feeds {}: a standard PLC input is not a safety input; use a separate auxiliary contact for status",
                        tag_of(project, device)
                    ));
                }
            }
        }
        if let Some(max) = device_number(project, relay, RELAY_MAX_FUSE_A) {
            let mut guards: Vec<f64> = Vec::new();
            let mut found = false;
            for net in &outputs {
                for (device, other) in devices_on(project, &netlist, *net, relay) {
                    if matches!(
                        class_of(&other),
                        Class::Fuse | Class::FuseSwitch | Class::Breaker
                    ) {
                        found = true;
                        guards.extend(crate::calc_checks::rating_a(project, device));
                    }
                }
            }
            if !found {
                notes.push(format!(
                    "No fuse or breaker is drawn on the safety contacts of {relay_tag}; its data sheet allows at most {max} A"
                ));
            } else if let Some(big) = guards.iter().copied().find(|a| *a > max) {
                notes.push(format!(
                    "A {big} A protective device on the safety contacts of {relay_tag} is above the {max} A its data sheet allows"
                ));
            }
        }
        let coils: Vec<DeviceId> = coils_from(project, &netlist, relay, &outputs, 3)
            .into_iter()
            .collect();
        if coils.is_empty() {
            notes.push(format!(
                "No contactor or relay coil was found behind the outputs of {relay_tag}: the output block is empty"
            ));
        }
        let mut actuator = Block::new(Role::Actuator, "Output contactors");
        actuator.channel1.clear();
        let monitored = !coils.is_empty()
            && coils
                .iter()
                .all(|c| has_feedback(project, &netlist, *c, &reset_nets));
        match coils.as_slice() {
            [] => {}
            [only] => actuator.channel1.push(part(project, *only)),
            [first, rest @ ..] => {
                actuator.channel1.push(part(project, *first));
                for c in rest {
                    actuator.channel2.push(part(project, *c));
                }
            }
        }
        actuator.category = match (coils.len(), monitored) {
            (0 | 1, _) => "1",
            (_, true) => "4",
            _ => "3",
        }
        .into();
        actuator.dc_percent = if monitored { DC_MONITORED_OUTPUT } else { 0.0 };
        if coils.len() == 1 {
            notes.push("One output contactor: one channel, no redundancy".into());
        }
        if !coils.is_empty() && !monitored {
            notes.push(
                "Not every output contactor has a break contact in the reset path: no feedback, DCavg of the output 0 %"
                    .into(),
            );
        }
        let mut f = SafetyFunction::new(format!(
            "{} via {relay_tag}",
            match (estop, protective) {
                (true, false) => "Emergency stop",
                (false, true) => "Guarding",
                _ => "Stop",
            }
        ));
        f.kind = match (estop, protective) {
            (true, false) => "estop",
            (false, true) => "protective",
            _ => "other",
        }
        .into();
        f.blocks = vec![sensor, logic, actuator];
        if !coils.is_empty() {
            f.feedback = Some(monitored);
        }
        f.contact_set = Some(if two_channel { "NC+NC" } else { "NC" }.into());
        f.single_locking_unit = false;
        f.series_devices = u32::try_from(channels[0].len().max(channels[1].len())).unwrap_or(0);
        out.push(Proposal {
            function: f,
            relay: relay_tag,
            notes,
        });
    }
    out
}

pub(crate) fn is_flag(project: &Project, device: DeviceId, key: &str) -> bool {
    let truthy = |v: &novo_core::Value| match v {
        novo_core::Value::Bool(b) => *b,
        novo_core::Value::Int(i) => *i != 0,
        novo_core::Value::Text(t) => {
            matches!(t.trim().to_ascii_lowercase().as_str(), "true" | "yes" | "1")
        }
        novo_core::Value::Float(f) => *f != 0.0,
    };
    project.device(device).is_some_and(|d| {
        d.properties.get(key).is_some_and(truthy)
            || d.parts
                .iter()
                .filter_map(|p| project.part(*p))
                .any(|p| p.properties.get(key).is_some_and(truthy))
    })
}

/// Functions through fail-safe PLC modules: each fail-safe digital input
/// device (property `failsafe`) is the logic; the stop devices wired to its
/// input symbols, in drawing order, are the channels; the contactor coils
/// behind the fail-safe output devices are the outputs. All fail-safe output
/// devices of the project are taken for each function, which the notes say.
pub fn propose_plc(project: &Project) -> Vec<Proposal> {
    let netlist = project.netlist();
    let failsafe = |name_part: &str| -> Vec<DeviceId> {
        let mut out: BTreeSet<DeviceId> = BTreeSet::new();
        for s in project.symbols() {
            if class_of(s) == Class::PlcIo
                && key_name(s).contains(name_part)
                && let Some(d) = s.device()
                && is_flag(project, d, FAILSAFE)
            {
                out.insert(d);
            }
        }
        out.into_iter().collect()
    };
    let inputs = failsafe("input");
    let outputs = failsafe("output");
    let mut all_in_nets: BTreeSet<NetId> = BTreeSet::new();
    for s in project.symbols() {
        if class_of(s) == Class::PlcIo && key_name(s).contains("input") {
            for i in 0..s.pins.len() {
                all_in_nets.extend(net_of_pin(&netlist, s, i));
            }
        }
    }
    let mut out = Vec::new();
    for di in inputs {
        let mut notes = Vec::new();
        let tag = tag_of(project, di);
        let mut channels: Vec<Vec<PartRef>> = Vec::new();
        let (mut estop, mut protective) = (false, false);
        for sym in project.symbols_of_device(di) {
            let mut ch: Vec<PartRef> = Vec::new();
            for i in 0..sym.pins.len() {
                let Some(net) = net_of_pin(&netlist, sym, i) else {
                    continue;
                };
                for (device, other) in devices_on(project, &netlist, net, di) {
                    if is_sensor(class_of(&other), &other) {
                        match class_of(&other) {
                            Class::EmergencyStop | Class::PullCord => estop = true,
                            _ => protective = true,
                        }
                        push_unique(&mut ch, part(project, device));
                    }
                }
            }
            if !ch.is_empty() {
                channels.push(ch);
            }
        }
        if channels.is_empty() {
            continue;
        }
        let two = channels.len() >= 2;
        let mut sensor = Block::new(Role::Sensor, "Input devices");
        sensor.channel1 = channels[0].clone();
        sensor.channel2 = if two { channels[1].clone() } else { Vec::new() };
        sensor.category = if two { "3" } else { "1" }.into();
        sensor.dc_percent = if two { DC_TWO_CHANNEL_INPUT } else { 0.0 };
        if !two {
            notes.push(
                "Only one fail-safe input is wired: one channel, category 1, no diagnostics".into(),
            );
        }
        let mut logic = Block::new(Role::Logic, "Fail-safe PLC");
        logic.channel1 = vec![part(project, di)];
        for o in &outputs {
            push_unique(&mut logic.channel1, part(project, *o));
        }
        logic.category = sensor.category.clone();
        logic.dc_percent = sensor.dc_percent.max(60.0);
        let mut start: BTreeSet<NetId> = BTreeSet::new();
        for o in &outputs {
            for sym in project.symbols_of_device(*o) {
                for i in 0..sym.pins.len() {
                    start.extend(net_of_pin(&netlist, sym, i));
                }
            }
        }
        if outputs.is_empty() {
            notes.push("No fail-safe output device is marked (property `failsafe`): the output block is empty".into());
        } else if outputs.len() > 1 {
            notes.push("All fail-safe output devices are taken for this function".into());
        }
        let coils: Vec<DeviceId> = coils_from(project, &netlist, di, &start, 3)
            .into_iter()
            .collect();
        let monitored = !coils.is_empty()
            && coils.iter().all(|c| {
                has_feedback(
                    project,
                    &netlist,
                    *c,
                    &loop_nets(project, &netlist, di, &all_in_nets),
                )
            });
        let mut actuator = Block::new(Role::Actuator, "Output contactors");
        actuator.channel1.clear();
        if let [first, rest @ ..] = coils.as_slice() {
            actuator.channel1.push(part(project, *first));
            for c in rest {
                actuator.channel2.push(part(project, *c));
            }
        }
        actuator.category = match (coils.len(), monitored) {
            (0 | 1, _) => "1",
            (_, true) => "4",
            _ => "3",
        }
        .into();
        actuator.dc_percent = if monitored { DC_MONITORED_OUTPUT } else { 0.0 };
        if !coils.is_empty() && !monitored {
            notes.push("Not every output contactor has a break contact read back by a PLC input: no feedback, DCavg of the output 0 %".into());
        }
        let mut f = SafetyFunction::new(format!(
            "{} via {tag}",
            match (estop, protective) {
                (true, false) => "Emergency stop",
                (false, true) => "Guarding",
                _ => "Stop",
            }
        ));
        f.kind = match (estop, protective) {
            (true, false) => "estop",
            (false, true) => "protective",
            _ => "other",
        }
        .into();
        f.blocks = vec![sensor, logic, actuator];
        if !coils.is_empty() {
            f.feedback = Some(monitored);
        }
        f.contact_set = Some(if two { "NC+NC" } else { "NC" }.into());
        out.push(Proposal {
            function: f,
            relay: tag,
            notes,
        });
    }
    out
}

/// Tags of every device a function binds, sorted.
pub fn bound_tags(f: &SafetyFunction) -> BTreeSet<String> {
    f.blocks
        .iter()
        .flat_map(|b| b.channel1.iter().chain(&b.channel2))
        .filter_map(|p| p.device.clone())
        .collect()
}

/// The proposals whose relay no stored function binds yet.
pub fn missing(project: &Project, stored: &[SafetyFunction]) -> Vec<Proposal> {
    let have: BTreeSet<String> = stored.iter().flat_map(bound_tags).collect();
    let mut all = propose(project);
    all.extend(propose_plc(project));
    all.into_iter()
        .filter(|p| !have.contains(&p.relay))
        .collect()
}
