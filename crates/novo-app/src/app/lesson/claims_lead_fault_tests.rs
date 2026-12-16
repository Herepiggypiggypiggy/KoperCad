//! What the Lead 108 fault lessons (first-wont-hold, first-wont-stop, first-welded,
//! first-lost-phase) say about the starter, checked against the engines. Each lesson is
//! replayed from its own solve on a fresh app and every step must tick (so each planted fault
//! really shows and each repair really clears it), then the devices the text names are read
//! off the example.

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

fn names(d: &Drive, wanted: &[&str]) {
    let t: Vec<String> = d
        .doc()
        .project()
        .devices()
        .map(|x| x.tag.to_string())
        .collect();
    for want in wanted {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}

#[test]
fn first_wont_hold_names_the_start_button_and_the_contactor_the_example_has() {
    names(&replayed("first-wont-hold"), &["-K1", "-S1"]);
}

#[test]
fn first_wont_stop_names_the_stop_button_the_example_has() {
    names(&replayed("first-wont-stop"), &["-K1", "-S0", "-S1"]);
}

#[test]
fn first_welded_names_the_contactor_and_the_motor_the_example_has() {
    names(&replayed("first-welded"), &["-K1", "-M1", "-S0", "-S1"]);
}

#[test]
fn first_lost_phase_names_the_fuses_and_the_motor_the_example_has() {
    names(&replayed("first-lost-phase"), &["-F1", "-K1", "-M1", "-S0"]);
}
