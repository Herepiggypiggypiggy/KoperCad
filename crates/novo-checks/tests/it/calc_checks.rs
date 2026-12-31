//! The calculation checks (crate::calc_checks) on the Gate 1 motor starter
//! with numbers added to it: each kind is flagged once when its numbers are
//! wrong, and the clean starter with the same numbers right is quiet.

use novo_checks::{ProblemKind, Severity, check};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    (doc, ms)
}

fn of_kind(doc: &Document, kind: ProblemKind) -> Vec<novo_checks::Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == kind)
        .collect()
}

#[test]
fn no_numbers_no_calc_problems() {
    let (doc, _) = starter();
    for kind in [
        ProblemKind::VoltageDrop,
        ProblemKind::ShortCircuit,
        ProblemKind::DisconnectionTime,
        ProblemKind::ThermalWithstand,
        ProblemKind::MotorStarter,
        ProblemKind::ProtectiveConductor,
        ProblemKind::CableRating,
    ] {
        assert!(of_kind(&doc, kind).is_empty(), "{kind:?}");
    }
}

#[test]
fn long_thin_motor_wire_drops_too_much() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        tx.set_property(ms.motor_wires[0], "length_m", Some(100.0.into()))?;
        tx.set_property(ms.motor_wires[0], "load_current_a", Some(16.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::VoltageDrop);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert!(found[0].message.contains("9.5"), "{}", found[0].message);
    assert_eq!(found[0].at, vec![AnyId::Wire(ms.motor_wires[0])]);

    // Half the length is fine.
    doc.transact("Shorter", |tx| {
        tx.set_property(ms.motor_wires[0], "length_m", Some(50.0.into()))
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::VoltageDrop).is_empty());
}

#[test]
fn device_below_the_supply_short_circuit_current() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 10.0.into());
        })?;
        tx.set_property(ms.f1, "breaking_capacity_ka", Some(6.0.into()))?;
        tx.set_property(ms.k1, "breaking_capacity_ka", Some(10.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::ShortCircuit);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert!(found[0].at.contains(&AnyId::Symbol(ms.f1_sym)));
    assert!(found[0].message.contains("10 kA") && found[0].message.contains("6 kA"));
}

#[test]
fn overload_relay_that_cannot_be_set_to_the_motor() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(9.0.into()))?;
        tx.set_property(ms.f2, "setting_min_a", Some(4.0.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(6.3.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::MotorStarter);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert!(
        found[0].message.contains("4 to 6.3 A"),
        "{}",
        found[0].message
    );
    assert!(found[0].at.contains(&AnyId::Symbol(ms.m1_sym)));
    assert!(found[0].at.contains(&AnyId::Symbol(ms.f2_main)));

    // A matching range clears it.
    doc.transact("Right relay", |tx| {
        tx.set_property(ms.f2, "setting_min_a", Some(6.0.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(10.0.into()))
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::MotorStarter).is_empty());
}

#[test]
fn a_rating_above_the_top_of_the_setting_range_is_said_even_when_estimated() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(4.0.into()))?;
        tx.set_property(ms.f2, "setting_min_a", Some(3.5.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(5.0.into()))?;
        tx.set_property(ms.f2, "rated_current_a", Some(10.0.into()))?;
        tx.set_property(ms.f2, "rated_current_a_basis", Some("estimated".into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::MotorStarter);
    assert_eq!(found.len(), 1, "{found:#?}");
    let said = &found[0].message;
    assert!(
        said.contains("rated 10 A") && said.contains("ends at 5 A"),
        "{said}"
    );
    assert!(said.contains("an estimate"), "{said}");
    // Rated at the top of its range it is quiet.
    doc.transact("Top", |tx| {
        tx.set_property(ms.f2, "rated_current_a", Some(5.0.into()))
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::MotorStarter).is_empty());
}

#[test]
fn a_motor_known_only_by_its_power_is_held_against_the_setting_range_as_an_estimate() {
    let (mut doc, ms) = starter();
    doc.transact("Power only", |tx| {
        tx.set_property(ms.m1, "power_kw", Some(4.0.into()))?;
        tx.set_property(ms.f2, "setting_min_a", Some(3.5.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(5.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::MotorStarter);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(
        found[0].severity,
        Severity::Warning,
        "an estimate is no error"
    );
    let said = &found[0].message;
    assert!(said.contains("cannot be set to the motor"), "{said}");
    assert!(said.contains("estimated from its power"), "{said}");
    // A range that covers the estimate is quiet.
    doc.transact("Right relay", |tx| {
        tx.set_property(ms.f2, "setting_min_a", Some(7.0.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(10.0.into()))
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::MotorStarter).is_empty());
}

#[test]
fn contactor_and_fuse_are_found_upstream_of_the_motor() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(9.0.into()))?;
        tx.set_property(ms.k1, "ac3_current_a", Some(7.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(32.0.into()))?;
        tx.set_property(ms.k1, "max_scpd_a", Some(25.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::MotorStarter);
    let messages: Vec<&str> = found.iter().map(|p| p.message.as_str()).collect();
    assert!(
        messages.iter().any(|m| m.contains("contactor")),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("coordinated up to 25 A")),
        "{messages:?}"
    );
}

#[test]
fn thin_protective_core_in_the_motor_cable() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.update::<Cable>(ms.w1, |c| {
            for core in &mut c.cores {
                core.cross_section_mm2 = Some(if core.name == "GNYE" { 0.75 } else { 2.5 });
            }
        })
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::ProtectiveConductor);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].at, vec![AnyId::Cable(ms.w1)]);
}

#[test]
fn long_protective_core_is_too_resistive() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.update::<Cable>(ms.w1, |c| {
            c.length_m = Some(200.0);
            for core in &mut c.cores {
                core.cross_section_mm2 = Some(2.5);
            }
        })
    })
    .unwrap();
    // No limit stated, nothing to judge.
    assert!(of_kind(&doc, ProblemKind::ProtectiveConductor).is_empty());
    let set_limit = |doc: &mut _, ohm: f64| {
        let doc: &mut novo_core::Document = doc;
        doc.transact("Limit", |tx| {
            tx.set_info(|info| {
                info.properties
                    .insert("check.pe_resistance_ohm".into(), ohm.into());
            })
        })
        .unwrap();
    };
    // 200 m of 2.5 mm² copper is about 1.4 Ω at 20 °C.
    set_limit(&mut doc, 0.5);
    let found = of_kind(&doc, ProblemKind::ProtectiveConductor);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("planning value"),
        "{}",
        found[0].message
    );
    set_limit(&mut doc, 2.0);
    assert!(of_kind(&doc, ProblemKind::ProtectiveConductor).is_empty());
}

#[test]
fn let_through_energy_above_what_the_wire_withstands() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the fuse's load side");
    doc.transact("Numbers", |tx| {
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(ms.f1, "let_through_i2t", Some(100_000.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::ThermalWithstand);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].at.contains(&AnyId::Wire(wire)));
    // 1.5 mm² PVC withstands 115²·1.5² = 29 756 A²s.
    assert!(
        found[0].message.contains("29756.25"),
        "{}",
        found[0].message
    );
}

#[test]
fn long_run_cannot_trip_its_breaker_on_an_earth_fault() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the fuse's load side");
    doc.transact("Numbers", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 10.0.into());
        })?;
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(wire, "length_m", Some(150.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(16.0.into()))?;
        tx.set_property(ms.f1, "trip_curve", Some("C".into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::DisconnectionTime);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].at.contains(&AnyId::Wire(wire)));

    doc.transact("Short run", |tx| {
        tx.set_property(wire, "length_m", Some(10.0.into()))
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::DisconnectionTime).is_empty());
}

#[test]
fn cable_rating_follows_the_installation_method_and_warns_without_it() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the fuse's load side");
    doc.transact("Numbers", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(ms.f1, "rated_current_a", Some(20.0.into()))
    })
    .unwrap();
    // No installation method: the wire list's verdict on the whole run, as
    // warnings that say what was taken.
    let found = of_kind(&doc, ProblemKind::CableRating);
    assert!(!found.is_empty());
    for p in &found {
        assert_eq!(p.severity, Severity::Warning, "{}", p.message);
        assert!(
            p.message.contains("estimate: installation method C"),
            "{}",
            p.message
        );
    }

    // Once stated on this wire, its own verdict is certain; the rest of the
    // run stays a warning.
    let on_wire = |doc: &Document| {
        of_kind(doc, ProblemKind::CableRating)
            .into_iter()
            .filter(|p| p.at.contains(&AnyId::Wire(wire)))
            .collect::<Vec<_>>()
    };
    doc.transact("Method C", |tx| {
        tx.set_property(wire, "install_method", Some("C".into()))
    })
    .unwrap();
    // 1.5 mm² PVC, method C, three loaded conductors: 17.5 A, below the 20 A fuse.
    let found = on_wire(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Error, "{found:#?}");
    assert!(found[0].message.contains("17.5 A"), "{}", found[0].message);
    assert!(found[0].at.contains(&AnyId::Wire(wire)));

    // A 16 A device is fine in the reference conditions, and fails again at
    // 45 °C ambient (17.5 · 0.79 = 13.8 A).
    doc.transact("16 A", |tx| {
        tx.set_property(ms.f1, "rated_current_a", Some(16.0.into()))
    })
    .unwrap();
    assert!(on_wire(&doc).is_empty());
    doc.transact("Hot", |tx| {
        tx.set_property(wire, "ambient_c", Some(45.0.into()))
    })
    .unwrap();
    assert_eq!(on_wire(&doc).len(), 1);
}

#[test]
fn a_transformer_supply_sets_the_breaking_capacity_to_check() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.transformer_kva".into(), 630.0.into());
            info.properties
                .insert("supply.uk_percent".into(), 4.0.into());
        })?;
        // 630 kVA, 4 %: about 24.5 kA at the terminals.
        tx.set_property(ms.f1, "breaking_capacity_ka", Some(10.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::ShortCircuit);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("24."), "{}", found[0].message);
}

#[test]
fn a_24_v_dc_wire_gets_the_control_limit_unless_the_project_states_one() {
    let (mut doc, ms) = starter();
    doc.transact("24 V wire", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| {
                p.voltage = Some(24.0);
                p.kind = PotentialKind::DcPositive;
            })?;
        }
        tx.set_property(ms.motor_wires[0], "length_m", Some(40.0.into()))?;
        tx.set_property(ms.motor_wires[0], "load_current_a", Some(1.0.into()))
    })
    .unwrap();
    // 4.58 %: inside the 5 % project limit, over the 3 % control limit.
    let found = of_kind(&doc, ProblemKind::VoltageDrop);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("limit 3 %"),
        "{}",
        found[0].message
    );
    assert!(found[0].message.ends_with("(planning value)"));

    // A limit the project states wins.
    doc.transact("Stated limit", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("check.voltage_drop_pct".into(), 5.0.into());
        })
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::VoltageDrop).is_empty());

    // A stated limit below the control limit beats it too.
    doc.transact("Tighter limit", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("check.voltage_drop_pct".into(), 2.0.into());
        })
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::VoltageDrop);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("limit 2 %"),
        "{}",
        found[0].message
    );
}

#[test]
fn disconnection_time_follows_the_device_band_not_only_the_instant_trip() {
    // A 16 A gG fuse needs about 5 s at 3 times its rating: the instant
    // multiple of a breaker curve cannot say that. Message carries the time.
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .unwrap();
    doc.transact("Numbers", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 10.0.into());
        })?;
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(wire, "length_m", Some(150.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(16.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::DisconnectionTime);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("allowed 0.4 s"),
        "{}",
        found[0].message
    );
    assert!(
        found[0]
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("s allowed")),
        "{:?}",
        found[0].detail
    );
    assert!(
        found[0].message.contains("estimate"),
        "{}",
        found[0].message
    );
}

#[test]
fn a_single_phase_circuit_on_a_400_v_net_has_two_loaded_conductors() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f3_sym, 1))
        .next()
        .expect("wire on the control breaker's load side");
    doc.transact("Numbers", |tx| {
        tx.update::<Potential>(ms.l, |p| p.voltage = Some(400.0))?;
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(wire, "install_method", Some("C".into()))?;
        tx.set_property(ms.f3, "rated_current_a", Some(18.0.into()))
    })
    .unwrap();
    // 1.5 mm² PVC, method C: 19.5 A with two loaded conductors, 17.5 A with
    // three. One line conductor and its neutral are two.
    assert!(of_kind(&doc, ProblemKind::CableRating).is_empty());
    doc.transact("Bigger", |tx| {
        tx.set_property(ms.f3, "rated_current_a", Some(20.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::CableRating);
    assert!(
        found.iter().any(|p| p.message.contains("19.5 A")),
        "{found:#?}"
    );
}

#[test]
fn rows_for_the_poles_of_one_device_name_their_wire() {
    let (mut doc, ms) = starter();
    let wires: Vec<WireId> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Thin", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        for (n, wire) in wires.iter().enumerate() {
            tx.update::<Wire>(*wire, |w| {
                w.cross_section_mm2 = Some(0.5);
                w.number = Some((n + 1).to_string());
            })?;
        }
        tx.set_property(ms.f1, "rated_current_a", Some(20.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::CableRating);
    assert!(found.len() > 1, "{found:#?}");
    let mut messages: Vec<&String> = found.iter().map(|p| &p.message).collect();
    messages.sort();
    messages.dedup();
    assert_eq!(messages.len(), found.len(), "{found:#?}");
}

#[test]
fn cables_in_parallel_share_the_current_in_the_voltage_drop() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        tx.set_property(ms.motor_wires[0], "length_m", Some(100.0.into()))?;
        tx.set_property(ms.motor_wires[0], "load_current_a", Some(32.0.into()))
    })
    .unwrap();
    // One cable carrying 32 A over 100 m drops twice the 16 A of the test above.
    assert_eq!(of_kind(&doc, ProblemKind::VoltageDrop).len(), 1);
    assert!(
        !of_kind(&doc, ProblemKind::VoltageDrop)[0]
            .message
            .contains("in parallel")
    );
    // Two cables carry 16 A each: the drop of one 16 A cable, which is the finding of that test.
    doc.transact("Two cables", |tx| {
        tx.set_property(ms.motor_wires[0], "parallel", Some(Value::Int(2)))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::VoltageDrop);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("9.5"), "{}", found[0].message);
    assert!(
        found[0].message.contains("2 cables in parallel"),
        "{}",
        found[0].message
    );
    // Four cables carry 8 A each: quiet.
    doc.transact("Four cables", |tx| {
        tx.set_property(ms.motor_wires[0], "parallel", Some(Value::Int(4)))
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::VoltageDrop).is_empty());
}

#[test]
fn cables_in_parallel_share_the_current_and_derate_each_other() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the fuse's load side");
    doc.transact("Numbers", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(wire, "install_method", Some("C".into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(30.0.into()))
    })
    .unwrap();
    let on_wire = |doc: &Document| {
        of_kind(doc, ProblemKind::CableRating)
            .into_iter()
            .filter(|p| p.at.contains(&AnyId::Wire(wire)))
            .collect::<Vec<_>>()
    };
    // 1.5 mm² method C carries 17.5 A: far below a 30 A fuse.
    assert_eq!(on_wire(&doc).len(), 1);
    assert!(
        !on_wire(&doc)[0].message.contains("in parallel"),
        "{}",
        on_wire(&doc)[0].message
    );
    // Two cables take 15 A each of the fuse, which one would carry (17.5 A) alone; but lying together
    // each is rated 0.8 times that, 14 A: the check says so and says why.
    doc.transact("Two cables", |tx| {
        tx.set_property(wire, "parallel", Some(Value::Int(2)))
    })
    .unwrap();
    let found = on_wire(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(
        found[0].message.contains("2 cables in parallel"),
        "{}",
        found[0].message
    );
    // Three cables take 10 A each, and 17.5 A x 0.7 = 12.25 A is enough.
    doc.transact("Three cables", |tx| {
        tx.set_property(wire, "parallel", Some(Value::Int(3)))
    })
    .unwrap();
    assert!(on_wire(&doc).is_empty(), "{:#?}", on_wire(&doc));
}

#[test]
fn the_section_a_run_needs_is_found_per_cable_for_cables_in_parallel() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the fuse's load side");
    doc.transact("Numbers", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(ms.f1, "rated_current_a", Some(30.0.into()))
    })
    .unwrap();
    let needed = |doc: &Document| {
        novo_checks::sections_for_rating(doc.project(), &doc.project().netlist())
            .into_iter()
            .find(|(w, _)| *w == wire)
            .map(|(_, s)| s)
    };
    // One cable behind a 30 A device, method C, one circuit: 4 mm2 (32 A).
    assert_eq!(needed(&doc), Some(4.0));
    // Two cables take 15 A each and derate each other to 0.8: 2.5 mm2 (24 A x 0.8 = 19 A).
    doc.transact("Two cables", |tx| {
        tx.set_property(wire, "parallel", Some(Value::Int(2)))
    })
    .unwrap();
    assert_eq!(needed(&doc), Some(2.5));
}

#[test]
fn the_cable_rating_check_judges_each_of_the_cables_in_parallel() {
    let (mut doc, ms) = starter();
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f3_sym, 1))
        .next()
        .expect("wire on the control breaker's load side");
    doc.transact("Numbers", |tx| {
        tx.update::<Potential>(ms.l, |p| p.voltage = Some(400.0))?;
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        tx.set_property(wire, "install_method", Some("C".into()))?;
        tx.set_property(ms.f3, "rated_current_a", Some(32.0.into()))
    })
    .unwrap();
    // One cable: 1.5 mm2, method C, two loaded conductors carry 19.5 A, below 32 A.
    let one = of_kind(&doc, ProblemKind::CableRating);
    assert!(one.iter().any(|p| p.message.contains("19.5 A")), "{one:#?}");
    assert!(
        one.iter().all(|p| !p.message.contains("in parallel")),
        "{one:#?}"
    );
    // Two cables: each takes 16 A of the 32 A and, lying together (0.8), carries 15.6 A: still short.
    doc.transact("Two cables", |tx| {
        tx.set_property(wire, "parallel", Some(Value::Int(2)))
    })
    .unwrap();
    let two = of_kind(&doc, ProblemKind::CableRating);
    let found = two
        .iter()
        .find(|p| p.message.contains("2 cables in parallel"))
        .unwrap_or_else(|| panic!("{two:#?}"));
    assert!(found.message.contains("15.6 A"), "{}", found.message);
    assert!(
        found.message.contains("1/2 of the current"),
        "{}",
        found.message
    );
    // Three cables: 10.7 A each against 19.5 x 0.7 = 13.65 A: fine.
    doc.transact("Three cables", |tx| {
        tx.set_property(wire, "parallel", Some(Value::Int(3)))
    })
    .unwrap();
    assert!(
        of_kind(&doc, ProblemKind::CableRating).is_empty(),
        "{:#?}",
        of_kind(&doc, ProblemKind::CableRating)
    );
}
