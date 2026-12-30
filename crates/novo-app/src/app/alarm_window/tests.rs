//! The alarm log of a generated pump station while its water rises.

use novo_checks::alarms::Class;
use novo_examples::lineup::PumpStationInput;

use super::{summary, time};
use crate::app::gate1_tests::Drive;

#[test]
fn times_and_the_summary_read_as_words() {
    assert_eq!(
        (time(127.9), time(3727.0)),
        ("2:07".into(), "1:02:07".into())
    );
    assert_eq!(summary(0, 0), "No alarm stands");
    assert_eq!(summary(2, 1), "2 alarms stand, 1 not seen");
}

/// With the pumps off the pit fills up: the high level alarm comes and is the first one, and the
/// circuit names the float behind it.
#[test]
fn a_pit_that_fills_up_is_in_the_alarm_log() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_pump_station(&PumpStationInput::default());
    d.frame();
    d.app.toggle_pump_pit();
    d.app.toggle_alarms();
    d.frame();
    d.reset_and_start();
    // The emergency stop waiting for its reset stood until the buttons were pressed.
    assert!(
        d.app
            .wb
            .live
            .alarms
            .log
            .entries()
            .iter()
            .all(|e| e.went_s.is_some()),
        "an alarm stands after Reset and Start"
    );
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    for _ in 0..3600 {
        let windows = &mut app.wb.sim_windows;
        assert!(windows.pump_pit.advance(&mut app.wb.live, project, 1.0));
        app.wb.live.solved(project, 1.0);
    }
    let alarms = &app.wb.live.alarms;
    let entries = alarms.log.entries();
    let high = entries
        .iter()
        .find(|e| e.class == Class::Alarm)
        .unwrap_or_else(|| panic!("no alarm in {entries:?}"));
    assert!(
        high.stands() && high.first && high.seen_s.is_none(),
        "{high:?}"
    );
    assert!((60.0..3600.0).contains(&high.came_s), "{high:?}");
    let points = &alarms.points.as_ref().unwrap().1;
    let point = points.iter().find(|p| p.symbol == high.symbol).unwrap();
    assert!(
        point.causes.iter().any(|c| c.tag.contains("+FLD-B")),
        "{:?}",
        point.causes
    );
    // The window shows it, and a reset of the plant forgets it.
    d.frame();
    d.app.wb.live.alarms.reset();
    let entries: Vec<String> = d
        .app
        .wb
        .live
        .alarms
        .log
        .entries()
        .iter()
        .map(|e| format!("{e:?}"))
        .collect();
    assert!(entries.is_empty(), "{entries:#?}");
}
