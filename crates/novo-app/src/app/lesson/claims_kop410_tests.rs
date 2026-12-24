//! What the KOP-410 lessons, the Koper thesis and the Koper self-check quote or rely on, checked
//! against the engines: the score the junior review lesson names, and the gates the thesis and the
//! self-check are graded by.

use novo_examples::defects::{self, Findings};

const ALL: [&str; 5] = ["checks", "safety", "cabinet", "heat", "calcs"];

fn gates_of_example(id: &str) -> std::collections::BTreeMap<String, bool> {
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    let mut doc = novo_core::Document::default();
    (spec.build)(&mut doc).unwrap();
    // As a lesson opens it: without the planning values.
    novo_examples::calc_inputs::strip(&mut doc).unwrap();
    let wanted: Vec<String> = ALL.iter().map(|s| (*s).to_owned()).collect();
    crate::app::learn::gates::measure(doc.project(), &wanted)
}

#[test]
fn the_junior_findings_of_the_review_lesson_score_forty() {
    let list = defects::embedded("pump-station").unwrap();
    let findings = Findings::parse(
        r#"
[[finding]]
subject = "=PMP-W0"
kind = "calculation"
[[finding]]
subject = "=PMP+FLD-M1"
kind = "safety"
[[finding]]
subject = "=PMP+CAB-K7"
kind = "naming"
[[finding]]
subject = "=PMP+CAB-Q1"
kind = "calculation"
"#,
    )
    .unwrap();
    let g = defects::grade(&list, &findings);
    assert_eq!(
        (g.found.len(), g.missed.len(), g.false_findings.len()),
        (3, 3, 1)
    );
    assert_eq!(g.score(), 40);
    // The missed list names the kinds, not the devices, until the learner asks to see them.
    let mut kinds: Vec<&str> = g.missed.iter().map(|(_, k)| k.word()).collect();
    kinds.sort();
    assert_eq!(kinds, ["documentation", "emc", "layout"]);
}

#[test]
fn the_selfcheck_gates_hold_on_the_clean_motor_starter() {
    let gates = gates_of_example("motor-starter");
    assert_eq!(gates.get("safety"), Some(&true), "{gates:?}");
    assert_eq!(gates.get("heat"), Some(&true), "{gates:?}");
}

#[test]
fn a_blank_project_meets_none_of_the_thesis_gates_that_need_a_design() {
    let wanted: Vec<String> = ALL.iter().map(|s| (*s).to_owned()).collect();
    let doc = novo_core::Document::default();
    let gates = crate::app::learn::gates::measure(doc.project(), &wanted);
    for gate in ["calcs", "safety", "cabinet", "heat"] {
        assert_eq!(gates.get(gate), Some(&false), "{gate}: {gates:?}");
    }
}

#[test]
fn the_review_projects_do_not_start_with_their_gates_met() {
    // A reviewer opens a flawed project through the lesson, which takes the planning values
    // out: the calculations gate asks for inputs, so the thesis cannot be met by opening one.
    for id in defects::IDS {
        let gates = gates_of_example(id);
        assert_eq!(gates.get("calcs"), Some(&false), "{id}: {gates:?}");
    }
}
