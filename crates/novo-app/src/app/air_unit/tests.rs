//! The drawn control of a generated ventilation unit, run by its air.

use novo_examples::lineup::{Heater, VentilationInput};
use novo_examples::pumping::air_unit::Watch;

use super::{AirUnit, advance};
use crate::app::gate1_tests::Drive;

/// The generated unit open, with the air running.
fn unit(heater: Heater, vfd: bool) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let input = VentilationInput {
        heater,
        vfd,
        ..VentilationInput::default()
    };
    d.app.new_ventilation_unit(&input);
    d.frame();
    d.app.toggle_air_unit();
    d.frame();
    assert!(d.app.wb.live.on, "the live view starts with it");
    (dir, d)
}

/// Puts a contact of a cabinet device in or out by hand.
fn hand(d: &mut Drive, code: &str, key: &str) {
    let project = d.app.backend.document().unwrap().project();
    let symbol = project
        .symbols()
        .find(|s| {
            s.symbol.0.contains(key)
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string() == format!("=AH+CAB-{code}"))
        })
        .unwrap_or_else(|| panic!("no {key} of {code}"))
        .id;
    let closed = d.app.wb.live.poles.is_closed(symbol, 0);
    d.app.wb.live.poles.set(symbol, 0, !closed);
}

fn air(d: &mut Drive) -> &mut AirUnit {
    match &mut d.app.wb.sim_windows.air_unit.bound {
        Some(Ok(b)) => &mut b.unit,
        Some(Err(why)) => panic!("{why}"),
        None => panic!("not bound"),
    }
}

/// Runs the air and the circuit, at the same pace.
fn seconds(d: &mut Drive, seconds: f64) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    let state = &mut app.wb.sim_windows.air_unit;
    // Ten frames of 0.1 s of air to one second of the circuit's timers.
    state.factor = 1;
    for _ in 0..seconds as usize {
        assert!(advance(
            &mut app.wb.sim_windows.air_unit,
            &mut app.wb.live,
            project,
            0.1
        ));
        app.wb.live.solved(project, 1.0);
    }
}

/// Both fans in service, reset the release and switch the unit on.
fn start(d: &mut Drive) {
    hand(d, "S111", "selector");
    hand(d, "S121", "selector");
    seconds(d, 5.0);
    hand(d, "S91", "pushbutton");
    seconds(d, 2.0);
    hand(d, "S91", "pushbutton");
    hand(d, "S90", "selector");
}

#[test]
fn the_unit_starts_in_order_and_holds_its_temperature() {
    for vfd in [false, true] {
        let (_dir, mut d) = unit(Heater::WaterCoil, vfd);
        start(&mut d);
        seconds(&mut d, 30.0);
        let u = air(&mut d);
        assert!(u.dampers[0] > 0.3 && u.dampers[0] < 0.9);
        assert_eq!(u.fans, [0.0; 2], "the fans wait for the dampers");
        seconds(&mut d, 60.0);
        assert!(air(&mut d).holds(Watch::Airflow));
        seconds(&mut d, 600.0);
        // From then on the thermostat keeps it near the set point, with the valve in and out.
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for _ in 0..60 {
            seconds(&mut d, 10.0);
            let c = air(&mut d).supply_c;
            (low, high) = (low.min(c), high.max(c));
        }
        assert!(low > 17.0 && high < 23.0, "{low:.1} to {high:.1}");
        assert!(high - low > 0.5, "an on/off valve: it swings");
    }
}

#[test]
fn without_hot_water_and_extract_the_frost_release_stops_the_fans() {
    let (_dir, mut d) = unit(Heater::WaterCoil, true);
    start(&mut d);
    seconds(&mut d, 400.0);
    air(&mut d).hot_water = false;
    seconds(&mut d, 300.0);
    assert!(
        air(&mut d).fans[0] > 0.9,
        "the heat recovery alone is no frost"
    );
    air(&mut d).outdoor_c = -25.0;
    air(&mut d).spec.recovery = 0.0;
    seconds(&mut d, 200.0);
    let u = air(&mut d);
    assert!(u.fans[0] < 0.05, "stopped: {:?}", u.fans);
    assert!(u.valve > 0.9, "and the valve opens on frost");
    // Warm again does not restart it: the release is latched until the reset.
    air(&mut d).outdoor_c = 15.0;
    air(&mut d).hot_water = true;
    seconds(&mut d, 900.0);
    let u = air(&mut d);
    assert!(u.holds(Watch::NoFrost) && u.fans[0] < 0.05);
}

#[test]
fn the_electric_stages_share_the_work_and_the_fans_run_on() {
    let (_dir, mut d) = unit(Heater::Electric { stages: 2 }, false);
    start(&mut d);
    seconds(&mut d, 700.0);
    let u = air(&mut d);
    assert!(!u.holds(Watch::Overheat));
    assert!((17.0..23.0).contains(&u.supply_c), "{}", u.supply_c);
    hand(&mut d, "S90", "selector");
    seconds(&mut d, 60.0);
    let u = air(&mut d);
    assert!(u.fans[0] > 0.9, "the fans carry the heat away");
    assert!(u.heat_kw < 0.5);
    seconds(&mut d, 120.0);
    assert!(air(&mut d).fans[0] < 0.05, "then they stop");
}

#[test]
fn a_closing_fire_damper_stops_the_unit() {
    let (_dir, mut d) = unit(Heater::None, false);
    start(&mut d);
    seconds(&mut d, 200.0);
    assert!(air(&mut d).fans[0] > 0.9);
    air(&mut d).fire_damper_open = false;
    seconds(&mut d, 60.0);
    assert!(air(&mut d).fans[0] < 0.05);
}

/// Every device of every variant that the air should move or work is found.
#[test]
fn every_variant_is_bound_completely() {
    for (heater, drives, watches) in [
        (Heater::None, 4, 7),
        (Heater::WaterCoil, 5, 8),
        (Heater::Electric { stages: 3 }, 7, 11),
    ] {
        let (_dir, d) = unit(heater, true);
        let Some(Ok(b)) = &d.app.wb.sim_windows.air_unit.bound else {
            panic!("not bound")
        };
        assert_eq!(
            (b.parts.len(), b.sensors.len()),
            (drives, watches),
            "{heater:?}"
        );
    }
}
