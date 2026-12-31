//! The motor starter's buttons are on the door and its wires go there through an opening, so
//! Autopilot asks for the door gap and does not claim that no opening joins the door to the plate.

use novo_core::Document;

#[test]
fn autopilot_does_not_call_the_starters_door_unjoined() {
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "motor-starter")
        .unwrap();
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap();
    let tables = novo_checks::calc::tables::TableSet::builtin();
    let lines = novo_reports::autopilot::plan_for(doc.project(), &tables).left_to_you;
    assert!(
        lines.iter().any(|l| l.contains("wire lengths to the door")),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.contains("no wiring opening joins")),
        "{lines:?}"
    );
}
