//! The Tin capstone, the Tin self-check on protection and the Koper thesis are graded by the engine
//! gates. A graded lesson that nobody can finish is worse than none, so these tests do what the
//! lessons ask in code on the example each one opens and assert the gates: open before, met after.
//! They also pin the facts the lesson text leans on (cabinet, heat and checks already hold at the
//! start, so those steps wait for Next with `pause`).

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::safety::{Basis, Block, PartRef, Role, SafetyFunction, encode};
use novo_core::{Document, Project, Value};

use crate::app::learn::gates::measure;

fn gates(project: &Project) -> std::collections::BTreeMap<String, bool> {
    let all: Vec<String> = novo_learn::grade::GATES
        .iter()
        .map(|g| g.to_string())
        .collect();
    measure(project, &all)
}

fn build(id: &str) -> Document {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == id)
        .expect("the example is registered");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    // As a lesson opens it: without the planning values.
    novo_examples::calc_inputs::strip(&mut doc).unwrap();
    doc
}

/// What the learner does for the calculations: the protective devices get a breaking capacity and
/// a trip curve, the wires a length.
fn enter_calculation_inputs(doc: &mut Document) {
    let devices: Vec<_> = {
        let p = doc.project();
        calc_sheet(
            p,
            &p.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        )
        .circuits
        .iter()
        .map(|c| c.device)
        .collect()
    };
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("calculation inputs", |tx| {
        for d in &devices {
            tx.set_property(*d, "trip_curve", Some(Value::Text("C".into())))?;
            tx.set_property(*d, "breaking_capacity_ka", Some(Value::Float(10.0)))?;
        }
        for w in &wires {
            tx.set_property(*w, "length_m", Some(Value::Float(5.0)))?;
        }
        Ok(())
    })
    .expect("the inputs apply");
}

/// What the motor control centre still lacks after the common inputs: the rating of three motor
/// protectors and a cable for the compressor that is thinner than its current allows.
fn finish_the_motor_control_centre(doc: &mut Document) {
    let protectors: Vec<(novo_core::DeviceId, f64)> = doc
        .project()
        .devices()
        .filter_map(|d| {
            let tag = d.tag.to_string();
            ["-Q1", "-Q2", "-Q3"]
                .iter()
                .position(|t| tag.ends_with(t))
                .map(|i| (d.id, [10.0, 6.0, 10.0][i]))
        })
        .collect();
    let thin: Vec<_> = doc
        .project()
        .wires()
        .filter(|w| w.cross_section_mm2.is_some_and(|s| s < 1.0))
        .map(|w| w.id)
        .collect();
    doc.transact("motor control centre inputs", |tx| {
        for (d, amps) in &protectors {
            tx.set_property(*d, "rated_current_a", Some(Value::Float(*amps)))?;
        }
        for w in &thin {
            tx.update::<novo_core::Wire>(*w, |w| w.cross_section_mm2 = Some(4.0))?;
        }
        Ok(())
    })
    .expect("the inputs apply");
}

/// The stop as a safety function bound by tag, category 1, one channel.
fn add_stop_function(doc: &mut Document, stop: &str, contactors: &[&str]) {
    doc.transact("stop function", |tx| {
        let part = |name: &str, device: &str, b10d: f64| PartRef {
            name: name.into(),
            device: Some(device.into()),
            basis: Basis::B10d,
            value: Some(b10d),
            response_ms: None,
        };
        let mut f = SafetyFunction::new("Stop");
        f.kind = "other".into();
        f.blocks = vec![
            Block {
                category: "1".into(),
                dc_percent: 0.0,
                ccf: 0,
                channel1: vec![part("Stop button", stop, 150_000.0)],
                ..Block::new(Role::Sensor, "Stop")
            },
            Block {
                category: "1".into(),
                dc_percent: 0.0,
                ccf: 0,
                channel1: contactors
                    .iter()
                    .map(|c| part("Contactor", c, 1_300_000.0))
                    .collect(),
                ..Block::new(Role::Actuator, "Contactors")
            },
        ];
        novo_checks::standards::set_info_property(
            tx,
            novo_checks::safety::FUNCTIONS_KEY,
            encode(&[f]),
        )
    })
    .expect("the function applies");
}

fn map(list: &[(&str, bool)]) -> std::collections::BTreeMap<String, bool> {
    list.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

#[test]
fn the_tin_capstone_can_be_finished_on_the_roller_door() {
    let mut doc = build("roller-door");
    assert_eq!(
        gates(doc.project()),
        map(&[
            ("safety", false),
            ("calcs", false),
            ("cabinet", true),
            ("heat", true),
            ("checks", true),
        ]),
        "the safety and calculation gates start open, the other three held"
    );
    enter_calculation_inputs(&mut doc);
    add_stop_function(&mut doc, "=DOR+CAB-S3", &["=DOR+CAB-K1", "=DOR+CAB-K2"]);
    let after = gates(doc.project());
    assert!(after.values().all(|met| *met), "{after:?}");
}

#[test]
fn the_tin_protection_self_check_can_be_finished_on_the_motor_control_centre() {
    let mut doc = build("motor-control-centre");
    let before = gates(doc.project());
    assert!(!before["calcs"], "the calculations start open: {before:?}");
    assert!(before["checks"], "the checks hold at the start: {before:?}");
    enter_calculation_inputs(&mut doc);
    finish_the_motor_control_centre(&mut doc);
    let after = gates(doc.project());
    assert!(after["calcs"] && after["checks"], "{after:?}");
}

#[test]
fn the_koper_thesis_can_be_finished_on_the_motor_control_centre() {
    let mut doc = build("motor-control-centre");
    assert_eq!(
        gates(doc.project()),
        map(&[
            ("safety", false),
            ("calcs", false),
            ("cabinet", true),
            ("heat", true),
            ("checks", true),
        ]),
        "the safety and calculation gates start open, the other three held"
    );
    enter_calculation_inputs(&mut doc);
    finish_the_motor_control_centre(&mut doc);
    add_stop_function(
        &mut doc,
        "=MCC+CAB-S0",
        &["=MCC+CAB-K1", "=MCC+CAB-K2", "=MCC+CAB-K3", "=MCC+CAB-K4"],
    );
    let after = gates(doc.project());
    assert!(after.values().all(|met| *met), "{after:?}");
}

#[test]
fn the_graded_tin_and_koper_lessons_grade_the_gates_the_tests_measure() {
    for (text, gates) in [
        (
            include_str!("../../../../../assets/lessons/tin-capstone/lesson.toml"),
            vec!["safety", "calcs", "cabinet", "heat", "checks"],
        ),
        (
            include_str!("../../../../../assets/lessons/tin-selfcheck-protection/lesson.toml"),
            vec!["calcs", "checks"],
        ),
        (
            include_str!("../../../../../assets/lessons/tin-selfcheck-faults/lesson.toml"),
            vec!["checks"],
        ),
        (
            include_str!("../../../../../assets/lessons/koper-thesis/lesson.toml"),
            vec!["safety", "calcs", "cabinet", "heat", "checks"],
        ),
        (
            include_str!("../../../../../assets/lessons/koper-selfcheck/lesson.toml"),
            vec!["checks"],
        ),
    ] {
        let lesson = novo_learn::Lesson::parse(text).unwrap();
        assert!(lesson.kind.is_graded(), "{}", lesson.id);
        assert_eq!(lesson.grade, gates, "{}", lesson.id);
    }
}
