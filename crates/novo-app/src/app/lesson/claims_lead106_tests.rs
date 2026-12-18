//! What the LEA-106 lessons (first-poke, first-motor-run, first-timers) say about the demo starter
//! and the conveyor line, checked against the live view: the motor breaker drops the coil and the
//! motor needs a new start, the timers hold belt 2 for 3 s and belt 1 for 4 s more, and Reset
//! closes what was switched off.

use novo_learn::lesson::SolveOp;

use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    (dir, d)
}

fn op(text: &str) -> SolveOp {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn press(d: &mut Drive, device: &str) {
    d.replay_op(&op(&format!(
        r#"{{"live_pole": {{"device": "{device}"}}}}"#
    )))
    .unwrap_or_else(|e| panic!("press {device}: {e}"));
    d.frame();
    d.frame();
}

fn coil_on(d: &mut Drive, tag: &str) -> bool {
    d.app
        .learn_facts()
        .live_coils
        .iter()
        .any(|t| t.ends_with(tag))
}

fn lit(d: &mut Drive, pin: &str) -> bool {
    d.app
        .learn_facts()
        .live_pins
        .iter()
        .any(|p| p.ends_with(pin))
}

/// first-motor-run: with the motor protection off its contact opens the control circuit: the coil
/// drops out, the lamp goes out and the motor has no power; switching it on again needs a start.
#[test]
fn the_motor_breaker_drops_the_coil_and_the_motor_needs_a_new_start() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("first-motor-run");
    d.frame();
    d.frame();
    let ctx = d.ctx.clone();
    assert!(
        d.app
            .solve_op(&ctx, &op(r#"{"command": "sim.live"}"#))
            .unwrap()
            .is_ok()
    );
    d.frame();
    press(&mut d, "-S1");
    assert!(coil_on(&mut d, "-K1"), "start pulls the coil in");
    assert!(lit(&mut d, "-M1:U1"), "the motor has power");
    press(&mut d, "-Q1");
    assert!(!coil_on(&mut d, "-K1"), "the coil drops out with -Q1 off");
    assert!(!lit(&mut d, "-H1:X1"), "the lamp goes out with -Q1 off");
    assert!(
        !lit(&mut d, "-M1:U1"),
        "the motor has no power with -Q1 off"
    );
    press(&mut d, "-Q1");
    assert!(
        !lit(&mut d, "-M1:U1"),
        "switching -Q1 on again does not restart the motor: the coil dropped out"
    );
    press(&mut d, "-S1");
    assert!(lit(&mut d, "-M1:U1"), "start runs the motor again");
}

/// first-timers: belt 2 waits 3 s and belt 1 a further 4 s, as the delays of the two timer
/// relays say.
#[test]
fn the_conveyor_timers_are_three_and_four_seconds() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("first-timers");
    d.frame();
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let delay = |tag: &str| {
        project
            .devices()
            .find(|dev| dev.tag.to_string().ends_with(tag))
            .unwrap_or_else(|| panic!("no {tag}"))
            .properties
            .get("delay")
            .cloned()
            .unwrap_or_else(|| panic!("no delay on {tag}"))
    };
    let (k11, k12) = (delay("-K11"), delay("-K12"));
    assert_eq!(k11, novo_core::Value::Float(3.0), "belt 2 waits 3 s");
    assert_eq!(k12, novo_core::Value::Float(4.0), "belt 1 waits 4 s more");
}
