//! What the Aluminium safety device lessons (ALU-302) say, checked against the
//! engines and the shipped example. The drawn lessons are replayed from their own solve on a fresh
//! app and every step must tick; the others read the engine or the example's program text the
//! lesson quotes. `WRITE_FINISHED=1 cargo test -p novo-app --lib claims_alu_302` rewrites the
//! `finished.json` of the blank-page lessons from the replayed drawing.

use novo_core::Project;
use novo_safety::interlock::{Coding, InterlockFacts, Lock, Severity, check_interlock};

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

fn keep_finished(id: &str, p: &Project) {
    if std::env::var_os("WRITE_FINISHED").is_some() {
        let path = format!(
            "{}/../../assets/lessons/{id}/finished.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(path, p.to_json()).unwrap();
    }
}

fn tags(p: &Project) -> Vec<String> {
    let mut v: Vec<String> = p.devices().map(|d| d.tag.to_string()).collect();
    v.sort();
    v
}

#[test]
fn guard_door_leaves_a_relay_a_door_switch_and_four_channel_wires() {
    let d = replayed("alu-302-guard-door");
    let p = d.doc().project();
    keep_finished("alu-302-guard-door", p);
    assert_eq!(tags(p), ["-K1", "-S1"], "the tags the text names");
    assert_eq!(p.wires().count(), 4, "out and back on two channels");
}

#[test]
fn light_curtain_leaves_a_transmitter_and_a_receiver() {
    let d = replayed("alu-302-light-curtain");
    let p = d.doc().project();
    keep_finished("alu-302-light-curtain", p);
    assert_eq!(
        tags(p),
        ["-B1", "-B2"],
        "the receiver is -B2, as the note says"
    );
}

#[test]
fn the_decision_lesson_replays() {
    replayed("alu-302-relay-or-plc");
}

#[test]
fn guard_locking_says_what_the_interlock_engine_says() {
    // A saw that stops slower than a person arrives, with no lock: an error.
    let slow = InterlockFacts {
        lock: Lock::None,
        stop_time_s: 3.0,
        hazard_distance_mm: 1000.0,
        ..InterlockFacts::default()
    };
    assert!(
        check_interlock(&slow)
            .iter()
            .any(|f| f.severity == Severity::Error)
    );
    // A low coded device that is easy to defeat: a finding.
    let low = InterlockFacts {
        coding: Coding::Low,
        defeat_easy: true,
        ..InterlockFacts::default()
    };
    assert!(!check_interlock(&low).is_empty());
    // A person can stay inside and closing restarts the machine: an error.
    let trapped = InterlockFacts {
        person_can_stay_inside: true,
        restart_on_close: true,
        ..InterlockFacts::default()
    };
    assert!(
        check_interlock(&trapped)
            .iter()
            .any(|f| f.severity == Severity::Error)
    );
    // A power lock opens when its power fails while the machine runs down: a warning.
    let power = InterlockFacts {
        lock: Lock::PowerLocked,
        stop_time_s: 2.0,
        unlock_delay_s: 3.0,
        ..InterlockFacts::default()
    };
    assert!(
        check_interlock(&power)
            .iter()
            .any(|f| f.severity == Severity::Warning)
    );
    // The window offers the three lock choices and the checkboxes the lesson names.
    let window = include_str!("../safety/stopping.rs");
    for label in [
        "No lock",
        "Spring lock",
        "Power lock",
        "Easy to defeat",
        "Person can stay inside",
        "Close restarts",
        "Detection mm",
        "Wear %",
    ] {
        assert!(window.contains(label), "the window has no `{label}`");
    }
}

#[test]
fn the_safety_window_has_the_tab_and_fields_the_light_curtain_lesson_names() {
    let tabs = include_str!("../safety/mod.rs");
    assert!(tabs.contains("\"Safe distance and stop\""));
    let fields = include_str!("../safety/stopping.rs");
    for label in ["Sensor ms", "Logic ms", "Output ms", "Wear %"] {
        assert!(fields.contains(label), "the tab has no `{label}`");
    }
}
