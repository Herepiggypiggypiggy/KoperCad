//! The protective devices in the live view, headless: `LiveView::solved` for the circuit and
//! `protect_tick` for the devices, the way the card drives them each frame.

use novo_checks::protection::live::Cause;
use novo_core::{DeviceId, Project, SymbolId};
use novo_sim::inject::Defect;
use novo_sim::network::analyse;
use novo_tests::protection_plant::{ProtectionPlant, protection_plant};

use super::trip_defect;
use crate::app::live::LiveView;

struct Rig {
    plant: ProtectionPlant,
    live: LiveView,
}

fn rig() -> Rig {
    let plant = protection_plant();
    let mut live = LiveView::default();
    let project = plant.doc.project();
    live.reset_poles(project);
    // The contactor is held in by hand: its coil is not part of this circuit.
    live.poles.set_all(project, plant.k1, true);
    live.on = true;
    live.solved(project, 0.0);
    Rig { plant, live }
}

impl Rig {
    fn project(&self) -> &Project {
        self.plant.doc.project()
    }

    /// One frame: solve, analyse, let the protective devices run for `wall_s`.
    fn frame(&mut self, wall_s: f64) -> Vec<String> {
        let project = self.plant.doc.project();
        self.live.solved(project, wall_s);
        let (netlist, poles) = self.live.solved_parts().expect("solved");
        let analysis = analyse(project, &netlist, &poles);
        self.live.protect_tick(project, &analysis, wall_s)
    }

    fn run_until(&mut self, tag: &str, limit_frames: usize) -> Option<usize> {
        for n in 0..limit_frames {
            self.frame(0.1);
            if self.live.protect.bench.tripped_tags().contains(tag) {
                return Some(n);
            }
        }
        None
    }

    fn pole_closed(&self, device: DeviceId) -> bool {
        let symbol: SymbolId = self.project().symbols_of_device(device)[0].id;
        let (_, poles) = self.live.solved_parts().unwrap();
        poles.is_closed(symbol, 0)
    }
}

#[test]
fn healthy_plant_runs_and_nothing_trips() {
    let mut r = rig();
    r.live.protect.speed = 3;
    for _ in 0..200 {
        assert!(r.frame(0.1).is_empty());
    }
    assert!(r.live.protect.bench.tripped_tags().is_empty());
    // Rated current heats the relay a little (8 A on an 8 A setting is 100 %): below the trip.
    let f2 = r.live.protect.bench.guard_by_tag("-F2").unwrap();
    assert!(f2.heat().unwrap() < 1.0);
    assert!(r.live.protect.busy());
}

#[test]
fn an_overloaded_motor_trips_the_relay_and_the_trip_opens_the_circuit() {
    let mut r = rig();
    r.live.protect.speed = 2; // x60
    r.live.defects.inject(Defect::Overload {
        device: "-M1".into(),
        percent: 150,
    });
    let frames = r.run_until("-F2", 600).expect("the relay trips");
    assert!(frames > 2, "not at once: {frames}");
    // The trip is a defect now, so the next solution has the relay's poles open.
    assert!(r.live.defects.has(&trip_defect("-F2")));
    r.frame(0.1);
    assert!(!r.pole_closed(r.plant.f2));
    assert!(
        r.live
            .protect
            .bench
            .guard_by_tag("-Q1")
            .unwrap()
            .tripped
            .is_none()
    );
    let trip = r
        .live
        .protect
        .bench
        .guard_by_tag("-F2")
        .unwrap()
        .tripped
        .clone()
        .unwrap();
    assert_eq!(trip.cause, Cause::Overload);
    assert!(!r.live.protect.log.is_empty());
}

#[test]
fn a_hot_relay_refuses_reset_and_a_cool_one_takes_it() {
    let mut r = rig();
    r.live.protect.speed = 2;
    r.live.defects.inject(Defect::Overload {
        device: "-M1".into(),
        percent: 150,
    });
    r.run_until("-F2", 600).unwrap();
    r.live.defects.repair_all(); // the overload goes away, the relay is still hot
    r.frame(0.1);
    let f2 = r.plant.f2;
    r.live.protect_reset(r.plant.doc.project(), f2);
    assert!(
        r.live
            .protect
            .refused
            .as_deref()
            .unwrap_or("")
            .contains("still hot")
    );
    assert!(r.live.protect.bench.guard(f2).unwrap().tripped.is_some());
    // Wait it out (the motor is stopped by the open relay: no current).
    r.live.protect.speed = 3;
    for _ in 0..200 {
        r.frame(0.1);
    }
    r.live.protect_reset(r.plant.doc.project(), f2);
    assert!(r.live.protect.bench.guard(f2).unwrap().tripped.is_none());
    assert!(!r.live.defects.has(&trip_defect("-F2")));
    r.frame(0.1);
    assert!(r.pole_closed(f2));
}

#[test]
fn repairing_the_trip_in_the_defects_list_resets_a_cool_device_and_not_a_hot_one() {
    let mut r = rig();
    r.live.protect.speed = 2;
    r.live.defects.inject(Defect::Overload {
        device: "-M1".into(),
        percent: 150,
    });
    r.run_until("-F2", 600).unwrap();
    // Repairing "Tripped -F2" from the Defects card while the strip is hot: it trips again.
    r.live.defects.repair(&trip_defect("-F2"));
    r.frame(0.1);
    assert!(
        r.live.defects.has(&trip_defect("-F2")),
        "hot relay stays tripped"
    );
    assert!(r.live.protect.refused.is_some());
}

#[test]
fn an_earth_leak_behind_the_rcd_trips_it_and_the_lamp_goes_dark() {
    let mut r = rig();
    r.live.defects.inject(Defect::EarthLeak {
        at: "-H1:1".into(),
        ohms: 1000,
    });
    let frames = r.run_until("-Q2", 100).expect("the RCD trips");
    assert!(
        frames <= 5,
        "within about half a second of wall time: {frames}"
    );
    r.frame(0.1);
    assert!(!r.pole_closed(r.plant.q2));
    let trip = r
        .live
        .protect
        .bench
        .guard_by_tag("-Q2")
        .unwrap()
        .tripped
        .clone()
        .unwrap();
    assert_eq!(trip.cause, Cause::Residual);
    // The motor circuit is untouched.
    assert!(
        r.live
            .protect
            .bench
            .guard_by_tag("-Q1")
            .unwrap()
            .tripped
            .is_none()
    );
    assert!(r.pole_closed(r.plant.q1));
}

#[test]
fn the_test_button_trips_the_rcd_of_a_healthy_circuit() {
    let mut r = rig();
    for _ in 0..5 {
        r.frame(0.1);
    }
    let q2 = r.plant.q2;
    assert!(r.live.protect.bench.press_test(q2, true));
    r.run_until("-Q2", 30).expect("the test button trips it");
    let trip = r
        .live
        .protect
        .bench
        .guard(q2)
        .unwrap()
        .tripped
        .clone()
        .unwrap();
    assert_eq!(trip.cause, Cause::Test);
}

#[test]
fn leaving_live_forgets_the_state() {
    let mut r = rig();
    r.live.defects.inject(Defect::EarthLeak {
        at: "-H1:1".into(),
        ohms: 1000,
    });
    r.run_until("-Q2", 100).unwrap();
    r.live.leave();
    assert!(r.live.protect.bench.guards.is_empty());
    assert!(!r.live.defects.has(&trip_defect("-Q2")));
}
