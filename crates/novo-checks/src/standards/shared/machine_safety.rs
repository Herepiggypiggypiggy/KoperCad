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

/// An emergency stop takes precedence over every other function (ISO 13850
/// 4.1.1; IEC 60204-1 9.2.3.4.2): no other switching element, such as a start
/// or reset button, a contact or a second emergency stop, sits across the
/// contact of an emergency stop device and so overrides it. Only two-terminal
/// elements across the contact are judged; the rest of the circuit is not.
pub(in crate::standards) fn estop_priority(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let switching = |c: Class| {
        matches!(
            c,
            Class::Contact
                | Class::Pushbutton
                | Class::Selector
                | Class::KeySwitch
                | Class::Footswitch
                | Class::EmergencyStop
                | Class::PullCord
        )
    };
    let nets_of = |sym: &SymbolInstance| -> Vec<NetId> {
        (0..sym.pins.len())
            .filter_map(|i| u16::try_from(i).ok())
            .filter_map(|i| e.nets.netlist.net_of(Endpoint::pin(sym.id, i)))
            .collect()
    };
    for (device, symbols) in
        devices_of_class(e, |c| matches!(c, Class::EmergencyStop | Class::PullCord))
    {
        let tag = e.tag(device);
        for sym in symbols {
            let mine = nets_of(sym);
            if sym.pins.len() != 2 || mine.len() != 2 || mine[0] == mine[1] {
                continue;
            }
            let mut bypass: Vec<String> = Vec::new();
            for end in &e.nets.netlist.net(mine[0]).endpoints {
                let Endpoint::Pin { symbol, .. } = end else {
                    continue;
                };
                if *symbol == sym.id {
                    continue;
                }
                let Some(other) = e.project.symbol(*symbol) else {
                    continue;
                };
                if other.pins.len() != 2 || !switching(class_of(other)) {
                    continue;
                }
                let theirs = nets_of(other);
                if theirs.len() == 2 && theirs.contains(&mine[0]) && theirs.contains(&mine[1]) {
                    let name = other
                        .device()
                        .map(|d| e.tag(d))
                        .unwrap_or_else(|| "a device".to_owned());
                    if !bypass.contains(&name) {
                        bypass.push(name);
                    }
                }
            }
            if bypass.is_empty() {
                s.pass(id);
            } else {
                s.fail(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!(
                        "{tag} is bypassed by {}: a start or reset command across the emergency stop contact would override it",
                        bypass.join(", ")
                    ),
                );
            }
        }
    }
}

/// A coil must not be energised, and a stop must not be lost, by an earth
/// fault in the control circuit. The common way is to connect one side of
/// every coil directly to the reference conductor (0 V or neutral) and
/// switch the other side. A coil that is switched on both sides, or whose
/// reference side runs through a contact, can be energised by one earth fault.
pub(in crate::standards) fn coil_return(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let is_reference = |p: &novo_core::PotentialId| {
        e.project.potential(*p).is_some_and(|p| {
            matches!(
                p.kind,
                PotentialKind::Neutral | PotentialKind::DcNegative | PotentialKind::ProtectiveEarth
            )
        })
    };
    // On the reference conductor itself: the net defines it, no switched pole between.
    let direct_reference = |net: NetId| e.nets.netlist.net(net).defined.iter().any(is_reference);
    let carries_reference =
        |net: NetId| e.nets.netlist.net(net).potentials.iter().any(is_reference);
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
            if nets.iter().any(|n| direct_reference(*n)) {
                s.pass(id);
            } else if nets.iter().any(|n| supplied(*n))
                && protective_return(e, sym, &nets, &direct_reference)
            {
                s.pass_note(
                    id,
                    format!(
                        "{tag}: the return leg runs through a protective device contact straight to the reference conductor; allowed when the link is very short and in the same enclosure (not checked)"
                    ),
                );
            } else if nets.iter().any(|n| supplied(*n) || carries_reference(*n)) {
                s.fail(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!(
                        "{tag}: neither side of the coil is connected straight to the reference conductor (0 V or neutral); with switching in the return leg one earth fault can energise it"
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

/// Whether the coil's side that is not on the reference conductor ends on a
/// protective device (overload relay, motor protection breaker, breaker, fuse)
/// whose other side is on the reference conductor: the exception of the
/// clause for contacts of a protective device directly on the contactor.
fn protective_return(
    e: &Env<'_>,
    coil: &SymbolInstance,
    coil_nets: &[NetId],
    reference: &dyn Fn(NetId) -> bool,
) -> bool {
    coil_nets.iter().any(|net| {
        e.nets.netlist.net(*net).endpoints.iter().any(|end| {
            let Endpoint::Pin { symbol, .. } = end else {
                return false;
            };
            if *symbol == coil.id {
                return false;
            }
            let Some(other) = e.project.symbol(*symbol) else {
                return false;
            };
            matches!(
                class_of(other),
                Class::OverloadRelay
                    | Class::MotorProtectionBreaker
                    | Class::MotorCircuitProtector
                    | Class::Breaker
                    | Class::Fuse
            ) && (0..other.pins.len())
                .filter_map(|i| u16::try_from(i).ok())
                .filter_map(|i| e.nets.netlist.net_of(Endpoint::pin(other.id, i)))
                .any(|n| n != *net && reference(n))
        })
    })
}
