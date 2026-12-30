//! The whole-machine lesson (conveyor-line): the emergency stop must stop something. With the
//! live view on and both motors running, pressing it stops both, and neither releasing it nor
//! resetting the safety relay starts them again (IEC 60204-1 9.2.3.4, ISO 13850 4.1.6).

use novo_learn::lesson::SolveOp;

use crate::app::gate1_tests::Drive;

fn op(text: &str) -> SolveOp {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn run(d: &mut Drive, text: &str) {
    let ctx = d.ctx.clone();
    let done = d.app.solve_op(&ctx, &op(text));
    match done {
        Some(Ok(())) => {}
        Some(Err(e)) => panic!("{text}: {e}"),
        None => d
            .replay_op(&op(text))
            .unwrap_or_else(|e| panic!("{text}: {e}")),
    }
    d.frame();
    d.frame();
}

fn press(d: &mut Drive, device: &str) {
    run(d, &format!(r#"{{"live_pole": {{"device": "{device}"}}}}"#));
}

fn lit(d: &mut Drive, pin: &str) -> bool {
    d.app
        .learn_facts()
        .live_pins
        .iter()
        .any(|p| p.ends_with(pin))
}

fn motors(d: &mut Drive) -> (bool, bool) {
    (lit(d, "-M1:U1"), lit(d, "-M2:U1"))
}

#[test]
fn the_conveyor_line_emergency_stop_stops_both_motors_and_nothing_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("conveyor-line");
    d.frame();
    d.frame();
    // The three repairs the lesson asks for.
    for step in [
        r#"{"page": "Conveyor"}"#,
        r#"{"wire": ["-S1:12", "-F2:95"]}"#,
        r#"{"page": "Mixer"}"#,
        r#"{"wire": ["-K4:22", "-K5:A1"]}"#,
        r#"{"page": "Safety"}"#,
        r#"{"wire": ["-S7:14", "-K7:S34"]}"#,
    ] {
        run(&mut d, step);
    }
    run(&mut d, r#"{"command": "sim.live"}"#);
    let start = |d: &mut Drive| {
        run(d, r#"{"page": "Conveyor"}"#);
        press(d, "-S2");
        run(d, r#"{"page": "Mixer"}"#);
        press(d, "-S5");
    };
    let reset = |d: &mut Drive| {
        run(d, r#"{"page": "Safety"}"#);
        press(d, "-S7");
    };
    start(&mut d);
    assert_eq!(
        motors(&mut d),
        (false, false),
        "nothing runs before the reset"
    );
    reset(&mut d);
    start(&mut d);
    assert_eq!(motors(&mut d), (true, true), "both motors run");

    run(&mut d, r#"{"page": "Safety"}"#);
    press(&mut d, "-S6");
    assert_eq!(
        motors(&mut d),
        (false, false),
        "the emergency stop stops both"
    );
    press(&mut d, "-S6");
    assert_eq!(
        motors(&mut d),
        (false, false),
        "releasing the emergency stop restarts nothing"
    );
    reset(&mut d);
    assert_eq!(motors(&mut d), (false, false), "the reset restarts nothing");
    start(&mut d);
    assert_eq!(motors(&mut d), (true, true), "a new start runs them again");
}
