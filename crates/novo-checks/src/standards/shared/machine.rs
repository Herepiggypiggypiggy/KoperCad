//! Supply and control-circuit protections of IEC 60204-1:2018 that depend on
//! the machine rather than on one wire: phase sequence (7.8), earth-fault
//! protection (7.7) and insulation faults in control circuits (9.4.3.1).

use super::*;

/// Devices of the project that state a flag as true on the device or a part.
fn flagged(e: &Env<'_>, key: &str) -> Vec<DeviceId> {
    e.project
        .devices()
        .map(|d| d.id)
        .filter(|d| device_flag(e, *d, key) == Some(true))
        .collect()
}

fn has_power_load(e: &Env<'_>) -> bool {
    e.project.symbols().any(|x| class_of(x).is_power_load())
}

/// A wrong phase sequence can hurt the machine: a monitor is present, or the
/// risk assessment says there is no such risk.
pub(in crate::standards) fn phase_sequence(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    if !has_power_load(e) || e.params.number(keys::PHASES).is_some_and(|p| p < 2.5) {
        return;
    }
    let monitors = flagged(e, "phase_sequence_monitor");
    match (e.params.flag("machine.phase_sequence_risk"), monitors.is_empty()) {
        (_, false) => s.pass_note(
            id,
            format!(
                "Phase sequence monitored by {}",
                monitors
                    .iter()
                    .map(|d| e.tag(*d))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
        (Some(false), true) => s.note(
            id,
            "The risk assessment states a wrong phase sequence is harmless".to_owned(),
        ),
        (Some(true), true) => s.fail(
            id,
            e.anchor(),
            "A wrong phase sequence is stated as a risk but no phase sequence monitor is drawn (add the property “phase sequence monitor” with the value true under Edit > Properties of the selection)".to_owned(),
        ),
        (None, true) => s.unknown(
            id,
            e.anchor(),
            "After the risk assessment, choose yes or no for “Wrong phase sequence is a risk” in Check > Electrical inputs, or draw a phase sequence monitor".to_owned(),
        ),
    }
}

/// Additional earth-fault protection: optional, so it is only judged when
/// the project asks for it or a residual-current device is drawn.
pub(in crate::standards) fn earth_fault(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let mut devices: Vec<DeviceId> = devices_of_class(e, |c| c == Class::Rcd)
        .keys()
        .copied()
        .collect();
    devices.extend(flagged(e, "earth_fault_protection"));
    devices.sort();
    devices.dedup();
    let wanted = e.params.flag("machine.earth_fault_protection");
    if wanted == Some(false) || (wanted.is_none() && devices.is_empty()) {
        return;
    }
    if devices.is_empty() {
        s.fail(
            id,
            e.anchor(),
            "Earth-fault protection is wanted (“Earth-fault protection wanted”) but no residual-current device is drawn".to_owned(),
        );
        return;
    }
    let drives = e
        .project
        .symbols()
        .any(|x| matches!(class_of(x), Class::Drive | Class::SoftStarter));
    for d in devices {
        let tag = e.tag(d);
        if !drives {
            s.pass_note(id, format!("{tag}: residual-current protection"));
            continue;
        }
        match device_text(e, d, "rcd_type").map(|t| t.trim().to_ascii_uppercase()) {
            Some(t) if t == "B" || t == "B+" => s.pass_note(id, format!("{tag}: type {t}")),
            Some(t) => s.fail(
                id,
                at_symbols(e, d),
                format!("{tag} is type {t}, but the machine has drives that can put a dc component into a fault current; a type B device may be needed"),
            ),
            None => s.unknown(
                id,
                at_symbols(e, d),
                format!("{tag}: the machine has drives; set the device's RCD type (AC, A, F or B) in the Inspector"),
            ),
        }
    }
}

/// Whether a net carries a potential of one of these kinds.
fn net_has_kind(e: &Env<'_>, net: NetId, kinds: &[PotentialKind]) -> bool {
    e.nets
        .netlist
        .net(net)
        .potentials
        .iter()
        .filter_map(|p| e.project.potential(*p))
        .any(|p| kinds.contains(&p.kind))
}

const EARTHED: [PotentialKind; 2] = [PotentialKind::ProtectiveEarth, PotentialKind::Pen];

/// The common (return) conductors that control devices end on: nets with a
/// 0 V or neutral potential and at least one control device.
fn control_commons(e: &Env<'_>) -> Vec<NetId> {
    e.nets
        .netlist
        .nets()
        .iter()
        .filter(|n| {
            e.nets.has_control_device(n.id)
                && net_has_kind(
                    e,
                    n.id,
                    &[PotentialKind::DcNegative, PotentialKind::Neutral],
                )
        })
        .map(|n| n.id)
        .collect()
}

/// A transformer or supply with its centre-tap pin, and the net of that pin.
fn centre_taps(e: &Env<'_>) -> Vec<(SymbolId, Option<NetId>)> {
    e.project
        .symbols()
        .filter(|x| matches!(class_of(x), Class::Transformer | Class::PowerSupply))
        .filter_map(|x| {
            let pin = ["CT", "MID", "CENTRE", "CENTER"]
                .iter()
                .find_map(|n| x.pin_index(n))?;
            Some((x.id, e.nets.netlist.net_of(Endpoint::pin(x.id, pin))))
        })
        .collect()
}

/// Insulation faults in control circuits (9.4.3.1): the method is chosen and
/// the circuit is traced for it. a) the common conductor is on a protective
/// earth net, b) it is not and an insulation monitor is drawn, c) the centre
/// tap of the transformer is on protective earth, d) no transformer feeds
/// the control circuit (accepted as declared).
pub(in crate::standards) fn control_insulation(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let has_control = e
        .nets
        .netlist
        .nets()
        .iter()
        .any(|n| e.nets.circuit(n.id) == Circuit::Control && e.nets.has_control_device(n.id));
    if !has_control {
        return;
    }
    let Some(method) = e
        .params
        .text("machine.control_insulation_method")
        .map(|t| t.trim().to_ascii_lowercase())
    else {
        s.unknown(
            id,
            e.anchor(),
            "Choose “Control circuit insulation fault method” in Check > Electrical inputs: a, b, c or d (9.4.3.1): a earthed secondary, b unearthed with insulation monitoring, c earthed centre tap, d no transformer".to_owned(),
        );
        return;
    };
    let commons = control_commons(e);
    match method.as_str() {
        "a" => {
            if commons.is_empty() {
                s.unknown(
                    id,
                    e.anchor(),
                    "Method a) earths the common conductor, but no 0 V, L- or neutral potential with control devices on it is drawn, so it cannot be traced".to_owned(),
                );
            }
            for net in commons {
                if net_has_kind(e, net, &EARTHED) {
                    s.pass_note(
                        id,
                        format!(
                            "Method a): common conductor {} is on protective earth",
                            net_label(e, net)
                        ),
                    );
                } else {
                    s.fail(
                        id,
                        net_marks(e, net),
                        format!(
                            "Method a) earths the common conductor, but {} is not connected to protective earth",
                            net_label(e, net)
                        ),
                    );
                }
            }
        }
        "b" => {
            let monitors = flagged(e, "insulation_monitor");
            if monitors.is_empty() {
                s.fail(
                    id,
                    e.anchor(),
                    "Method b) leaves the control circuit unearthed and needs an insulation monitor (add the property “insulation monitor” with the value true under Edit > Properties of the selection)".to_owned(),
                );
            } else {
                s.pass_note(id, "Method b): an insulation monitor is drawn".to_owned());
            }
            for net in commons {
                if net_has_kind(e, net, &EARTHED) {
                    s.fail(
                        id,
                        net_marks(e, net),
                        format!(
                            "Method b) leaves the control circuit unearthed, but common conductor {} is connected to protective earth",
                            net_label(e, net)
                        ),
                    );
                }
            }
        }
        "c" => {
            let taps = centre_taps(e);
            if taps.is_empty() {
                s.unknown(
                    id,
                    e.anchor(),
                    "Method c) needs a transformer with a centre tap on protective earth; no transformer with a pin named CT, MID or CENTRE is drawn".to_owned(),
                );
            }
            for (sym, net) in taps {
                let at = vec![AnyId::Symbol(sym)];
                if net.is_some_and(|n| net_has_kind(e, n, &EARTHED)) {
                    s.pass_note(
                        id,
                        "Method c): centre tap is on protective earth".to_owned(),
                    );
                } else {
                    s.fail(
                        id,
                        at,
                        "Method c) earths the centre tap, but the centre-tap pin is not connected to protective earth".to_owned(),
                    );
                }
            }
        }
        "d" => s.pass_note(
            id,
            "Method d) declared: control circuit not fed by a transformer".to_owned(),
        ),
        other => s.unknown(
            id,
            e.anchor(),
            format!("“Control circuit insulation fault method” is \"{other}\"; use a, b, c or d"),
        ),
    }
}
