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
fn a_breaker_the_generator_cannot_trip_instantly_is_warned_about() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        for id in [ms.l1, ms.l2, ms.l3] {
            tx.update::<Potential>(id, |p| p.voltage = Some(400.0))?;
        }
        tx.update::<Potential>(ms.l, |p| p.voltage = Some(230.0))?;
        tx.set_property(ms.f3, "rated_current_a", Some(16.0.into()))?;
        tx.set_property(ms.f3, "trip_curve", Some("C".into()))
    })
    .unwrap();
    // Without a generator nothing is said.
    let said = |doc: &Document| {
        of_kind(doc, ProblemKind::DisconnectionTime)
            .into_iter()
            .filter(|p| p.message.contains("generator"))
            .collect::<Vec<_>>()
    };
    assert!(said(&doc).is_empty());
    let size = |doc: &mut Document, kva: f64| {
        doc.transact("Generator", |tx| {
            tx.set_info(|info| {
                info.properties
                    .insert("supply.generator_kva".into(), kva.into());
            })
        })
        .unwrap();
    };
    // 20 kVA is 28.9 A, held at 3 times: 87 A, under the 160 A of a C16.
    size(&mut doc, 20.0);
    let found = said(&doc);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].message.contains("160 A"), "{}", found[0].message);
    assert!(found[0].message.contains("87 A"), "{}", found[0].message);
    // 60 kVA holds 260 A: the breaker fires.
    size(&mut doc, 60.0);
    assert!(said(&doc).is_empty());
}

#[test]
fn a_drive_drawn_with_nfpa_symbols_or_on_one_phase_is_counted_as_drawn() {
    use novo_checks::calc::power_quality::project_drives;
    let mut doc = Document::default();
    doc.transact("Drives", |tx| {
        let page = tx.add_page("1")?;
        let (_, pots) = tx.add_potential_system(
            "230 V",
            PotentialSet::ThreePhase {
                voltage: 400.0,
                neutral: true,
                pe: true,
                pen: false,
            },
            Some(50.0),
            "",
        )?;
        for (i, (tag, key)) in [
            ("T1", "nfpa/drives/frequency_converter"),
            ("T2", "iec/drives/frequency_converter"),
            ("T3", "iec/drives/frequency_converter"),
        ]
        .into_iter()
        .enumerate()
        {
            let device = tx.add_device(DeviceTag::product(tag), "")?;
            tx.set_property(device, "power_kw", Some(1.1.into()))?;
            let symbol = tx.place_symbol(
                page,
                key,
                Placement::at(Point::new(40.0 * i as f64, 0.0)),
                vec![Pin::new("L1", 0.0, 0.0), Pin::new("L2", 8.0, 0.0)],
                SymbolRole::Device { device, main: true },
            )?;
            // -T2 is fed from one line and the neutral.
            if i == 1 {
                for (pin, potential) in [(0, pots[0]), (1, pots[3])] {
                    tx.set_pin_feed(symbol, pin, Some(potential))?;
                }
            }
            // -T3 from two lines without the neutral.
            if i == 2 {
                for (pin, potential) in [(0, pots[0]), (1, pots[1])] {
                    tx.set_pin_feed(symbol, pin, Some(potential))?;
                }
            }
        }
        Ok(())
    })
    .unwrap();
    let found = project_drives(doc.project(), 400.0);
    let of = |tag: &str| found.drives.iter().find(|d| d.0.contains(tag)).unwrap().1;
    // 1.1 / 0.841 kW = 1308 W. Three-phase: over √3 · 400 · 0.95 = 1.99 A. One line and the
    // neutral: over 230.9 · 0.95 = 5.96 A. Two lines without it: over 400 · 0.95 = 3.44 A.
    assert!((of("T1") - 1.987).abs() < 0.01, "{found:?}");
    assert!((of("T2") - 5.962).abs() < 0.01, "{found:?}");
    assert!((of("T3") - 3.442).abs() < 0.01, "{found:?}");
}

#[test]
fn a_generator_is_judged_where_the_potentials_state_no_voltage() {
    let (mut doc, ms) = starter();
    doc.transact("Numbers", |tx| {
        let potentials: Vec<_> = tx.project().potentials().map(|p| p.id).collect();
        for p in potentials {
            tx.update::<Potential>(p, |p| p.voltage = None)?;
        }
        tx.set_info(|info| {
            info.properties
                .insert("supply.generator_kva".into(), 20.0.into());
        })?;
        tx.set_property(ms.f3, "rated_current_a", Some(16.0.into()))?;
        tx.set_property(ms.f3, "trip_curve", Some("C".into()))
    })
    .unwrap();
    assert!(
        check(doc.project())
            .iter()
            .any(|p| p.message.contains("on the generator")),
        "{:#?}",
        check(doc.project())
    );
}
