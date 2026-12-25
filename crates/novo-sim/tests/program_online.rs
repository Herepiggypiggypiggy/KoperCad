//! Online change: a new program text replaces the running one and the state carries over.

use novo_sim::program::{Controller, IoImage, Program, ScanConfig, Signal};

const V1: &str = "PROGRAM P\nVAR n : INT; keep : INT; old_only : INT; t : TON; kind : INT; END_VAR\nn := n + 1;\nold_only := 5;\nt(IN := TRUE, PT := T#1s);\nEND_PROGRAM";
const V2: &str = "PROGRAM P\nVAR n : INT; keep : INT; fresh : INT := 9; t : TON; kind : REAL; END_VAR\nn := n + 10;\nfresh := fresh + 1;\nt(IN := TRUE, PT := T#1s);\nEND_PROGRAM";

fn ctrl(src: &str) -> Controller {
    Controller::running(Program::parse(src).unwrap(), ScanConfig::cyclic_ms(100))
}

fn num(c: &Controller, name: &str) -> f64 {
    c.read(&Signal::parse(name)).unwrap_or(f64::NAN)
}

#[test]
fn variables_and_timers_keep_their_state_across_the_change() {
    let mut c = ctrl(V1);
    for _ in 0..5 {
        c.scan(&IoImage::new());
    }
    assert_eq!(num(&c, "n"), 5.0);
    c.runtime_mut().write_text("keep", "77").unwrap();
    let r = c.online_change(Program::parse(V2).unwrap());
    assert_eq!(
        num(&c, "keep"),
        77.0,
        "an untouched variable keeps its value"
    );
    assert_eq!(num(&c, "n"), 5.0, "the counter did not restart");
    assert_eq!(r.added, ["fresh"]);
    assert_eq!(r.removed, ["old_only"]);
    assert_eq!(r.retyped, ["kind"]);
    assert_eq!(r.kept, 3, "n, keep and the timer");
    assert!(r.summary().contains("new: fresh") && r.summary().contains("removed: old_only"));
    c.scan(&IoImage::new());
    assert_eq!(num(&c, "n"), 15.0, "the new body runs on the old value");
    assert_eq!(
        num(&c, "fresh"),
        10.0,
        "a new variable starts from its initial value"
    );
    // The timer had run for 5 scans of 100 ms; it finishes soon, not a full second later.
    assert_eq!(num(&c, "t.Q"), 0.0);
    for _ in 0..6 {
        c.scan(&IoImage::new());
    }
    assert_eq!(num(&c, "t.Q"), 1.0, "the timer's elapsed time carried over");
}

#[test]
fn mode_forces_and_trend_are_untouched() {
    let mut c = ctrl(V1);
    c.trend_add("n");
    assert!(c.force("%IX0.0", novo_sim::program::IoValue::Bool(true)));
    for _ in 0..3 {
        c.scan(&IoImage::new());
    }
    let samples = c.trend().samples().count();
    let forces = c.forces().len();
    c.online_change(Program::parse(V2).unwrap());
    assert!(c.is_running());
    assert_eq!(c.forces().len(), forces);
    assert_eq!(c.trend().samples().count(), samples);
    assert_eq!(c.trend().channels.len(), 1);
}
