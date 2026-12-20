//! Group E: safety functions.

use std::collections::{BTreeMap, BTreeSet};

use super::{Channel, Model, Sink, SupplySide};

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    estop_removes_supply(model, sink);
    faults_block_hoisting_only(model, sink);
    thermal_monitoring(model, sink);
    lamps(model, sink);
    limits(model, sink);
    ptc_supply(model, sink);
    channels(model, sink);
}

/// E01: the E-stop removes every motor's supply through a contactor that only a safety relay can
/// energise. A contactor qualifies if every parallel path to its coil holds a safety relay contact.
fn estop_removes_supply(model: &Model, sink: &mut Sink<'_>) {
    let safety: BTreeSet<&str> = model.safety_relays.iter().map(String::as_str).collect();
    for m in &model.motor_supplies {
        let ok = m.contactors.iter().any(|c| {
            !c.enable_paths.is_empty()
                && c.enable_paths
                    .iter()
                    .all(|path| path.iter().any(|d| safety.contains(d.as_str())))
        });
        if !ok {
            let why = if m.contactors.is_empty() {
                "no contactor in its supply".to_owned()
            } else {
                "no contactor in its supply can only be energised through a safety relay".to_owned()
            };
            sink.add(
                "E01",
                &m.motor,
                format!("the E-stop does not remove the supply: {why}"),
            );
        }
    }
}

/// E02: faults block hoisting, not lowering.
fn faults_block_hoisting_only(model: &Model, sink: &mut Sink<'_>) {
    for f in &model.hoist_faults {
        let subject = format!("{}: {}", f.hoist, f.fault);
        if f.blocks_lowering {
            sink.add(
                "E02",
                &subject,
                "fault blocks lowering; the load could not be set down",
            );
        }
        if !f.blocks_hoisting {
            sink.add("E02", &subject, "fault does not block hoisting");
        }
    }
}

/// E03: thermal monitoring at every motor.
fn thermal_monitoring(model: &Model, sink: &mut Sink<'_>) {
    let Some(monitored) = &model.monitored_motors else {
        return;
    };
    for m in &model.motors {
        if !monitored.contains(&m.tag) {
            sink.add("E03", &m.tag, "motor has no thermal monitoring");
        }
    }
}

/// E04: lamp states in rest, E-stop and each fault.
fn lamps(model: &Model, sink: &mut Sink<'_>) {
    for l in &model.lamps {
        let missing: Vec<&str> = l
            .required
            .iter()
            .filter(|r| !l.defined.contains(r))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            sink.add(
                "E04",
                &l.lamp,
                format!("no lamp state for: {}", missing.join(", ")),
            );
        }
    }
}

/// E05: what each limit cuts.
fn limits(model: &Model, sink: &mut Sink<'_>) {
    for l in &model.limits {
        if l.cuts.is_empty() {
            sink.add("E05", &l.tag, "limit cuts nothing");
        } else {
            sink.add("E05", &l.tag, format!("cuts: {}", l.cuts.join(", ")));
        }
    }
}

/// E06: PTC relay supplied from the supply side.
fn ptc_supply(model: &Model, sink: &mut Sink<'_>) {
    for r in model
        .ptc_relays
        .iter()
        .filter(|r| r.supplied == SupplySide::After)
    {
        sink.add("E06", &r.tag, "temperature relay is supplied from behind the drive contactors; it must stay live when they drop out");
    }
}

/// E07: channel A and B of one function not in one moving cable (safety-PLC variant).
fn channels(model: &Model, sink: &mut Sink<'_>) {
    let mut by: BTreeMap<(&str, &str), (bool, bool, bool)> = BTreeMap::new();
    for c in model.safety_channels.iter().filter(|c| c.moving) {
        let e = by
            .entry((c.function.as_str(), c.cable.as_str()))
            .or_default();
        match c.channel {
            Channel::A => e.0 = true,
            Channel::B => e.1 = true,
        }
        e.2 |= c.deviation_recorded;
    }
    for ((function, cable), (a, b, deviation)) in by {
        if a && b {
            let suffix = if deviation {
                " (deviation recorded)"
            } else {
                ""
            };
            sink.add_as(
                "E07",
                if deviation {
                    super::Severity::Warning
                } else {
                    sink.settings.severity("E07")
                },
                function,
                format!("channels A and B share the moving cable {cable}{suffix}"),
            );
        }
    }
}
