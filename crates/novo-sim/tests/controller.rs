//! The virtual PLC: modes, scan time, watchdog, restarts, forces, breakpoints, trends and replay.

use novo_sim::program::{
    Condition, Controller, Fault, IoImage, IoValue, Mode, Pause, Program, Restart, ScanConfig,
};

fn program(src: &str) -> Program {
    Program::parse(src).unwrap_or_else(|e| panic!("{e}\n{src}"))
}

fn image(pairs: &[(&str, IoValue)]) -> IoImage {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
}

fn on(address: &str) -> IoImage {
    image(&[(address, IoValue::Bool(true))])
}

fn off(address: &str) -> IoImage {
    image(&[(address, IoValue::Bool(false))])
}

const SEAL_IN: &str = r#"
PROGRAM Motor
VAR
    start AT %IX0.0 : BOOL;
    stop  AT %IX0.1 : BOOL;
    run   AT %QX0.0 : BOOL;
END_VAR
RUNG "Seal-in"
    { [start] | [run] } -- [/stop] -- (run);
END_PROGRAM
"#;

const DELAY: &str = r#"
PROGRAM Delay
VAR
    go  AT %IX0.0 : BOOL;
    out AT %QX0.0 : BOOL;
    t   : TON;
END_VAR
t(IN := go, PT := T#1s);
out := t.Q;
END_PROGRAM
"#;

fn out(report: &novo_sim::program::ScanReport, address: &str) -> bool {
    report.outputs.get(address).is_some_and(|v| v.as_bool())
}

#[test]
fn a_new_cpu_is_in_stop_with_outputs_off() {
    let mut c = Controller::new(program(SEAL_IN), ScanConfig::default());
    assert_eq!(c.mode(), &Mode::Stop);
    let r = c.scan(&on("%IX0.0"));
    assert!(!out(&r, "%QX0.0"), "STOP does not run the program");
    assert_eq!(r.exec_us, 0);
}

#[test]
fn run_scans_the_program_and_reports_a_modelled_scan_time() {
    let mut c = Controller::running(program(SEAL_IN), ScanConfig::default());
    let r = c.scan(&on("%I0.0"));
    assert!(out(&r, "%QX0.0"), "%I0.0 and %IX0.0 are the same bit");
    assert_eq!(r.period_us, 10_000);
    assert_eq!(r.read_us + r.write_us, 200, "the fixed I/O cost");
    // 100 ns a statement: scan time is I/O plus steps * 0.1 us, to the microsecond.
    assert_eq!(r.exec_us, 200 + (r.steps as i64 * 100) / 1_000);
    assert!(r.steps > 0 && !r.overrun);
    assert!(r.load() < 0.05);
    // Seal-in: the output holds after the button is released.
    let r = c.scan(&off("%IX0.0"));
    assert!(out(&r, "%QX0.0"));
    let r = c.scan(&on("%IX0.1"));
    assert!(!out(&r, "%QX0.0"), "stop drops it");
}

#[test]
fn a_one_second_timer_pulls_in_after_exactly_one_second_of_cycles() {
    let mut c = Controller::running(program(DELAY), ScanConfig::cyclic_ms(10));
    let mut first = None;
    for n in 1..=130u32 {
        let r = c.scan(&on("%IX0.0"));
        if out(&r, "%QX0.0") && first.is_none() {
            first = Some(n);
        }
    }
    // The first scan starts the timer at t=10 ms of controller time; Q comes 1 s later.
    assert_eq!(first, Some(101));
    assert_eq!(c.time_us(), 130 * 10_000);
}

#[test]
fn jitter_is_seeded_bounded_and_repeatable() {
    let config = ScanConfig {
        jitter_us: 500,
        seed: 7,
        ..ScanConfig::default()
    };
    let run = |config: &ScanConfig| {
        let mut c = Controller::running(program(SEAL_IN), config.clone());
        (0..200)
            .map(|_| c.scan(&IoImage::new()).period_us)
            .collect::<Vec<_>>()
    };
    let a = run(&config);
    assert_eq!(a, run(&config), "same seed, same periods");
    assert!(a.iter().all(|p| (9_500..=10_500).contains(p)));
    assert!(a.iter().any(|p| *p != 10_000), "jitter does something");
    let other = run(&ScanConfig { seed: 8, ..config });
    assert_ne!(a, other, "another seed, another sequence");
}

#[test]
fn a_scan_longer_than_the_cycle_is_an_overrun_and_starts_the_next_one_late() {
    // 2 ms a statement: this program needs well over the 1 ms cycle.
    let config = ScanConfig {
        cycle_us: Some(1_000),
        ns_per_step: 2_000_000,
        ..ScanConfig::default()
    };
    let mut c = Controller::running(program(SEAL_IN), config);
    let r = c.scan(&IoImage::new());
    assert!(r.overrun);
    assert!(r.exec_us > 1_000);
    assert_eq!(c.stats().overruns, 1);
    let t0 = c.time_us();
    assert_eq!(t0, r.exec_us, "the next scan starts when this one ends");
}

#[test]
fn a_runaway_loop_trips_the_watchdog_and_drops_the_outputs() {
    let src = r#"
PROGRAM Runaway
VAR
    go AT %IX0.0 : BOOL;
    q  AT %QX0.0 : BOOL;
END_VAR
q := TRUE;
IF go THEN
    WHILE TRUE DO
        q := TRUE;
    END_WHILE;
END_IF;
END_PROGRAM
"#;
    let mut c = Controller::running(program(src), ScanConfig::default());
    let r = c.scan(&off("%IX0.0"));
    assert!(out(&r, "%QX0.0"));
    let r = c.scan(&on("%IX0.0"));
    assert!(matches!(
        r.mode,
        Mode::Fault(Fault::Watchdog { limit_us: 150_000 })
    ));
    assert!(!out(&r, "%QX0.0"), "FAULT puts the outputs off");
    assert_eq!(r.exec_us, 150_000, "stopped at the watchdog time");
    // Stays in FAULT until started again.
    let r = c.scan(&off("%IX0.0"));
    assert!(matches!(r.mode, Mode::Fault(_)));
    c.start(Restart::Cold);
    let r = c.scan(&off("%IX0.0"));
    assert_eq!(r.mode, Mode::Run);
    assert!(out(&r, "%QX0.0"));
}

#[test]
fn a_program_error_is_a_fault_with_its_line() {
    let src = r#"
PROGRAM Div
VAR
    d AT %IW0 : INT;
    n : INT;
END_VAR
n := 100 / d;
END_PROGRAM
"#;
    let mut c = Controller::running(program(src), ScanConfig::default());
    let r = c.scan(&image(&[("%IW0", IoValue::Int(4))]));
    assert_eq!(r.mode, Mode::Run);
    let r = c.scan(&image(&[("%IW0", IoValue::Int(0))]));
    match r.mode {
        Mode::Fault(Fault::Program(e)) => assert_eq!(e.line, 7),
        other => panic!("{other:?}"),
    }
}

const COUNTER: &str = r#"
PROGRAM Count
VAR RETAIN
    kept : DINT;
END_VAR
VAR
    lost : DINT;
    tick AT %IX0.0 : BOOL;
    edge : R_TRIG;
END_VAR
edge(CLK := tick);
IF edge.Q THEN
    kept := kept + 1;
    lost := lost + 1;
END_IF;
END_PROGRAM
"#;

#[test]
fn warm_restart_keeps_retained_variables_and_cold_clears_them() {
    let mut c = Controller::running(program(COUNTER), ScanConfig::default());
    for _ in 0..3 {
        c.scan(&on("%IX0.0"));
        c.scan(&off("%IX0.0"));
    }
    assert_eq!(c.runtime().get("kept").unwrap().as_int(), 3);
    assert_eq!(c.runtime().get("lost").unwrap().as_int(), 3);
    c.stop();
    c.start(Restart::Warm);
    assert_eq!(c.runtime().get("kept").unwrap().as_int(), 3, "retained");
    assert_eq!(c.runtime().get("lost").unwrap().as_int(), 0, "not retained");
    c.stop();
    c.start(Restart::Cold);
    assert_eq!(c.runtime().get("kept").unwrap().as_int(), 0);
}

#[test]
fn forced_inputs_replace_the_field_and_forced_outputs_replace_the_program() {
    let mut c = Controller::running(program(SEAL_IN), ScanConfig::default());
    assert!(c.force("%IX0.0", IoValue::Bool(true)));
    let r = c.scan(&off("%IX0.0"));
    assert!(out(&r, "%QX0.0"), "the forced start runs the program");
    assert!(c.force("%Q0.0", IoValue::Bool(false)));
    let r = c.scan(&on("%IX0.0"));
    assert!(
        !out(&r, "%QX0.0"),
        "the forced output wins over the program"
    );
    assert!(
        c.runtime().output_bool("%QX0.0".parse_addr()),
        "the program still wants it on"
    );
    c.stop();
    let r = c.scan(&IoImage::new());
    assert!(!out(&r, "%QX0.0"));
    c.force("%QX0.0", IoValue::Bool(true));
    let r = c.scan(&IoImage::new());
    assert!(out(&r, "%QX0.0"), "forces stay in STOP");
    assert!(
        !c.force("%MX0.0", IoValue::Bool(true)),
        "memory is not an I/O point"
    );

    let findings = c.handover_findings();
    assert_eq!(findings.len(), 2);
    assert!(findings[0].contains("%IX0.0"));
    c.unforce_all();
    assert!(c.handover_findings().is_empty());
}

trait ParseAddr {
    fn parse_addr(&self) -> novo_sim::program::Address;
}
impl ParseAddr for str {
    fn parse_addr(&self) -> novo_sim::program::Address {
        novo_sim::program::Address::parse(self).unwrap()
    }
}

#[test]
fn a_breakpoint_fires_once_on_the_scan_its_condition_turns_true() {
    let mut c = Controller::running(program(SEAL_IN), ScanConfig::default());
    let id = c.add_breakpoint(Condition::parse("run = TRUE").unwrap());
    let r = c.scan(&off("%IX0.0"));
    assert!(r.paused.is_none());
    let r = c.scan(&on("%IX0.0"));
    assert_eq!(
        r.paused,
        Some(Pause::Breakpoint {
            id,
            label: "run = 1".into()
        })
    );
    // Paused: scan does nothing and time stands still.
    let t = c.time_us();
    let r = c.scan(&on("%IX0.1"));
    assert!(r.paused.is_some());
    assert_eq!(c.time_us(), t);
    assert!(out(&r, "%QX0.0"), "the stop button was not read");
    // Step one scan: it reads the stop button and stays paused.
    let r = c.step_scan(&on("%IX0.1"));
    assert!(!out(&r, "%QX0.0"));
    assert_eq!(r.paused, Some(Pause::Stepped));
    c.resume();
    // Inputs keep their last value, so release the start button too.
    let r = c.scan(&image(&[
        ("%IX0.1", IoValue::Bool(false)),
        ("%IX0.0", IoValue::Bool(false)),
    ]));
    assert!(r.paused.is_none());
    // Condition stayed true for no more scans; it re-arms after going false and true again.
    let r = c.scan(&on("%IX0.0"));
    assert!(matches!(r.paused, Some(Pause::Breakpoint { .. })));
}

#[test]
fn breakpoint_text_is_checked() {
    assert!(Condition::parse("count >= 5").is_ok());
    assert!(Condition::parse("%IX0.0 <> 0").is_ok());
    assert!(Condition::parse("count 5").is_err());
    assert!(Condition::parse("= 5").is_err());
    assert!(Condition::parse("x = lots").is_err());
}

#[test]
fn a_trend_records_signals_per_scan_in_a_ring() {
    let mut c = Controller::running(program(DELAY), ScanConfig::cyclic_ms(100));
    c.trend_add("%IX0.0");
    c.trend_add("t.Q");
    c.trend_add("out");
    c.trend_mut().capacity = 5;
    for _ in 0..8 {
        c.scan(&on("%IX0.0"));
    }
    let samples: Vec<_> = c.trend().samples().collect();
    assert_eq!(samples.len(), 5, "the ring keeps the newest");
    assert_eq!(samples[0].scan, 4);
    assert_eq!(c.trend().series(0).len(), 5);
    // `t.Q` is a block parameter: low until the 1 s timer is done, which these 8 x 100 ms
    // scans never reach.
    assert_eq!(samples[0].values[1], 0.0);
    assert_eq!(samples[4].values[0], 1.0);
    c.trend_add("nope");
    assert!(c.trend().samples().next().unwrap().values.len() == 4);
}

#[test]
fn replay_reproduces_a_run_state_for_state() {
    let mut c = Controller::running(
        program(DELAY),
        ScanConfig {
            jitter_us: 300,
            seed: 42,
            ..ScanConfig::default()
        },
    );
    c.start_recording();
    for n in 0..150 {
        c.scan(&image(&[("%IX0.0", IoValue::Bool(n % 40 < 25))]));
        if n == 60 {
            c.force("%QX0.1", IoValue::Bool(true));
        }
        if n == 100 {
            c.stop();
            c.start(Restart::Warm);
        }
    }
    let end = c.state_hash();
    let recording = c.stop_recording().expect("was recording");
    assert_eq!(recording.scans(), 150);
    let replay = recording.replay();
    assert_eq!(replay.divergence, None);
    assert_eq!(replay.scans, 150);
    assert_eq!(replay.controller.state_hash(), end);
    assert_eq!(replay.controller.time_us(), c.time_us());
}

#[test]
fn a_hand_edit_of_program_memory_shows_up_as_a_divergence() {
    let mut c = Controller::running(program(COUNTER), ScanConfig::default());
    c.start_recording();
    c.scan(&on("%IX0.0"));
    c.runtime_mut()
        .set("kept", novo_sim::program::Value::Int(99));
    c.scan(&off("%IX0.0"));
    let replay = c.stop_recording().unwrap().replay();
    let d = replay.divergence.expect("the edit was not recorded");
    assert_eq!(d.event, 1);
}

#[test]
fn reactions_pair_an_input_edge_with_the_output_edge_and_bound_the_latency() {
    let mut c = Controller::running(program(SEAL_IN), ScanConfig::default());
    c.scan(&off("%IX0.0"));
    c.scan(&off("%IX0.0"));
    let r = c.scan(&on("%IX0.0"));
    assert_eq!(r.reactions.len(), 1);
    let reaction = &r.reactions[0];
    assert_eq!(reaction.input, "%IX0.0");
    assert_eq!(reaction.output, "%QX0.0");
    assert_eq!(reaction.input_scan, reaction.output_scan, "same scan");
    // Filter 3 ms plus this scan's time at best; a full period more at worst.
    assert_eq!(reaction.best_us, 3_000 + r.exec_us);
    assert_eq!(reaction.worst_us, 3_000 + 10_000 + r.exec_us);
    assert_eq!(c.reactions().count(), 1);
}

#[test]
fn free_running_uses_the_scan_time_as_the_period() {
    let config = ScanConfig {
        cycle_us: None,
        ..ScanConfig::default()
    };
    let mut c = Controller::running(program(SEAL_IN), config);
    let first = c.scan(&IoImage::new());
    let second = c.scan(&IoImage::new());
    assert_eq!(second.period_us, first.exec_us);
    assert!(!second.overrun);
}
