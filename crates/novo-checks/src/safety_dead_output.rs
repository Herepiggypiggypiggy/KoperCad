//! A contactor or relay that a safety relay drives, but that switches nothing: the safety relay
//! drops it out, and no contact of it is connected in any circuit, so the stop does nothing.
//!
//! Found from the drawing: the coils reached from a safety relay's output pins (over series
//! contacts, fuses and terminals, as the safety link proposals follow them), then every contact
//! the same device has. A contact counts when it is connected: at least two of its pins sit on
//! nets that other pins or junctions share. A contact that is drawn but wired to nothing does
//! not count, a spare contact that is wired does. The device is judged as a whole (the main poles
//! and the auxiliary contacts of one contactor), so a contactor whose contacts sit on another
//! page is not reported.
//!
//! Not reported: a safety output that goes to a drive's own safe-torque-off input (that pin is
//! not a coil, so no coil is found), and a coil with at least one connected contact, whatever it
//! switches: whether that contact is in the right circuit is the reader's to judge.
//!
//! Not seen: fail-safe PLC outputs (their pins carry power as well as the signal, so which pin is
//! the output is not known from the drawing alone), and contacts that are connected only to each
//! other.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{AnyId, DeviceId, Endpoint, NetId, Netlist, Project, SymbolInstance};

use crate::safety_link::{PinGroup, coils_from, is_relay, net_of_pin, pin_group, tag_of};
use crate::standards::symbols::{Class, class_of};
use crate::{Context, Problem, ProblemKind};

/// How many hops from the relay's output pin to the coil are followed (as in the proposals).
const DEPTH: usize = 3;

/// Whether the pin sits on a net that something else also touches: a pin of another symbol, a
/// junction or the like. A pin on a net with only itself, or on no net, is connected to nothing.
fn pin_connected(netlist: &Netlist, symbol: &SymbolInstance, index: usize) -> bool {
    let Some(net) = net_of_pin(netlist, symbol, index) else {
        return false;
    };
    let own = Endpoint::pin(symbol.id, u16::try_from(index).unwrap_or(u16::MAX));
    netlist.net(net).endpoints.iter().any(|e| *e != own)
}

/// Whether a symbol is a switching element: the poles of a contactor or an auxiliary contact.
fn is_switching(symbol: &SymbolInstance) -> bool {
    matches!(class_of(symbol), Class::Contactor | Class::Contact)
}

/// Whether the device has a contact that is connected in some circuit.
fn has_connected_contact(project: &Project, netlist: &Netlist, device: DeviceId) -> bool {
    project.symbols_of_device(device).iter().any(|s| {
        is_switching(s)
            && (0..s.pins.len())
                .filter(|&i| pin_connected(netlist, s, i))
                .count()
                >= 2
    })
}

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    // Per safety relay, the nets of its output pins.
    let mut by_relay: BTreeMap<DeviceId, BTreeSet<NetId>> = BTreeMap::new();
    for s in project.symbols().filter(|s| is_relay(s)) {
        let Some(relay) = s.device() else { continue };
        for (i, pin) in s.pins.iter().enumerate() {
            if pin_group(&pin.name) == PinGroup::Output
                && let Some(net) = net_of_pin(netlist, s, i)
            {
                by_relay.entry(relay).or_default().insert(net);
            }
        }
    }
    // Per coil device, the relays that drive it.
    let mut driven: BTreeMap<DeviceId, BTreeSet<DeviceId>> = BTreeMap::new();
    for (relay, nets) in &by_relay {
        for coil in coils_from(project, netlist, *relay, nets, DEPTH) {
            // A relay never judges itself (a cascaded relay's own coil).
            if coil != *relay {
                driven.entry(coil).or_default().insert(*relay);
            }
        }
    }
    for (coil, relays) in driven {
        if has_connected_contact(project, netlist, coil) {
            continue;
        }
        let tag = tag_of(project, coil);
        let relay_tags: Vec<String> = relays.iter().map(|r| tag_of(project, *r)).collect();
        let at: Vec<AnyId> = project
            .symbols_of_device(coil)
            .iter()
            .filter(|s| class_of(s) == Class::Coil)
            .map(|s| AnyId::Symbol(s.id))
            .collect();
        out.push(Problem::new(
            ProblemKind::DeadSafetyOutput,
            at,
            format!(
                "{tag} is switched by the safety relay {} but none of its contacts is connected in any circuit, so the stop switches nothing through it. Draw its contacts into the power or control circuit it is meant to open.",
                relay_tags.join(" and ")
            ),
        ));
    }
}
