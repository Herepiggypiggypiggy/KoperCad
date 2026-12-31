//! The alarm and trip setpoint list against hand-worked figures.

use novo_examples::analog::{Level, Limit, Setpoint, SetpointList, SetpointRange, Signal};

fn range() -> SetpointRange {
    SetpointRange {
        tag: "PT1".into(),
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        signal: Signal::Current,
        accuracy_pct: Some(0.5),
    }
}

fn point(limit: Limit, value: f64) -> Setpoint {
    Setpoint {
        tag: "PT1".into(),
        limit,
        value,
        hysteresis: 0.1,
        delay_s: 2.0,
        trip: false,
    }
}

fn list(setpoints: Vec<Setpoint>) -> SetpointList {
    SetpointList {
        ranges: vec![range()],
        setpoints,
    }
}

#[test]
fn raw_counts_and_reset_points_follow_the_range() {
    let rows = list(vec![point(Limit::High, 7.5), point(Limit::Low, 2.5)])
        .rows()
        .unwrap();
    assert_eq!(rows[0].setpoint.limit, Limit::Low, "ordered from LL to HH");
    assert_eq!(rows[0].counts, 6912);
    assert!((rows[0].reset - 2.6).abs() < 1e-9);
    assert_eq!(rows[1].counts, 20736);
    assert!((rows[1].reset - 7.4).abs() < 1e-9);
    assert_eq!(rows[0].worst(), Level::Ok);
}

#[test]
fn the_report_says_what_a_broken_wire_does_and_a_sound_list_is_clean() {
    let l = list(vec![point(Limit::High, 7.5), point(Limit::Low, 2.5)]);
    assert!(l.rows().unwrap().iter().all(|r| r.worst() == Level::Ok));
    let report = l.report().unwrap();
    assert!(report.contains("diagnostics on it reads 32767"), "{report}");
    assert!(report.contains("-32768"), "{report}");
    assert!(!report.contains("0-10 V:"), "{report}");
}

#[test]
fn order_range_and_hysteresis_mistakes_are_wrong() {
    let rows = list(vec![point(Limit::LowLow, 3.0), point(Limit::Low, 2.0)])
        .rows()
        .unwrap();
    assert_eq!(rows[1].worst(), Level::Fail, "L is not above LL");
    let rows = list(vec![point(Limit::HighHigh, 10.0)]).rows().unwrap();
    assert_eq!(rows[0].worst(), Level::Fail);
    let mut wide = point(Limit::Low, 2.0);
    wide.hysteresis = 8.0;
    assert_eq!(list(vec![wide]).rows().unwrap()[0].worst(), Level::Fail);
}

#[test]
fn a_setpoint_within_the_accuracy_of_the_end_is_questioned() {
    let rows = list(vec![point(Limit::LowLow, 0.02)]).rows().unwrap();
    assert!(rows[0].checks.iter().any(|c| c.1.contains("accuracy")));
}

#[test]
fn bad_input_is_refused() {
    assert!(list(vec![]).rows().is_err());
    assert!(
        list(vec![point(Limit::Low, 1.0), point(Limit::Low, 2.0)])
            .rows()
            .is_err()
    );
    let mut lost = point(Limit::Low, 1.0);
    lost.tag = "nobody".into();
    assert!(list(vec![lost]).rows().is_err());
}

#[test]
fn report_csv_and_pages_hold_every_setpoint() {
    let mut trip = point(Limit::HighHigh, 9.0);
    trip.trip = true;
    let l = list(vec![point(Limit::Low, 2.0), trip]);
    let report = l.report().unwrap();
    assert!(report.contains("2 setpoints: 0 wrong, 0 to look at"));
    assert!(report.contains("not a safety function"));
    assert_eq!(l.csv().unwrap().lines().count(), 3);
    let pages = l.pages().unwrap();
    assert_eq!(pages.len(), 1);
    assert!(pages[0].texts.iter().any(|t| t.2 == "9 bar"));
}
