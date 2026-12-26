//! What the ALU-323 fault lessons say about the plant and the calculations, checked against the
//! engines: which defect leaves the coil dead, what the welded power poles do to the reversing
//! starter, which way the door motor turns on up and down, and the figures of the Starting table
//! with the load stated. The lesson text is the claim; these tests read it against the code.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_core::{Document, Value};
use novo_examples::build::build_spec;
use novo_examples::gallery::build_example;
use novo_examples::spec::Spec;
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Check, MotorIs, Walkthrough, run};

fn press(device: &str, operated: bool) -> Action {
    Action::Operate {
        device: device.into(),
        pin: None,
        operated,
    }
}

fn coil(device: &str, on: bool) -> Action {
    Action::Expect {
        check: Check::Coil {
            device: device.into(),
            on,
        },
    }
}

fn motor(is: MotorIs) -> Action {
    Action::Expect {
        check: Check::Motor {
            device: "-M1".into(),
            is,
        },
    }
}

fn starter() -> Document {
    let mut doc = Document::default();
    build_example(&mut doc).unwrap();
    doc
}

fn door() -> Document {
    let mut doc = Document::default();
    let spec = Spec::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/roller-door"
    )))
    .unwrap();
    build_spec(&mut doc, &spec).unwrap();
    doc
}

fn passes(doc: &Document, walk: &Walkthrough) {
    let report = run(doc.project(), walk);
    assert!(report.ok(), "{}", report.to_markdown());
    assert!(report.passed > 0, "nothing was checked");
}

fn weld(pin: &str) -> Defect {
    Defect::ContactWelded {
        device: "-K1".into(),
        pin: Some(pin.into()),
        mirror: false,
    }
}

#[test]
fn two_faults_the_tripped_overload_hides_the_open_holding_contact() {
    let tripped = Defect::Tripped {
        device: "-F2".into(),
    };
    let walk = Walkthrough::new("two faults")
        .at(
            0.1,
            Action::Inject {
                with: tripped.clone(),
            },
        )
        .at(
            0.1,
            Action::Inject {
                with: Defect::ContactStuckOpen {
                    device: "-K1".into(),
                    pin: Some("13".into()),
                },
            },
        )
        .at(1.0, press("-S1", true))
        .at(1.5, coil("-K1", false))
        .at(1.6, press("-S1", false))
        .at(2.0, Action::Repair { with: tripped })
        .at(2.5, press("-S1", true))
        .at(3.0, coil("-K1", true))
        .at(3.1, press("-S1", false))
        .at(3.6, coil("-K1", false));
    passes(&starter(), &walk);
}

#[test]
fn earth_fault_on_the_start_button_leaves_the_start_dead() {
    let walk = Walkthrough::new("earth fault")
        .at(
            0.1,
            Action::Inject {
                with: Defect::EarthFault {
                    at: "-S1:13".into(),
                },
            },
        )
        .at(1.0, press("-S1", true))
        .at(1.5, coil("-K1", false))
        .at(1.6, press("-S1", false));
    passes(&starter(), &walk);
}

#[test]
fn welded_up_poles_pass_the_interlock_and_the_down_start_shorts_two_phases() {
    let walk = Walkthrough::new("welded interlock")
        .at(1.0, press("-S1", true))
        .at(1.2, press("-S1", false))
        .at(1.5, coil("-K1", true))
        .at(1.5, motor(MotorIs::Forward))
        .at(2.0, Action::Inject { with: weld("1") })
        .at(2.0, Action::Inject { with: weld("3") })
        .at(2.0, Action::Inject { with: weld("5") })
        .at(2.5, press("-S3", true))
        .at(2.7, press("-S3", false))
        .at(3.0, coil("-K1", false))
        .at(3.0, motor(MotorIs::Forward))
        .at(3.5, press("-S2", true))
        .at(3.7, press("-S2", false))
        .at(4.0, coil("-K2", true))
        .at(4.0, motor(MotorIs::Fault));
    passes(&door(), &walk);
}

#[test]
fn the_door_motor_turns_forward_on_up_and_reverse_on_down() {
    let walk = Walkthrough::new("directions")
        .at(1.0, press("-S1", true))
        .at(1.2, press("-S1", false))
        .at(1.5, motor(MotorIs::Forward))
        .at(2.0, press("-S3", true))
        .at(2.2, press("-S3", false))
        .at(2.5, motor(MotorIs::Stopped))
        .at(3.0, press("-S2", true))
        .at(3.2, press("-S2", false))
        .at(3.5, motor(MotorIs::Reverse));
    passes(&door(), &walk);
}

#[test]
fn nuisance_trip_the_starting_table_changes_once_the_load_is_stated() {
    let mut doc = starter();
    let m1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-M1"))
        .unwrap()
        .id;
    let direct = |doc: &Document| {
        let p = doc.project();
        let sheet = calc_sheet(
            p,
            &p.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        let starting = sheet.starters[0]
            .starting
            .clone()
            .expect("a starting table");
        let row = starting.compared[0].clone();
        (row, starting.notes)
    };
    let (row, notes) = direct(&doc);
    // "Every row passes, and the start of the direct row takes about 0.1 s", with a note that
    // asks for the load inertia.
    assert!(row.ok());
    let t = row.run.as_ref().unwrap().time_s;
    assert!((0.05..0.2).contains(&t), "{t}");
    assert!(
        notes.iter().any(|n| n.contains("load_inertia_kgm2")),
        "{notes:?}"
    );
    doc.transact("state the load", |tx| {
        tx.set_property(m1, "load_inertia_kgm2", Some(Value::Float(0.4)))?;
        tx.set_property(m1, "starts_per_hour", Some(Value::Float(60.0)))?;
        Ok(())
    })
    .unwrap();
    let (row, _) = direct(&doc);
    // "takes about two seconds ... allows 35 starts an hour against the 60 the process asks for".
    let t = row.run.as_ref().unwrap().time_s;
    assert!((1.8..2.2).contains(&t), "{t}");
    assert!(!row.ok());
    assert_eq!(
        row.heating.as_ref().unwrap().permissible.unwrap().round() as i64,
        35
    );
    let h = row.heating.as_ref().unwrap();
    assert!(h.peak_c > h.limit_c, "{} vs {}", h.peak_c, h.limit_c);
}

#[test]
fn nuisance_trip_the_right_answer_is_the_inertia_the_table_assumes() {
    let lesson = novo_learn::Lesson::parse(include_str!(
        "../../../../../assets/lessons/alu-323-nuisance-trip/lesson.toml"
    ))
    .unwrap();
    let quiz = lesson
        .steps
        .iter()
        .find(|s| s.id == "assumption")
        .and_then(|s| s.predict.as_ref())
        .unwrap();
    assert!(
        quiz.options[quiz.answer].contains("as much inertia as the motor"),
        "{}",
        quiz.options[quiz.answer]
    );
    assert!(quiz.options.iter().any(|o| o.contains("no inertia")));

    let mut doc = starter();
    let m1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-M1"))
        .unwrap()
        .id;
    let time = |doc: &Document| {
        let p = doc.project();
        let sheet = calc_sheet(
            p,
            &p.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        let starting = sheet.starters[0].starting.clone().unwrap();
        starting.compared[0].run.as_ref().unwrap().time_s
    };
    let assumed = time(&doc);
    // A load with no inertia would start in about half the time, so "none" is the wrong answer.
    doc.transact("a load without inertia", |tx| {
        tx.set_property(m1, "load_inertia_kgm2", Some(Value::Float(1e-6)))
    })
    .unwrap();
    let none = time(&doc);
    assert!(
        (0.4..0.6).contains(&(none / assumed)),
        "{none} vs {assumed}"
    );
}

#[test]
fn zz_probe() {
    let walk = Walkthrough::new("probe")
        .at(1.0, press("-S1", true))
        .at(1.2, press("-S1", false))
        .at(2.0, Action::Inject { with: weld("1") })
        .at(2.0, Action::Inject { with: weld("3") })
        .at(2.0, Action::Inject { with: weld("5") })
        .at(2.5, press("-S3", true))
        .at(2.7, press("-S3", false))
        .at(3.5, press("-S2", true))
        .at(3.7, press("-S2", false))
        .at(4.0, Action::RepairAll)
        .at(4.5, coil("-K2", true))
        .at(4.6, press("-S3", true))
        .at(5.0, coil("-K2", false))
        .at(5.0, coil("-K1", false))
        .at(5.0, motor(MotorIs::Stopped));
    let report = run(door().project(), &walk);
    println!("{}", report.to_markdown());
}

#[test]
fn after_the_control_breaker_trips_on_an_earth_fault_the_coil_stays_dead() {
    // RW-28: the Live card said "-F3 tripped" while -K1 was pulled in and the motor ran.
    let tripped = Defect::Tripped {
        device: "-F3".into(),
    };
    let walk = Walkthrough::new("earth fault then trip")
        .at(
            0.1,
            Action::Inject {
                with: Defect::EarthFault {
                    at: "-S1:13".into(),
                },
            },
        )
        .at(0.2, Action::Inject { with: tripped })
        .at(1.0, press("-S1", true))
        .at(1.5, coil("-K1", false))
        .at(1.5, motor(MotorIs::Stopped))
        .at(1.6, press("-S1", false));
    passes(&starter(), &walk);
}

#[test]
fn a_breaker_that_trips_after_the_press_drops_the_coil_out_again() {
    // RW-28: start pressed under the earth fault, the control breaker trips 130 ms later.
    let walk = Walkthrough::new("press then trip")
        .at(
            0.1,
            Action::Inject {
                with: Defect::EarthFault {
                    at: "-S1:13".into(),
                },
            },
        )
        .at(1.0, press("-S1", true))
        .at(
            1.13,
            Action::Inject {
                with: Defect::Tripped {
                    device: "-F3".into(),
                },
            },
        )
        .at(1.5, coil("-K1", false))
        .at(1.6, press("-S1", false))
        .at(2.0, coil("-K1", false))
        .at(2.0, motor(MotorIs::Stopped));
    passes(&starter(), &walk);
}
