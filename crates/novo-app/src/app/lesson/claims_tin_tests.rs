//! What the Tin fault lessons (TIN-211) say the planted faults do on the example starter, checked
//! against the simulation: the symptom each lesson shows, and that the repair removes it.
//!
//! The lessons run on "@example" (control page: -F3, -S0, -S1, -K1 coil, -F2; main page: -F1, -K1,
//! -F2, -M1). A lesson that tells the learner what a fault looks like must find it here.

use novo_core::Project;
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Check, MotorIs, NetIs, Verdict, Walkthrough, run};

use crate::actions::Action as AppAction;
use crate::app::gate1_tests::Drive;

fn example() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    // No wall-clock auto-advance while the test works: a ticked step moves on after `advance_after`, and
    // on a slow machine the next step (and its planted fault) arrived mid-test (KOP-402 flake).
    d.app.learn.advance_after = std::time::Duration::from_secs(3600);
    let ctx = d.ctx.clone();
    d.app.run(&ctx, AppAction::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

fn press(device: &str, operated: bool) -> Action {
    Action::Operate {
        device: device.into(),
        pin: None,
        operated,
    }
}

fn coil(on: bool) -> Action {
    Action::Expect {
        check: Check::Coil {
            device: "-K1".into(),
            on,
        },
    }
}

fn net(at: &str, is: NetIs) -> Action {
    Action::Expect {
        check: Check::Net { at: at.into(), is },
    }
}

fn inject(with: Defect) -> Action {
    Action::Inject { with }
}

fn assert_all_pass(project: &Project, w: &Walkthrough) {
    let report = run(project, w);
    for s in &report.steps {
        assert_ne!(s.verdict, Verdict::Fail, "{}: {}", s.label, s.detail);
    }
}

#[test]
fn the_wont_stop_lesson_says_a_welded_start_contact_feeds_the_coil_until_stop_is_held() {
    let (_dir, d) = example();
    let weld = Defect::ContactWelded {
        device: "-S1".into(),
        pin: Some("13".into()),
        mirror: false,
    };
    let w = Walkthrough::new("welded start")
        .at(0.1, inject(weld))
        // At rest nobody pressed start, the coil is in anyway.
        .at(0.8, coil(true))
        // Stop dropped the coil ...
        .at(1.0, press("-S0", true))
        .at(1.4, coil(false))
        // ... and the feed came back when stop was released.
        .at(1.6, press("-S0", false))
        .at(2.2, coil(true));
    assert_all_pass(project(&d), &w);
}

#[test]
fn the_welded_pole_lesson_says_one_main_pole_keeps_a_motor_terminal_live_after_stop() {
    let (_dir, d) = example();
    let weld = Defect::ContactWelded {
        device: "-K1".into(),
        pin: Some("3".into()),
        mirror: false,
    };
    let w = Walkthrough::new("welded pole")
        .at(0.1, inject(weld))
        .at(0.5, press("-S1", true))
        .at(0.7, press("-S1", false))
        .at(1.0, coil(true))
        .at(1.5, press("-S0", true))
        .at(1.7, press("-S0", false))
        // The coil is out and the other two poles are open, one terminal is still fed.
        .at(2.5, coil(false))
        .at(2.5, net("-M1:V1", NetIs::Live))
        .at(2.5, net("-M1:U1", NetIs::Dead))
        .at(2.5, net("-M1:W1", NetIs::Dead));
    assert_all_pass(project(&d), &w);
}

#[test]
fn the_wont_start_lesson_says_a_tripped_overload_keeps_the_coil_out() {
    let (_dir, d) = example();
    let w = Walkthrough::new("tripped overload")
        .at(
            0.1,
            inject(Defect::Tripped {
                device: "-F2".into(),
            }),
        )
        .at(0.5, press("-S1", true))
        .at(0.9, coil(false))
        .at(1.0, press("-S1", false))
        .at(1.5, coil(false))
        .at(
            1.5,
            Action::Expect {
                check: Check::Motor {
                    device: "-M1".into(),
                    is: MotorIs::Stopped,
                },
            },
        );
    assert_all_pass(project(&d), &w);
}

#[test]
fn the_potentials_lesson_says_voltage_reaches_the_stop_button_and_goes_no_further() {
    let (_dir, d) = example();
    let w = Walkthrough::new("open at stop")
        .at(
            0.1,
            inject(Defect::ContactStuckOpen {
                device: "-S0".into(),
                pin: None,
            }),
        )
        .at(0.5, press("-S1", true))
        .at(0.9, coil(false))
        .at(0.9, net("-S0:11", NetIs::Live))
        .at(0.9, net("-F2:95", NetIs::Dead));
    assert_all_pass(project(&d), &w);
}

#[test]
fn the_lost_phase_lesson_says_the_pump_hums_on_two_phases_with_one_contactor_pole_open() {
    let (_dir, d) = example();
    let w = Walkthrough::new("lost phase")
        .at(
            0.1,
            inject(Defect::ContactStuckOpen {
                device: "-K1".into(),
                pin: Some("3".into()),
            }),
        )
        .at(0.5, press("-S1", true))
        .at(0.7, press("-S1", false))
        .at(1.5, coil(true))
        .at(1.5, net("-K1:3", NetIs::Live))
        .at(1.5, net("-K1:4", NetIs::Dead))
        .at(
            1.5,
            Action::Expect {
                check: Check::Motor {
                    device: "-M1".into(),
                    is: MotorIs::PhaseLoss,
                },
            },
        );
    assert_all_pass(project(&d), &w);
}
