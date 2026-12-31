//! Fault-finding lessons (docs/learning/PIPELINE.md, P6): a fault is planted in the live
//! circuit when a step opens, a `fault` solve op plants one on request, `repair` takes it out
//! again, and ending the lesson leaves no fault behind. The shipped fault lessons are
//! checked for the symptom their text promises.

use novo_learn::lesson::SolveOp;

use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    (dir, d)
}

fn op(text: &str) -> SolveOp {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn step(d: &Drive) -> String {
    d.app
        .learn
        .run
        .as_ref()
        .and_then(|r| r.step())
        .map(|s| s.id.clone())
        .unwrap_or_default()
}

/// Starts the lesson and skips until `until` is the open step.
fn open_at(d: &mut Drive, lesson: &str, until: &str) {
    d.app.start_lesson(lesson);
    d.frame();
    d.frame();
    let ctx = d.ctx.clone();
    for _ in 0..12 {
        if step(d) == until {
            return;
        }
        d.app.learn_skip(&ctx);
        d.frame();
        d.frame();
        // A step the button does with the pointer takes frames.
        for _ in 0..600 {
            if !d.app.learn_hand_busy() {
                break;
            }
            d.frame();
        }
    }
    assert_eq!(step(d), until, "{lesson} never reached `{until}`");
}

fn press(d: &mut Drive, device: &str) {
    let ctx = d.ctx.clone();
    let _ = &ctx;
    d.replay_op(&op(&format!(
        r#"{{"live_pole": {{"device": "{device}"}}}}"#
    )))
    .unwrap_or_else(|e| panic!("press {device}: {e}"));
    d.frame();
    d.frame();
}

fn coil_on(d: &mut Drive) -> bool {
    d.app
        .learn_facts()
        .live_coils
        .iter()
        .any(|t| t.ends_with("-K1"))
}

fn lit(d: &mut Drive, pin: &str) -> bool {
    d.app
        .learn_facts()
        .live_pins
        .iter()
        .any(|p| p.ends_with(pin))
}

#[test]
fn a_fault_is_planted_when_its_step_opens_and_stays_repaired() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("fault-start-dead");
    d.frame();
    d.frame();
    assert!(
        d.app.learn_facts().faults.is_empty(),
        "nothing is wrong yet"
    );
    open_at(&mut d, "fault-start-dead", "try");
    let names = d.app.learn_facts().faults;
    assert!(
        names.iter().any(|n| n.ends_with("-K1:A1")),
        "the fault sits on -K1:A1: {names:?}"
    );
    assert!(d.app.wb.live.on, "the live view is on");

    // The learner repairs it; stepping on does not plant it again.
    let ctx = d.ctx.clone();
    assert!(
        d.app
            .solve_op(&ctx, &op(r#"{"repair": "-K1"}"#))
            .unwrap()
            .is_ok()
    );
    d.frame();
    d.frame();
    assert!(d.app.learn_facts().faults.is_empty());
    assert!(
        d.app
            .solve_op(&ctx, &op(r#"{"repair": "-K1"}"#))
            .unwrap()
            .is_err(),
        "there is nothing left to repair"
    );

    // Ending the lesson leaves no fault behind, planted or not repaired.
    d.app
        .solve_op(
            &ctx,
            &op(r#"{"fault": {"defect": "coil_open", "device": "-K1"}}"#),
        )
        .unwrap()
        .unwrap();
    assert!(
        d.app
            .learn_facts()
            .faults
            .iter()
            .any(|n| n.ends_with("-K1"))
    );
    d.app.learn_project_changed();
    assert!(
        d.app.learn_facts().faults.is_empty(),
        "a lesson's faults do not outlive it"
    );
}

#[test]
fn a_bad_fault_is_refused_not_dropped() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.start_lesson("fault-start-dead");
    d.frame();
    let bad = d
        .app
        .solve_op(
            &ctx,
            &op(r#"{"fault": {"defect": "gremlins", "device": "-K1"}}"#),
        )
        .unwrap();
    assert!(bad.unwrap_err().contains("no fault kind"));
    let missing = d
        .app
        .solve_op(&ctx, &op(r#"{"fault": {"defect": "coil_open"}}"#))
        .unwrap();
    assert!(missing.unwrap_err().contains("needs `device`"));
}

#[test]
fn start_dead_shows_no_coil_and_a_dead_coil_feed() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "kind");
    press(&mut d, "-S1");
    assert!(!coil_on(&mut d), "the coil never pulls in");
    assert!(
        !lit(&mut d, "-K1:A1"),
        "and the coil pin never gets voltage"
    );
}

#[test]
fn wont_hold_drops_out_when_start_is_released() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-wont-hold", "kind");
    press(&mut d, "-S1");
    assert!(
        !coil_on(&mut d),
        "the coil drops out once start is released"
    );
}

#[test]
fn wont_stop_keeps_the_coil_in_after_stop() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-wont-stop", "kind");
    press(&mut d, "-S1");
    assert!(coil_on(&mut d), "start works");
    press(&mut d, "-S0");
    assert!(coil_on(&mut d), "stop does not drop the coil");
}

#[test]
fn welded_contactor_drops_the_coil_but_not_the_motor() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-welded-contactor", "kind");
    press(&mut d, "-S1");
    press(&mut d, "-S0");
    assert!(!coil_on(&mut d), "stop drops the coil");
    assert!(lit(&mut d, "-M1:U1"), "the motor is still fed");
}

#[test]
fn lost_phase_leaves_one_motor_terminal_dead() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-lost-phase", "kind");
    press(&mut d, "-S1");
    assert!(coil_on(&mut d), "control works");
    let live = ["-M1:U1", "-M1:V1", "-M1:W1"]
        .iter()
        .filter(|p| lit(&mut d, p))
        .count();
    assert_eq!(live, 2, "two of three motor terminals carry voltage");
}

#[test]
fn a_hidden_fault_is_not_announced_by_the_status_bar_or_the_title() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "try");
    assert!(d.app.wb.live.defects.any_masked(), "the lesson hides it");
    assert!(
        d.app.mode_chips().iter().all(|c| !c.alert),
        "no DEFECT INJECTED chip gives the fault away"
    );
    let card = d.app.card_header().unwrap_or_default();
    assert!(!card.contains("Fix it"), "title: {card}");
}

#[test]
fn the_header_of_a_planting_lesson_never_says_fix_it_not_even_after_the_repair() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "repair");
    let before = d.app.card_header().unwrap_or_default();
    let ctx = d.ctx.clone();
    d.app.learn_skip(&ctx);
    d.frame();
    d.frame();
    assert!(d.app.learn_facts().faults.is_empty(), "the fault is out");
    let after = d.app.card_header().unwrap_or_default();
    assert!(
        !before.contains("Fix it") && !after.contains("Fix it"),
        "{before} / {after}"
    );
}

#[test]
fn do_it_for_me_repairs_a_planted_fault_on_the_repair_step() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "repair");
    assert!(!d.app.learn_facts().faults.is_empty(), "a fault is planted");
    let ctx = d.ctx.clone();
    d.app.learn_skip(&ctx);
    d.frame();
    d.frame();
    assert!(
        d.app.learn_facts().faults.is_empty(),
        "Do it for me took the fault out"
    );
    assert_ne!(step(&d), "repair", "and the lesson moved on");
}

#[test]
fn repair_all_takes_out_a_welded_contact_fault_too() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("fault-start-dead");
    d.frame();
    let ctx = d.ctx.clone();
    d.app
        .solve_op(
            &ctx,
            &op(r#"{"fault": {"defect": "contact_welded", "device": "-K1", "pin": "13"}}"#),
        )
        .unwrap()
        .unwrap();
    assert!(!d.app.learn_facts().faults.is_empty());
    d.app
        .solve_op(&ctx, &op(r#"{"repair": "*"}"#))
        .unwrap()
        .unwrap();
    assert!(d.app.learn_facts().faults.is_empty());
}

/// B5-44, B5-38: after Repair the plant is as drawn, so start then stop leaves the motor
/// without voltage (a welded pole used to stay closed in the live circuit after its row was
/// repaired).
#[test]
fn after_repairing_a_welded_contactor_stop_leaves_the_motor_dead() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-welded-contactor", "repair");
    d.replay_op(&op(r#"{"page": "Control circuit"}"#)).unwrap();
    d.frame();
    d.frame();
    press(&mut d, "-S1");
    press(&mut d, "-S0");
    assert!(lit(&mut d, "-M1:U1"), "the welded poles keep the motor fed");
    let ctx = d.ctx.clone();
    d.app
        .solve_op(&ctx, &op(r#"{"repair": "*"}"#))
        .unwrap()
        .unwrap();
    d.frame();
    d.frame();
    assert!(!lit(&mut d, "-M1:U1"), "the repaired poles let go (B5-44)");
    assert!(d.app.learn_facts().faults.is_empty(), "repaired");
    assert!(!coil_on(&mut d), "nothing is latched in after the repair");
    press(&mut d, "-S1");
    assert!(coil_on(&mut d), "start pulls the coil in");
    assert!(lit(&mut d, "-M1:U1"), "and the motor runs");
    press(&mut d, "-S0");
    assert!(!coil_on(&mut d), "stop drops the coil");
    assert!(!lit(&mut d, "-M1:U1"), "and the motor is dead (B5-44)");
}

/// B5-38: a coil that was latched on before the repair does not stay on after it.
#[test]
fn a_coil_latched_on_before_the_repair_is_off_after_it() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-wont-stop", "repair");
    press(&mut d, "-S1");
    assert!(coil_on(&mut d), "the fault keeps the coil in");
    let ctx = d.ctx.clone();
    d.app
        .solve_op(&ctx, &op(r#"{"repair": "*"}"#))
        .unwrap()
        .unwrap();
    d.frame();
    d.frame();
    assert!(
        !coil_on(&mut d),
        "the repair left the coil latched on (B5-38)"
    );
}

#[test]
fn the_first_save_of_a_lesson_copy_takes_the_file_name() {
    let (dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "try");
    d.app.project_path = None;
    assert!(d.app.name_and_save(&dir.path().join("My motor.kopercad")));
    assert_eq!(d.app.project_name().as_deref(), Some("My motor"));
}

fn symbol(d: &Drive, device: &str) -> novo_core::SymbolId {
    let p = d.app.backend.document().unwrap().project();
    let (found, _) = p
        .symbols()
        .filter_map(|s| {
            let tag = p.device(s.device()?)?.tag.to_string();
            tag.ends_with(device)
                .then_some((s.id, s.pass_through.len()))
        })
        .find(|(_, poles)| *poles > 0)
        .unwrap_or_else(|| panic!("{device} has no contact"));
    found
}

/// A break at the coil terminal leaves the contacts before it closed and live (B7-54).
#[test]
fn a_break_at_the_coil_leaves_the_contacts_before_it_closed_and_live() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "try");
    let (s1, f2) = (symbol(&d, "-S1"), symbol(&d, "-F2"));
    let project = d.app.backend.document().unwrap().project().clone();
    // Start held down.
    d.app.wb.live.press(&project, s1, 0);
    assert!(d.app.wb.live.poles.is_closed(f2, 0));
    assert!(lit(&mut d, "-F2:95") && lit(&mut d, "-F2:96"));
    assert!(!lit(&mut d, "-K1:A1"));
}

/// Clicking a contact to select it, as the step asks, does not also switch it (B7-54).
#[test]
fn a_click_in_a_select_step_leaves_the_contact_as_it_is() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "fault-start-dead", "find");
    let f2 = symbol(&d, "-F2");
    d.app.live_pole_clicked(f2, 0, false);
    d.frame();
    assert!(d.app.wb.live.poles.is_closed(f2, 0));
}

/// Live view off and on keeps the lesson's hidden faults, and no repair step ticks (R2B72-5).
#[test]
fn hidden_faults_survive_the_live_view_being_turned_off_and_on() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "alu-selfcheck-faults", "first");
    assert_eq!(d.app.wb.live.defects.count(), 2);
    let ctx = d.ctx.clone();
    // Escape, the card's close button and the workspaces all go through `leave`.
    d.app.wb.live.leave();
    for _ in 0..4 {
        d.frame();
    }
    d.app
        .solve_op(&ctx, &op(r#"{"command": "sim.live"}"#))
        .unwrap()
        .unwrap();
    for _ in 0..4 {
        d.frame();
    }
    assert!(d.app.wb.live.on);
    assert_eq!(d.app.wb.live.defects.count(), 2);
    assert!(d.app.wb.live.defects.any_masked(), "still hidden");
    assert_eq!(step(&d), "first");
}

/// PC2-62: in the self-check a welded contactor pole is drawn like its siblings, not marked.
#[test]
fn a_self_check_does_not_mark_the_welded_pole() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "alu-selfcheck-faults", "first");
    let k3 = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .symbols()
        .find(|s| {
            let project = d.app.backend.document().unwrap().project();
            s.pass_through.len() == 3
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|dev| dev.tag.to_string().ends_with("-K3"))
        })
        .expect("the main poles of K3")
        .clone();
    let project = d.app.backend.document().unwrap().project().clone();
    let solved = d.app.wb.live.solved(&project, 0.0);
    let mut badges = crate::app::live::pole_badges(&project, k3.page, &solved.settled.poles);
    let of_k3 = |badges: &[crate::app::live::PoleBadge]| -> Vec<(bool, bool)> {
        badges
            .iter()
            .filter(|b| b.symbol == k3.id)
            .map(|b| (b.closed, b.mixed))
            .collect()
    };
    assert!(
        of_k3(&badges).iter().any(|b| b.1),
        "the weld splits the poles"
    );
    crate::app::live::hide_split_poles(
        &project,
        &mut badges,
        &solved.settled.driven,
        &solved.settled.energized,
    );
    let badges = of_k3(&badges);
    assert_eq!(badges, [(false, false); 3]);
}

/// Another project dropping the faults is not a repair: the step stays open.
#[test]
fn faults_dropped_for_another_project_tick_no_repair_step() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "alu-selfcheck-faults", "first");
    let ctx = d.ctx.clone();
    d.app
        .solve_op(&ctx, &op(r#"{"repair": "-K2"}"#))
        .unwrap()
        .unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "second");
    d.app.learn_project_changed();
    for _ in 0..4 {
        d.frame();
    }
    assert!(d.app.learn_facts().faults.is_empty());
    let run = d.app.learn.run.as_ref().unwrap();
    assert_eq!(run.phase(), novo_learn::Phase::Active);
    assert_eq!(step(&d), "second");
}

/// A conductor the person breaks is marked on the drawing; a lesson's hidden one is not.
#[test]
fn only_your_own_broken_conductor_is_marked_on_the_drawing() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "alu-305-analog-loop", "break");
    let ctx = d.ctx.clone();
    d.app
        .solve_op(
            &ctx,
            &op(r#"{"fault": {"defect": "conductor_open", "at": "-B6:+"}}"#),
        )
        .unwrap()
        .unwrap();
    d.frame();
    assert_eq!(d.app.wb.live.defects.count(), 1);
    assert!(d.app.wb.live.defects.visible_breaks().is_empty(), "planted");
    d.app.wb.live.defects.repair_all();
    d.app
        .wb
        .live
        .defects
        .inject(novo_sim::inject::Defect::ConductorOpen {
            at: "-B6:+".to_owned(),
        });
    assert_eq!(d.app.wb.live.defects.visible_breaks(), ["-B6:+"]);
}

/// A hidden earth fault trips the breaker without the message saying why (B7-80).
#[test]
fn a_trip_from_a_hidden_fault_does_not_name_its_cause() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "alu-323-earth-fault", "try");
    for _ in 0..30 {
        d.frame();
    }
    let said: Vec<&str> = d.app.messages.iter().map(|m| m.text.as_str()).collect();
    assert!(said.iter().any(|t| t.ends_with("tripped")), "{said:?}");
    assert!(
        !said.iter().any(|t| t.contains("short circuit")),
        "{said:?}"
    );
}

/// No way of putting the live view away repairs a lesson's fault, in any fault lesson
/// (build 8 walk: Close on the Live card ticked "Repair it").
#[test]
fn closing_the_live_view_repairs_no_lesson_fault() {
    let ids: Vec<String> = {
        let (_dir, d) = drive();
        d.app
            .learn
            .catalog
            .entries
            .iter()
            .filter(|e| e.lesson.steps.iter().any(|s| !s.plant.is_empty()))
            .map(|e| e.lesson.id.clone())
            .collect()
    };
    assert!(ids.iter().any(|id| id == "first-fault"), "{ids:?}");
    for id in ids {
        let (_dir, mut d) = drive();
        d.app.start_lesson(&id);
        d.frame();
        d.frame();
        let ctx = d.ctx.clone();
        for _ in 0..40 {
            if d.app.wb.live.defects.count() > 0 {
                break;
            }
            d.app.learn_skip(&ctx);
            d.frame();
            d.frame();
        }
        let faults = d.app.wb.live.defects.count();
        assert!(faults > 0, "{id} planted nothing");
        let at = step(&d);
        let settle = |d: &mut Drive| {
            for _ in 0..4 {
                d.frame();
            }
        };
        if !d.app.wb.live.on {
            d.app.toggle_live();
            settle(&mut d);
        }
        // Shift+L off and on.
        d.app.toggle_live();
        settle(&mut d);
        d.app.toggle_live();
        settle(&mut d);
        // The card's Close button and Escape end in these two.
        d.app.wb.live.leave();
        settle(&mut d);
        d.app.toggle_live();
        d.app.wb.live.escape();
        settle(&mut d);
        // Another simulation, and another workspace and back.
        for command in ["simulate.motor-start", "view.protection", "heat.simulate"] {
            d.app.toggle_live();
            d.app.run_command(&ctx, command, None);
            settle(&mut d);
        }
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Reports);
        settle(&mut d);
        d.app
            .switch_workspace(crate::app::workspace::Workspace::Schematic);
        settle(&mut d);
        assert_eq!(d.app.wb.live.defects.count(), faults, "{id}");
        assert_eq!(step(&d), at, "{id}: a step ticked by itself");
    }
}

fn pulled_in(d: &mut Drive, tag: &str) -> bool {
    d.app
        .learn_facts()
        .live_coils
        .iter()
        .any(|t| t.ends_with(tag))
}

/// Skips forward (from wherever the lesson is) until `until` is the open step.
fn skip_to(d: &mut Drive, until: &str) {
    let ctx = d.ctx.clone();
    for _ in 0..12 {
        if step(d) == until {
            return;
        }
        d.app.learn_skip(&ctx);
        // A step the button does with the pointer takes frames.
        for _ in 0..600 {
            if !d.app.learn_hand_busy() {
                break;
            }
            d.frame();
        }
        d.frame();
        d.frame();
    }
    assert_eq!(step(d), until);
}

/// A repair rests the lines the proof depends on: a line still sealed in from the try before
/// the repair pulled the proof's coil in by itself, and "Prove the repair" ticked without a
/// press.
#[test]
fn a_proof_after_repair_waits_for_the_learner_to_start_the_line() {
    for (lesson, button, prove, proof) in [
        ("alu-323-belt-two-waits", "-S2", "prove", "-K2"),
        ("alu-323-belt-one-held", "-S2", "prove", "-K1"),
        ("tin-fault-wont-stop", "-S1", "verify", "-K1"),
    ] {
        let (_dir, mut d) = drive();
        open_at(&mut d, lesson, "try");
        // Start, and let go: what seals in stays in.
        press(&mut d, button);
        press(&mut d, button);
        skip_to(&mut d, "repair");
        let ctx = d.ctx.clone();
        d.app
            .solve_op(&ctx, &op(r#"{"repair": "*"}"#))
            .unwrap()
            .unwrap();
        for _ in 0..6 {
            d.frame();
        }
        // Time passes: a line left sealed in would run its timers out and pull the proof in.
        for _ in 0..4 {
            let project = d.app.backend.document().unwrap().project();
            d.app.wb.live.solved(project, 120.0);
        }
        assert_eq!(step(&d), prove, "{lesson}");
        assert!(
            !pulled_in(&mut d, proof),
            "{lesson}: {proof} came in by itself"
        );
    }
}

/// PC2-182: a fault lesson continued after a restart has its live view and the fault the
/// learner made back, not only its drawing.
#[test]
fn continuing_after_a_restart_brings_back_live_and_the_learners_fault() {
    const LESSON: &str = "alu-323-wrong-phase-order";
    let (dir, mut d) = drive();
    open_at(&mut d, LESSON, "meter");
    for _ in 0..4 {
        d.frame();
    }
    let mut again = Drive::new(&dir.path().join("untitled2"));
    again.app.learn.reload();
    again
        .app
        .learn
        .use_progress_file(dir.path().join("learn.json"));
    again.app.start_lesson(LESSON);
    for _ in 0..4 {
        again.frame();
    }
    assert_eq!(step(&again), "meter");
    assert!(again.app.wb.live.on, "live view");
    assert_eq!(again.app.wb.live.defects.count(), 1, "the swapped phases");
}

/// PC2-260: a lesson with a page of its own does not open in the workspace the lesson before
/// left, such as Commissioning.
#[test]
fn a_lesson_with_its_own_page_opens_on_the_schematic() {
    use crate::app::workspace::Workspace;
    let (_dir, mut d) = drive();
    d.app.start_lesson("alu-323-wrong-phase-order");
    d.frame();
    d.app.switch_workspace(Workspace::Commissioning);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Commissioning);
    d.app.start_lesson("alu-313-reuse-parts");
    d.frame();
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Schematic);
}

/// A single click on a fuse's badge only picks it, so the button has to double-click to pull it.
#[test]
fn do_it_for_me_pulls_a_fuse() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "measure-dead", "off");
    // One press only: a second press of a button that could not do the step moves on anyway.
    let ctx = d.ctx.clone();
    d.app.learn_skip(&ctx);
    for _ in 0..600 {
        d.frame();
        if step(&d) != "off" {
            break;
        }
    }
    assert_eq!(step(&d), "test-tester", "the fuses of -F1 are still in");
}

/// LS-TRIP: the lesson plants the trip on `-Q1`, the device is `=MCC+CAB-Q1`, and "Switch on"
/// did nothing and said nothing.
#[test]
fn switch_on_says_why_a_breaker_tripped_by_a_lesson_stays_off() {
    let (_dir, mut d) = drive();
    open_at(&mut d, "mcc-one-trips", "guess");
    let project = d.app.backend.document().unwrap().project();
    let pole = |tag: &str| {
        project
            .symbols()
            .find(|s| {
                s.pass_through.len() == 3
                    && s.device()
                        .and_then(|id| project.device(id))
                        .is_some_and(|x| x.tag.to_string().ends_with(tag))
            })
            .expect("a pole of the breaker")
            .id
    };
    let (breaker, other) = (pole("-Q1"), pole("-Q2"));
    // -Q1's trip is not -Q2's: the healthy breaker goes off and on again and is not refused.
    for _ in 0..2 {
        d.app.live_pole_clicked(other, 0, true);
        assert_eq!(d.app.wb.live.refused_text(), None);
    }
    d.app.live_pole_clicked(breaker, 0, true);
    let said = d.app.wb.live.refused_text();
    assert!(
        said.is_some_and(|t| t.contains("does not stay on")),
        "{said:?}"
    );
}

/// B7-609: in a step that takes a reading, clicking two pins with no meter out drew a wire in
/// the lesson's drawing.
#[test]
fn clicked_pins_draw_no_wire_while_a_step_asks_for_a_reading() {
    use eframe::egui;
    let (_dir, mut d) = drive();
    open_at(&mut d, "tin-fault-plc-sensor-wire", "contact");
    for _ in 0..30 {
        d.frame();
    }
    let wires = |d: &Drive| d.app.backend.document().unwrap().project().wires().count();
    let before = wires(&d);
    for pin in [0, 1] {
        let project = d.app.backend.document().unwrap().project();
        let switch = project
            .symbols()
            .find(|s| {
                Some(s.page) == d.app.current_page
                    && s.device()
                        .and_then(|id| project.device(id))
                        .is_some_and(|x| x.tag.to_string().ends_with("-B3"))
            })
            .expect("-B3 is on the page shown")
            .id;
        let at = project
            .endpoint_position(novo_core::Endpoint::pin(switch, pin))
            .unwrap();
        let (_, canvas) = d.app.wb.pointer.canvas_area.expect("the canvas was shown");
        let view = d.app.canvas.schematic().unwrap();
        let p = view
            .canvas
            .viewport
            .world_to_screen(novo_canvas::Vec2::new(at.x as f32, at.y as f32));
        let p = canvas.min + egui::vec2(p.x, p.y);
        let button = |pressed| egui::Event::PointerButton {
            pos: p,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        d.frame_with(vec![egui::Event::PointerMoved(p)]);
        d.frame_with(vec![button(true)]);
        d.frame_with(vec![button(false)]);
        d.frame();
        let view = d.app.canvas.schematic().unwrap();
        assert!(!view.editor.tool_active(), "pin {pin} started a wire");
    }
    assert_eq!(wires(&d), before);
}
