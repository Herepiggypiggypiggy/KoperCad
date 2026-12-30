//! Part of the former single-file `shared.rs`; no behaviour change.

use super::*;

/// A motor's branch protective device against its type's allowed percentage
/// of full-load current.
pub(in crate::standards) fn motor_branch_size(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    for (device, symbols) in devices_of_class(e, |c| c == Class::Motor) {
        let Some(flc) = device_number(e, device, keys::FLC_A).filter(|a| *a > 0.0) else {
            if let Some(sym) = symbols.first() {
                s.unknown(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!(
                        "{}: state the motor's full-load current (property “flc a”)",
                        e.tag(device)
                    ),
                );
            }
            continue;
        };
        for sym in symbols {
            let tag = e.tag(device);
            let Some((psym, protector, rated)) = branch_protector(e, sym) else {
                s.unknown(
                    id,
                    vec![AnyId::Symbol(sym.id)],
                    format!("{tag}: no overcurrent device with a rated current was found upstream"),
                );
                continue;
            };
            let class = e.project.symbol(psym).map_or(Class::Other, class_of);
            let Some(percent) = branch_percent(e, protector, class) else {
                s.unknown(
                    id,
                    vec![AnyId::Symbol(sym.id), AnyId::Symbol(psym)],
                    format!(
                        "{}: state its type (property “protection kind”: non_time_delay_fuse, time_delay_fuse, inverse_time_breaker or instantaneous_trip) to size it against {tag}",
                        e.tag(protector)
                    ),
                );
                continue;
            };
            let limit = next_standard_rating(flc * percent / 100.0);
            if rated > limit + 1e-9 {
                s.fail(
                    id,
                    vec![AnyId::Symbol(sym.id), AnyId::Symbol(psym)],
                    format!(
                        "{} is rated {} A, above the {} A allowed for {tag} ({} % of {} A, taken up to the next standard rating)",
                        e.tag(protector),
                        number(rated),
                        number(limit),
                        number(percent),
                        number(flc)
                    ),
                );
            } else {
                s.pass(id);
            }
        }
    }
}

/// An overload relay's setting against the motor's full-load current.
pub(in crate::standards) fn overload_setting(e: &Env<'_>, s: &mut Sink, id: &'static str) {
    let project = e.project;
    for (device, symbols) in devices_of_class(e, |c| c == Class::Motor) {
        let tag = e.tag(device);
        let Some(flc) = device_number(e, device, keys::FLC_A).filter(|a| *a > 0.0) else {
            continue;
        };
        for sym in symbols {
            let mut overloads: BTreeSet<DeviceId> = BTreeSet::new();
            for net in e.nets.live_nets_of(sym) {
                let up = e.nets.upstream(net);
                for p in up.poles.keys() {
                    if let Some(x) = project.symbol(*p)
                        && matches!(
                            class_of(x),
                            Class::OverloadRelay | Class::MotorProtectionBreaker
                        )
                        && let Some(d) = symbol_device(x)
                    {
                        overloads.insert(d);
                    }
                }
                for x in project.symbols() {
                    if matches!(class_of(x), Class::OverloadRelay)
                        && let Some(d) = symbol_device(x)
                        && (0..x.pins.len())
                            .filter_map(|i| u16::try_from(i).ok())
                            .filter_map(|i| e.nets.netlist.net_of(Endpoint::pin(x.id, i)))
                            .any(|n| up.nets.contains(&n))
                    {
                        overloads.insert(d);
                    }
                }
            }
            let service_factor = device_number(e, device, "service_factor");
            let rise = device_number(e, device, "temp_rise_c");
            let generous =
                service_factor.is_some_and(|f| f >= 1.15) || rise.is_some_and(|r| r <= 40.0);
            let known = service_factor.is_some() || rise.is_some();
            for relay in overloads {
                // The relay's range must reach the motor's current (walk AC-16): a 6-10 A relay
                // on a 12.5 A motor cannot be set right, whatever number is typed.
                let range = device_number(e, relay, "setting_min_a")
                    .zip(device_number(e, relay, "setting_max_a"))
                    .filter(|(lo, hi)| *lo > 0.0 && *hi >= *lo);
                if let Some((lo, hi)) = range
                    && (flc > hi + 1e-9 || flc < lo - 1e-9)
                {
                    s.fail(
                        id,
                        at_symbols(e, relay),
                        format!(
                            "{} can be set from {} to {} A, which does not reach {tag}'s {} A",
                            e.tag(relay),
                            number(lo),
                            number(hi),
                            number(flc)
                        ),
                    );
                    continue;
                }
                let Some(setting) = device_number(e, relay, "setting_a").filter(|a| *a > 0.0)
                else {
                    s.unknown(
                        id,
                        at_symbols(e, relay),
                        format!(
                            "{}: state its setting (property “setting a”) to check it against {tag}",
                            e.tag(relay)
                        ),
                    );
                    continue;
                };
                let high = 1.25 * flc;
                let low = 1.15 * flc;
                if setting > high + 1e-9 {
                    s.fail(
                        id,
                        at_symbols(e, relay),
                        format!(
                            "{} is set to {} A, above 125 % of {tag}'s {} A ({} A)",
                            e.tag(relay),
                            number(setting),
                            number(flc),
                            number(high)
                        ),
                    );
                } else if setting > low + 1e-9 && !generous {
                    if known {
                        s.fail(
                            id,
                            at_symbols(e, relay),
                            format!(
                                "{} is set to {} A, above 115 % of {tag}'s {} A ({} A); the motor's marking does not allow 125 %",
                                e.tag(relay),
                                number(setting),
                                number(flc),
                                number(low)
                            ),
                        );
                    } else {
                        s.unknown(
                            id,
                            at_symbols(e, relay),
                            format!(
                                "{} is set to {} A, between 115 % and 125 % of {tag}'s {} A: state the motor's “service factor” or “temp rise c” to decide which limit applies",
                                e.tag(relay),
                                number(setting),
                                number(flc)
                            ),
                        );
                    }
                } else {
                    s.pass(id);
                }
            }
        }
    }
}

// ----- operators and indicators --------------------------------------------
