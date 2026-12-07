//! Machine safety rules beyond the stop category: how an emergency stop is
//! reset (ISO 13850, IEC 60204-1 9.2.5.4) and how a fault in the control
//! circuit behaves (IEC 60204-1 9.4). Written in our own words.

use super::*;

/// An emergency stop device stays stopped and is reset by hand: the device or
/// part states `latching = true`, and a `reset` of `manual` when it says one.
pub(in crate::standards) fn estop_reset(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let devices = devices_of_class(e, |c| matches!(c, Class::EmergencyStop | Class::PullCord));
    let mut unknown: Vec<AnyId> = Vec::new();
    for device in devices.keys() {
        let tag = e.tag(*device);
        let at = at_symbols(e, *device);
        let latching = device_flag(e, *device, "latching");
        let reset = device_text(e, *device, "reset").map(|t| t.trim().to_ascii_lowercase());
        let auto_reset = matches!(reset.as_deref(), Some("auto" | "automatic"));
        match (latching, auto_reset) {
            (Some(false), _) => s.fail(
                id,
                at,
                format!("{tag} does not latch: it must stay stopped until it is reset by hand"),
            ),
            (_, true) => s.fail(
                id,
                at,
                format!("{tag} resets automatically; an emergency stop is reset by hand"),
            ),
            (Some(true), false) => s.pass(id),
            (None, false) => unknown.extend(at),
        }
    }
    if !unknown.is_empty() {
        s.unknown(
            id,
            unknown,
            "Emergency stop devices without `latching` (true or false) on the device or its part"
                .to_owned(),
        );
    }
}

/// A coil must not be energised, and a stop must not be lost, by an earth
/// fault in the control circuit. The common way is to connect one side of
/// every coil directly to the reference conductor (0 V or neutral) and
/// switch the other side. A coil that is switched on both sides, or whose
/// reference side runs through a contact, can be energised by one earth fault.
pub(in crate::standards) fn control_fault(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let reference = |net: NetId| {
        e.nets.netlist.net(net).potentials.iter().any(|p| {
            e.project.potential(*p).is_some_and(|p| {
                matches!(
                    p.kind,
                    PotentialKind::Neutral
                        | PotentialKind::DcNegative
                        | PotentialKind::ProtectiveEarth
                )
            })
        })
    };
    let supplied = |net: NetId| {
        e.nets.netlist.net(net).potentials.iter().any(|p| {
            e.project
                .potential(*p)
                .is_some_and(|p| matches!(p.kind, PotentialKind::Line | PotentialKind::DcPositive))
        })
    };
    let mut unknown: Vec<AnyId> = Vec::new();
    for (device, symbols) in devices_of_class(e, |c| c == Class::Coil) {
        let tag = e.tag(device);
        for sym in symbols {
            let nets: Vec<NetId> = (0..sym.pins.len())
                .filter_map(|i| u16::try_from(i).ok())
                .filter_map(|i| e.nets.netlist.net_of(Endpoint::pin(sym.id, i)))
                .collect();
            if nets.len() < 2 {
                continue;
            }
            // Coils of the control circuit only; a coil on a power net is not judged here.
            if nets.iter().any(|n| e.nets.circuit(*n) == Circuit::Power) {
                continue;
            }
            if nets.iter().any(|n| reference(*n)) {
                s.pass(id);
            } else if nets.iter().any(|n| supplied(*n)) {
                s.fail(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!(
                        "{tag}: neither side of the coil is on the reference conductor (0 V or neutral); a contact in the return leg lets one earth fault energise it"
                    ),
                );
            } else {
                unknown.push(AnyId::Symbol(sym.id));
            }
        }
    }
    if !unknown.is_empty() {
        s.unknown(
            id,
            unknown,
            "Coils whose nets carry no potential: assign the supply and the reference conductor (0 V or neutral)"
                .to_owned(),
        );
    }
}
