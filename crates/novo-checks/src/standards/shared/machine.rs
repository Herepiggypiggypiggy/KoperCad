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
            "A wrong phase sequence is stated as a risk but no phase sequence monitor is drawn (`phase_sequence_monitor = true` on the device)".to_owned(),
        ),
        (None, true) => s.unknown(
            id,
            e.anchor(),
            "State `machine.phase_sequence_risk` (true or false) after the risk assessment, or draw a phase sequence monitor".to_owned(),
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
            "Earth-fault protection is wanted (`machine.earth_fault_protection`) but no residual-current device is drawn".to_owned(),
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
                format!("{tag}: the machine has drives; state `rcd_type` (AC, A, F or B) on the device"),
            ),
        }
    }
}

/// Insulation faults in control circuits: the method is chosen and its mark
/// is drawn.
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
            "State `machine.control_insulation_method` as a, b, c or d (9.4.3.1): a earthed secondary, b unearthed with insulation monitoring, c earthed centre tap, d no transformer".to_owned(),
        );
        return;
    };
    match method.as_str() {
        "a" | "c" => {
            let pe = e
                .project
                .potentials()
                .any(|p| p.kind == PotentialKind::ProtectiveEarth);
            if pe {
                s.pass_note(
                    id,
                    format!("Method {method}) declared; a protective-earth potential exists"),
                );
            } else {
                s.fail(
                    id,
                    e.anchor(),
                    format!("Method {method}) earths the control circuit, but the project has no protective-earth potential"),
                );
            }
        }
        "b" => {
            let monitors = flagged(e, "insulation_monitor");
            if monitors.is_empty() {
                s.fail(
                    id,
                    e.anchor(),
                    "Method b) leaves the control circuit unearthed and needs an insulation monitor (`insulation_monitor = true` on the device)".to_owned(),
                );
            } else {
                s.pass_note(
                    id,
                    "Method b) declared with an insulation monitor".to_owned(),
                );
            }
        }
        "d" => s.pass_note(
            id,
            "Method d) declared: control circuit not fed by a transformer".to_owned(),
        ),
        other => s.unknown(
            id,
            e.anchor(),
            format!("`machine.control_insulation_method` is \"{other}\"; use a, b, c or d"),
        ),
    }
}
