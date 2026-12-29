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

// ---- the motor starter example (Gate 1 project with its supply voltages) ---------------------

fn symbol_of(project: &Project, tag: &str, main: bool) -> SymbolId {
    let device = project
        .devices()
        .find(|d| d.tag.to_string().ends_with(tag))
        .unwrap_or_else(|| panic!("no device {tag}"))
        .id;
    project
        .symbols_of_device(device)
        .into_iter()
        .find(|s| matches!(s.role, novo_core::SymbolRole::Device { main: m, .. } if m == main))
        .unwrap_or_else(|| panic!("no symbol of {tag}"))
        .id
}

fn starter_rig() -> Rig2 {
    let mut doc = novo_core::Document::new(Project::new("Starter"));
    novo_examples::gallery::build_example(&mut doc).expect("builds");
    let mut live = LiveView::default();
    let project = doc.project();
    live.reset_poles(project);
    let s1 = symbol_of(project, "-S1", true);
    live.poles.set_all(project, s1, true);
    live.on = true;
    live.solved(project, 0.0);
    Rig2 { doc, live }
}

struct Rig2 {
    doc: novo_core::Document,
    live: LiveView,
}

impl Rig2 {
    fn frame(&mut self, wall_s: f64) {
        let project = self.doc.project();
        self.live.solved(project, wall_s);
        let (netlist, poles) = self.live.solved_parts().expect("solved");
        let analysis = analyse(project, &netlist, &poles);
        self.live.protect_tick(project, &analysis, wall_s);
    }
}

#[test]
fn the_starters_overload_relay_reads_the_motor_current_not_the_control_breaker() {
    let mut r = starter_rig();
    r.frame(0.1);
    r.frame(0.1);
    let f2 = r
        .live
        .protect
        .bench
        .guard_by_tag("=A1+CAB-F2")
        .expect("modelled");
    // 2.2 kW at 400 V: about 4.6 A through the heaters; the control breaker -F3 carries the coil.
    assert!((f2.last.line_a - 4.6).abs() < 0.3, "{:?}", f2.last);
    let f3 = r
        .live
        .protect
        .bench
        .guard_by_tag("=A1+CAB-F3")
        .expect("modelled");
    assert!(f3.last.line_a < 0.1, "{:?}", f3.last);
    assert!(
        f2.relay()
            .is_some_and(|x| (x.setting_a() - 4.8).abs() < 1e-9)
    );
}

#[test]
fn an_overloaded_starter_motor_trips_its_relay_and_the_contactor_drops() {
    let mut r = starter_rig();
    r.live.protect.speed = 2; // x60
    r.live.defects.inject(Defect::Overload {
        device: "-M1".into(),
        percent: 150,
    });
    let mut tripped = None;
    for n in 0..600 {
        r.frame(0.1);
        if r.live.protect.bench.tripped_tags().contains("=A1+CAB-F2") {
            tripped = Some(n);
            break;
        }
    }
    assert!(tripped.is_some_and(|n| n > 2), "{tripped:?}");
    // The trip opens the relay's contact in the coil circuit: the contactor falls and the motor
    // stops drawing current.
    for _ in 0..30 {
        r.frame(0.1);
    }
    let project = r.doc.project();
    let k1 = symbol_of(project, "-K1", true);
    let (_, poles) = r.live.solved_parts().unwrap();
    assert!(!poles.is_closed(k1, 0), "the contactor is still closed");
}

#[test]
fn an_earth_fault_at_the_starters_motor_blows_its_fuses_and_spares_the_relay() {
    let mut r = starter_rig();
    r.live.defects.inject(Defect::EarthFault {
        at: "-M1:V1".into(),
    });
    for _ in 0..20 {
        r.frame(0.1);
    }
    let tripped = r.live.protect.bench.tripped_tags();
    assert!(tripped.contains("=A1+CAB-F1"), "{tripped:?}");
    assert!(!tripped.contains("=A1+CAB-F2"), "{tripped:?}");
}

#[test]
fn an_earth_fault_at_the_start_button_trips_the_control_breaker_and_the_contactor_stays_out() {
    for pin in ["13", "14"] {
        let mut doc = novo_core::Document::new(Project::new("Starter"));
        novo_examples::gallery::build_example(&mut doc).expect("builds");
        let mut r = Rig2 {
            doc,
            live: LiveView::default(),
        };
        let project = r.doc.project();
        r.live.reset_poles(project);
        r.live.on = true;
        r.live.solved(project, 0.0);
        r.live.defects.inject(Defect::EarthFault {
            at: format!("=A1+CAB-S1:{pin}"),
        });
        // Pin 13 shorts the live conductor at once: the breaker trips before anyone presses start.
        for _ in 0..30 {
            r.frame(0.016);
        }
        // (Pin 14 only shorts once start closes the button.)
        let project = r.doc.project();
        let s1 = symbol_of(project, "-S1", true);
        r.live.press(project, s1, 0);
        let k1 = symbol_of(project, "-K1", true);
        for _ in 0..120 {
            r.frame(0.016);
            let (_, poles) = r.live.solved_parts().unwrap();
            assert!(
                !poles.is_closed(k1, 0),
                "-K1 pulled in with the fault at pin {pin}"
            );
        }
        assert!(
            r.live.protect.bench.tripped_tags().contains("=A1+CAB-F3"),
            "pin {pin}"
        );
    }
}

#[test]
fn a_protective_trip_is_not_counted_as_an_injected_defect() {
    let mut r = starter_rig();
    r.live.defects.inject(Defect::EarthFault {
        at: "-M1:V1".into(),
    });
    for _ in 0..20 {
        r.frame(0.1);
    }
    let tripped: Vec<_> = r
        .live
        .protect
        .bench
        .tripped_tags()
        .iter()
        .map(|t| trip_defect(t))
        .collect();
    assert!(!tripped.is_empty());
    let (count, _) = r
        .live
        .defects
        .summary_without(&tripped)
        .expect("the earth fault");
    assert_eq!(count, 1, "only the fault somebody injected");
}
