//! The drawn control of a generated dosing station, run by the water alone.

use novo_examples::lineup::DosingStationInput;
use novo_examples::pumping::dosing::Watch;

use super::{Bound, too_low};
use crate::app::gate1_tests::Drive;

/// The default station with both pumps on automatic, the water running.
fn station() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.new_dosing_station(&DosingStationInput::default());
    d.frame();
    d.app.toggle_dosing_tank();
    d.frame();
    assert!(d.app.wb.live.on, "the live view starts with it");
    d.reset_and_start();
    for tag in ["=DS+CAB-S112", "=DS+CAB-S122"] {
        operate(&mut d, tag, "selector_no");
    }
    (dir, d)
}

/// Works a switch or trips a breaker of the drawing.
fn operate(d: &mut Drive, tag: &str, symbol: &str) {
    let project = d.app.backend.document().unwrap().project();
    let id = project
        .symbols()
        .find(|s| {
            s.symbol.0.contains(symbol)
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string() == tag)
        })
        .unwrap_or_else(|| panic!("{tag}"))
        .id;
    d.app.live_pole_clicked(id, 0, true);
    d.frame();
}

fn bound(d: &mut Drive) -> &mut Bound {
    d.app.wb.sim_windows.dosing_tank.shown_for_test()
}

fn minutes(d: &mut Drive, minutes: usize) {
    let app = &mut d.app;
    let project = app.backend.document().unwrap().project();
    for _ in 0..minutes * 60 {
        let window = &mut app.wb.sim_windows.dosing_tank;
        assert!(window.advance(&mut app.wb.live, project, 1.0));
        app.wb.live.solved(project, 1.0);
    }
}

#[test]
fn the_drawn_station_keeps_the_dose_at_every_flow() {
    let (_dir, mut d) = station();
    let b = bound(&mut d);
    assert_eq!((b.pumps.len(), b.contacts.len()), (2, 4));
    for flow in [40.0, 15.0] {
        bound(&mut d).station.flow_m3h = flow;
        minutes(&mut d, 2);
        let s = &bound(&mut d).station;
        assert!((s.dose_mg_l - 2.0).abs() < 1e-6, "{flow}: {}", s.dose_mg_l);
        assert!(s.pumps[0].running && !s.pumps[1].running);
    }
    bound(&mut d).station.flow_m3h = 40.0;
    minutes(&mut d, 150);
    let s = &bound(&mut d).station;
    assert!(s.holds(Watch::Residual));
    let settled = s.spec.settled_mg_l(40.0, 2.0);
    assert!((s.residual_mg_l() - settled).abs() < 0.02, "{settled}");
}

#[test]
fn a_leak_and_standing_water_stop_the_pumps_through_the_drawing() {
    let (_dir, mut d) = station();
    minutes(&mut d, 1);
    assert!(bound(&mut d).station.pumps[0].running);
    bound(&mut d).station.flow_m3h = 0.0;
    minutes(&mut d, 1);
    assert!(!bound(&mut d).station.pumps[0].running);
    let s = &mut bound(&mut d).station;
    s.flow_m3h = 20.0;
    s.leaks = true;
    minutes(&mut d, 5);
    let s = &bound(&mut d).station;
    assert!(s.holds(Watch::Bund) && !s.pumps[0].running);
    bound(&mut d).station.flush();
    let why = too_low(bound(&mut d)).unwrap();
    assert!(why.contains("bund"), "{why}");
}

/// Gas in the pump head is what no contact of the drawing sees: only the residual says so.
#[test]
fn the_window_says_why_too_little_is_left() {
    let (_dir, mut d) = station();
    assert_eq!(too_low(bound(&mut d)), None);
    bound(&mut d).station.flush();
    minutes(&mut d, 1);
    assert!(too_low(bound(&mut d)).unwrap().contains("not reached"));
    bound(&mut d).station.pumps[0].gas = true;
    minutes(&mut d, 1);
    assert!(too_low(bound(&mut d)).unwrap().contains("gas"));
    for _ in 0..3 {
        d.frame();
    }
    // Pump 2 takes over when the person lets it lead.
    operate(&mut d, "=DS+CAB-S90", "selector_no");
    minutes(&mut d, 1);
    let s = &bound(&mut d).station;
    assert!(s.pumps[1].lph > 0.0 && !s.pumps[0].running);
}
