//! The drawn sequence of a generated water treatment plant, run by its water.

use novo_examples::lineup::WaterTreatmentInput;
use novo_examples::pumping::filter::{Filter, Watch};

use crate::app::gate1_tests::Drive;

/// The generated plant open, with the water running.
fn plant(input: &WaterTreatmentInput) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_water_treatment(input);
    d.frame();
    d.app.toggle_filter_plant();
    d.frame();
    assert!(d.app.wb.live.on, "the live view starts with it");
    d.app.wb.live.cogs.allow_pending_for_test();
    (dir, d)
}

/// Works a switch of the cabinet by hand.
fn hand(d: &mut Drive, code: &str, key: &str) {
    let project = d.app.backend.document().unwrap().project();
    let symbol = project
        .symbols()
        .find(|s| {
            s.symbol.0.contains(key)
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string() == format!("=WT+CAB-{code}"))
        })
        .unwrap_or_else(|| panic!("no {key} of {code}"))
        .id;
    let closed = d.app.wb.live.poles.is_closed(symbol, 0);
    d.app.wb.live.poles.set(symbol, 0, !closed);
}

fn water(d: &mut Drive) -> &mut Filter {
    match &mut d.app.wb.sim_windows.filter_plant.bound {
        Some(Ok(b)) => &mut b.plant,
        Some(Err(why)) => panic!("{why}"),
        None => panic!("not bound"),
    }
}

/// Runs the water and the circuit as the live view does, frames of 0.1 s at 10x.
fn seconds(d: &mut Drive, seconds: f64) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    app.wb.sim_windows.process.set_factor_for_test(10.0);
    for _ in 0..seconds as usize {
        let step = crate::app::process_sim::advance(
            &mut app.wb.sim_windows,
            &mut app.wb.live,
            project,
            0.1,
            false,
        );
        assert_eq!(step, 1.0);
        app.wb.live.solved(project, step);
    }
}

/// The pumps on automatic and the plant on.
fn start(d: &mut Drive, pumps: usize) {
    d.reset_and_start();
    for n in 1..=pumps {
        hand(d, &format!("S1{n}2"), "selector_no");
    }
    hand(d, "S90", "selector_no");
}

#[test]
fn a_dirty_filter_is_washed_and_goes_back_into_service() {
    let (_dir, mut d) = plant(&WaterTreatmentInput::default());
    start(&mut d, 3);
    seconds(&mut d, 30.0);
    assert!(water(&mut d).lamp_s > 20.0, "the lamp warms up");
    assert_eq!(water(&mut d).flow_m3h, 0.0, "no water before it is ready");
    seconds(&mut d, 60.0);
    let w = water(&mut d);
    assert_eq!(w.flow_m3h, 20.0);
    assert!((w.dose_mg_l(0) - 2.0).abs() < 1e-6 && (w.dose_mg_l(1) - 2.0).abs() < 1e-6);
    // 100 mg/l at 20 m3/h is 2 kg/h: the last per cent of 4 kg takes about a minute.
    w.raw_mg_l = 100.0;
    w.set_load(0.99);
    let (mut washed, mut rinsed, mut together) = (0.0, 0.0, false);
    for _ in 0..600 {
        seconds(&mut d, 1.0);
        let w = water(&mut d);
        washed += f64::from(u8::from(w.wash_m3h > 0.0));
        rinsed += f64::from(u8::from(w.rinsing));
        together |= w.wash_m3h > 0.0 && w.flow_m3h > 0.0;
    }
    assert!((175.0..=190.0).contains(&washed), "3 min of it: {washed}");
    assert!((115.0..=130.0).contains(&rinsed), "2 min of it: {rinsed}");
    let w = water(&mut d);
    assert!(!together && w.blocked_s < 6.0);
    assert_eq!((w.backwashes, w.flow_m3h, w.rinsing), (1, 20.0, false));
    assert!(w.load() < 0.1, "{}", w.load());
}

/// A backwash that does not lift the bed leaves it dirty: the controller reports it after the rinse
/// and does not wash again and again.
#[test]
fn a_weak_backwash_ends_in_a_fault() {
    let (_dir, mut d) = plant(&WaterTreatmentInput::default());
    start(&mut d, 3);
    seconds(&mut d, 90.0);
    let w = water(&mut d);
    w.wash_share = 0.3;
    // So dirty that what such a backwash takes out does not bring it below the switch.
    w.set_load(1.5);
    seconds(&mut d, 1200.0);
    let w = water(&mut d);
    assert_eq!(w.backwashes, 1);
    assert!(w.holds(Watch::FilterDirty) && w.load() > 1.2);
    let project = d.app.backend.document().unwrap().project();
    let lamp = project
        .symbols()
        .find(|s| {
            s.symbol.0 == "iec/signalling/lamp_red"
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string().ends_with("-H90"))
        })
        .expect("the fault lamp")
        .id;
    assert!(d.app.wb.live.is_fed(lamp, 0, 1), "the fault lamp is lit");
}

#[test]
fn without_raw_water_or_lamp_the_water_stops() {
    let (_dir, mut d) = plant(&WaterTreatmentInput::default());
    start(&mut d, 3);
    seconds(&mut d, 90.0);
    assert!(water(&mut d).flow_m3h > 0.0);
    water(&mut d).lamp_ok = false;
    seconds(&mut d, 20.0);
    assert_eq!(water(&mut d).valves[0], 0.0, "no water without UV");
    water(&mut d).lamp_ok = true;
    water(&mut d).raw_water = false;
    seconds(&mut d, 20.0);
    let w = water(&mut d);
    assert!(!w.holds(Watch::RawPressure));
    assert_eq!((w.valves, w.lamp_s), ([0.0; 3], 0.0));
}

#[test]
fn an_empty_tank_stops_the_dosing_but_not_the_water() {
    let (_dir, mut d) = plant(&WaterTreatmentInput::default());
    start(&mut d, 3);
    seconds(&mut d, 90.0);
    water(&mut d).tank_l = 3.0;
    seconds(&mut d, 10.0);
    let w = water(&mut d);
    assert_eq!(w.dosing_lph, [0.0; 2]);
    assert!(w.flow_m3h > 0.0 && w.tank_l > 0.0, "{}", w.tank_l);
}

/// Every device of every variant that the water should move or work is found.
#[test]
fn every_variant_is_bound_completely() {
    let full = WaterTreatmentInput::default();
    let bare = WaterTreatmentInput {
        dosing: Vec::new(),
        uv: None,
        ..full.clone()
    };
    for (input, drives, watches) in [(full, 7, 4), (bare, 4, 2)] {
        let (_dir, mut d) = plant(&input);
        let Some(Ok(b)) = &d.app.wb.sim_windows.filter_plant.bound else {
            panic!("not bound")
        };
        assert_eq!((b.parts.len(), b.sensors.len()), (drives, watches));
        start(&mut d, 1 + input.dosing.len());
        seconds(&mut d, 90.0);
        assert!(water(&mut d).flow_m3h > 0.0);
    }
}
