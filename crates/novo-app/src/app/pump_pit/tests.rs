//! The drawn control of a generated pump station, run by the water alone.

use novo_core::{DeviceTag, Value};
use novo_examples::lineup::PumpStationInput;
use novo_examples::pumping::pit::{Float, PUMP_KEY, Trouble};

use super::Bound;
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
        Some(Ok(plants)) => &plants[0].process,
        Some(Err(why)) => panic!("{why}"),
        None => panic!("not bound"),
    }
}

/// Runs the water and the circuit for this many minutes of water time, at 6 s a step.
fn minutes(d: &mut Drive, minutes: f64) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    for _ in 0..(minutes * 10.0) as usize {
        assert!(
            app.wb
                .sim_windows
                .pump_pit
                .advance(&mut app.wb.live, project, 6.0)
        );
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
    if let Some(Ok(plants)) = &mut d.app.wb.sim_windows.pump_pit.bound {
        let b = &mut plants[0].process;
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
    if let Some(Ok(plants)) = &mut d.app.wb.sim_windows.pump_pit.bound {
        let b = &mut plants[0].process;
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

/// Two stations that the Factory builder put under a structure of their own: each has its own water,
/// worked by its own floats and pumps.
#[test]
fn stations_of_one_site_run_side_by_side() {
    let dir = tempfile::tempdir().unwrap();
    let mut source = Drive::new(&dir.path().join("station"));
    source.app.new_pump_station(&PumpStationInput::default());
    let station = source.app.backend.document().unwrap().project().clone();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_project();
    for place in ["=H1", "=H2"] {
        d.app
            .backend
            .document_mut()
            .unwrap()
            .transact("Append", |tx| {
                novo_workflow::append::append_project(
                    tx,
                    &station,
                    &DeviceTag::parse(place).unwrap(),
                )
            })
            .unwrap();
    }
    d.app.toggle_pump_pit();
    d.frame();
    d.app.wb.live.cogs.allow_pending_for_test();
    let plants = |d: &Drive| match &d.app.wb.sim_windows.pump_pit.bound {
        Some(Ok(plants)) => plants
            .iter()
            .map(|p| {
                (
                    p.place.clone(),
                    p.process.pit.level_m,
                    p.process.pumps.len(),
                )
            })
            .collect::<Vec<_>>(),
        _ => panic!("not bound"),
    };
    let before = plants(&d);
    assert_eq!(before.len(), 2);
    assert_eq!((before[0].0.as_str(), before[1].0.as_str()), ("=H1", "=H2"));
    assert_eq!((before[0].2, before[1].2), (2, 2));
    // Only the second one gets water.
    if let Some(Ok(plants)) = &mut d.app.wb.sim_windows.pump_pit.bound {
        plants[0].process.pit.inflow_m3h = 0.0;
        plants[1].process.pit.inflow_m3h = 10.0;
    }
    minutes(&mut d, 5.0);
    let after = plants(&d);
    assert_eq!(after[0].1, before[0].1);
    assert!(after[1].1 > before[1].1 + 0.01, "{before:?} {after:?}");
}

/// The motor protection runs on the same clock as the water: sped up, the jammed pump trips before
/// the pit runs over.
#[test]
fn sped_up_time_reaches_the_breaker_too() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled.novo"));
    station(&mut d, &PumpStationInput::default());
    automatic(&mut d, 2);
    d.app.wb.sim_windows.pump_pit.shown_for_test().pit.pumps[0].trouble = Trouble::Jammed;
    minutes(&mut d, 5.0);
    d.app.wb.sim_windows.process.set_factor_for_test(60.0);
    frames(&mut d, 240);
    let guards = &d.app.wb.live.protect.bench.guards;
    assert_eq!(guards.iter().filter(|g| g.tripped.is_some()).count(), 1);
    assert_eq!(bound(&d).pit.overflow_m3, 0.0);
    let log = &d.app.wb.live.alarms.log;
    // At the current of a jammed rotor a motor breaker needs seconds, not minutes. The five
    // minutes before pass without the protection, so its clock starts with the frames.
    let trip = log.entries().iter().find(|e| e.tag == "=PS+CAB-Q11");
    assert!(trip.is_some_and(|e| e.came_s < 30.0), "{:?}", log.entries());
}

/// Draws this many frames: the motor protection only runs with them.
fn frames(d: &mut Drive, n: usize) {
    for _ in 0..n {
        d.frame();
    }
}

#[test]
fn a_jammed_pump_trips_its_breaker_and_the_other_one_takes_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled.novo"));
    station(&mut d, &PumpStationInput::default());
    automatic(&mut d, 2);
    d.app.wb.sim_windows.pump_pit.shown_for_test().pit.pumps[0].trouble = Trouble::Jammed;
    // The pit fills to the start float; then the first motor stands under voltage.
    minutes(&mut d, 8.0);
    frames(&mut d, 1500);
    let live = &d.app.wb.live;
    let tripped: Vec<&str> = live
        .protect
        .bench
        .guards
        .iter()
        .filter(|g| g.tripped.is_some())
        .map(|g| g.tag.as_str())
        .collect();
    assert_eq!(tripped, ["=PS+CAB-Q11"]);
    minutes(&mut d, 30.0);
    let pit = &bound(&d).pit;
    assert_eq!(pit.pumps[0].starts.len(), 0, "it never turned");
    assert!(pit.pumps[1].starts.len() > 1, "{:?}", pit.pumps[1].starts);
    // Closing the window takes the starting current off the motor again; the trip stays.
    assert_eq!(d.app.wb.live.defects.count(), 2);
    d.app.toggle_pump_pit();
    d.frame();
    assert_eq!(d.app.wb.live.defects.count(), 1);
}

#[test]
fn a_jammed_pump_leaves_no_overload_behind_when_the_plant_is_not_carried_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled.novo"));
    station(&mut d, &PumpStationInput::default());
    automatic(&mut d, 2);
    d.app.wb.sim_windows.pump_pit.shown_for_test().pit.pumps[0].trouble = Trouble::Jammed;
    minutes(&mut d, 8.0);
    frames(&mut d, 1500);
    let jammed = d.app.wb.live.defects.count();
    assert!(jammed >= 1, "the jam is on the motor");
    // The pit's sizes change (a new curve, a new pump count, or the plant is no longer readable): the old plant is
    // not carried on, and what it put on the motor goes with it.
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Pit sizes", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    super::PIT_KEY.to_owned(),
                    novo_core::Value::Text("unreadable".into()),
                );
            })
        })
        .unwrap();
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    let window = &mut app.wb.sim_windows.pump_pit;
    window.advance(&mut app.wb.live, project, 1.0);
    assert_eq!(
        app.wb.live.defects.count(),
        jammed - 1,
        "the overload stays on the motor"
    );
}

#[test]
fn a_hanging_stop_float_is_caught_by_the_dry_run_float() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled.novo"));
    station(&mut d, &PumpStationInput::default());
    automatic(&mut d, 2);
    let b = d.app.wb.sim_windows.pump_pit.shown_for_test();
    b.pit.stuck[Float::Stop as usize] = Some(true);
    minutes(&mut d, 60.0);
    let pit = &bound(&d).pit;
    // The pump goes on below the stop level, and the dry-run relay takes it off above its inlet.
    assert!(pit.pumps.iter().any(|p| p.starts.len() > 1));
    assert!(pit.pumps.iter().all(|p| p.dry_s == 0.0), "{:?}", pit.pumps);
    assert!(pit.level_m < pit.spec.stop_m, "{}", pit.level_m);
}

#[test]
fn a_hidden_fault_is_one_thing_that_shows_and_stays_out_of_the_cards() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled.novo"));
    station(&mut d, &PumpStationInput::default());
    let b = d.app.wb.sim_windows.pump_pit.shown_for_test();
    let mut names = std::collections::BTreeSet::new();
    for pick in 0..40 {
        let (faults, mut plant) = b.breakable();
        names.insert(faults.hide_for_test(&mut plant, pick));
        let broken = b
            .pit
            .pumps
            .iter()
            .filter(|p| p.trouble != Trouble::None)
            .count()
            + b.pit.stuck.iter().flatten().count();
        assert_eq!(broken, 1);
    }
    // Four faults on each of two pumps, and the floats without the two that show nothing.
    assert_eq!(names.len(), 8 + 6, "{names:?}");
    // Pick 2 jams the first pump: the Defects card has it without its name.
    let (faults, mut plant) = b.breakable();
    assert_eq!(faults.hide_for_test(&mut plant, 2), "-M11: jammed impeller");
    frames(&mut d, 3);
    let (count, label) = d.app.wb.live.defects.summary().unwrap();
    assert_eq!((count, label.as_str()), (1, "hidden fault"));
}

#[test]
fn a_monitored_pump_stops_when_its_winding_is_hot_and_only_warns_of_a_leak() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let input = PumpStationInput {
        monitoring: true,
        ..PumpStationInput::default()
    };
    station(&mut d, &input);
    automatic(&mut d, 2);
    assert_eq!(bound(&d).watches.len(), 4);
    let energised = |d: &mut Drive, tag: &str| {
        let project = d.app.backend.document().unwrap().project().clone();
        let coils = d.app.wb.live.energized_coils(&project);
        coils.iter().any(|c| {
            project
                .symbol(*c)
                .and_then(|s| project.device(s.device()?))
                .is_some_and(|x| x.tag.to_string() == tag)
        })
    };
    let pit = &mut d.app.wb.sim_windows.pump_pit.shown_for_test().pit;
    pit.pumps[0].trouble = Trouble::Crust;
    pit.pumps[1].trouble = Trouble::SealLeak;
    // A wet day: every run is long. Crusted over, the first pump gets hot; then the second does it all.
    pit.inflow_m3h = 0.9 * input.flow_m3h;
    let mut hot = false;
    for _ in 0..80 {
        minutes(&mut d, 5.0);
        if bound(&d).pit.pumps[0].hot {
            hot = true;
            break;
        }
    }
    assert!(hot, "{}", bound(&d).pit.pumps[0].winding_rise_k);
    minutes(&mut d, 0.2);
    assert!(!energised(&mut d, "=PS+CAB-K21") && energised(&mut d, "=PS+CAB-K22"));
    let before = bound(&d).pit.pumps[0].starts.len();
    minutes(&mut d, 15.0);
    let pit = &bound(&d).pit;
    assert_eq!(pit.pumps[0].starts.len(), before);
    assert!(pit.pumps[1].starts.len() > 1 && pit.overflow_m3 == 0.0);
    // The leak only lights its lamp: that pump is the one that works.
    assert!(energised(&mut d, "=PS+CAB-K31") && !energised(&mut d, "=PS+CAB-K32"));
}
