//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

/// Short-circuit protection of power loads, protection of control circuits
/// and motor overload protection, under one standard's ids.
pub(in crate::standards) fn protection(
    e: &Env<'_>,
    s: &mut Sink,
    short_id: &'static str,
    control_id: &'static str,
    overload_id: &'static str,
    exempt_kw: Option<f64>,
) {
    let project = e.project;
    let starts = live_sources(e);
    let protector = |sym: SymbolId| {
        project
            .symbol(sym)
            .is_some_and(|x| class_of(x).is_short_circuit_protector())
    };
    let loads = devices_of_class(e, Class::is_power_load);
    if !loads.is_empty() {
        let blocked = e.nets.reach(&starts, protector);
        let open = e.nets.reach(&starts, |_| false);
        for (device, symbols) in &loads {
            let tag = e.tag(*device);
            for sym in symbols {
                let nets = e.nets.live_nets_of(sym);
                if class_of(sym) == Class::Motor
                    && nets.iter().any(|n| is_drive_pin_on(e, *n, sym.id))
                {
                    s.pass_note(short_id, format!("{tag}: supplied through a drive"));
                } else if blocked.any(&nets) {
                    s.fail(
                        short_id,
                        vec![AnyId::Symbol(sym.id)],
                        format!("{tag} can be reached from the supply without passing a fuse or circuit breaker"),
                    );
                } else if open.any(&nets) {
                    s.pass_note(short_id, format!("{tag}: behind a fuse or circuit breaker"));
                } else if starts.is_empty() {
                    s.unknown(
                        short_id,
                        e.anchor(),
                        "No supply feed (a Line potential defined on a net) is drawn".to_owned(),
                    );
                } else {
                    s.unknown(
                        short_id,
                        vec![AnyId::Symbol(sym.id)],
                        format!("{tag} is not reached by any supply feed through switched poles"),
                    );
                }
            }
        }
    }

    // Control circuits: no path from the supply to a control net that does
    // not cross a fuse or breaker.
    let control_nets: Vec<NetId> = e
        .nets
        .netlist
        .nets()
        .iter()
        .filter(|n| {
            e.nets.circuit(n.id) == Circuit::Control
                && e.nets.has_control_device(n.id)
                && e.nets.is_fed(n.id)
        })
        .map(|n| n.id)
        .collect();
    if !control_nets.is_empty() {
        let blocked = e.nets.reach(&starts, protector);
        let mut bare: BTreeMap<String, Vec<AnyId>> = BTreeMap::new();
        for net in control_nets {
            if blocked.contains(net) {
                bare.entry(net_label(e, net))
                    .or_default()
                    .extend(net_marks(e, net));
            } else {
                s.pass(control_id);
            }
        }
        for (label, at) in bare {
            s.fail(
                control_id,
                at,
                format!("Control circuit {label} is fed without a fuse or circuit breaker between the source and the control devices"),
            );
        }
    }

    // Motor overload.
    let motors = devices_of_class(e, |c| c == Class::Motor);
    if motors.is_empty() {
        return;
    }
    let protectors: Vec<(SymbolId, Vec<NetId>)> = project
        .symbols()
        .filter(|x| class_of(x).is_overload_protector() && class_of(x) != Class::Drive)
        .map(|x| {
            let mut nets: Vec<NetId> = (0..x.pins.len())
                .filter_map(|i| u16::try_from(i).ok())
                .filter_map(|i| e.nets.netlist.net_of(Endpoint::pin(x.id, i)))
                .collect();
            nets.sort();
            nets.dedup();
            (x.id, nets)
        })
        .collect();
    for (device, symbols) in &motors {
        let tag = e.tag(*device);
        if let (Some(limit), Some(kw)) = (exempt_kw, device_number(e, *device, "power_kw"))
            && kw <= limit + 1e-9
        {
            s.note(
                overload_id,
                format!(
                    "{tag}: {} kW is within the exemption of {} kW",
                    number(kw),
                    number(limit)
                ),
            );
            continue;
        }
        if device_flag(e, *device, "thermal_protection") == Some(true) {
            s.pass_note(
                overload_id,
                format!("{tag}: thermal protection in the motor"),
            );
            continue;
        }
        for sym in symbols {
            let nets = e.nets.live_nets_of(sym);
            if nets.iter().any(|n| is_drive_pin_on(e, *n, sym.id)) {
                s.pass(overload_id);
                continue;
            }
            if !nets.iter().any(|n| e.nets.is_fed(*n)) {
                s.unknown(
                    overload_id,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag} is not reached by any supply feed, so its protection cannot be followed (or state the property “thermal protection” on the motor)"),
                );
                continue;
            }
            let mut region: BTreeSet<NetId> = BTreeSet::new();
            let mut poles: BTreeSet<SymbolId> = BTreeSet::new();
            for net in &nets {
                let up = e.nets.upstream(*net);
                region.extend(up.nets.iter().copied());
                poles.extend(up.poles.keys().copied());
            }
            let protected = poles.iter().any(|p| {
                project
                    .symbol(*p)
                    .is_some_and(|x| class_of(x).is_overload_protector())
            }) || protectors
                .iter()
                .any(|(_, pnets)| pnets.iter().any(|n| region.contains(n)));
            if protected {
                s.pass_note(overload_id, format!("{tag}: overload protection upstream"));
            } else {
                s.fail(
                    overload_id,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag} has no overload relay, motor protection breaker or drive in its supply path, and no the property “thermal protection” on the motor"),
                );
            }
        }
    }
}

// ----- protective earth ----------------------------------------------------

pub(super) fn motor_pe_pin(sym: &SymbolInstance) -> Option<u16> {
    sym.pin_index("PE")
        .or_else(|| sym.pin_index("PEN"))
        .or_else(|| sym.pin_index("E"))
}

/// Motors are connected to a protective-earth net.
pub(in crate::standards) fn earth_connection(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let project = e.project;
    for (device, symbols) in devices_of_class(e, |c| c == Class::Motor) {
        let tag = e.tag(device);
        for sym in symbols {
            let Some(pin) = motor_pe_pin(sym) else {
                s.unknown(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag}: its symbol has no PE connection point to check"),
                );
                continue;
            };
            let end = Endpoint::pin(sym.id, pin);
            if project.wires_at(end).next().is_none() {
                s.fail(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag} has its PE connection unconnected"),
                );
                continue;
            }
            let Some(net) = e.nets.netlist.net_of(end) else {
                continue;
            };
            let kinds: Vec<PotentialKind> = e
                .nets
                .netlist
                .net(net)
                .potentials
                .iter()
                .filter_map(|p| project.potential(*p))
                .map(|p| p.kind)
                .collect();
            if e.nets.circuit(net) == Circuit::ProtectiveEarth {
                s.pass(id);
            } else if kinds.is_empty() {
                s.unknown(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag}: the net on its PE connection has no PE potential; assign PE to it or connect it to a PE terminal"),
                );
            } else {
                s.fail(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!(
                        "{tag}'s PE connection is on net {}, which is not a protective-earth net",
                        net_label(e, net)
                    ),
                );
            }
        }
    }
}

/// Protective conductor against the phase conductors at each power load
/// (metric steps).
pub(in crate::standards) fn pe_size_metric(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let project = e.project;
    let mut missing: Vec<AnyId> = Vec::new();
    for (device, symbols) in devices_of_class(e, |c| c.is_power_load() || c == Class::Transformer) {
        let tag = e.tag(device);
        let mut phase: Vec<(WireId, f64)> = Vec::new();
        let mut pe: Vec<(WireId, f64)> = Vec::new();
        let mut gaps: Vec<AnyId> = Vec::new();
        for sym in &symbols {
            for pin in 0..sym.pins.len() {
                let Ok(pin) = u16::try_from(pin) else { break };
                for w in project.wires_at(Endpoint::pin(sym.id, pin)) {
                    let Some(net) = project.wire(w).and_then(|w| e.nets.netlist.net_of_wire(w))
                    else {
                        continue;
                    };
                    let bucket = match e.nets.circuit(net) {
                        Circuit::ProtectiveEarth => &mut pe,
                        Circuit::Power => &mut phase,
                        _ => continue,
                    };
                    match wire_section(e, w) {
                        Some(mm2) => bucket.push((w, mm2)),
                        None => gaps.push(AnyId::Wire(w)),
                    }
                }
            }
        }
        if pe.is_empty() && gaps.is_empty() || phase.is_empty() && gaps.is_empty() {
            continue;
        }
        if !gaps.is_empty() {
            missing.extend(gaps);
            continue;
        }
        let largest = phase.iter().map(|(_, a)| *a).fold(0.0, f64::max);
        let smallest = pe.iter().map(|(_, a)| *a).fold(f64::INFINITY, f64::min);
        let required = if largest <= 16.0 {
            largest
        } else if largest <= 35.0 {
            16.0
        } else {
            largest / 2.0
        };
        if smallest + 1e-9 < required {
            let mut at: Vec<AnyId> = pe
                .iter()
                .filter(|(_, a)| *a < required)
                .map(|(w, _)| AnyId::Wire(*w))
                .collect();
            at.extend(symbols.iter().map(|x| AnyId::Symbol(x.id)));
            s.fail(
                id,
                at,
                format!(
                    "{tag}: the protective conductor is {} mm², phase conductors up to {} mm² need at least {} mm²",
                    number(smallest),
                    number(largest),
                    number(required)
                ),
            );
        } else {
            s.pass(id);
        }
    }
    if !missing.is_empty() {
        s.unknown(
            id,
            missing.clone(),
            format!(
                "{} at power loads no cross-section set, so the protective conductor cannot be compared with the phase conductors",
                plural_have(missing.len(), "wire has", "wires have")
            ),
        );
    }
}

/// The nearest upstream overcurrent device of a motor with a rated current.
pub(super) fn branch_protector(
    e: &Env<'_>,
    sym: &SymbolInstance,
) -> Option<(SymbolId, DeviceId, f64)> {
    let mut poles: Vec<(u32, SymbolId)> = Vec::new();
    for net in e.nets.live_nets_of(sym) {
        let up = e.nets.upstream(net);
        poles.extend(up.poles.iter().map(|(s, d)| (*d, *s)));
    }
    poles.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    poles.dedup_by_key(|p| p.1);
    for (_, id) in poles {
        let Some(x) = e.project.symbol(id) else {
            continue;
        };
        if !class_of(x).is_short_circuit_protector() {
            continue;
        }
        let device = symbol_device(x)?;
        if let Some(rated) = crate::calc_checks::rating_a(e.project, device).filter(|a| *a > 0.0) {
            return Some((id, device, rated));
        }
    }
    None
}

/// Equipment grounding conductor of each motor, sized for the nearest
/// overcurrent device above it (AWG steps).
pub(in crate::standards) fn ground_size_awg(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let project = e.project;
    let mut unknown: Vec<AnyId> = Vec::new();
    for (device, symbols) in devices_of_class(e, |c| c == Class::Motor) {
        let tag = e.tag(device);
        for sym in symbols {
            let Some(pin) = motor_pe_pin(sym) else {
                continue;
            };
            let wires: Vec<WireId> = project.wires_at(Endpoint::pin(sym.id, pin)).collect();
            if wires.is_empty() {
                continue;
            }
            let Some((_, protector, rated)) = branch_protector(e, sym) else {
                unknown.push(AnyId::Symbol(sym.id));
                continue;
            };
            let Some(size) = grounding_conductor(rated) else {
                unknown.push(AnyId::Symbol(sym.id));
                continue;
            };
            let sections: Vec<(WireId, Option<f64>)> =
                wires.iter().map(|w| (*w, wire_section(e, *w))).collect();
            if sections.iter().any(|(_, a)| a.is_none()) {
                unknown.extend(
                    sections
                        .iter()
                        .filter(|(_, a)| a.is_none())
                        .map(|(w, _)| AnyId::Wire(*w)),
                );
                continue;
            }
            let thin: Vec<AnyId> = sections
                .iter()
                .filter(|(_, a)| a.is_some_and(|a| !covers(a, size)))
                .map(|(w, _)| AnyId::Wire(*w))
                .collect();
            if thin.is_empty() {
                s.pass(id);
            } else {
                let smallest = sections
                    .iter()
                    .filter_map(|(_, a)| *a)
                    .fold(f64::INFINITY, f64::min);
                let mut at = thin;
                at.push(AnyId::Symbol(sym.id));
                s.fail(
                    id,
                    at,
                    format!(
                        "{tag}: the grounding conductor is {} mm², {} protects its branch at {} A and needs at least {} ({} mm²)",
                        number(smallest),
                        e.tag(protector),
                        number(rated),
                        size.label,
                        number(size.mm2)
                    ),
                );
            }
        }
    }
    if !unknown.is_empty() {
        s.unknown(
            id,
            unknown,
            "A motor's grounding conductor could not be sized: no overcurrent device with a rated current (rated current) was found upstream of it, its rating is above the steps in the table, or the wire has no cross-section".to_owned(),
        );
    }
}

// ----- ampacity ------------------------------------------------------------
