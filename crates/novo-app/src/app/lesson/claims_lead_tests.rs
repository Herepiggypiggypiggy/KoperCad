//! What the Lead 101 lessons (first-parts, first-wires, first-supply, first-reading) say about
//! the drawing, checked against the engines. Each lesson is replayed from its own solve on a
//! fresh app, every step must tick, and then the text's claims are read off the project: the
//! tags the parts get, the wires that appear, the potentials the feeds carry, and the pages and
//! devices of the example that the reading lesson names. A lesson that quotes a tag, a count or a
//! name adds its claim here (`assets/lessons/claims.toml` maps lesson to test once P2 lands).

use novo_core::Project;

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

/// `WRITE_FINISHED=1 cargo test -p novo-app --lib claims_lead` rewrites the `finished.json` of the
/// blank-page lessons from the replayed drawing ("Open finished version" on the lesson card).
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
fn first_parts_gives_f1_s1_k1_and_two_wires() {
    let d = replayed("first-parts");
    let p = d.doc().project();
    keep_finished("first-parts", p);
    assert_eq!(tags(p), ["-F1", "-K1", "-S1"], "the tags the text names");
    assert_eq!(p.wires().count(), 2, "two wires the learner did not draw");
}

#[test]
fn first_wires_leaves_four_parts_and_three_wires() {
    let d = replayed("first-wires");
    let p = d.doc().project();
    keep_finished("first-wires", p);
    assert_eq!(tags(p), ["-F1", "-K1", "-S1", "-S2"]);
    assert_eq!(
        p.wires().count(),
        3,
        "drag, corners and lines: one wire each"
    );
}

#[test]
fn first_supply_names_l1_l2_l3_and_pe() {
    let d = replayed("first-supply");
    let p = d.doc().project();
    keep_finished("first-supply", p);
    assert_eq!(
        tags(p),
        ["-F1", "-K1", "-M1"],
        "breaker, contactor and motor tags"
    );
    let names: Vec<String> = p.potentials().map(|x| x.name.clone()).collect();
    for want in ["L1", "L2", "L3", "PE"] {
        assert!(
            names.iter().any(|n| n == want),
            "no potential {want}: {names:?}"
        );
    }
}

#[test]
fn first_reading_names_pages_and_devices_the_example_has() {
    let d = replayed("first-reading");
    let p = d.doc().project();
    let titles: Vec<String> = p.pages_in_order().iter().map(|g| g.title.clone()).collect();
    for want in ["Main circuit", "Control circuit"] {
        assert!(
            titles.iter().any(|t| t == want),
            "no page {want}: {titles:?}"
        );
    }
    let t = tags(p);
    for want in ["-F1", "-F2", "-K1", "-M1"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}

#[test]
fn first_live_names_the_buttons_and_the_coil_the_example_has() {
    let d = replayed("first-live");
    let t = tags(d.doc().project());
    for want in ["-K1", "-S0", "-S1"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
    let titles: Vec<String> = d
        .doc()
        .project()
        .pages_in_order()
        .iter()
        .map(|g| g.title.clone())
        .collect();
    for want in ["Main circuit", "Control circuit"] {
        assert!(titles.iter().any(|t| t == want), "no page {want}");
    }
}

#[test]
fn first_predict_names_the_breaker_button_and_coil_the_example_has() {
    let d = replayed("first-predict");
    let t = tags(d.doc().project());
    for want in ["-F3", "-S1", "-K1"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}

#[test]
fn first_fault_names_the_pin_the_planted_defect_opens() {
    let d = replayed("first-fault");
    let t = tags(d.doc().project());
    for want in ["-K1", "-S1"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}

#[test]
fn first_overload_names_the_relay_and_buttons_the_example_has() {
    let d = replayed("first-overload");
    let t = tags(d.doc().project());
    for want in ["-F2", "-K1", "-S1"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}

#[test]
fn first_copy_leaves_two_coils_k1_and_k2() {
    let d = replayed("first-copy");
    let t = tags(d.doc().project());
    for want in ["-K1", "-K2"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}

#[test]
fn first_cable_names_the_cable_the_example_has() {
    let d = replayed("first-cable");
    let cables: Vec<String> = d
        .doc()
        .project()
        .cables()
        .map(|c| c.tag.to_string())
        .collect();
    assert!(
        cables.iter().any(|t| t.ends_with("-W1")),
        "no -W1 in {cables:?}"
    );
}

#[test]
fn first_strip_names_the_strip_the_example_has() {
    let d = replayed("first-strip");
    let t = tags(d.doc().project());
    assert!(t.iter().any(|x| x.ends_with("-X1")), "no -X1 in {t:?}");
}

#[test]
fn first_control_draws_the_stop_start_coil_and_a_supply() {
    let d = replayed("first-control");
    keep_finished("first-control", d.doc().project());
    let t = tags(d.doc().project());
    for want in ["-F1", "-S1", "-S2", "-K1"] {
        assert!(t.iter().any(|x| x.ends_with(want)), "no {want} in {t:?}");
    }
}
