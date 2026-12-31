//! Valve positioner outputs against hand-worked figures.

use novo_examples::analog::{
    Level, OnStop, OutputCard, Position, Signal, Valve, valve_pages, valve_rows, valves_report,
};

fn valve() -> Valve {
    Valve {
        tag: "FV101".into(),
        signal: Signal::Current,
        positioner_v: 8.0,
        positioner_ohm: 10_000.0,
        cable_m: 100.0,
        mm2: 0.75,
        fail: Position::Closed,
        wanted: Position::Closed,
        on_stop: OnStop::Zero,
        range: (0.0, 100.0),
    }
}

fn one(v: Valve) -> novo_examples::analog::ValveRow {
    valve_rows(&[v], &OutputCard::default()).unwrap().remove(0)
}

#[test]
fn load_is_cable_plus_positioner_and_raw_values_cover_the_stroke() {
    let r = one(valve());
    // 2 * 100 m * 0.0175 / 0.75 = 4.667 ohm, plus 8 V / 20 mA = 400 ohm
    assert!((r.cable_ohm - 4.6667).abs() < 1e-3);
    assert!((r.load_ohm - 404.67).abs() < 0.01);
    assert_eq!(r.counts, [0, 13824, 27648]);
    assert_eq!(r.worst(), Level::Ok);
}

#[test]
fn too_much_load_is_wrong_and_close_to_it_is_looked_at() {
    let mut v = valve();
    v.positioner_v = 10.5;
    assert_eq!(one(v.clone()).worst(), Level::Fail);
    v.positioner_v = 9.2;
    assert_eq!(one(v).worst(), Level::Warn);
}

#[test]
fn a_fail_position_against_the_process_is_wrong() {
    let mut v = valve();
    v.fail = Position::Open;
    assert_eq!(one(v).worst(), Level::Fail);
}

#[test]
fn cpu_stop_behaviour_is_checked() {
    let mut v = valve();
    v.on_stop = OnStop::Hold;
    assert_eq!(one(v.clone()).worst(), Level::Warn);
    v.on_stop = OnStop::Substitute(0.0);
    assert_eq!(one(v.clone()).worst(), Level::Ok);
    v.on_stop = OnStop::Substitute(100.0);
    assert_eq!(one(v).worst(), Level::Fail);
}

#[test]
fn split_range_moves_the_raw_values() {
    let mut v = valve();
    v.range = (50.0, 100.0);
    assert_eq!(one(v).counts, [13824, 20736, 27648]);
}

#[test]
fn a_voltage_output_checks_the_load() {
    let mut v = valve();
    v.signal = Signal::Voltage;
    v.positioner_ohm = 500.0;
    assert_eq!(one(v).worst(), Level::Fail);
}

#[test]
fn bad_input_is_refused_and_report_and_pages_hold_every_valve() {
    let card = OutputCard::default();
    assert!(valve_rows(&[], &card).is_err());
    assert!(valve_rows(&[valve(), valve()], &card).is_err());
    let mut bad = valve();
    bad.range = (60.0, 40.0);
    assert!(valve_rows(&[bad], &card).is_err());
    let rows = valve_rows(&[valve()], &card).unwrap();
    assert!(valves_report(&rows).contains("1 outputs: 0 wrong, 0 to look at"));
    assert_eq!(valve_pages(&rows).len(), 1);
    assert_eq!(OnStop::from_word("25%"), Some(OnStop::Substitute(25.0)));
    assert_eq!(OnStop::from_word("150"), None);
    assert_eq!(Position::from_word("Close"), Some(Position::Closed));
}

/// 0 V is the command 0 %: a fail-open valve on a 0-10 V output is shut by a broken wire and by
/// a stopped CPU that puts out zero.
#[test]
fn a_voltage_output_at_zero_is_a_closed_command() {
    let mut v = valve();
    v.signal = Signal::Voltage;
    v.fail = Position::Open;
    v.wanted = Position::Open;
    let report = valves_report(&valve_rows(&[v.clone()], &OutputCard::default()).unwrap());
    assert!(
        report.contains("broken 0-10 V wire looks like 0 %"),
        "{report}"
    );
    assert!(
        report.contains("CPU stop the output goes to 0 %"),
        "{report}"
    );
    v.range = (50.0, 100.0);
    v.fail = Position::Closed;
    v.wanted = Position::Closed;
    assert_eq!(one(v).worst(), Level::Ok);
}
