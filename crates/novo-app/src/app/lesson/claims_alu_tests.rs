//! The Aluminium capstone and self-checks are graded by the engine gates. A graded lesson that
//! nobody can finish is worse than none, so these tests do what the lessons ask in code on the
//! example each one opens, and assert the gates: open before, all met after. They also pin the
//! one fact the lesson text leans on, that cabinet, heat and checks already hold at the start
//! (those steps wait for Next, `pause`, instead of ticking at once).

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
    // The lessons start from the example without its planning values (the capstone's gate).
    novo_examples::calc_inputs::strip(&mut doc).expect("the planning values come out");
    doc
}

/// What the learner does: the protective devices get a breaking capacity and a trip curve, the
/// wires a length, and the stop becomes a safety function bound by tag.
fn do_the_work(doc: &mut Document, stop: &str, contactors: &[&str]) {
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
    doc.transact("alu capstone work", |tx| {
        for d in &devices {
            tx.set_property(*d, "trip_curve", Some(Value::Text("C".into())))?;
            tx.set_property(*d, "breaking_capacity_ka", Some(Value::Float(10.0)))?;
        }
        for w in &wires {
            tx.set_property(*w, "length_m", Some(Value::Float(5.0)))?;
        }
        let part = |name: &str, device: &str, b10d: f64| PartRef {
            name: name.into(),
            device: Some(device.into()),
            basis: Basis::B10d,
            value: Some(b10d),
            response_ms: None,
        };
        let mut f = SafetyFunction::new("Emergency stop");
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
    .expect("the work applies");
}

fn assert_open_then_met(id: &str, stop: &str, contactors: &[&str]) {
    let mut doc = build(id);
    let before = gates(doc.project());
    assert_eq!(
        before,
        [
            ("safety", false),
            ("calcs", false),
            ("cabinet", true),
            ("heat", true),
            ("checks", true),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect(),
        "{id}: the safety and calculation gates start open, the other three held"
    );
    do_the_work(&mut doc, stop, contactors);
    let after = gates(doc.project());
    assert!(
        after.values().all(|met| *met),
        "{id}: every gate is met after the work: {after:?}"
    );
}

#[test]
fn the_alu_capstone_can_be_finished_on_the_conveyor_line() {
    assert_open_then_met(
        "conveyor-line",
        "=CNV+CAB-S0",
        &["=CNV+CAB-K1", "=CNV+CAB-K2", "=CNV+CAB-K3"],
    );
}

#[test]
fn the_alu_hoist_selfcheck_can_be_finished_on_the_hoist() {
    assert_open_then_met(
        "hoist-basic",
        "=HST+CAB-S0",
        &["=HST+CAB-K1", "=HST+CAB-K2"],
    );
}

#[test]
fn the_alu_lessons_grade_the_gates_the_tests_measure() {
    for (text, gates) in [
        (
            include_str!("../../../../../assets/lessons/alu-capstone/lesson.toml"),
            vec!["safety", "calcs", "cabinet", "heat", "checks"],
        ),
        (
            include_str!("../../../../../assets/lessons/alu-selfcheck-hoist/lesson.toml"),
            vec!["safety", "calcs", "cabinet", "heat", "checks"],
        ),
        (
            include_str!("../../../../../assets/lessons/alu-selfcheck-faults/lesson.toml"),
            vec!["checks"],
        ),
    ] {
        let lesson = novo_learn::Lesson::parse(text).unwrap();
        assert!(lesson.kind.is_graded(), "{}", lesson.id);
        assert_eq!(lesson.grade, gates, "{}", lesson.id);
    }
}

/// A function that lost its input or its output is not a safety function, however good the
/// rest rates: the safety and checks gates shut and the problem says which part is gone.
#[test]
fn a_graded_safety_function_without_its_input_or_output_does_not_pass() {
    for (id, stop, contactors) in [
        (
            "hoist-basic",
            "=HST+CAB-S0",
            &["=HST+CAB-K1", "=HST+CAB-K2"][..],
        ),
        (
            "conveyor-line",
            "=CNV+CAB-S0",
            &["=CNV+CAB-K1", "=CNV+CAB-K2", "=CNV+CAB-K3"][..],
        ),
    ] {
        for (gone, named) in [
            (Role::Sensor, "no input (sensor) block"),
            (Role::Actuator, "no output (actuator) block"),
        ] {
            let mut doc = build(id);
            do_the_work(&mut doc, stop, contactors);
            let mut f = novo_checks::safety::functions(doc.project()).remove(0);
            f.blocks.retain(|b| b.role != gone);
            doc.transact("remove a part", |tx| {
                novo_checks::standards::set_info_property(
                    tx,
                    novo_checks::safety::FUNCTIONS_KEY,
                    encode(&[f]),
                )
            })
            .expect("the block comes out");
            let after = gates(doc.project());
            assert!(!after["safety"], "{id} without {gone:?}: safety stays open");
            assert!(!after["checks"], "{id} without {gone:?}: checks report it");
            let told = novo_checks::check(doc.project())
                .iter()
                .any(|p| p.message.contains(named));
            assert!(told, "{id} without {gone:?}: a problem names the part");
        }
    }
}
