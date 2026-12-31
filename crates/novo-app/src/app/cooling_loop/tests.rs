//! The drawn control of a generated cooling water station, run by the temperature alone.

use novo_examples::lineup::{Control, PumpStationInput};
use novo_examples::pumping::cooling::Watch;
use novo_examples::pumping::hydraulics::System;

use super::{Bound, too_warm};
use crate::app::gate1_tests::Drive;

/// 300 kW between 26 and 30 degrees, one duty pump and a standby on automatic, the water running.
fn station() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let defaults = PumpStationInput::default();
    d.app.new_pump_station(&PumpStationInput {
        flow_m3h: 60.0,
        control: Control::Cooling {
            load_kw: 300.0,
            start_c: 30.0,
            stop_c: 26.0,
            wet_bulb_c: 21.0,
        },
        system: System {
            static_head_m: 7.0,
            length_m: 40.0,
            diameter_mm: 125.0,
            ..defaults.system.clone()
        },
        starts_per_hour: 6.0,
        ..defaults
    });
    d.frame();
    d.app.toggle_cooling_loop();
    d.frame();
    assert!(d.app.wb.live.on, "the live view starts with it");
    d.app.wb.live.cogs.allow_pending_for_test();
    d.reset_and_start();
    for n in 1..=2 {
        let project = d.app.backend.document().unwrap().project();
        let tag = format!("=PS+CAB-S1{n}2");
        let switch = project
            .symbols()
            .find(|s| {
                s.symbol.0.contains("selector_no")
                    && s.device()
                        .and_then(|id| project.device(id))
                        .is_some_and(|x| x.tag.to_string() == tag)
            })
            .expect("the automatic switch")
            .id;
        d.app.live_pole_clicked(switch, 0, true);
        d.frame();
    }
    (dir, d)
}

fn bound(d: &mut Drive) -> &mut Bound {
    d.app.wb.sim_windows.cooling_loop.shown_for_test()
}

/// Runs the water and the circuit a second at a time; gives the lowest and highest temperature.
fn minutes(d: &mut Drive, minutes: usize) -> (f64, f64) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    let (mut low, mut high) = (f64::MAX, 0.0f64);
    for _ in 0..minutes * 60 {
        let window = &mut app.wb.sim_windows.cooling_loop;
        assert!(window.advance(&mut app.wb.live, project, 1.0));
        app.wb.live.solved(project, 1.0);
        let now = &app.wb.sim_windows.cooling_loop.shown_for_test().station;
        low = low.min(now.temp_c);
        high = high.max(now.temp_c);
    }
    (low, high)
}

#[test]
fn the_temperature_starts_and_stops_the_pumps_in_turn() {
    let (_dir, mut d) = station();
    let b = bound(&mut d);
    assert_eq!((b.pumps.len(), b.switches.len()), (2, 4));
    let (low, high) = minutes(&mut d, 120);
    assert!((25.0..26.1).contains(&low), "{low}");
    assert!((29.9..30.5).contains(&high), "{high}");
    let s = &bound(&mut d).station;
    assert!((2..=8).contains(&s.starts_last_hour()));
    let each: Vec<usize> = s.pumps.iter().map(|p| p.starts.len()).collect();
    assert!(each[0] > 0 && each[0].abs_diff(each[1]) <= 1, "{each:?}");
}

#[test]
fn a_standing_fan_brings_the_alarm_and_make_up_water_keeps_the_pumps_wet() {
    let (_dir, mut d) = station();
    let s = &mut bound(&mut d).station;
    s.load_kw = 300.0;
    s.fan = false;
    minutes(&mut d, 60);
    let s = &bound(&mut d).station;
    assert!(s.holds(Watch::High) && s.temp_c > 32.0, "{}", s.temp_c);
    assert!(s.filled() > 0.99);
    // The basin empty: the drawing stops the pumps.
    bound(&mut d).station.water_m3 *= 0.2;
    bound(&mut d).station.make_up = false;
    minutes(&mut d, 1);
    let s = &bound(&mut d).station;
    assert!(!s.holds(Watch::Basin));
    assert!(s.pumps.iter().all(|p| p.speed == 0.0));
}

/// The window draws, with every hint it can give.
#[test]
fn the_window_says_why_the_water_is_too_warm() {
    let (_dir, mut d) = station();
    let s = &mut bound(&mut d).station;
    s.temp_c = 40.0;
    s.fan = false;
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(too_warm(bound(&mut d)), Some("the tower fan stands still"));
    let s = &mut bound(&mut d).station;
    (s.fan, s.wet_bulb_c) = (true, 28.0);
    let why = too_warm(bound(&mut d)).unwrap();
    assert!(why.contains("damper"), "{why}");
    bound(&mut d).station.temp_c = 28.0;
    assert_eq!(too_warm(bound(&mut d)), None);
}
