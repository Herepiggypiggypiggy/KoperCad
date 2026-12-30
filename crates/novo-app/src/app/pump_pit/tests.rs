//! The drawn control of a generated pump station, run by the water alone.

use novo_core::{DeviceTag, Value};
use novo_examples::lineup::PumpStationInput;
use novo_examples::pumping::pit::PUMP_KEY;

use super::{Bound, advance};
use crate::app::gate1_tests::Drive;

fn station(d: &mut Drive, input: &PumpStationInput) {
    d.app.new_pump_station(input);
    d.frame();
    d.app.toggle_pump_pit();
    d.frame();
    assert!(d.app.wb.live.on, "the live view starts with it");
    d.app.wb.live.cogs.allow_pending_for_test();
}

/// Puts the switch of every pump on automatic.
fn automatic(d: &mut Drive, pumps: usize) {
    d.reset_and_start();
    for n in 1..=pumps {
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
}

fn bound(d: &Drive) -> &Bound {
    match &d.app.wb.sim_windows.pump_pit.bound {
        Some(Ok(b)) => b,
        Some(Err(why)) => panic!("{why}"),
        None => panic!("not bound"),
    }
}

/// Runs the water and the circuit for this many minutes of water time, at 6 s a step.
fn minutes(d: &mut Drive, minutes: f64) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    for _ in 0..(minutes * 10.0) as usize {
        assert!(advance(
            &mut app.wb.sim_windows.pump_pit,
            &mut app.wb.live,
            project,
            6.0
        ));
        app.wb.live.solved(project, 0.1);
    }
}

#[test]
fn the_window_says_to_reset_and_start_until_the_run_latch_is_in() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    station(&mut d, &PumpStationInput::default());
    let waits = |d: &Drive| {
        let project = d.app.backend.document().unwrap().project();
        crate::app::process_sim::waits_for_start(&d.app.wb.live, project)
    };
    d.frame();
    assert!(waits(&d));
    d.reset_and_start();
    assert!(!waits(&d));
}

#[test]
fn the_water_starts_and_stops_the_pumps_in_turn() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    station(&mut d, &PumpStationInput::default());
    let b = bound(&d);
    assert_eq!((b.pumps.len(), b.floats.len()), (2, 4));
    automatic(&mut d, 2);
    minutes(&mut d, 60.0);
    let pit = &bound(&d).pit;
    let starts: Vec<usize> = (0..2).map(|i| pit.pumps[i].starts.len()).collect();
    // Half the pump flow runs in: about ten starts an hour by the sizing, shared by two pumps.
    let total: usize = starts.iter().sum();
    assert!((7..=11).contains(&total), "{starts:?}");
    assert!(starts[0].abs_diff(starts[1]) <= 1, "in turn: {starts:?}");
    assert_eq!(pit.overflow_m3, 0.0);
    assert_eq!(pit.pumps[0].dry_s + pit.pumps[1].dry_s, 0.0);
    let top = bound(&d).trend.values().fold(0.0, f64::max);
    assert!(top < pit.spec.high_m, "the high float stays down: {top}");
}

/// Two duty pumps and a standby: the second duty pump runs once the high float comes up.
#[test]
fn more_water_than_one_pump_takes_calls_the_second() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let mut input = PumpStationInput::default();
    (input.scheme.duty, input.scheme.standby) = (2, 1);
    station(&mut d, &input);
    automatic(&mut d, 3);
    if let Some(Ok(b)) = &mut d.app.wb.sim_windows.pump_pit.bound {
        b.pit.inflow_m3h = 0.9 * input.flow_m3h;
    }
    let (mut most, mut one_below_high) = (0, false);
    for _ in 0..400 {
        minutes(&mut d, 0.1);
        let pit = &bound(&d).pit;
        let run = pit.pumps.iter().filter(|p| p.speed > 0.0).count();
        one_below_high |= most == 0 && run == 1 && pit.level_m < pit.spec.high_m;
        most = most.max(run);
    }
    assert!(one_below_high, "one pump starts first");
    assert_eq!(most, 2, "then the second, and the standby stays off");
    assert_eq!(bound(&d).pit.overflow_m3, 0.0);
}

/// One duty pump and a standby: the standby is no second duty pump, so more water than the station
/// is made for runs over with the high float up.
#[test]
fn more_water_than_the_station_is_made_for_runs_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    station(&mut d, &PumpStationInput::default());
    automatic(&mut d, 2);
    if let Some(Ok(b)) = &mut d.app.wb.sim_windows.pump_pit.bound {
        b.pit.inflow_m3h = 50.0;
    }
    minutes(&mut d, 30.0);
    let pit = &bound(&d).pit;
    assert!(pit.is_up(super::Float::High) && pit.overflow_m3 > 0.0);
    assert_eq!(pit.pumps.iter().filter(|p| p.speed > 0.0).count(), 1);
}

/// Motors on frequency drives run from the drive's output, and count as running too.
#[test]
fn a_station_on_drives_pumps_as_well() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let input = PumpStationInput {
        vfd: true,
        ..PumpStationInput::default()
    };
    station(&mut d, &input);
    automatic(&mut d, 2);
    minutes(&mut d, 30.0);
    let pit = &bound(&d).pit;
    assert!(pit.pumps.iter().all(|p| !p.starts.is_empty()));
    assert_eq!(pit.overflow_m3, 0.0);
}

#[test]
fn pumps_that_are_off_let_the_pit_run_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    station(&mut d, &PumpStationInput::default());
    minutes(&mut d, 15.0);
    let pit = &bound(&d).pit;
    assert!(pit.overflow_m3 > 0.0 && pit.pumped_m3 == 0.0);
    assert_eq!(pit.level_m, pit.spec.height_m);
}

/// The devices are found by what they are in the pit, not by their tags.
#[test]
fn a_renamed_pump_stays_in_the_pit() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    station(&mut d, &PumpStationInput::default());
    let doc = d.app.backend.document_mut().unwrap();
    let motor = doc
        .project()
        .devices()
        .find(|x| matches!(x.properties.get(PUMP_KEY), Some(Value::Text(_))))
        .unwrap()
        .id;
    doc.transact("Rename", |tx| {
        tx.update::<novo_core::Device>(motor, |x| x.tag = DeviceTag::parse("=PS+FLD-M99").unwrap())
    })
    .unwrap();
    d.frame();
    d.frame();
    assert!(bound(&d).pumps.iter().any(|p| p.tag == "=PS+FLD-M99"));
}

#[test]
fn a_project_without_a_pit_says_where_one_comes_from() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_project();
    d.frame();
    d.app.toggle_pump_pit();
    d.frame();
    let state = &d.app.wb.sim_windows.pump_pit;
    assert!(state.open && !state.running);
    let Some(Err(why)) = &state.bound else {
        panic!("no pit here")
    };
    assert!(why.contains("Process and pumping kit"), "{why}");
}
