//! The standard block library against known cases.

use novo_sim::program::stdlib::{self, ALL};
use novo_sim::program::{Program, Runtime, Value};

fn rt(blocks: &[&str], program: &str) -> Runtime {
    let src = format!("{}\n{}", stdlib::source_of(blocks).unwrap(), program);
    match Program::parse(&src) {
        Ok(p) => Runtime::new(p),
        Err(e) => panic!("{e}\n{src}"),
    }
}

fn real(rt: &Runtime, name: &str) -> f64 {
    rt.value_of(name).unwrap().as_real()
}

fn flag(rt: &Runtime, name: &str) -> bool {
    rt.value_of(name).unwrap().as_bool()
}

fn set(rt: &mut Runtime, name: &str, v: Value) {
    assert!(rt.set(name, v), "no variable {name}");
}

#[test]
fn every_block_of_the_library_parses_inside_a_program() {
    for b in ALL {
        let src = format!("{}\nPROGRAM P\nVAR x : INT; END_VAR\nEND_PROGRAM", b.source);
        Program::parse(&src).unwrap_or_else(|e| panic!("{}: {e}", b.name));
        assert!(!b.summary.is_empty());
    }
    assert!(stdlib::source_of(&["Nope"]).is_err());
    let added = stdlib::add_to("PROGRAM P\nEND_PROGRAM", stdlib::PID);
    assert!(added.contains("FUNCTION_BLOCK PID") && added.contains("PROGRAM P"));
    assert_eq!(
        stdlib::add_to(&added, stdlib::PID),
        added,
        "not added twice"
    );
}

#[test]
fn hysteresis_holds_between_its_two_levels() {
    let mut r = rt(
        &["Hysteresis"],
        "PROGRAM P\nVAR h : Hysteresis; x : REAL; q : BOOL; END_VAR\nh(x := x, on_at := 60.0, off_at := 50.0);\nq := h.q;\nEND_PROGRAM",
    );
    let q_at = |r: &mut Runtime, x: f64| {
        set(r, "x", Value::Real(x));
        r.scan(10_000).unwrap();
        flag(r, "q")
    };
    assert!(!q_at(&mut r, 55.0), "never been above on_at");
    assert!(q_at(&mut r, 61.0));
    assert!(q_at(&mut r, 55.0), "holds on between the levels");
    assert!(!q_at(&mut r, 49.0));
    assert!(!q_at(&mut r, 55.0), "holds off between the levels");
}

#[test]
fn scale_maps_the_ends_and_the_middle_and_holds_outside() {
    let mut r = rt(
        &["Scale"],
        "PROGRAM P\nVAR x : REAL; y : REAL; END_VAR\ny := Scale(x, 0.0, 27648.0, 0.0, 100.0);\nEND_PROGRAM",
    );
    for (x, want) in [
        (0.0, 0.0),
        (13824.0, 50.0),
        (27648.0, 100.0),
        (30000.0, 100.0),
        (-5.0, 0.0),
    ] {
        set(&mut r, "x", Value::Real(x));
        r.scan(10_000).unwrap();
        assert!(
            (real(&r, "y") - want).abs() < 1e-9,
            "{x} -> {}",
            real(&r, "y")
        );
    }
}

#[test]
fn blink_is_off_then_on_with_the_set_times() {
    let mut r = rt(
        &["Blink"],
        "PROGRAM P\nVAR b : Blink; en : BOOL; q : BOOL; END_VAR\nb(enable := en, on_t := T#300ms, off_t := T#200ms);\nq := b.q;\nEND_PROGRAM",
    );
    set(&mut r, "en", Value::Bool(true));
    let mut trace = String::new();
    for _ in 0..100 {
        r.scan(10_000).unwrap();
        trace.push(if flag(&r, "q") { '1' } else { '0' });
    }
    // 200 ms off (20 scans), 300 ms on (about 30), repeating; count the on scans in the first period.
    let first_on = trace.find('1').unwrap();
    assert!(
        (19..=22).contains(&first_on),
        "off time {first_on} scans: {trace}"
    );
    let on_run = trace[first_on..].chars().take_while(|c| *c == '1').count();
    assert!(
        (29..=32).contains(&on_run),
        "on time {on_run} scans: {trace}"
    );
    set(&mut r, "en", Value::Bool(false));
    r.scan(10_000).unwrap();
    assert!(!flag(&r, "q"));
}

#[test]
fn debounce_ignores_a_short_pulse_and_follows_a_long_one() {
    let mut r = rt(
        &["Debounce"],
        "PROGRAM P\nVAR d : Debounce; x : BOOL; q : BOOL; END_VAR\nd(x := x, on_t := T#50ms, off_t := T#50ms);\nq := d.q;\nEND_PROGRAM",
    );
    set(&mut r, "x", Value::Bool(true));
    for _ in 0..3 {
        r.scan(10_000).unwrap();
    }
    set(&mut r, "x", Value::Bool(false));
    for _ in 0..10 {
        r.scan(10_000).unwrap();
    }
    assert!(!flag(&r, "q"), "30 ms is shorter than 50 ms");
    set(&mut r, "x", Value::Bool(true));
    for _ in 0..8 {
        r.scan(10_000).unwrap();
    }
    assert!(flag(&r, "q"));
    set(&mut r, "x", Value::Bool(false));
    for _ in 0..3 {
        r.scan(10_000).unwrap();
    }
    assert!(flag(&r, "q"), "still on during the off delay");
    for _ in 0..8 {
        r.scan(10_000).unwrap();
    }
    assert!(!flag(&r, "q"));
}

#[test]
fn lag_follows_a_first_order_step_response() {
    let mut r = rt(
        &["Lag"],
        "PROGRAM P\nVAR f : Lag; x : REAL; y : REAL; END_VAR\nf(x := x, tau := 1.0, dt := 0.01);\ny := f.y;\nEND_PROGRAM",
    );
    r.scan(10_000).unwrap();
    set(&mut r, "x", Value::Real(1.0));
    for _ in 0..100 {
        r.scan(10_000).unwrap();
    }
    // 1 - exp(-1) = 0.632 after one time constant; backward Euler lands within 0.01.
    assert!((real(&r, "y") - 0.632).abs() < 0.01, "{}", real(&r, "y"));
    for _ in 0..400 {
        r.scan(10_000).unwrap();
    }
    assert!(real(&r, "y") > 0.99);
}

#[test]
fn ramp_moves_at_the_set_rate_and_stops_on_the_target() {
    let mut r = rt(
        &["Ramp"],
        "PROGRAM P\nVAR rp : Ramp; t : REAL; v : REAL; done : BOOL; END_VAR\nrp(target := t, rate := 10.0, dt := 0.1);\nv := rp.value;\ndone := rp.at_target;\nEND_PROGRAM",
    );
    r.scan(100_000).unwrap();
    set(&mut r, "t", Value::Real(5.0));
    for _ in 0..3 {
        r.scan(100_000).unwrap();
    }
    assert!((real(&r, "v") - 3.0).abs() < 1e-9, "1 unit a scan");
    assert!(!flag(&r, "done"));
    for _ in 0..10 {
        r.scan(100_000).unwrap();
    }
    assert!((real(&r, "v") - 5.0).abs() < 1e-9);
    assert!(flag(&r, "done"));
}

#[test]
fn integrator_adds_rate_times_dt_and_resets() {
    let mut r = rt(
        &["Integrator"],
        "PROGRAM P\nVAR i : Integrator; rate : REAL; rst : BOOL; total : REAL; END_VAR\ni(rate := rate, dt := 0.1, reset := rst);\ntotal := i.total;\nEND_PROGRAM",
    );
    set(&mut r, "rate", Value::Real(2.0));
    for _ in 0..50 {
        r.scan(100_000).unwrap();
    }
    assert!((real(&r, "total") - 10.0).abs() < 1e-3);
    set(&mut r, "rst", Value::Bool(true));
    r.scan(100_000).unwrap();
    assert_eq!(real(&r, "total"), 0.0);
}

const PID_PROGRAM: &str = "PROGRAM P\nVAR c : PID; pv : REAL; sp : REAL; kp : REAL := 2.0; ti : REAL; td : REAL; man : BOOL; mo : REAL; out : REAL; END_VAR\nc(pv := pv, sp := sp, kp := kp, ti := ti, td := td, dt := 0.1, out_min := 0.0, out_max := 100.0, manual := man, man_out := mo);\nout := c.out;\nEND_PROGRAM";

#[test]
fn pid_proportional_only_gives_kp_times_the_error_and_limits() {
    let mut r = rt(&["PID"], PID_PROGRAM);
    set(&mut r, "sp", Value::Real(10.0));
    set(&mut r, "pv", Value::Real(7.0));
    r.scan(100_000).unwrap();
    assert!((real(&r, "out") - 6.0).abs() < 1e-9);
    set(&mut r, "pv", Value::Real(-100.0));
    r.scan(100_000).unwrap();
    assert_eq!(real(&r, "out"), 100.0, "limited");
    set(&mut r, "pv", Value::Real(50.0));
    r.scan(100_000).unwrap();
    assert_eq!(real(&r, "out"), 0.0, "limited at the bottom");
}

#[test]
fn pid_integral_adds_kp_err_dt_over_ti_each_scan() {
    let mut r = rt(&["PID"], PID_PROGRAM);
    set(&mut r, "ti", Value::Real(5.0));
    set(&mut r, "sp", Value::Real(10.0));
    set(&mut r, "pv", Value::Real(9.0));
    // err 1, kp 2: P = 2; each scan adds 2 * 1 * 0.1 / 5 = 0.04.
    for _ in 0..10 {
        r.scan(100_000).unwrap();
    }
    assert!(
        (real(&r, "out") - (2.0 + 0.4)).abs() < 1e-4,
        "{}",
        real(&r, "out")
    );
}

#[test]
fn pid_does_not_wind_up_at_a_limit_and_recovers_at_once() {
    let mut r = rt(&["PID"], PID_PROGRAM);
    set(&mut r, "ti", Value::Real(1.0));
    set(&mut r, "sp", Value::Real(100.0));
    set(&mut r, "pv", Value::Real(0.0));
    for _ in 0..500 {
        r.scan(100_000).unwrap();
    }
    assert_eq!(real(&r, "out"), 100.0);
    // The error flips sign: with no windup the output leaves the limit on the next scan.
    set(&mut r, "pv", Value::Real(120.0));
    r.scan(100_000).unwrap();
    assert!(real(&r, "out") < 100.0, "{}", real(&r, "out"));
}

#[test]
fn pid_manual_follows_man_out_and_goes_back_without_a_jump() {
    let mut r = rt(&["PID"], PID_PROGRAM);
    set(&mut r, "ti", Value::Real(5.0));
    set(&mut r, "sp", Value::Real(10.0));
    set(&mut r, "pv", Value::Real(9.0));
    set(&mut r, "man", Value::Bool(true));
    set(&mut r, "mo", Value::Real(40.0));
    r.scan(100_000).unwrap();
    assert_eq!(real(&r, "out"), 40.0);
    set(&mut r, "man", Value::Bool(false));
    r.scan(100_000).unwrap();
    // Bumpless: automatic continues from 40, plus the one scan of integral (0.04).
    assert!(
        (real(&r, "out") - 40.04).abs() < 1e-4,
        "{}",
        real(&r, "out")
    );
}

const STARTER: &str = "PROGRAM P\nVAR m : MotorStarter; start : BOOL; stop_ok : BOOL := TRUE; ol : BOOL := TRUE; fb : BOOL; ack : BOOL; k : BOOL; run : BOOL; flt : BOOL; END_VAR\nm(start := start, stop_ok := stop_ok, overload_ok := ol, feedback := fb, ack := ack, fb_time := T#1s);\nk := m.contactor;\nrun := m.running;\nflt := m.fault;\nEND_PROGRAM";

fn scans(r: &mut Runtime, n: usize) {
    for _ in 0..n {
        r.scan(10_000).unwrap();
    }
}

#[test]
fn the_starter_seals_in_runs_with_feedback_and_stops() {
    let mut r = rt(&["MotorStarter"], STARTER);
    set(&mut r, "start", Value::Bool(true));
    scans(&mut r, 2);
    set(&mut r, "start", Value::Bool(false));
    set(&mut r, "fb", Value::Bool(true));
    scans(&mut r, 5);
    assert!(flag(&r, "k") && flag(&r, "run") && !flag(&r, "flt"));
    set(&mut r, "stop_ok", Value::Bool(false));
    set(&mut r, "fb", Value::Bool(false));
    scans(&mut r, 3);
    assert!(!flag(&r, "k"));
}

#[test]
fn the_starter_latches_a_fault_without_feedback_and_clears_it_on_ack() {
    let mut r = rt(&["MotorStarter"], STARTER);
    set(&mut r, "start", Value::Bool(true));
    scans(&mut r, 2);
    set(&mut r, "start", Value::Bool(false));
    scans(&mut r, 120); // 1.2 s, feedback never comes
    assert!(flag(&r, "flt"));
    assert!(!flag(&r, "k"), "the contactor drops with the fault");
    scans(&mut r, 5);
    assert!(flag(&r, "flt"), "latched");
    set(&mut r, "ack", Value::Bool(true));
    scans(&mut r, 3);
    assert!(!flag(&r, "flt"));
}

#[test]
fn the_starter_detects_a_welded_contactor_and_an_overload() {
    let mut r = rt(&["MotorStarter"], STARTER);
    set(&mut r, "fb", Value::Bool(true)); // feedback with no command
    scans(&mut r, 120);
    assert!(flag(&r, "flt"));
    let mut r = rt(&["MotorStarter"], STARTER);
    set(&mut r, "ol", Value::Bool(false));
    scans(&mut r, 2);
    assert!(flag(&r, "flt"));
}

#[test]
fn pid_with_a_negative_kp_does_not_wind_up_either() {
    // Cooling: a negative kp, so a positive pv above sp drives the output up.
    let mut r = rt(&["PID"], PID_PROGRAM);
    set(&mut r, "kp", Value::Real(-2.0));
    set(&mut r, "ti", Value::Real(1.0));
    set(&mut r, "sp", Value::Real(0.0));
    set(&mut r, "pv", Value::Real(60.0));
    for _ in 0..500 {
        r.scan(100_000).unwrap();
    }
    assert_eq!(real(&r, "out"), 100.0, "raw 120 sits at the top limit");
    // The process comes back: with no windup the output leaves the limit at once.
    set(&mut r, "pv", Value::Real(40.0));
    r.scan(100_000).unwrap();
    assert!(
        (real(&r, "out") - 88.0).abs() < 0.5,
        "80 from kp plus this scan's 8 of integral: {}",
        real(&r, "out")
    );
}

#[test]
fn a_held_start_does_not_restart_the_motor_after_a_fault_is_acknowledged() {
    let mut r = rt(&["MotorStarter"], STARTER);
    set(&mut r, "start", Value::Bool(true));
    scans(&mut r, 120); // commanded, no feedback: the fault latches with start still held
    assert!(flag(&r, "flt"));
    set(&mut r, "ack", Value::Bool(true));
    scans(&mut r, 3);
    set(&mut r, "ack", Value::Bool(false));
    scans(&mut r, 3);
    assert!(!flag(&r, "flt"), "the fault is acknowledged");
    assert!(!flag(&r, "k"), "a held start must not restart the motor");
    set(&mut r, "start", Value::Bool(false));
    scans(&mut r, 2);
    set(&mut r, "start", Value::Bool(true));
    scans(&mut r, 2);
    assert!(flag(&r, "k"), "released and pressed again it starts");
}

#[test]
fn a_ramp_puts_its_value_on_the_first_target_and_is_limited_after_that() {
    let prog = "PROGRAM P\nVAR r : Ramp; target : REAL; v : REAL; END_VAR\nr(target := target, rate := 10.0, dt := 0.1);\nv := r.value;\nEND_PROGRAM";
    let mut r = rt(&["Ramp"], prog);
    set(&mut r, "target", Value::Real(1500.0));
    r.scan(100_000).unwrap();
    assert_eq!(
        real(&r, "v"),
        1500.0,
        "the first scan has nothing to move from"
    );
    set(&mut r, "target", Value::Real(0.0));
    r.scan(100_000).unwrap();
    assert!((real(&r, "v") - 1499.0).abs() < 1e-3, "{}", real(&r, "v"));
}

#[test]
fn pid_without_an_integral_does_not_jump_when_it_leaves_manual() {
    let mut r = rt(&["PID"], PID_PROGRAM);
    set(&mut r, "sp", Value::Real(10.0));
    set(&mut r, "pv", Value::Real(9.0));
    set(&mut r, "man", Value::Bool(true));
    set(&mut r, "mo", Value::Real(40.0));
    r.scan(100_000).unwrap();
    set(&mut r, "man", Value::Bool(false));
    r.scan(100_000).unwrap();
    assert!(
        (real(&r, "out") - 40.0).abs() < 1e-4,
        "ti = 0 keeps the manual offset: {}",
        real(&r, "out")
    );
}

#[test]
fn a_block_counts_as_present_only_when_it_is_really_defined() {
    use novo_sim::program::stdlib::{add_to, defines, find};
    let pid = find("PID").unwrap();
    // A block with a longer name, or a comment that mentions it, is not the block.
    assert!(!defines("FUNCTION_BLOCK PID2\nEND_FUNCTION_BLOCK", "PID"));
    assert!(!defines(
        "(* function_block pid *)\nPROGRAM P\nEND_PROGRAM",
        "PID"
    ));
    assert!(!defines(
        "// FUNCTION_BLOCK PID\nPROGRAM P\nEND_PROGRAM",
        "PID"
    ));
    assert!(
        add_to("(* function_block pid *)\nPROGRAM P\nEND_PROGRAM", pid).contains("anti-windup")
    );
    // Blanks and tabs between the words do not hide a definition.
    assert!(defines("FUNCTION_BLOCK  PID\nEND_FUNCTION_BLOCK", "PID"));
    assert!(defines("function_block\tpid\nEND_FUNCTION_BLOCK", "PID"));
    let once = "FUNCTION_BLOCK  PID\nEND_FUNCTION_BLOCK\nPROGRAM P\nEND_PROGRAM";
    assert_eq!(add_to(once, pid), once, "no second PID is added");
}
