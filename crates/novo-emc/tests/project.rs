//! The adapter on real projects: classes read from the drawing, routes from
//! the router, fixes applied as commands.

use novo_core::*;
use novo_emc::project::{analyse_project, apply, input_of};
use novo_emc::{EmcClass, Fix, Origin, Subject};
use novo_layout::enclosure::{Door, Enclosure, Hinge};

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

struct Cab {
    project: Project,
    drive: DeviceId,
    plc: DeviceId,
    motor_wire: WireId,
    analog_wire: WireId,
    duct: RailId,
    cab: StructureId,
}

/// A 800 x 400 plate with a horizontal duct at y = 300. A drive at the left
/// feeds a motor at the right, and an analog module at the left reads a
/// transmitter at the right: both wires run the length of the duct.
fn cabinet() -> Cab {
    let mut project = Project::new("EMC");
    let (ids, _) = project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let cab = tx.add_structure(tag("+CAB"), "", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 800.0,
                    height: 400.0,
                    margin: 10.0,
                }),
            )?;
            let duct = tx.add_rail(cab, 20.0, 300.0, 760.0, RailKind::Duct)?;
            tx.set_rail_size(duct, 760.0, 60.0, 60.0)?;
            let mut place = |t: &str,
                             key: &str,
                             pins: &[&str],
                             x: f64,
                             y: f64|
             -> Result<(DeviceId, SymbolId)> {
                let d = tx.add_device(tag(t), "")?;
                tx.set_property(d, "width_mm", Some(Value::Float(60.0)))?;
                tx.set_property(d, "height_mm", Some(Value::Float(80.0)))?;
                tx.place_device(d, cab, Point::new(x, y), false, None)?;
                let s = tx.place_symbol(
                    page,
                    key,
                    Placement::at(Point::new(x, 10.0)),
                    pins.iter()
                        .enumerate()
                        .map(|(i, p)| Pin::new(*p, 8.0 * i as f64, 0.0))
                        .collect(),
                    SymbolRole::Device {
                        device: d,
                        main: true,
                    },
                )?;
                Ok((d, s))
            };
            let (drive, s_drive) = place(
                "-T1",
                "iec/drives/frequency_converter",
                &["L1", "U"],
                40.0,
                190.0,
            )?;
            let (_m, s_motor) = place("-M1", "iec/motors/motor_3ph", &["U1"], 700.0, 190.0)?;
            let (plc, s_plc) = place("-A1", "iec/plc/analog_input", &["AI1"], 100.0, 190.0)?;
            let (_b, s_b) = place("-B1", "iec/sensors/transmitter", &["1"], 640.0, 190.0)?;
            let motor_wire = tx.connect(Endpoint::pin(s_drive, 1), Endpoint::pin(s_motor, 0))?;
            let analog_wire = tx.connect(Endpoint::pin(s_plc, 0), Endpoint::pin(s_b, 0))?;
            Ok((drive, plc, motor_wire, analog_wire, duct, cab))
        })
        .unwrap();
    Cab {
        project,
        drive: ids.0,
        plc: ids.1,
        motor_wire: ids.2,
        analog_wire: ids.3,
        duct: ids.4,
        cab: ids.5,
    }
}

#[test]
fn classes_come_from_the_drawing_and_say_why() {
    let c = cabinet();
    let input = input_of(&c.project, &c.project.netlist());
    let motor = input
        .runs
        .iter()
        .find(|r| r.id == c.motor_wire.raw())
        .unwrap();
    assert_eq!(motor.class, EmcClass::Motor);
    assert_eq!(motor.origin, Origin::Derived);
    assert!(
        motor.class_reason.contains("motor output"),
        "{}",
        motor.class_reason
    );
    assert_eq!(motor.drive, Some(c.drive.raw()));
    let analog = input
        .runs
        .iter()
        .find(|r| r.id == c.analog_wire.raw())
        .unwrap();
    assert_eq!(analog.class, EmcClass::Analog);
    // The routes lie in the duct.
    assert!(
        !motor.ducts.is_empty() && motor.ducts == analog.ducts,
        "{:?} {:?}",
        motor.ducts,
        analog.ducts
    );
    assert!(motor.path.len() >= 2);
}

#[test]
fn a_declared_class_wins_and_is_marked_so() {
    let mut c = cabinet();
    c.project
        .transact("declare", |tx| {
            tx.set_property(
                c.analog_wire,
                "emc.class",
                Some(Value::Text("control".into())),
            )
        })
        .unwrap();
    let input = input_of(&c.project, &c.project.netlist());
    let analog = input
        .runs
        .iter()
        .find(|r| r.id == c.analog_wire.raw())
        .unwrap();
    assert_eq!(
        (analog.class, analog.origin),
        (EmcClass::Control, Origin::Declared)
    );
}

#[test]
fn motor_and_analog_wires_in_one_duct_are_found_and_scored() {
    let c = cabinet();
    let report = analyse_project(&c.project);
    let f: Vec<_> = report.of_rule("EMC-01").collect();
    assert_eq!(f.len(), 1, "{:#?}", report.findings);
    assert!(f[0].subjects.contains(&Subject::Run(c.analog_wire.raw())));
    assert!(f[0].message.contains("same duct"), "{}", f[0].message);
    let score = report.score_of(Subject::Run(c.analog_wire.raw())).unwrap();
    assert!(score.points >= 50, "{score:#?}");
    // The drive has no filter and its motor wire is not a shielded cable.
    assert_eq!(report.of_rule("EMC-07").count(), 1);
    assert_eq!(report.of_rule("EMC-04").count(), 1);
    // The analog module sits 40 mm from the drive: too close.
    assert_eq!(
        report.of_rule("EMC-17").count(),
        1,
        "{:#?}",
        report.findings
    );
    assert!(report.nets.iter().any(|(_, s)| s.points == score.points));
}

#[test]
fn fixes_apply_as_commands_and_clear_their_findings() {
    let mut c = cabinet();
    // Put the motor wire in a cable first, then fix it by the suggestions.
    let (cable, _) = c
        .project
        .transact("cable", |tx| {
            let cable = tx.add_cable(tag("-W1"), vec![CableCore::new("BK")])?;
            tx.assign_core(cable, 0, Some(c.motor_wire))?;
            Ok(cable)
        })
        .unwrap();
    let before = analyse_project(&c.project);
    let fixes: Vec<Fix> = before
        .of_rule("EMC-04")
        .flat_map(|f| f.fixes.clone())
        .collect();
    assert_eq!(fixes, vec![Fix::AddShield { cable: cable.raw() }]);
    c.project
        .transact("shield", |tx| apply(tx, &fixes[0]).map(|_| ()))
        .unwrap();
    let mid = analyse_project(&c.project);
    // One complete fix: the shield and its ends in one step, nothing left to ask.
    assert_eq!(
        mid.of_rule("EMC-04").count(),
        0,
        "{:#?}",
        mid.of_rule("EMC-04").collect::<Vec<_>>()
    );
    let cable_after = c.project.cable(cable).unwrap();
    for key in ["emc.shield_a", "emc.shield_b"] {
        assert_eq!(
            cable_after.properties.get(key),
            Some(&Value::Text("360".into())),
            "{key}"
        );
    }

    // A filter for the drive: the device is created with its role and target.
    let add = Fix::AddFilter {
        drive: c.drive.raw(),
    };
    let before_filter = c.project.clone();
    c.project
        .transact("filter", |tx| apply(tx, &add).map(|_| ()))
        .unwrap();
    let filter = c
        .project
        .devices()
        .find(|d| d.tag.to_string().contains("Z1"))
        .expect("a filter device");
    match filter.properties.get("emc.filter_for") {
        Some(Value::Text(t)) => assert!(t.contains("T1"), "{t}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        filter.properties.get("emc.role"),
        Some(&Value::Text("filter".into()))
    );
    let filter_id = filter.id;

    // A filter that is only in the device list filters nothing: the finding
    // stays, says why, and offers no fix that would pretend otherwise.
    let listed = analyse_project(&c.project);
    let f = listed.of_rule("EMC-07").next().expect("finding stays");
    assert!(f.message.contains("not drawn and wired"), "{}", f.message);
    assert!(f.fixes.is_empty());
    // The preview of the same fix on the project before it: the finding stays.
    let pv = novo_emc::project::preview(&before_filter, &add).unwrap();
    assert!(pv.cleared.is_empty(), "{:?}", pv.cleared);
    assert!(pv.added.is_empty(), "{:?}", pv.added);
    assert!(
        listed
            .score_of(Subject::Device(c.drive.raw()))
            .unwrap()
            .points
            >= 30,
        "the risk stays"
    );

    // Drawn and wired in series (line side and load side): it counts.
    let page = c.project.pages().next().unwrap().id;
    let drive_sym = c
        .project
        .symbols()
        .find(|s| matches!(&s.role, SymbolRole::Device { device, .. } if *device == c.drive))
        .unwrap()
        .id;
    c.project
        .transact("draw filter", |tx| {
            let s = tx.place_symbol(
                page,
                "iec/transformers/emc_filter",
                Placement::at(Point::new(20.0, 10.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 8.0, 0.0)],
                SymbolRole::Device {
                    device: filter_id,
                    main: true,
                },
            )?;
            tx.connect(Endpoint::pin(s, 1), Endpoint::pin(drive_sym, 0))?;
            Ok(())
        })
        .unwrap();
    // One wired pin is a stub, not a filter in series.
    assert_eq!(analyse_project(&c.project).of_rule("EMC-07").count(), 1);
    let free_sym = c
        .project
        .symbols()
        .find(|s| matches!(&s.role, SymbolRole::Device { device, .. } if *device == filter_id))
        .unwrap()
        .id;
    let supply = c
        .project
        .symbols()
        .find(|s| matches!(&s.role, SymbolRole::Device { device, .. } if *device == c.plc))
        .unwrap()
        .id;
    c.project
        .transact("wire line side", |tx| {
            tx.connect(Endpoint::pin(free_sym, 0), Endpoint::pin(supply, 0))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(analyse_project(&c.project).of_rule("EMC-07").count(), 0);

    // Fixes done by hand are refused rather than faked.
    let hand = Fix::MoveDevice {
        device: c.drive.raw(),
        from: c.plc.raw(),
        to_mm: 100.0,
    };
    assert!(
        c.project
            .transact("hand", |tx| apply(tx, &hand).map(|_| ()))
            .is_err()
    );
    let _ = (c.duct, c.plc);
}

#[test]
fn each_fix_is_one_undo_step() {
    let c = cabinet();
    let mut doc = Document::new(c.project);
    let devices = doc.project().devices().count();
    let depth = doc.undo_depth();
    let add = Fix::AddFilter {
        drive: c.drive.raw(),
    };
    doc.transact("EMC fix", |tx| apply(tx, &add).map(|_| ()))
        .unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(doc.project().devices().count(), devices + 1);
    doc.undo().unwrap();
    assert_eq!(doc.project().devices().count(), devices);
    // A shield on a cable is one step as well.
    let wire = c.motor_wire;
    let (cable, _) = (
        doc.transact("cable", |tx| {
            let cable = tx.add_cable(tag("-W9"), vec![CableCore::new("BK")])?;
            tx.assign_core(cable, 0, Some(wire))?;
            Ok(cable)
        })
        .unwrap()
        .0,
        (),
    );
    let before = doc.undo_depth();
    doc.transact("EMC fix", |tx| {
        apply(tx, &Fix::AddShield { cable: cable.raw() }).map(|_| ())
    })
    .unwrap();
    assert_eq!(doc.undo_depth(), before + 1);
    assert!(
        doc.project()
            .cable(cable)
            .unwrap()
            .cores
            .iter()
            .any(|k| k.shield)
    );
    doc.undo().unwrap();
    assert!(
        !doc.project()
            .cable(cable)
            .unwrap()
            .cores
            .iter()
            .any(|k| k.shield)
    );
}

#[test]
fn currents_come_from_a_rating_or_the_user_and_phases_from_the_pin() {
    let mut c = cabinet();
    // No rating and no statement: no current, so the field rules say so.
    let none = novo_emc::project::currents_of(
        &c.project,
        &c.project.netlist(),
        &input_of(&c.project, &c.project.netlist()),
    );
    assert!(none.is_empty(), "{none:?}");
    let report = analyse_project(&c.project);
    let st = report.rules.iter().find(|r| r.rule == "EMC-19").unwrap();
    assert_eq!(st.status, novo_emc::Status::NotEvaluated);
    // A rated current on the drive: the motor wire carries it, phase from "U".
    c.project
        .transact("rating", |tx| {
            tx.set_property(c.drive, "rated_current_a", Some(Value::Float(16.0)))
        })
        .unwrap();
    let net = c.project.netlist();
    let input = input_of(&c.project, &net);
    let got = novo_emc::project::currents_of(&c.project, &net, &input);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].run, c.motor_wire.raw());
    assert_eq!(got[0].amps, 16.0);
    assert!(!got[0].declared && got[0].phase_known);
    assert!(got[0].source.contains("-T1"), "{}", got[0].source);
    // The user's number wins over the rating.
    let wire = c.motor_wire;
    c.project
        .transact("state", |tx| {
            tx.set_property(wire, "emc.current_a", Some(Value::Text("5,5".into())))?;
            tx.set_property(wire, "emc.phase_deg", Some(Value::Float(-120.0)))
        })
        .unwrap();
    let net = c.project.netlist();
    let input = input_of(&c.project, &net);
    let got = novo_emc::project::currents_of(&c.project, &net, &input);
    assert_eq!((got[0].amps, got[0].phase_deg), (5.5, -120.0));
    assert!(got[0].declared);
    // The report carries the table and the settings can be overridden.
    c.project
        .transact("hz", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert("emc.field_hz".into(), Value::Float(150.0));
            })
        })
        .unwrap();
    let p = novo_emc::project::field_params_of(&c.project);
    assert_eq!(p.hz, 150.0);
    assert!(p.user_set.contains(&"field_hz"));
    let report = analyse_project(&c.project);
    assert_eq!(report.field.as_ref().unwrap().currents.len(), 1);
}

fn set(c: &mut Cab, id: impl Into<AnyId> + Copy, key: &str, v: &str) {
    c.project
        .transact("set", |tx| {
            tx.set_property(id, key, Some(Value::Text(v.into())))
        })
        .unwrap();
}

#[test]
fn a_painted_plate_preview_clears_the_bonding_finding_without_touching_the_project() {
    let mut c = cabinet();
    let cab = c.cab;
    set(&mut c, cab, "emc.finish", "painted");
    let report = analyse_project(&c.project);
    let f = report.of_rule("EMC-11").next().expect("painted plate");
    let fix = f.fixes[0].clone();
    assert!(matches!(fix, Fix::BarePlate { .. }) && fix.applicable());
    let revision = c.project.revision();
    let p = novo_emc::project::preview(&c.project, &fix).unwrap();
    assert_eq!(c.project.revision(), revision, "a preview changes nothing");
    assert!(p.cleared.iter().any(|(r, _)| *r == "EMC-11"), "{p:#?}");
    assert!(p.added.is_empty(), "{p:#?}");
    assert!(p.findings_after < p.findings_before);
    assert!(
        p.scores
            .iter()
            .any(|(s, _, b, a)| matches!(s, Subject::Device(_)) && a < b),
        "{p:#?}"
    );
    c.project
        .transact("apply", |tx| apply(tx, &fix).map(|_| ()))
        .unwrap();
    assert_eq!(analyse_project(&c.project).of_rule("EMC-11").count(), 0);
}

#[test]
fn a_device_stated_as_not_bonded_gets_the_strap_fix_not_the_plate_fix() {
    let mut c = cabinet();
    c.project
        .transact("not bonded", |tx| {
            tx.set_property(c.drive, "emc.bonded", Some(Value::Bool(false)))
        })
        .unwrap();
    let f = analyse_project(&c.project);
    let f = f.of_rule("EMC-11").next().expect("not bonded");
    assert_eq!(
        f.fixes,
        vec![Fix::BondDevice {
            device: c.drive.raw()
        }]
    );
    let p = novo_emc::project::preview(&c.project, &f.fixes[0]).unwrap();
    assert!(p.cleared.iter().any(|(r, _)| *r == "EMC-11"), "{p:#?}");
    c.project
        .transact("apply", |tx| apply(tx, &f.fixes[0]).map(|_| ()))
        .unwrap();
    assert_eq!(analyse_project(&c.project).of_rule("EMC-11").count(), 0);
}

#[test]
fn a_long_pigtail_is_shortened_on_the_ends_that_are_too_long_only() {
    let mut c = cabinet();
    let (cable, _) = c
        .project
        .transact("cable", |tx| {
            let cable = tx.add_cable(tag("-W1"), vec![CableCore::new("BK")])?;
            tx.assign_core(cable, 0, Some(c.motor_wire))?;
            let mut core = CableCore::new("SH");
            core.shield = true;
            tx.update::<Cable>(cable, |k| k.cores.push(core))?;
            Ok(cable)
        })
        .unwrap();
    set(&mut c, cable, "emc.shield_a", "pigtail:200");
    set(&mut c, cable, "emc.shield_b", "pigtail:20");
    let report = analyse_project(&c.project);
    let f = report.of_rule("EMC-05").next().expect("a long pigtail");
    let fix = f
        .fixes
        .iter()
        .find(|x| matches!(x, Fix::ShortenPigtail { .. }))
        .unwrap()
        .clone();
    assert!(fix.applicable());
    let p = novo_emc::project::preview(&c.project, &fix).unwrap();
    assert!(p.said.contains("1 shield end"), "{}", p.said);
    assert!(p.cleared.iter().any(|(r, _)| *r == "EMC-05"), "{p:#?}");
    c.project
        .transact("apply", |tx| apply(tx, &fix).map(|_| ()))
        .unwrap();
    assert_eq!(analyse_project(&c.project).of_rule("EMC-05").count(), 0);
    // A second time there is nothing to shorten, and it says so.
    assert!(novo_emc::project::preview(&c.project, &fix).is_err());
}

#[test]
fn fixes_done_by_hand_cannot_be_previewed() {
    let c = cabinet();
    let hand = Fix::SeparateRuns {
        a: 1,
        b: 2,
        to_mm: 50.0,
    };
    assert!(novo_emc::project::preview(&c.project, &hand).is_err());
}

#[test]
fn a_victim_can_be_asked_to_leave_a_shared_duct_when_another_duct_reaches_both_ends() {
    let mut c = cabinet();
    // A second duct below the devices: both wires can reach it.
    c.project
        .transact("second duct", |tx| {
            let d2 = tx.add_rail(c.cab, 20.0, 100.0, 760.0, RailKind::Duct)?;
            tx.set_rail_size(d2, 760.0, 60.0, 60.0)
        })
        .unwrap();
    let report = analyse_project(&c.project);
    let finding = report.of_rule("EMC-01").next().expect("one shared duct");
    let fix = finding
        .fixes
        .iter()
        .find(|f| matches!(f, Fix::AvoidDuct { .. }))
        .expect("an avoid-duct fix on the victim")
        .clone();
    assert!(fix.applicable());
    let Fix::AvoidDuct { wire, duct } = fix else {
        unreachable!()
    };
    assert_eq!(
        wire,
        c.analog_wire.raw(),
        "the victim is the one asked to move"
    );
    assert_eq!(duct, c.duct.raw());
    let p = novo_emc::project::preview(&c.project, &fix).unwrap();
    assert!(p.cleared.iter().any(|(r, _)| *r == "EMC-01"), "{p:#?}");
    let (said, _) = c.project.transact("apply", |tx| apply(tx, &fix)).unwrap();
    assert!(said.contains("cut length can change"), "{said}");
    let input = input_of(&c.project, &c.project.netlist());
    let analog = input.runs.iter().find(|r| r.id == wire).unwrap();
    let motor = input
        .runs
        .iter()
        .find(|r| r.id == c.motor_wire.raw())
        .unwrap();
    assert!(
        analog.ducts.iter().all(|d| !motor.ducts.contains(d)),
        "{:?} {:?}",
        analog.ducts,
        motor.ducts
    );
}

#[test]
fn with_one_duct_only_the_avoid_fix_changes_nothing_and_says_so() {
    let c = cabinet();
    let fix = Fix::AvoidDuct {
        wire: c.analog_wire.raw(),
        duct: c.duct.raw(),
    };
    let p = novo_emc::project::preview(&c.project, &fix).unwrap();
    assert!(p.cleared.is_empty(), "{p:#?}");
    assert!(p.said.contains("only if one reaches both"), "{}", p.said);
}

fn with_second_duct(c: &mut Cab, y: f64) {
    c.project
        .transact("second duct", |tx| {
            let d2 = tx.add_rail(c.cab, 20.0, y, 760.0, RailKind::Duct)?;
            tx.set_rail_size(d2, 760.0, 60.0, 60.0)
        })
        .unwrap();
}

fn keep_clear_fix(c: &Cab) -> Fix {
    let report = analyse_project(&c.project);
    report
        .of_rule("EMC-01")
        .next()
        .expect("one shared duct")
        .fixes
        .iter()
        .find(|f| matches!(f, Fix::KeepClear { .. }))
        .expect("a keep-clear fix")
        .clone()
}

#[test]
fn two_wires_can_be_asked_to_run_in_ducts_a_hard_distance_apart() {
    let mut c = cabinet();
    // 140 mm of gap between the two ducts; ask for 100.
    with_second_duct(&mut c, 100.0);
    let (wire, other) = (c.analog_wire.raw(), c.motor_wire.raw());
    let fix = Fix::KeepClear {
        wire,
        other,
        to_mm: 100.0,
    };
    assert!(fix.applicable());
    let p = novo_emc::project::preview(&c.project, &fix).unwrap();
    assert!(p.cleared.iter().any(|(r, _)| *r == "EMC-01"), "{p:#?}");
    assert!(p.said.contains("edge to edge"), "{}", p.said);
    c.project
        .transact("apply", |tx| apply(tx, &fix).map(|_| ()))
        .unwrap();
    let routed = novo_routing::model::route_project(&c.project);
    assert!(
        routed
            .plans
            .iter()
            .flat_map(|(_, p)| &p.problems)
            .all(|p| !matches!(p, novo_routing::Problem::ClearanceUnmet { .. })),
        "{:?}",
        routed.plans
    );
    let a = &routed.routes[&wire];
    let m = &routed.routes[&other];
    assert!(a.ducts.iter().all(|d| !m.ducts.contains(d)), "{a:?} {m:?}");
}

#[test]
fn the_finding_offers_the_fix_with_the_planning_distance() {
    let mut c = cabinet();
    with_second_duct(&mut c, 100.0);
    let Fix::KeepClear { wire, other, to_mm } = keep_clear_fix(&c) else {
        unreachable!()
    };
    assert_eq!(wire, c.analog_wire.raw(), "the victim is asked");
    assert_eq!(other, c.motor_wire.raw());
    assert!(
        to_mm >= 100.0,
        "the class pair's planning distance, {to_mm}"
    );
}

#[test]
fn when_no_ducts_are_far_enough_apart_the_fix_is_refused_and_says_how_far_they_are() {
    let mut c = cabinet();
    // Only 140 mm of gap between the two ducts: less than the planning distance.
    with_second_duct(&mut c, 100.0);
    let fix = keep_clear_fix(&c);
    let err = novo_emc::project::preview(&c.project, &fix)
        .unwrap_err()
        .to_string();
    assert!(err.contains("No ducts keep the two wires"), "{err}");
    assert!(err.contains("at most 140 mm apart"), "{err}");
    assert!(err.contains("by hand"), "{err}");
    // Nothing was written to the project.
    let w = c.project.get::<novo_core::Wire>(c.analog_wire).unwrap();
    assert!(novo_routing::model::keep_clear(&w.properties).is_empty());
}

#[test]
fn a_device_moves_out_of_the_field_of_a_wire() {
    use novo_emc::project::preview;
    let mut c = cabinet();
    let wire = c.motor_wire;
    c.project
        .transact("state", |tx| {
            tx.set_property(wire, "emc.current_a", Some(Value::Text("3,3".into())))
        })
        .unwrap();
    let plc = c.plc;
    let warns = |p: &Project| {
        analyse_project(p).findings.iter().any(|f| {
            f.rule == "EMC-19"
                && f.severity == novo_emc::Severity::Warning
                && f.subjects.contains(&Subject::Device(plc.raw()))
        })
    };
    assert!(warns(&c.project), "the PLC is not over the planning value");
    let report = analyse_project(&c.project);
    let f = report
        .findings
        .iter()
        .find(|f| f.rule == "EMC-19" && f.subjects.contains(&Subject::Device(plc.raw())))
        .unwrap();
    let fix = f
        .fixes
        .iter()
        .find(|x| matches!(x, Fix::MoveOutOfField { .. }))
        .expect("a move-out-of-field fix")
        .clone();
    assert!(fix.applicable());
    let pv = preview(&c.project, &fix).unwrap();
    assert!(pv.said.contains("field"), "{}", pv.said);
    // The warning stays as a note: the preview says it is eased.
    assert!(pv.eased.iter().any(|e| e.rule == "EMC-19"), "{pv:?}");
    let before = c
        .project
        .all::<CabinetPlacement>()
        .find(|p| p.device == c.plc)
        .map(|p| (p.x, p.y))
        .unwrap();
    c.project
        .transact("fix", |tx| apply(tx, &fix).map(|_| ()))
        .unwrap();
    let after = c
        .project
        .all::<CabinetPlacement>()
        .find(|p| p.device == c.plc)
        .map(|p| (p.x, p.y))
        .unwrap();
    assert_ne!(before, after);
    assert!(!warns(&c.project));
}

#[test]
fn no_spot_under_the_planning_value_is_refused() {
    use novo_emc::project::preview;
    let mut c = cabinet();
    let wire = c.motor_wire;
    c.project
        .transact("state", |tx| {
            tx.set_property(wire, "emc.current_a", Some(Value::Text("400,400".into())))
        })
        .unwrap();
    let fix = Fix::MoveOutOfField {
        device: c.plc.raw(),
        below_ut: 12.6,
    };
    let err = preview(&c.project, &fix).unwrap_err().to_string();
    assert!(err.contains("modelled field"), "{err}");
}

#[test]
fn the_enclosure_record_on_the_structure_reaches_the_shell_rule() {
    use novo_layout::spec::{CatalogueRow, Field, Source};
    let mut c = cabinet();
    let run = |c: &Cab, w: f64, h: f64| -> Option<String> {
        let mut spec = CatalogueRow {
            article: "T-1".into(),
            series: "T".into(),
            width: w,
            height: h,
            depth: 300.0,
            wall: 2.0,
            plate_article: String::new(),
            source: "test".into(),
            terms: "test".into(),
        }
        .spec();
        spec.plate_setback = Some(Field::new(20.0, Source::Catalogue));
        let mut p = c.project.clone();
        let mut props = p.get::<Structure>(c.cab).unwrap().properties.clone();
        spec.write(&mut props);
        p.transact("spec", |tx| {
            for (k, v) in props {
                tx.set_property(c.cab, k, Some(v))?;
            }
            Ok(())
        })
        .unwrap();
        analyse_project(&p)
            .of_rule("EMC-22")
            .next()
            .map(|f| f.message.clone())
    };
    assert!(
        analyse_project(&c.project)
            .of_rule("EMC-22")
            .next()
            .is_none()
    );
    let big = run(&c, 1000.0, 800.0).expect("a big box is flagged");
    assert!(big.contains("MHz"), "{big}");
    assert!(big.ends_with(novo_layout::spec::ESTIMATE_NOTICE), "{big}");
    assert!(run(&c, 400.0, 300.0).is_none());
    let _ = &mut c;
}

#[test]
fn a_door_gets_its_first_loop_then_a_second_that_takes_its_wires_and_clears_the_warning() {
    let mut c = cabinet();
    let (motor, plc_side) = (c.motor_wire, c.analog_wire);
    let cab = c.cab;
    // The motor and the transmitter stand on the door.
    let door: Vec<u64> = c
        .project
        .all::<CabinetPlacement>()
        .filter(|p| p.x > 500.0)
        .map(|p| p.device.raw())
        .collect();
    assert_eq!(door.len(), 2);
    c.project
        .transact("to the door", |tx| {
            novo_layout::model::set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 850.0,
                    height: 450.0,
                    depth: 250.0,
                    plate_setback: 20.0,
                    door: Some(Door {
                        hinge: Hinge::Left,
                        ..Door::default()
                    }),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            for d in &door {
                novo_layout::model::set_surface(tx, cab, *d, "door")?;
            }
            Ok(())
        })
        .unwrap();
    let add = |project: &mut Project, class| {
        let fix = Fix::AddHingeLoop {
            plate: cab.raw(),
            class,
        };
        project.transact("loop", |tx| apply(tx, &fix)).unwrap().0
    };
    add(&mut c.project, EmcClass::Control);
    let clash = |p: &Project| -> Vec<Fix> {
        analyse_project(p)
            .of_rule("EMC-12")
            .filter(|f| f.message.contains("wires both cross the hinge"))
            .flat_map(|f| f.fixes.clone())
            .collect()
    };
    assert_eq!(
        clash(&c.project),
        vec![Fix::AddHingeLoop {
            plate: cab.raw(),
            class: EmcClass::Analog
        }]
    );
    let said = add(&mut c.project, EmcClass::Analog);
    assert!(said.contains("loop-analog"), "{said}");
    assert_eq!(clash(&c.project), Vec::new());
    let report = analyse_project(&c.project);
    assert!(
        !report
            .of_rule("EMC-12")
            .any(|f| f.message.contains("mm apart")),
        "the new loop keeps its distance"
    );
    let loops = input_of(&c.project, &c.project.netlist()).loops;
    let of = |w: WireId| {
        loops
            .iter()
            .find(|l| l.wires.contains(&w.raw()))
            .map(|l| l.name.clone())
    };
    assert_eq!(of(motor).as_deref(), Some("hinge"));
    assert_eq!(of(plc_side).as_deref(), Some("loop-analog"));
}
