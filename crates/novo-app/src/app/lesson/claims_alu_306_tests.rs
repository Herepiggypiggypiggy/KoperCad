//! What the Aluminium PLC lessons (ALU-306) say, checked against the
//! engines and the shipped example. The drawn lessons are replayed from their own solve on a fresh
//! app and every step must tick; the others read the engine or the example's program text the
//! lesson quotes. `WRITE_FINISHED=1 cargo test -p novo-app --lib claims_alu_306` rewrites the
//! `finished.json` of the blank-page lessons from the replayed drawing.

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
fn the_plc_cabinet_program_is_the_one_the_plc_lessons_read() {
    let program = include_str!("../../../../../examples/plc-cabinet/plc/program.st");
    // alu-306-program-structure: the stop is read as true while not pressed, a fault is its own
    // variable, cleared only by reset, and each output is written once at the bottom.
    assert!(
        program.contains("stop_ok   AT %IX0.1 : BOOL;   (* S2 stop, NC: TRUE while not pressed *)")
    );
    assert!(program.contains("fault := TRUE;"));
    assert!(
        program.contains("IF reset AND estop_ok AND therm_ok AND air_ok THEN\n    fault := FALSE;")
    );
    assert!(program.contains("run := (started.Q OR run) AND stop_ok AND NOT fault;"));
    for out in [
        "conveyor",
        "mixer",
        "inlet",
        "drain",
        "running",
        "fault_lamp",
    ] {
        assert_eq!(
            program.matches(&format!("\n{out} := ")).count(),
            1,
            "{out} must be written in one place"
        );
    }
    // alu-306-failsafe-io: the float is read as false when the level is low, and a low level opens
    // the inlet.
    assert!(program.contains(
        "level_ok  AT %IX1.1 : BOOL;   (* B4 float, NC: FALSE when the tank level is low *)"
    ));
    assert!(program.contains("inlet := run AND NOT level_ok;"));
}

#[test]
fn the_plc_and_cogs_lessons_replay() {
    replayed("alu-306-io-naming");
    replayed("alu-306-program-structure");
    replayed("alu-306-failsafe-io");
}

#[test]
fn the_cogs_lesson_places_a_relay_tagged_k1_and_the_model_pairs_are_as_quoted() {
    let d = replayed("alu-306-cogs-model");
    let p = d.doc().project();
    keep_finished("alu-306-cogs-model", p);
    assert_eq!(tags(p), ["-K1"]);
    let spec = include_str!("../../../assets/cogs/safety-relay-2ch.cog.toml");
    for quoted in [
        r#"pairs = [["S11", "S12"]]"#,
        r#"pairs = [["S21", "S22"]]"#,
        r#"terminals = ["S34", "A2"]"#,
        r#"pairs = [["13", "14"], ["23", "24"], ["33", "34"]]"#,
        r#"pairs = [["41", "42"]]"#,
    ] {
        assert!(spec.contains(quoted), "the model no longer has {quoted}");
    }
}
