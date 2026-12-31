//! Tests for the defects card of the live view (lane F1), headless and through
//! `LiveView::solved`, the path the live view draws from.

use novo_core::{Document, Value};
use novo_sim::inject::{Defect, DefectKind};
use novo_sim::walkthrough::{Action, Check, MotorIs, Walkthrough};
use novo_sim::{MotorRun, device_states, rest_state};
use novo_tests::motor_starter;

use super::{PROPERTY, operate_steps};
use crate::app::live::LiveView;

fn starter() -> (Document, LiveView) {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture builds");
    let mut live = LiveView::default();
    live.reset_poles(doc.project());
    live.solved(doc.project(), 0.0);
    (doc, live)
}

fn motor(live: &mut LiveView, doc: &Document) -> MotorRun {
    let solved = live.solved(doc.project(), 0.05);
    device_states(doc.project(), &solved.netlist, &solved.settled)
        .motors
        .values()
        .copied()
        .next()
        .expect("the starter has a motor")
}

/// Holds the start button for a few frames, then lets go.
fn start(live: &mut LiveView, doc: &Document) {
    let s1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-S1"))
        .unwrap()
        .id;
    let symbol = doc.project().symbols_of_device(s1)[0].id;
    live.press(doc.project(), symbol, 0);
    for _ in 0..3 {
        live.solved(doc.project(), 0.05);
    }
    live.release(doc.project());
    for _ in 0..3 {
        live.solved(doc.project(), 0.05);
    }
}

#[test]
fn a_welded_contactor_keeps_the_motor_running_in_the_live_view() {
    let (doc, mut live) = starter();
    start(&mut live, &doc);
    assert!(matches!(motor(&mut live, &doc), MotorRun::Running { .. }));
    live.defects
        .inject(DefectKind::ContactWelded.build("-K1", ""));
    // The stop button no longer stops it: the main contact conducts on its own.
    let s0 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-S0"))
        .unwrap()
        .id;
    let symbol = doc.project().symbols_of_device(s0)[0].id;
    live.press(doc.project(), symbol, 0);
    for _ in 0..3 {
        live.solved(doc.project(), 0.05);
    }
    live.release(doc.project());
    assert!(matches!(motor(&mut live, &doc), MotorRun::Running { .. }));
    assert!(live.defects.active());
    // The welded seal-in contact re-latched the coil when stop was let go, so after the repair
    // the coil still holds itself: a stop press now stops the healthy plant.
    live.defects.repair_all();
    live.solved(doc.project(), 0.05);
    assert!(matches!(motor(&mut live, &doc), MotorRun::Running { .. }));
    live.press(doc.project(), symbol, 0);
    for _ in 0..3 {
        live.solved(doc.project(), 0.05);
    }
    live.release(doc.project());
    assert_eq!(motor(&mut live, &doc), MotorRun::Stopped);
}

#[test]
fn leaving_the_live_view_repairs_everything() {
    let (doc, mut live) = starter();
    live.defects.inject(DefectKind::CoilOpen.build("-K1", ""));
    assert!(live.defects.active());
    live.leave();
    assert!(!live.defects.active());
    start(&mut live, &doc);
    live.on = true;
    assert!(matches!(motor(&mut live, &doc), MotorRun::Running { .. }));
}

#[test]
fn a_cut_wire_is_solved_on_its_own_netlist_and_stays_stable() {
    let (doc, mut live) = starter();
    live.defects.inject(Defect::ConductorOpen {
        at: "-S0:12".into(),
    });
    start(&mut live, &doc);
    // The stop chain is open: the start button cannot pull the coil in.
    assert_eq!(motor(&mut live, &doc), MotorRun::Stopped);
    // Solving again without any change does not rebuild (the faulted netlist is not "stale").
    let first = live.solved(doc.project(), 0.0).netlist.clone();
    let second = live.solved(doc.project(), 0.0).netlist.clone();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

#[test]
fn operator_moves_become_walkthrough_steps() {
    let (doc, mut live) = starter();
    let rest = rest_state(doc.project());
    let before = live.poles.clone();
    let s1 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-S1"))
        .unwrap()
        .id;
    let symbol = doc.project().symbols_of_device(s1)[0].id;
    live.press(doc.project(), symbol, 0);
    let steps = operate_steps(doc.project(), &rest, &before, &live.poles);
    assert_eq!(
        steps,
        vec![Action::Operate {
            device: "=A1+CAB-S1".into(),
            pin: None,
            operated: true
        }]
    );
    let held = live.poles.clone();
    live.release(doc.project());
    let steps = operate_steps(doc.project(), &rest, &held, &live.poles);
    assert!(matches!(
        steps.as_slice(),
        [Action::Operate {
            operated: false,
            ..
        }]
    ));
    assert!(operate_steps(doc.project(), &rest, &live.poles, &live.poles).is_empty());
}

#[test]
fn saved_walkthroughs_are_read_from_the_project_property() {
    let (mut doc, mut live) = starter();
    let w = Walkthrough::new("stop must stop").at(
        1.0,
        Action::Expect {
            check: Check::Motor {
                device: "-M1".into(),
                is: MotorIs::Stopped,
            },
        },
    );
    let text = serde_json::to_string(&vec![w.clone()]).unwrap();
    doc.transact("Walk-throughs", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert(PROPERTY.to_owned(), Value::Text(text.clone()));
        })
    })
    .unwrap();
    live.defects.sync(doc.project());
    let report = novo_sim::walkthrough::run(doc.project(), &w);
    assert!(report.ok(), "{report:?}");
}

#[test]
fn a_walkthrough_with_a_hoist_defect_runs_from_the_card() {
    use novo_sim::machine::{HoistDefect, HookIs};
    let mut doc = Document::default();
    novo_tests::hoist::hoist(&mut doc).expect("fixture builds");
    let (modules, _) = crate::app::hoist_run::hoists_of(doc.project());
    let id = modules[0].id.clone();
    let w = Walkthrough::new("worn brake")
        .at(
            0.5,
            Action::Machine {
                hoist: id.clone(),
                with: HoistDefect::BrakeLining { share: 0.05 },
            },
        )
        .at(
            1.0,
            Action::Operate {
                device: "-S1".into(),
                pin: None,
                operated: true,
            },
        )
        .at(
            2.0,
            Action::Expect {
                check: novo_sim::walkthrough::Check::Hook {
                    hoist: id,
                    is: HookIs::Moving,
                },
            },
        );
    let report = super::run_walkthrough(doc.project(), &w);
    assert!(report.ok(), "{:?}", report.steps);
}

#[test]
fn a_walkthrough_with_a_closed_loop_winch_runs_from_the_card() {
    use novo_sim::inject::Defect;
    use novo_sim::walkthrough::Check;
    use novo_sim::winch_check::WinchIs;
    let mut doc = Document::default();
    novo_tests::closed_winch::closed_winch(&mut doc).expect("fixture builds");
    let motor = "=A1+FLD-M1";
    let w = Walkthrough::new("open STO coil")
        .at(
            1.0,
            Action::Operate {
                device: "=A1+RAD-S1".into(),
                pin: None,
                operated: true,
            },
        )
        .at(
            4.0,
            Action::Inject {
                with: Defect::CoilOpen {
                    device: "=A1+CAB-STOA".into(),
                },
            },
        )
        .at(
            9.0,
            Action::Expect {
                check: Check::Winch {
                    winch: motor.into(),
                    is: WinchIs::Fault { code: "STD".into() },
                },
            },
        );
    let report = super::run_walkthrough(doc.project(), &w);
    assert!(report.ok(), "{:?}", report.steps);
}

/// The injected-defect warning is a mode chip of the status bar, in the error
/// colour, not a strip floating over the sheet.
#[test]
fn an_injected_defect_is_a_status_bar_chip() {
    use crate::app::gate1_tests::Drive;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(dir.path());
    d.app.wb.live.on = true;
    assert!(d.app.mode_chips().iter().all(|c| !c.alert));
    d.app
        .wb
        .live
        .defects
        .inject(DefectKind::CoilOpen.build("-K1", ""));
    let chips = d.app.mode_chips();
    let chip = chips.iter().find(|c| c.alert).expect("a defect chip");
    assert!(chip.label.contains("DEFECT INJECTED (1)"), "{}", chip.label);
    assert_eq!(chip.command, "sim.defects");
}

#[test]
fn every_fault_kind_a_lesson_can_name_is_a_defect_the_simulator_knows() {
    use novo_learn::lesson::{FAULT_KINDS, FaultSpec};
    for (kind, needs) in FAULT_KINDS.iter().filter(|(k, _)| *k != "safety_test") {
        let mut object = serde_json::Map::new();
        object.insert("defect".into(), (*kind).into());
        for key in *needs {
            if matches!(*key, "ohms" | "percent") {
                object.insert((*key).into(), 5.into());
            } else {
                object.insert((*key).into(), "x:1".into());
            }
        }
        let spec: FaultSpec = serde_json::from_value(object.into()).unwrap();
        let mut live = super::DefectsLive::default();
        live.plant(Document::default().project(), &spec)
            .unwrap_or_else(|e| panic!("{kind} is a lesson kind but not a defect: {e}"));
        assert_eq!(live.set.defects().len(), 1, "{kind}");
    }
}

fn lesson_fault() -> novo_learn::lesson::FaultSpec {
    novo_learn::lesson::FaultSpec {
        defect: "conductor_open".into(),
        device: None,
        pin: None,
        at: Some("-K1:A1".into()),
        number: None,
        potential: None,
        function: None,
        test: None,
        mirror: false,
        ohms: None,
        percent: None,
    }
}

#[test]
fn a_fault_a_lesson_planted_is_not_named_until_it_is_repaired() {
    let mut d = super::DefectsLive::default();
    d.plant(&Document::default().project().clone(), &lesson_fault())
        .unwrap();
    let (count, label) = d.summary().expect("one defect");
    assert_eq!(count, 1);
    assert_eq!(label, "hidden fault", "the status strip does not name it");
    assert!(d.any_masked());
    assert!(d.revealed.is_empty());

    d.repair_named("*");
    assert!(d.summary().is_none());
    assert!(!d.any_masked());
    let was = d
        .revealed
        .first()
        .cloned()
        .expect("it is named once repaired");
    assert!(was.contains("-K1:A1"), "{was}");

    // Ending the lesson (repair everything) leaves no note behind.
    d.plant(&Document::default().project().clone(), &lesson_fault())
        .unwrap();
    d.repair_all();
    assert!(d.revealed.is_empty() && d.masked.is_empty());
}

#[test]
fn a_defect_the_user_injects_is_named_as_before() {
    let mut d = super::DefectsLive::default();
    d.inject(Defect::CoilOpen {
        device: "-K1".into(),
    });
    assert!(!d.any_masked());
    let (_, label) = d.summary().unwrap();
    assert!(label.contains("-K1"), "{label}");
}

#[test]
fn two_hidden_faults_are_named_one_by_one_as_each_is_repaired() {
    let mut d = super::DefectsLive::default();
    let project = Document::default();
    let project = project.project();
    let spec = |at: &str| {
        let mut f = lesson_fault();
        f.at = Some(at.into());
        f
    };
    d.plant(project, &spec("-K1:A1")).unwrap();
    d.plant(project, &spec("-F1:1")).unwrap();
    assert_eq!(d.count(), 2);
    assert_eq!(d.summary().unwrap().1, "hidden fault");
    d.repair_named("-K1");
    assert_eq!(d.count(), 1);
    assert!(d.any_masked(), "the second one is still hidden");
    assert_eq!(d.revealed.len(), 1);
    assert!(d.revealed[0].contains("-K1:A1"));
    d.repair_named("-F1");
    assert_eq!(d.count(), 0);
    assert_eq!(d.revealed.len(), 2, "both are named once both are repaired");
}

#[test]
fn a_lesson_can_plant_the_fault_a_safety_validation_test_injects() {
    use novo_checks::safety::{Basis, Block, PartRef, Role, SafetyFunction};
    use novo_learn::lesson::FaultSpec;
    let (mut doc, mut live) = starter();
    let part = |d: &str| PartRef {
        name: d.into(),
        device: Some(d.into()),
        basis: Basis::B10d,
        value: Some(1.0e6),
        response_ms: None,
    };
    let mut f = SafetyFunction::new("Stop");
    f.kind = "other".into();
    f.blocks = vec![
        Block {
            channel1: vec![part("-S0")],
            ..Block::new(Role::Sensor, "Stop")
        },
        Block {
            channel1: vec![part("-K1")],
            ..Block::new(Role::Actuator, "Contactor")
        },
    ];
    doc.transact("Safety functions", |tx| {
        novo_checks::standards::set_info_property(
            tx,
            novo_checks::safety::FUNCTIONS_KEY,
            novo_checks::safety::encode(&[f.clone()]),
        )
    })
    .unwrap();
    let spec = |test: &str| -> FaultSpec {
        serde_json::from_value(serde_json::json!({
            "defect": "safety_test", "function": "Stop", "test": test
        }))
        .unwrap()
    };
    live.defects
        .plant(doc.project(), &spec("fault:weld:-K1"))
        .unwrap();
    assert!(
        live.defects.fault_names().contains("-K1"),
        "the plan's welded contactor"
    );
    let err = live
        .defects
        .plant(doc.project(), &spec("fault:nothing"))
        .unwrap_err();
    assert!(
        err.contains("has no test") && err.contains("fault:weld:-K1"),
        "{err}"
    );
    let mut other = spec("trigger");
    other.function = Some("Missing".into());
    let err = live.defects.plant(doc.project(), &other).unwrap_err();
    assert!(err.contains("no safety function"), "{err}");
}

#[test]
fn a_hidden_fault_is_repaired_by_naming_its_device_not_by_a_blanket_repair() {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == "conveyor-line")
        .expect("the example is registered");
    let mut doc = Document::new(novo_core::Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    let project = doc.project().clone();
    let mut d = super::DefectsLive::default();
    let mut spec = lesson_fault();
    spec.defect = "coil_open".into();
    spec.device = Some("-K2".into());
    spec.at = None;
    d.plant(&project, &spec).unwrap();
    assert!(d.any_masked());
    assert!(d.hidden_all(&project, "-K1").is_empty(), "a healthy device");
    assert!(d.hidden_all(&project, "nonsense").is_empty());
    let hit = d.hidden_all(&project, "=CNV+CAB-K2").pop();
    assert!(hit.is_some(), "the faulty device, by its full tag");
    // A tag typed without its dash is the same device; another device's ending is not.
    assert!(!d.hidden_all(&project, "K2").is_empty(), "K2 means -K2");
    assert!(d.hidden_all(&project, "K1").is_empty(), "K1 is healthy");
    assert!(d.hidden_all(&project, "2").is_empty(), "a number is no tag");
    d.repair(&hit.unwrap());
    assert!(d.summary().is_none());
}

#[test]
fn a_hidden_conductor_fault_is_repaired_by_naming_the_device_of_its_pin() {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == "conveyor-line")
        .expect("the example is registered");
    let mut doc = Document::new(novo_core::Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    let project = doc.project().clone();
    let mut d = super::DefectsLive::default();
    let mut spec = lesson_fault();
    spec.defect = "conductor_open".into();
    spec.device = None;
    spec.at = Some("-K2:A1".into());
    d.plant(&project, &spec).unwrap();
    assert!(d.any_masked());
    assert!(d.hidden_all(&project, "-K1").is_empty(), "a healthy device");
    let hit = d.hidden_all(&project, "=CNV+CAB-K2").pop();
    assert!(hit.is_some(), "the device that owns the open pin");
    d.repair(&hit.unwrap());
    assert!(d.summary().is_none());
}

/// B5-75: the Stop and keep steps tick when a recording is kept, not before.
#[test]
fn keeping_a_recording_ticks_the_stop_and_keep_step() {
    let mut lv = crate::app::lesson::verify_cables_tests::Lv::start("alu-323-fault-set");
    for _ in 0..30 {
        if lv.step() == "keep-weld" {
            break;
        }
        lv.d.app.learn_move(crate::app::learn::Move::Skip);
        lv.frames(1);
    }
    assert_eq!(lv.step(), "keep-weld");
    let done = |lv: &crate::app::lesson::verify_cables_tests::Lv| {
        lv.d.app.learn.run.as_ref().unwrap().is_done("keep-weld")
    };
    lv.d.app.keep_walkthrough();
    assert!(!done(&lv), "nothing was recorded, nothing to tick");
    let poles = lv.d.app.wb.live.poles.clone();
    lv.d.app.wb.live.defects.start_recording(&poles);
    let rec = lv.d.app.wb.live.defects.rec.as_mut().unwrap();
    rec.recorder.note(
        0.0,
        Action::Operate {
            device: "-S1".into(),
            pin: None,
            operated: true,
        },
    );
    lv.d.app.keep_walkthrough();
    lv.frames(2);
    assert!(done(&lv), "keeping the recording ticks the step");
}

/// R2B53-1: crossed cores at a motor turn it the other way and nothing trips; the repair puts it
/// right.
#[test]
fn swapped_phases_reverse_the_motor_until_repaired() {
    use novo_sim::Direction;
    let (doc, mut live) = starter();
    let direction = |run: MotorRun| match run {
        MotorRun::Running { direction, .. } => direction,
        other => panic!("not running: {other:?}"),
    };
    start(&mut live, &doc);
    assert_eq!(direction(motor(&mut live, &doc)), Direction::Forward);
    let kind = DefectKind::PhasesSwapped;
    let motors = novo_sim::inject::devices_for(doc.project(), kind.target());
    live.defects.inject(kind.build(&motors[0], ""));
    assert_eq!(direction(motor(&mut live, &doc)), Direction::Reverse);
    live.defects.repair_all();
    assert_eq!(direction(motor(&mut live, &doc)), Direction::Forward);
}

#[test]
fn injecting_and_repairing_do_not_move_the_walk_throughs_part() {
    let mut lv = crate::app::lesson::verify_cables_tests::Lv::start("alu-323-fault-set");
    for _ in 0..30 {
        if lv.step() == "inject-weld" {
            break;
        }
        lv.d.app.learn_move(crate::app::learn::Move::Skip);
        lv.frames(1);
    }
    lv.d.app.wb.live.on = true;
    lv.d.app.wb.live.defects.open = true;
    lv.frames(4);
    let healthy = lv.d.app.wb.live.defects.walk_top;
    let weld = DefectKind::CoilOpen.build("-K1", "");
    lv.d.app.wb.live.defects.inject(weld.clone());
    lv.frames(4);
    let injected = lv.d.app.wb.live.defects.walk_top;
    assert!(healthy > 0.0, "the card was drawn");
    assert_eq!(injected, healthy, "the first Inject moves nothing");
    lv.d.app.wb.live.defects.repair(&weld);
    lv.frames(4);
    assert_eq!(lv.d.app.wb.live.defects.walk_top, injected);
}

#[test]
fn replacing_a_device_clears_every_welded_pole_at_once() {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|s| s.id == "conveyor-line")
        .expect("the example is registered");
    let mut doc = Document::new(novo_core::Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    let project = doc.project().clone();
    let mut d = super::DefectsLive::default();
    let mut fault = lesson_fault();
    fault.defect = "contact_welded".into();
    fault.device = Some("-K2".into());
    fault.at = None;
    for pin in ["1", "3", "5"] {
        fault.pin = Some(pin.into());
        d.plant(&project, &fault).unwrap();
    }
    assert_eq!(d.hidden_counts(), (1, 1), "one device to find");
    let hits = d.hidden_all(&project, "-K2");
    assert_eq!(hits.len(), 3, "one device, three poles");
    for hit in &hits {
        d.repair(hit);
    }
    assert_eq!(d.hidden_counts(), (0, 1));
    assert!(d.summary().is_none());
}

/// PC2-60: a defect injected into a running plant is compared against a healthy plant that
/// was started too, so the sealed-in contactor is not listed as a difference.
#[test]
fn a_fault_in_a_running_plant_is_compared_with_a_running_healthy_plant() {
    let (doc, mut live) = starter();
    start(&mut live, &doc);
    assert!(matches!(motor(&mut live, &doc), MotorRun::Running { .. }));
    live.defects.inject(DefectKind::PhaseLost.build("", "L2"));
    for _ in 0..3 {
        live.solved(doc.project(), 0.05);
    }
    let differences = &live.defects.differences;
    assert!(!differences.is_empty(), "the motor lost a phase");
    assert!(
        !differences.iter().any(|d| d.contains("coil")),
        "{differences:?}"
    );
}

/// A tripped protective device is reset; only an injected defect is repaired.
#[test]
fn the_row_of_a_tripped_device_says_reset() {
    let tripped = Defect::Tripped {
        device: "-F2".into(),
    };
    assert_eq!(super::button_of(&tripped).0, "Reset");
    let injected = DefectKind::CoilOpen.build("-K1", "");
    assert_eq!(super::button_of(&injected).0, "Repair");
}
