//! The drawn control of a generated booster set, run by the pressure alone.

use novo_examples::lineup::{Control, PumpStationInput};
use novo_examples::pumping::booster::Watch;
use novo_examples::pumping::duty::Scheme;

use super::Bound;
use crate::app::gate1_tests::Drive;

/// Two duty pumps and a standby between 3 and 4.5 bar, on automatic, with the water running.
fn set() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_pump_station(&PumpStationInput {
        flow_m3h: 24.0,
        control: Control::Pressure {
            cut_in_bar: 3.0,
            cut_out_bar: 4.5,
        },
        scheme: Scheme {
            duty: 2,
            standby: 1,
        },
        ..PumpStationInput::default()
    });
    d.frame();
    d.app.toggle_booster_set();
    d.frame();
    assert!(d.app.wb.live.on, "the live view starts with it");
    d.app.wb.live.cogs.allow_pending_for_test();
    d.reset_and_start();
    for n in 1..=3 {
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
    d.app.wb.sim_windows.booster_set.shown_for_test()
}

/// Runs the water and the circuit a second at a time; gives the lowest and highest pressure.
fn minutes(d: &mut Drive, minutes: usize) -> (f64, f64) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    let (mut low, mut high) = (f64::MAX, 0.0f64);
    for _ in 0..minutes * 60 {
        let window = &mut app.wb.sim_windows.booster_set;
        assert!(window.advance(&mut app.wb.live, project, 1.0));
        app.wb.live.solved(project, 1.0);
        let bar = app
            .wb
            .sim_windows
            .booster_set
            .shown_for_test()
            .set
            .pressure_bar;
        low = low.min(bar);
        high = high.max(bar);
    }
    (low, high)
}

#[test]
fn the_pressure_starts_and_stops_the_pumps_in_turn() {
    let (_dir, mut d) = set();
    let b = bound(&mut d);
    assert_eq!((b.pumps.len(), b.switches.len()), (3, 4));
    minutes(&mut d, 10);
    let (low, high) = minutes(&mut d, 60);
    assert!((2.75..3.0).contains(&low), "{low}");
    assert!((4.4..4.8).contains(&high), "{high}");
    let set = &bound(&mut d).set;
    // The worst demand for one pump: about the starts the vessel was sized for, shared by all.
    assert!(
        (5..=13).contains(&set.starts_last_hour()),
        "{}",
        set.starts_last_hour()
    );
    let each: Vec<usize> = set.pumps.iter().map(|p| p.starts.len()).collect();
    assert!(each.iter().all(|n| n.abs_diff(each[0]) <= 1), "{each:?}");
}

#[test]
fn more_use_brings_the_second_pump_and_the_standby_waits() {
    let (_dir, mut d) = set();
    minutes(&mut d, 10);
    let design = bound(&mut d).set.spec.pump_flow_m3h;
    bound(&mut d).set.demand_m3h = 2.3 * design;
    let mut most = 0;
    for _ in 0..20 {
        minutes(&mut d, 1);
        let set = &bound(&mut d).set;
        most = most.max(set.pumps.iter().filter(|p| p.speed > 0.0).count());
    }
    assert_eq!(most, 2);
}

#[test]
fn a_vessel_without_air_makes_the_pumps_hunt() {
    let (_dir, mut d) = set();
    bound(&mut d).set.air_lost = true;
    minutes(&mut d, 30);
    let set = &bound(&mut d).set;
    assert!(set.starts_last_hour() > 60, "{}", set.starts_last_hour());
}

#[test]
fn without_water_at_the_inlet_the_drawing_stops_the_pumps() {
    let (_dir, mut d) = set();
    minutes(&mut d, 3);
    bound(&mut d).set.inlet_water = false;
    minutes(&mut d, 5);
    let set = &bound(&mut d).set;
    assert!(!set.holds(Watch::Inlet));
    assert!(set.pumps.iter().all(|p| p.speed == 0.0 && p.dry_s <= 3.0));
    // Back again: the pumps go on.
    bound(&mut d).set.inlet_water = true;
    minutes(&mut d, 3);
    assert!(bound(&mut d).set.pressure_bar > 2.0);
}

#[test]
fn the_recorder_draws_the_pressure_beside_the_contacts() {
    let (_dir, mut d) = set();
    d.app.wb.live.recorder.open = true;
    for _ in 0..120 {
        d.frame();
    }
    let mut diagram = d.app.wb.live.recorder.rec.diagram(|_| true, |_| false).0;
    d.app
        .wb
        .live
        .recorder
        .rec
        .add_values(&mut diagram, |_| true);
    let pressure = diagram
        .analog
        .iter()
        .find(|t| t.name == "pressure")
        .expect("the pressure");
    assert_eq!(pressure.unit, "bar");
    assert!(pressure.v.len() > 1);
    assert!(novo_sim::recorder::to_csv(&diagram).starts_with("time_s,"));
    assert!(novo_sim::recorder::to_csv(&diagram).contains("pressure (bar)"));
}
