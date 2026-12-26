//! What "What a terminal accepts" says about its sample.

use crate::app::gate1_tests::Drive;

fn replayed(id: &str) -> Drive {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    let outcomes = d.replay_lesson(id);
    assert!(!outcomes.is_empty(), "{id}: the lesson did not start");
    for (step, outcome) in &outcomes {
        let seen = format!("{outcome:?}");
        assert!(seen == "Ticked" || seen == "Reading", "{id}/{step}: {seen}");
    }
    // Keep the temporary folder alive until the app is dropped.
    std::mem::forget(dir);
    d
}

#[test]
fn the_terminal_lesson_shows_a_range_a_torque_and_one_wire_that_does_not_fit() {
    let d = replayed("alu-320-terminals");
    let project = d.doc().project();
    let found: Vec<String> = novo_checks::check(project)
        .into_iter()
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .map(|p| format!("{:?} {}", p.severity, p.message))
        .collect();
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].contains("6 mm"), "{found:?}");
}
