//! A load on a supply with no fuse or circuit breaker in front of it.
//!
//! Basis (NEN 1010, read from the held copy): 431.1, every line conductor is
//! protected against overcurrent; 434.2, at the point where the current
//! capacity drops; 436, a conductor fed by a source that cannot deliver more
//! than it carries counts as protected. The drawing does not show what a
//! supply can deliver, so a direct current supply is taken as unprotected
//! unless the person states `current_limited = true` on the device that
//! makes it, and the message says that this is not known.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    AnyId, DeviceId, Endpoint, NetId, Netlist, PotentialId, PotentialKind, SymbolId,
    SymbolInstance, SymbolRole, TerminalKind,
};

use crate::standards::netclass::Nets;
use crate::standards::symbols::{Class, class_of};
use crate::standards::{as_bool, device_property};
use crate::{Context, Problem, ProblemKind};

/// The device or part property that says a supply cannot deliver more than
/// the wiring behind it carries.
pub const CURRENT_LIMITED: &str = "current_limited";

fn is_load(symbol: &SymbolInstance) -> bool {
    matches!(
        class_of(symbol),
        Class::Motor
            | Class::Drive
            | Class::SoftStarter
            | Class::Heater
            | Class::Lamp
            | Class::Sounder
            | Class::Coil
            | Class::PowerSupply
            | Class::Transformer
    ) || symbol.symbol.0.contains("socket")
}

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    // The power supplies on each direct current potential, and the nets of
    // their outputs (drawn without a potential of their own).
    let mut supplies: BTreeMap<PotentialId, Vec<DeviceId>> = BTreeMap::new();
    let mut outputs: Vec<(NetId, DeviceId)> = Vec::new();
    for symbol in project.symbols() {
        // The PLC's `power_supply` symbol is the supply connection of a card, not a supply.
        let Some(device) = symbol.device() else {
            continue;
        };
        if !symbol.symbol.0.contains("supplies/power_supply") {
            continue;
        }
        for (pin, info) in symbol.pins.iter().enumerate() {
            if !info.name.contains('+') {
                continue;
            }
            let Some(net) = u16::try_from(pin)
                .ok()
                .and_then(|pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
            else {
                continue;
            };
            outputs.push((net, device));
            for p in &netlist.net(net).potentials {
                supplies.entry(*p).or_default().push(device);
            }
        }
    }

    let limited = |device: DeviceId| {
        device_property(project, device, CURRENT_LIMITED).and_then(as_bool) == Some(true)
    };

    // One start per supply: each live potential, and each output with none.
    struct Source {
        nets: Vec<NetId>,
        name: String,
        direct: bool,
        device: Option<DeviceId>,
    }
    let mut feeds: BTreeMap<PotentialId, Vec<NetId>> = BTreeMap::new();
    for net in netlist.nets() {
        for p in &net.defined {
            if project
                .potential(*p)
                .is_some_and(|p| matches!(p.kind, PotentialKind::Line | PotentialKind::DcPositive))
            {
                feeds.entry(*p).or_default().push(net.id);
            }
        }
    }
    let tag = |device: DeviceId| {
        project
            .device(device)
            .map_or_else(|| "a supply".to_owned(), |d| d.tag.to_string())
    };
    let mut sources: Vec<Source> = Vec::new();
    let mut limited_nets: Vec<NetId> = Vec::new();
    for (p, nets) in feeds {
        let Some(potential) = project.potential(p) else {
            continue;
        };
        let device = supplies.get(&p).and_then(|d| d.first().copied());
        if supplies
            .get(&p)
            .is_some_and(|d| d.iter().all(|d| limited(*d)))
        {
            limited_nets.extend(nets);
            continue;
        }
        sources.push(Source {
            nets,
            name: potential.name.clone(),
            direct: potential.kind == PotentialKind::DcPositive,
            device,
        });
    }
    for (net, device) in outputs {
        if limited(device) {
            limited_nets.push(net);
        } else if netlist.net(net).potentials.is_empty() {
            sources.push(Source {
                nets: vec![net],
                name: format!("the output of {}", tag(device)),
                direct: true,
                device: Some(device),
            });
        }
    }
    if sources.is_empty() {
        return;
    }

    let nets = Nets::new(project, netlist);
    let protects = |id: SymbolId| {
        let Some(symbol) = project.symbol(id) else {
            return false;
        };
        class_of(symbol).is_short_circuit_protector()
            || matches!(symbol.role, SymbolRole::Terminal { .. })
                && symbol
                    .pins
                    .iter()
                    .enumerate()
                    .filter_map(|(pin, _)| symbol.terminal_of_pin(u16::try_from(pin).ok()?))
                    .any(|t| {
                        project
                            .terminal(t)
                            .is_some_and(|t| t.kind == TerminalKind::Fuse)
                    })
    };
    // A drive or soft starter watches its own output.
    let driven: BTreeSet<NetId> = project
        .symbols()
        .filter(|s| matches!(class_of(s), Class::Drive | Class::SoftStarter))
        .flat_map(|s| {
            (0..s.pins.len()).filter_map(move |pin| {
                let name = s.pins[pin].name.as_str();
                matches!(name, "U" | "V" | "W" | "2/T1" | "4/T2" | "6/T3")
                    .then(|| netlist.net_of(Endpoint::pin(s.id, u16::try_from(pin).ok()?)))?
            })
        })
        .collect();
    let mut reported: BTreeSet<AnyId> = BTreeSet::new();
    // One warning per supply, so that the potentials of one supply and the
    // loads on it do not fill the list.
    let mut by_supply: BTreeMap<(Option<DeviceId>, String), Vec<&SymbolInstance>> = BTreeMap::new();
    // A potential on the load side of a protective device that another source
    // feeds is a name for a protected branch, not a supply of its own.
    let behind: Vec<bool> = sources
        .iter()
        .enumerate()
        .map(|(i, source)| {
            let others: Vec<NetId> = sources
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .flat_map(|(_, s)| s.nets.iter().copied())
                .chain(limited_nets.iter().copied())
                .collect();
            let fed = nets.reach(&others, protects);
            project.symbols().filter(|s| protects(s.id)).any(|s| {
                s.pass_through.iter().any(|group| {
                    let mut ends = group
                        .iter()
                        .map(|&pin| netlist.net_of(Endpoint::pin(s.id, pin)));
                    let line = ends.next().flatten();
                    let load = ends.next().flatten();
                    // The branch may run on through a contactor before it
                    // is given its name.
                    line.is_some_and(|n| fed.contains(n))
                        && load.is_some_and(|n| nets.reach(&[n], protects).any(&source.nets))
                })
            })
        })
        .collect();
    // A rectifier is no supply of its own: where no unprotected source reaches
    // its AC inputs (a brake rectifier behind the motor or brake breaker), what
    // it feeds is covered by that protection.
    for symbol in project.symbols() {
        if !symbol.symbol.0.ends_with("bridge_rectifier") {
            continue;
        }
        let pins = |wanted: fn(&str) -> bool| -> Vec<NetId> {
            symbol
                .pins
                .iter()
                .enumerate()
                .filter(|(_, p)| wanted(&p.name))
                .filter_map(|(pin, _)| {
                    netlist.net_of(Endpoint::pin(symbol.id, u16::try_from(pin).ok()?))
                })
                .collect()
        };
        let fed = nets.reach(&pins(|name| name.starts_with('~')), protects);
        let exposed = sources
            .iter()
            .zip(&behind)
            .any(|(source, behind)| !behind && fed.any(&source.nets));
        if !exposed {
            limited_nets.extend(pins(|name| name == "+"));
        }
    }
    // What a self-limiting supply reaches without passing a protective device
    // is covered by it.
    let covered = nets.reach(&limited_nets, protects);
    for (source, behind) in sources.iter().zip(behind) {
        if behind || covered.any(&source.nets) || source.nets.iter().any(|n| driven.contains(n)) {
            continue;
        }
        let open = nets.reach(&source.nets, protects);
        for symbol in project.symbols().filter(|s| is_load(s)) {
            let key: AnyId = symbol.device().map_or(symbol.id.into(), AnyId::from);
            // A supply is not a load on its own output.
            let own = symbol.pins.iter().enumerate().any(|(pin, info)| {
                info.name.contains('+')
                    && u16::try_from(pin)
                        .ok()
                        .and_then(|pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                        .is_some_and(|net| source.nets.contains(&net))
            });
            if own || reported.contains(&key) || !open.any(&nets.live_nets_of(symbol)) {
                continue;
            }
            reported.insert(key);
            let group = match source.device {
                Some(supply) => (Some(supply), tag(supply)),
                None => (None, source.name.clone()),
            };
            by_supply.entry(group).or_default().push(symbol);
        }
    }
    for ((supply, name), loads) in by_supply {
        let mut tags: Vec<String> = loads
            .iter()
            .map(|s| s.device().map_or_else(|| "a load".to_owned(), tag))
            .collect();
        let more = tags.len().saturating_sub(3);
        tags.truncate(3);
        let mut who = tags.join(", ");
        if more > 0 {
            who.push_str(&format!(" and {more} more"));
        }
        let verb = if loads.len() == 1 { "is" } else { "are" };
        let direct = sources
            .iter()
            .any(|s| s.direct && (s.device == supply && supply.is_some() || s.name == name));
        let mut message = format!(
            "{who} {verb} fed from {name} with no fuse or circuit breaker in front of {}",
            if loads.len() == 1 { "it" } else { "them" }
        );
        if let Some(_supply) = supply {
            message.push_str(&format!(
                "; the drawing does not say whether {name} limits its own current \
                 (if it does, add the property {CURRENT_LIMITED} = true to {name})"
            ));
        } else if direct {
            message.push_str(
                "; the drawing does not say what supplies it or whether that limits its own current",
            );
        }
        let at: Vec<AnyId> = loads
            .iter()
            .map(|s| AnyId::from(s.id))
            .chain(loads.iter().filter_map(|s| s.device().map(AnyId::from)))
            .collect();
        out.push(Problem::new(ProblemKind::UnprotectedLoad, at, message));
    }
}
