//! The alarm model against a controller running a program.

use novo_sim::program::alarms::{AlarmEngine, AlarmState, HmiConfig};
use novo_sim::program::{Controller, IoImage, Program, ScanConfig};

const SRC: &str = r#"
PROGRAM P
VAR
    go   AT %IX0.0 : BOOL;
    level : INT;
    hi   : BOOL;
    trip : BOOL;
END_VAR
IF go THEN
    level := level + 10;
ELSE
    level := 0;
END_IF;
hi := level >= 50;
trip := level >= 70;
END_PROGRAM
"#;

fn rig(script: &str) -> (Controller, AlarmEngine) {
    let ctrl = Controller::running(Program::parse(SRC).unwrap(), ScanConfig::cyclic_ms(100));
    let cfg = HmiConfig::parse(script).unwrap();
    (ctrl, AlarmEngine::new(cfg.alarms))
}

fn frame(c: &mut Controller, e: &mut AlarmEngine, go: bool, n: usize) {
    let mut io = IoImage::new();
    io.insert("%IX0.0".into(), novo_sim::program::IoValue::Bool(go));
    for _ in 0..n {
        c.scan(&io);
        e.update(c);
    }
}

#[test]
fn an_alarm_waits_for_its_delay_then_needs_an_acknowledge() {
    let (mut c, mut e) = rig("ALARM \"High\" WHEN hi = TRUE DELAY 300 ms CLASS warning");
    frame(&mut c, &mut e, true, 5); // level 50 on the 5th scan: condition starts
    assert_eq!(e.status(0).unwrap().state, AlarmState::Normal);
    frame(&mut c, &mut e, true, 4);
    assert_eq!(e.status(0).unwrap().state, AlarmState::ActiveUnacked);
    assert_eq!(e.unacknowledged(), 1);
    e.acknowledge(0, c.time_us());
    assert_eq!(e.status(0).unwrap().state, AlarmState::Active);
    frame(&mut c, &mut e, false, 1);
    assert_eq!(e.status(0).unwrap().state, AlarmState::Normal);
    assert!(e.log().any(|l| l.text.contains("raised")));
}

#[test]
fn a_condition_that_goes_before_the_delay_never_raises() {
    let (mut c, mut e) = rig("ALARM \"High\" WHEN hi = TRUE DELAY 1 s");
    frame(&mut c, &mut e, true, 6);
    frame(&mut c, &mut e, false, 1);
    frame(&mut c, &mut e, true, 6);
    assert_eq!(e.status(0).unwrap().count, 0);
}

#[test]
fn an_unacknowledged_alarm_that_clears_stays_in_the_list_until_acknowledged() {
    let (mut c, mut e) = rig("ALARM \"High\" WHEN hi = TRUE");
    frame(&mut c, &mut e, true, 5);
    frame(&mut c, &mut e, false, 1);
    assert_eq!(e.status(0).unwrap().state, AlarmState::ReturnedUnacked);
    assert_eq!(e.list(), vec![0]);
    e.acknowledge_all(c.time_us());
    assert_eq!(e.status(0).unwrap().state, AlarmState::Normal);
    assert!(e.list().is_empty());
}

#[test]
fn a_latched_alarm_stays_until_acknowledged_and_reset() {
    let (mut c, mut e) = rig("ALARM \"Trip\" WHEN trip = TRUE LATCH CLASS trip");
    frame(&mut c, &mut e, true, 7);
    frame(&mut c, &mut e, false, 3);
    assert_eq!(e.status(0).unwrap().state, AlarmState::ActiveUnacked);
    e.reset(c.time_us());
    assert_eq!(
        e.status(0).unwrap().state,
        AlarmState::ActiveUnacked,
        "not acknowledged yet"
    );
    e.acknowledge(0, c.time_us());
    e.reset(c.time_us());
    assert_eq!(e.status(0).unwrap().state, AlarmState::Normal);
}

#[test]
fn the_first_alarm_of_a_group_is_the_first_out_and_the_list_is_worst_first() {
    let (mut c, mut e) = rig("ALARM \"High\" WHEN hi = TRUE CLASS warning GROUP tank\n\
         ALARM \"Trip\" WHEN trip = TRUE CLASS trip GROUP tank");
    frame(&mut c, &mut e, true, 8);
    assert!(e.status(0).unwrap().first_out);
    assert!(!e.status(1).unwrap().first_out);
    assert_eq!(e.list(), vec![1, 0]);
}
