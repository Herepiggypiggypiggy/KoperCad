//! Project fields in lessons: the `set_project_field` solve op writes what the Electrical inputs
//! drop-down writes, the `project_field` check reads it, and the window registers its
//! drop-downs as anchors a step can point at.

use novo_learn::lesson::SolveOp;

use crate::app::gate1_tests::Drive;

fn op(text: &str) -> SolveOp {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// A drive with a project open: the lesson that teaches the earthing drop-down starts one.
fn open_lesson(dir: &std::path::Path) -> Drive {
    let mut d = Drive::new(&dir.join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.join("learn.json"));
    d.app.start_lesson("alu-308-earthing-systems");
    d.frame();
    d.frame();
    d
}

fn earthing(d: &Drive) -> Option<String> {
    match d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .info()
        .properties
        .get(novo_checks::plant::EARTHING)
    {
        Some(novo_core::Value::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

#[test]
fn set_project_field_writes_the_plant_drop_down_value_and_refuses_a_value_it_does_not_offer() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = open_lesson(dir.path());
    assert_eq!(earthing(&d), None);
    d.replay_op(&op(
        r#"{"set_project_field": {"name": "plant.earthing", "value": "TN-S"}}"#,
    ))
    .unwrap();
    assert_eq!(earthing(&d).as_deref(), Some("TN-S"));
    let err = d
        .replay_op(&op(
            r#"{"set_project_field": {"name": "plant.earthing", "value": "TN-X"}}"#,
        ))
        .unwrap_err();
    assert!(err.contains("TN-X") && err.contains("TT"), "{err}");
    assert_eq!(
        earthing(&d).as_deref(),
        Some("TN-S"),
        "a refused value changes nothing"
    );
    d.replay_op(&op(
        r#"{"set_project_field": {"name": "plant.earthing", "value": ""}}"#,
    ))
    .unwrap();
    assert_eq!(earthing(&d), None, "an empty value is `not stated` again");
}

#[test]
fn the_electrical_inputs_window_anchors_its_plant_drop_downs() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = open_lesson(dir.path());
    d.app.toggle_electrical();
    d.frame();
    d.frame();
    for id in ["electrical.earthing", "electrical.zone"] {
        assert!(d.app.learn.seen.contains_key(id), "no anchor `{id}`");
    }
}

#[test]
fn the_phase_risk_statement_is_set_as_the_window_stores_it_and_read_as_yes() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = open_lesson(dir.path());
    d.replay_op(&op(
        r#"{"set_project_field": {"name": "machine.phase_sequence_risk", "value": "yes"}}"#,
    ))
    .unwrap();
    let project = d.app.backend.document().unwrap().project().clone();
    assert_eq!(
        project.info().properties.get("machine.phase_sequence_risk"),
        Some(&novo_core::Value::Bool(true))
    );
    assert!(
        d.replay_op(&op(
            r#"{"set_project_field": {"name": "machine.phase_sequence_risk", "value": "maybe"}}"#,
        ))
        .is_err(),
        "only yes or no are offered"
    );
}

#[test]
fn the_earth_fault_lesson_opens_the_electrical_inputs_at_the_method_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("alu-323-earth-fault");
    d.frame();
    for _ in 0..20 {
        if d.app.learn_step_is("alu-323-earth-fault", "method") {
            break;
        }
        d.app.learn_move(super::Move::Skip);
    }
    assert!(d.app.learn_step_is("alu-323-earth-fault", "method"));
    d.app.toggle_electrical();
    assert_eq!(
        d.app
            .wb
            .engineering
            .electrical
            .as_ref()
            .and_then(|w| w.reveal),
        Some("electrical.control_method")
    );
}
