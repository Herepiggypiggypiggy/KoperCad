//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

pub(super) fn net_marks(e: &Env<'_>, net: NetId) -> Vec<AnyId> {
    let n = e.nets.netlist.net(net);
    let mut at: Vec<AnyId> = n.wires.iter().take(24).map(|w| AnyId::Wire(*w)).collect();
    if at.is_empty() {
        at = n.potentials.iter().map(|p| AnyId::Potential(*p)).collect();
    }
    at
}

pub(super) fn net_voltage(e: &Env<'_>, net: NetId) -> Option<f64> {
    e.nets
        .netlist
        .net(net)
        .potentials
        .iter()
        .filter_map(|p| e.project.potential(*p)?.voltage)
        .reduce(f64::max)
}

/// Control circuit voltage against the limits for ac and dc.
pub(in crate::standards) fn control_voltage(
    e: &Env<'_>,
    s: &mut Sink,
    set: StandardSet,
    id: &'static str,
    ac_default: f64,
    dc_default: Option<f64>,
) {
    let ac_limit = e.params.limit(set, "max_control_ac_v", ac_default);
    let dc_limit = e
        .params
        .number(&format!("standards.{}.max_control_dc_v", set.id()))
        .or(dc_default);
    let mut no_voltage: Vec<AnyId> = Vec::new();
    let mut no_limit: Vec<AnyId> = Vec::new();
    let mut ambiguous: Vec<AnyId> = Vec::new();
    for net in e.nets.netlist.nets() {
        if e.nets.circuit(net.id) != Circuit::Control || net.potentials.is_empty() {
            continue;
        }
        // A return conductor (0 V, neutral) has no voltage of its own.
        let carries_voltage = net
            .potentials
            .iter()
            .filter_map(|p| e.project.potential(*p))
            .any(|p| matches!(p.kind, PotentialKind::Line | PotentialKind::DcPositive));
        if !carries_voltage {
            continue;
        }
        let Some(v) = net_voltage(e, net.id) else {
            no_voltage.extend(net_marks(e, net.id));
            continue;
        };
        let label = net_label(e, net.id);
        let check = |s: &mut Sink, limit: f64, kind: &str| {
            if v > limit + 1e-9 {
                s.fail(
                    id,
                    net_marks(e, net.id),
                    format!(
                        "Control circuit {label} is {} V {kind}, above the limit of {} V",
                        number(v),
                        number(limit)
                    ),
                );
            } else {
                s.pass(id);
            }
        };
        match e.nets.current(net.id) {
            Current::Ac => check(s, ac_limit, "ac"),
            Current::Dc => match dc_limit {
                Some(limit) => check(s, limit, "dc"),
                None => no_limit.extend(net_marks(e, net.id)),
            },
            Current::Unknown => match dc_limit {
                Some(dc) if v > ac_limit.max(dc) + 1e-9 => check(s, ac_limit.max(dc), "ac/dc"),
                Some(dc) if v <= ac_limit.min(dc) + 1e-9 => s.pass(id),
                _ => ambiguous.extend(net_marks(e, net.id)),
            },
        }
    }
    if !no_voltage.is_empty() {
        s.unknown(
            id,
            no_voltage,
            "Control circuits carry a potential without a voltage; set the voltage on the potential".to_owned(),
        );
    }
    if !no_limit.is_empty() {
        s.unknown(
            id,
            no_limit,
            format!(
                "No dc control voltage limit is built in for this standard; set `standards.{}.max_control_dc_v` from your copy",
                set.id()
            ),
        );
    }
    if !ambiguous.is_empty() {
        s.unknown(
            id,
            ambiguous,
            "Control circuits whose voltage lies between the ac and dc limits and whose current type is not known".to_owned(),
        );
    }
}

/// Control circuits are not tapped from the power supply potentials.
pub(in crate::standards) fn control_supply(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    for net in e.nets.netlist.nets() {
        if e.nets.circuit(net.id) != Circuit::Control || e.nets.current(net.id) != Current::Ac {
            continue;
        }
        let Some(p) = net.potential() else { continue };
        let on_power = e
            .nets
            .netlist
            .nets_with_potential(p)
            .any(|other| e.nets.circuit(other.id) == Circuit::Power);
        if on_power {
            s.fail(
                id,
                net_marks(e, net.id),
                format!(
                    "Control circuit {} uses a potential that also feeds power circuits; feed control circuits from a control transformer with its own source",
                    net_label(e, net.id)
                ),
            );
        } else {
            s.pass(id);
        }
    }
}

// ----- protection ----------------------------------------------------------
