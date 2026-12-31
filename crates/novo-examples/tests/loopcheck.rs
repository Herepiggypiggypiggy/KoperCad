//! Loop check sheets against hand-worked figures.

use novo_examples::analog::{
    AnalogCard, Limit, Setpoint, SetpointRange, Signal, check_sheets, sheet_pages, sheets_report,
};

fn range(signal: Signal) -> SetpointRange {
    SetpointRange {
        tag: "PT1".into(),
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        signal,
        accuracy_pct: None,
    }
}

#[test]
fn the_sheet_walks_the_range_then_setpoints_then_the_wire_break() {
    let high = Setpoint {
        tag: "PT1".into(),
        limit: Limit::High,
        value: 7.5,
        hysteresis: 0.1,
        delay_s: 2.0,
        trip: false,
    };
    let sheets = check_sheets(&[range(Signal::Current)], &[high], AnalogCard::Generic).unwrap();
    let steps = &sheets[0].steps;
    assert_eq!(steps.len(), 7);
    assert_eq!(steps[2].action, "apply 12.00 mA");
    assert_eq!(steps[2].expect, "raw 13824, 5.000 bar");
    assert_eq!(steps[5].action, "rising past 16.00 mA");
    assert_eq!(steps[5].expect, "H alarms at 7.5 bar after 2 s");
    assert!(steps[6].expect.contains("32767"));
    assert!(steps[6].expect.contains("-32768"));
    assert!(sheets_report(&sheets).contains("1 loop check sheets"));
    assert_eq!(sheet_pages(&sheets)[0].title, "Loop check PT1");
}

#[test]
fn a_voltage_input_does_not_report_a_broken_wire() {
    let sheets = check_sheets(&[range(Signal::Voltage)], &[], AnalogCard::Generic).unwrap();
    assert!(sheets[0].steps[5].expect.contains("does not report"));
}

#[test]
fn mistakes_are_refused() {
    let card = AnalogCard::Generic;
    assert!(check_sheets(&[], &[], card).is_err());
    let r = range(Signal::Current);
    assert!(check_sheets(&[r.clone(), r], &[], card).is_err());
}
