//! Plant data: networks, distance, voltage drop of a remote motor, parts
//! against their supply.

use novo_checks::plant::{self, NetworkOf};
use novo_checks::standards::set_info_property;
use novo_checks::{Problem, ProblemKind, Severity, check};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    (doc, ms)
}

fn of_kind(doc: &Document, kind: ProblemKind) -> Vec<Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == kind)
        .collect()
}

fn plant_msgs(doc: &Document) -> Vec<String> {
    of_kind(doc, ProblemKind::PlantData)
        .into_iter()
        .map(|p| p.message)
        .collect()
}

#[test]
fn a_project_with_no_plant_data_gets_no_plant_findings() {
    let (doc, _) = starter();
    let msgs = plant_msgs(&doc);
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn a_motor_400_m_away_on_the_drive_network_drops_voltage_and_says_so() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        set_info_property(
            tx,
            plant::NETWORKS,
            Some(Value::Text("Drive; 1000; 50; 3".into())),
        )?;
        tx.set_property(ms.m1, "network", Some(Value::Text("Drive".into())))?;
        tx.set_property(ms.m1, "distance_m", Some(400.0.into()))?;
        tx.set_property(ms.m1, "flc_a", Some(40.0.into()))?;
        tx.update::<Cable>(ms.w1, |c| c.length_m = None)?;
        tx.update::<Wire>(ms.motor_wires[0], |w| w.cross_section_mm2 = Some(6.0))
    })
    .unwrap();
    let project = doc.project();
    assert!(matches!(
        plant::network_of(project, ms.m1),
        NetworkOf::Named(n) if n.volts == 1000.0
    ));
    let runs = plant::remote_runs(project);
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert_eq!(run.distance_m, 400.0);
    assert_eq!(run.network, "1 kV 50 Hz 3~");
    let drop = run.drop_percent.expect("section and current are known");
    // 40 A over 400 m of 6 mm2 copper is about 5 percent of 1 kV, far
    // beyond what the same run costs at a few metres.
    assert!(drop > 4.0, "{drop}");
    assert!(run.missing.is_empty());
    let drops = of_kind(&doc, ProblemKind::VoltageDrop);
    assert!(
        drops
            .iter()
            .any(|p| p.at == vec![AnyId::Wire(ms.motor_wires[0])]),
        "{drops:#?}"
    );
}

#[test]
fn a_remote_run_without_a_section_or_current_names_what_is_missing() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        tx.set_property(ms.m1, "power_kw", None)?;
        tx.set_property(ms.m1, "distance_m", Some(400.0.into()))
    })
    .unwrap();
    let runs = plant::remote_runs(doc.project());
    assert_eq!(runs.len(), 1);
    assert!(runs[0].drop_percent.is_none());
    assert!(runs[0].missing.contains(&"a current or power"));
}

#[test]
fn an_undefined_network_is_flagged() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        tx.set_property(ms.m1, "network", Some(Value::Text("Nowhere".into())))
    })
    .unwrap();
    let msgs = plant_msgs(&doc);
    assert!(msgs.iter().any(|m| m.contains("Nowhere")), "{msgs:?}");
}

#[test]
fn a_230_v_part_on_a_440_v_network_is_an_error_and_a_400_v_part_is_not() {
    let (mut doc, ms) = starter();
    let part = |tx: &mut Tx<'_>, order: &str, volts: f64| -> Result<PartId> {
        let id = tx.add_part("Acme", order)?;
        tx.update::<Part>(id, |p| {
            p.properties.insert("rated_voltage_v".into(), volts.into());
        })?;
        Ok(id)
    };
    doc.transact("Plant", |tx| {
        set_info_property(
            tx,
            plant::NETWORKS,
            Some(Value::Text("Ship; 440; 60; 3".into())),
        )?;
        tx.set_property(ms.m1, "network", Some(Value::Text("Ship".into())))?;
        let low = part(tx, "PSU-230", 230.0)?;
        tx.assign_part(ms.m1, low)
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::PlantData);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].severity, Severity::Error);
    assert!(found[0].message.contains("230 V"), "{}", found[0].message);
    assert!(found[0].message.contains("440 V 60 Hz 3~"));

    let id = doc.project().device(ms.m1).unwrap().parts[0];
    doc.transact("Right part", |tx| {
        tx.update::<Part>(id, |p| {
            p.properties.insert("rated_voltage_v".into(), 440.0.into());
        })
    })
    .unwrap();
    assert!(of_kind(&doc, ProblemKind::PlantData).is_empty());
}

#[test]
fn a_50_hz_part_on_a_60_hz_network_is_a_warning() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        set_info_property(
            tx,
            plant::NETWORKS,
            Some(Value::Text("Ship; 440; 60; 3".into())),
        )?;
        tx.set_property(ms.m1, "network", Some(Value::Text("Ship".into())))?;
        tx.set_property(ms.m1, "frequency_hz", Some(50.0.into()))
    })
    .unwrap();
    let found = of_kind(&doc, ProblemKind::PlantData);
    assert!(
        found
            .iter()
            .any(|p| p.message.contains("50 Hz") && p.severity == Severity::Warning),
        "{found:#?}"
    );
}

#[test]
fn a_zone_device_needs_an_ex_marking() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        tx.set_property(ms.m1, "zone", Some(Value::Text("1".into())))
    })
    .unwrap();
    assert!(plant_msgs(&doc).iter().any(|m| m.contains("zone 1")));
}

#[test]
fn a_remote_device_below_the_plant_ip_class_is_flagged() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        set_info_property(tx, plant::IP_MIN, Some(Value::Text("IP65".into())))?;
        tx.set_property(ms.m1, "distance_m", Some(50.0.into()))?;
        tx.set_property(ms.m1, "ip_rating", Some(Value::Text("IP54".into())))
    })
    .unwrap();
    assert!(plant_msgs(&doc).iter().any(|m| m.contains("needs IP65")));
}

#[test]
fn a_cable_much_shorter_than_the_stated_distance_is_a_warning() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        tx.set_property(ms.m1, "distance_m", Some(400.0.into()))
    })
    .unwrap();
    // The fixture's cable states 12 m.
    assert!(plant_msgs(&doc).iter().any(|m| m.contains("states 12 m")));
}

#[test]
fn a_remote_motor_with_no_current_or_power_says_it_cannot_be_sized() {
    let (mut doc, ms) = starter();
    doc.transact("Plant", |tx| {
        tx.set_property(ms.m1, "distance_m", Some(400.0.into()))
    })
    .unwrap();
    // The fixture's motor states 2.2 kW: nothing to say.
    assert!(
        !plant_msgs(&doc)
            .iter()
            .any(|m| m.contains("no current or power"))
    );
    doc.transact("No power", |tx| tx.set_property(ms.m1, "power_kw", None))
        .unwrap();
    assert!(
        plant_msgs(&doc)
            .iter()
            .any(|m| m.contains("no current or power"))
    );
}

/// PW-B-322: the unit comes from the field, and a doubtful value is never silent.
#[test]
fn a_doubtful_motor_power_is_named() {
    let said = |key: &str, value: f64| {
        let (mut doc, ms) = starter();
        doc.transact("Power", |tx| {
            tx.set_property(ms.m1, "power_kw", None)?;
            tx.set_property(ms.m1, key, Some(value.into()))
        })
        .unwrap();
        plant_msgs(&doc)
            .into_iter()
            .filter(|m| m.contains("power"))
            .collect::<Vec<_>>()
    };
    // A very small motor stored in watts is read as watts, with a note to confirm it.
    let small = said("power_w", 90.0);
    assert!(
        small[0].contains("90 W") && small[0].contains("0.09 kW"),
        "{small:?}"
    );
    // Kilowatts typed into the old watts field.
    assert!(said("power_w", 2.2)[0].contains("2.2 W"));
    // Watts typed into the kilowatts field.
    assert!(said("power_kw", 15000.0)[0].contains("check the unit"));
    assert!(said("power_w", 2_000_000.0)[0].contains("check the unit"));
    // Ordinary values are quiet, large motors included.
    for (key, value) in [
        ("power_w", 15000.0),
        ("power_kw", 0.09),
        ("power_kw", 630.0),
    ] {
        assert!(said(key, value).is_empty(), "{key} {value}");
    }
}

#[test]
fn a_remote_load_takes_the_watts_its_part_states() {
    let (mut doc, ms) = starter();
    doc.transact("Heater", |tx| {
        tx.set_property(ms.m1, "power_kw", None)?;
        tx.set_property(ms.m1, "rated_current_a", None)?;
        tx.set_property(ms.m1, "distance_m", Some(100.0.into()))?;
        let part = tx.add_part("Acme", "HEATER-1500")?;
        tx.update::<Part>(part, |p| {
            p.properties.insert("power_w".into(), 1500.0.into());
        })?;
        tx.assign_part(ms.m1, part)
    })
    .unwrap();
    assert!(
        !plant_msgs(&doc)
            .iter()
            .any(|m| m.contains("no current or power")),
        "{:#?}",
        plant_msgs(&doc)
    );
    let runs = novo_checks::plant::remote_runs(doc.project());
    let run = runs.iter().find(|r| r.device == ms.m1).unwrap();
    assert!(run.current_a.is_some(), "{run:?}");
}

#[test]
fn a_typed_full_load_current_goes_before_the_parts_rating() {
    let (mut doc, ms) = starter();
    doc.transact("Current", |tx| {
        tx.set_property(ms.m1, "rated_current_a", None)?;
        tx.set_property(ms.m1, "flc_a", Some(28.0.into()))?;
        tx.set_property(ms.f2, "setting_min_a", Some(4.0.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(6.0.into()))?;
        tx.set_property(ms.m1, "distance_m", Some(100.0.into()))?;
        let part = tx.add_part("Acme", "MOTOR-4A5")?;
        tx.update::<Part>(part, |p| {
            p.properties.insert("rated_current_a".into(), 4.5.into());
        })?;
        tx.assign_part(ms.m1, part)
    })
    .unwrap();
    let runs = novo_checks::plant::remote_runs(doc.project());
    let run = runs.iter().find(|r| r.device == ms.m1).unwrap();
    assert_eq!(run.current_a, Some((28.0, "full-load current")), "{run:?}");
    assert!(
        of_kind(&doc, ProblemKind::MotorStarter)
            .iter()
            .any(|p| p.message.contains("28 A")),
        "{:#?}",
        of_kind(&doc, ProblemKind::MotorStarter)
    );
}

/// One current typed on a motor, against a part that states another, must be the number every
/// reader works with: starter, wires, voltage drop, single line and calculations.
#[test]
fn a_typed_motor_current_is_the_same_number_everywhere() {
    let (mut doc, ms) = starter();
    doc.transact("Current", |tx| {
        tx.set_property(ms.m1, "rated_current_a", None)?;
        tx.set_property(ms.m1, "power_kw", None)?;
        tx.set_property(ms.m1, "flc_a", Some(28.0.into()))?;
        tx.set_property(ms.m1, "distance_m", Some(100.0.into()))?;
        tx.set_property(ms.f2, "setting_min_a", Some(4.0.into()))?;
        tx.set_property(ms.f2, "setting_max_a", Some(6.0.into()))?;
        let part = tx.add_part("Acme", "MOTOR-4A5")?;
        tx.update::<Part>(part, |p| {
            p.properties.insert("rated_current_a".into(), 4.5.into());
            p.properties.insert("power_kw".into(), 2.2.into());
        })?;
        tx.assign_part(ms.m1, part)?;
        for wire in ms.motor_wires {
            tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.update::<Cable>(ms.w1, |c| c.length_m = None)
    })
    .unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    assert_eq!(
        novo_checks::motor_current(project, ms.m1),
        Some((28.0, novo_checks::CurrentSource::Typed))
    );
    assert!(
        novo_checks::motor_loads(project)
            .values()
            .any(|a| *a == 28.0)
    );
    let runs = plant::remote_runs(project);
    let run = runs.iter().find(|r| r.device == ms.m1).unwrap();
    assert_eq!(run.current_a, Some((28.0, "full-load current")), "{run:?}");

    // The thin motor wires are judged against 28 A, not against the part's 4.5 A.
    let problems = check(project);
    assert!(
        problems
            .iter()
            .any(|p| p.message.contains("wire(s) carry 28 A")),
        "{problems:#?}"
    );
    assert!(
        problems.iter().any(|p| {
            p.at.contains(&AnyId::Wire(ms.motor_wires[0])) && p.message.contains("28")
        }),
        "{problems:#?}"
    );

    let tables = novo_checks::calc::tables::TableSet::builtin();
    let diagram =
        novo_checks::single_line::single_line(project, &netlist, &tables, &Default::default());
    let node = diagram
        .nodes
        .iter()
        .find(|n| n.device == Some(ms.m1))
        .expect("the motor is on the single line");
    assert_eq!(node.rated_a.value, Some(28.0), "{node:?}");
    assert_eq!(node.current_a.value, Some(28.0), "{node:?}");

    let sheet = novo_checks::calc_view::calc_sheet(project, &netlist, Default::default(), &tables);
    let entry = sheet
        .starters
        .iter()
        .find(|s| s.motor == ms.m1)
        .expect("a starter entry for the motor");
    assert!(
        !entry.missing.iter().any(|m| m.contains("rated current")),
        "{entry:?}"
    );
}

#[test]
fn a_typed_power_takes_the_parts_current_only_for_the_same_power() {
    let (mut doc, ms) = starter();
    doc.transact("Power", |tx| {
        tx.set_property(ms.m1, "rated_current_a", None)?;
        tx.set_property(ms.m1, "power_kw", Some(5.5.into()))?;
        let part = tx.add_part("Acme", "MOTOR-5K5")?;
        tx.update::<Part>(part, |p| {
            p.properties.insert("rated_current_a".into(), 12.0.into());
            p.properties.insert("rated_power_kw".into(), 5.5.into());
        })?;
        tx.assign_part(ms.m1, part)
    })
    .unwrap();
    assert_eq!(
        novo_checks::motor_current(doc.project(), ms.m1),
        Some((12.0, novo_checks::CurrentSource::Part))
    );
    // Another power typed: the part's current is not this motor's.
    doc.transact("Power", |tx| {
        tx.set_property(ms.m1, "power_kw", Some(2.2.into()))
    })
    .unwrap();
    let (amps, source) = novo_checks::motor_current(doc.project(), ms.m1).unwrap();
    assert_eq!(source, novo_checks::CurrentSource::TypedPower);
    assert!((amps - 4.58).abs() < 0.01, "{amps}");
}

/// The voltage drop warning of a wire to a remote motor uses the motor's one current: a typed
/// rated current, and a current worked out from a typed power.
#[test]
fn the_wire_drop_warning_uses_the_motors_current() {
    for (key, value, amps) in [
        ("rated_current_a", 28.0, "28 A"),
        ("power_kw", 15.0, "27.99 A"),
    ] {
        let (mut doc, ms) = starter();
        doc.transact("Current", |tx| {
            set_info_property(
                tx,
                plant::NETWORKS,
                Some(Value::Text("Drive; 400; 50; 3".into())),
            )?;
            tx.set_property(ms.m1, "network", Some(Value::Text("Drive".into())))?;
            tx.set_property(ms.m1, "rated_current_a", None)?;
            tx.set_property(ms.m1, "power_kw", None)?;
            tx.set_property(ms.m1, key, Some(value.into()))?;
            tx.set_property(ms.m1, "distance_m", Some(200.0.into()))?;
            for wire in ms.motor_wires {
                tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
            }
            tx.update::<Cable>(ms.w1, |c| c.length_m = None)
        })
        .unwrap();
        let drops = of_kind(&doc, ProblemKind::VoltageDrop);
        assert!(
            drops.iter().any(|p| p.message.contains(amps)),
            "{key}: {drops:#?}"
        );
    }
}

/// A remote switch's rating is not the cable's current: the smaller protective rating on the
/// net still counts, and a remote motor on the same wire goes first, whichever way it is drawn.
#[test]
fn a_remote_switch_rating_does_not_stand_for_the_cable_current() {
    for reversed in [false, true] {
        let (mut doc, ms) = starter();
        // Run the motor cable from the contactor itself, as with no terminals between.
        let project = doc.project();
        let pin = project
            .wires()
            .filter(|w| !ms.motor_wires.contains(&w.id))
            .flat_map(|w| [w.from, w.to])
            .find(|e| plant::endpoint_device(project, *e) == Some(ms.k1))
            .expect("a wire on the contactor");
        let first = project.wire(ms.motor_wires[0]).unwrap().from;
        let motor_is_from = (plant::endpoint_device(project, first) == Some(ms.m1)) != reversed;
        doc.transact("Remote switch", |tx| {
            set_info_property(
                tx,
                plant::NETWORKS,
                Some(Value::Text("Drive; 400; 50; 3".into())),
            )?;
            tx.set_property(ms.m1, "network", Some(Value::Text("Drive".into())))?;
            tx.set_property(ms.m1, "power_kw", None)?;
            tx.set_property(ms.m1, "rated_current_a", Some(4.6.into()))?;
            tx.set_property(ms.m1, "distance_m", Some(200.0.into()))?;
            tx.set_property(ms.k1, "distance_m", Some(200.0.into()))?;
            tx.set_property(ms.k1, "rated_current_a", Some(25.0.into()))?;
            for wire in ms.motor_wires {
                tx.update::<Wire>(wire, |w| {
                    w.cross_section_mm2 = Some(0.5);
                    if wire == ms.motor_wires[0] {
                        if motor_is_from {
                            w.to = pin;
                        } else {
                            w.from = pin;
                        }
                    }
                    if reversed {
                        std::mem::swap(&mut w.from, &mut w.to);
                    }
                })?;
            }
            tx.update::<Cable>(ms.w1, |c| c.length_m = None)
        })
        .unwrap();
        let drops = of_kind(&doc, ProblemKind::VoltageDrop);
        assert!(
            !drops.is_empty() && drops.iter().all(|p| !p.message.contains("25")),
            "reversed {reversed}: {drops:#?}"
        );
    }
}

/// The drop warning needs no Distance on the motor: a long cable is enough, and every way of
/// stating the motor's current counts.
#[test]
fn a_long_motor_cable_warns_without_a_distance() {
    for (key, value, first) in [
        ("flc_a", 28.0, "U1"),
        ("power_kw", 15.0, "U1"),
        ("flc_a", 28.0, "1U"),
        ("flc_a", 28.0, "A1"),
    ] {
        let (mut doc, ms) = starter();
        doc.transact("Long cable", |tx| {
            set_info_property(
                tx,
                plant::NETWORKS,
                Some(Value::Text("Drive; 400; 50; 3".into())),
            )?;
            tx.set_property(ms.m1, "network", Some(Value::Text("Drive".into())))?;
            tx.set_property(ms.m1, "power_kw", None)?;
            tx.set_property(ms.m1, "rated_current_a", None)?;
            tx.set_property(ms.m1, key, Some(value.into()))?;
            // Other motors name their windings otherwise.
            let motor: Vec<_> = tx
                .project()
                .symbols_of_device(ms.m1)
                .iter()
                .map(|s| s.id)
                .collect();
            for id in motor {
                tx.update::<SymbolInstance>(id, |s| {
                    for pin in s.pins.iter_mut().filter(|p| p.name != "PE") {
                        pin.name = first.into();
                    }
                })?;
            }
            for wire in ms.motor_wires {
                tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(2.5))?;
            }
            tx.update::<Cable>(ms.w1, |c| c.length_m = Some(200.0))
        })
        .unwrap();
        let drops = of_kind(&doc, ProblemKind::VoltageDrop);
        assert!(!drops.is_empty(), "{key} {first}");
    }
}

/// A one-phase motor's plate current counts in the plant run too, not an estimate.
#[test]
fn a_one_phase_remote_motor_runs_on_its_plate_current() {
    let (mut doc, ms) = starter();
    doc.transact("One phase", |tx| {
        set_info_property(
            tx,
            plant::NETWORKS,
            Some(Value::Text("Aux; 230; 50; 1".into())),
        )?;
        tx.set_property(ms.m1, "network", Some(Value::Text("Aux".into())))?;
        tx.set_property(ms.m1, "distance_m", Some(50.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", None)?;
        tx.set_property(ms.m1, "power_kw", Some(1.5.into()))?;
        let part = tx.add_part("Acme", "MOTOR-1PH")?;
        tx.update::<Part>(part, |p| {
            p.properties.insert("rated_current_a".into(), 9.5.into());
            p.properties.insert("rated_power_kw".into(), 1.5.into());
        })?;
        tx.assign_part(ms.m1, part)
    })
    .unwrap();
    let runs = plant::remote_runs(doc.project());
    let current = runs.iter().find(|r| r.device == ms.m1).unwrap().current_a;
    assert_eq!(current.map(|c| c.0), Some(9.5), "{runs:?}");
}

/// A 24 V sensor or brake wire on a motor carries its own current, not the motor's, however far
/// away the motor is.
#[test]
fn a_motors_sensor_wire_does_not_carry_the_motor_current() {
    // A thermistor, and a brake coil drawn as part of the motor.
    for names in [["T1", "T2"], ["A1", "A2"]] {
        a_wire_on_pins_carries_no_motor_current(names);
    }
}

fn a_wire_on_pins_carries_no_motor_current(names: [&str; 2]) {
    let (mut doc, ms) = starter();
    let wire = doc
        .transact("Sensor", |tx| {
            tx.set_property(ms.m1, "power_kw", Some(15.0.into()))?;
            tx.set_property(ms.m1, "distance_m", Some(200.0.into()))?;
            let supply = tx.add_potential("24VS", PotentialKind::DcPositive)?;
            tx.update::<Potential>(supply, |p| p.voltage = Some(24.0))?;
            let page = tx.add_page("Sensor")?;
            let pins = vec![Pin::new(names[0], 0.0, 0.0), Pin::new(names[1], 0.0, 8.0)];
            let sensor = tx.place_symbol(
                page,
                "test/block",
                Placement::at(Point::new(0.0, 0.0)),
                pins,
                SymbolRole::Device {
                    device: ms.m1,
                    main: false,
                },
            )?;
            let feed = tx.place_symbol(
                page,
                "test/block",
                Placement::at(Point::new(0.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::PotentialFeed { potential: supply },
            )?;
            let wire = tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(sensor, 0))?;
            tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(0.75))?;
            Ok(wire)
        })
        .unwrap()
        .0;
    let drops = of_kind(&doc, ProblemKind::VoltageDrop);
    assert!(
        !drops.iter().any(|p| p.at == vec![AnyId::Wire(wire)]),
        "{drops:#?}"
    );
}
