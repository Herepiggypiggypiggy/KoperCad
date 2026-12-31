//! Steps tick from what really happened (walk 2 of 2026-12-17): a command that answered "nothing
//! to do" does not tick its step; the context menu and the card's own check boxes tick the steps
//! that name them.

use crate::app::lesson::verify_cables_tests::Lv;
use crate::app::workspace::Workspace;
use eframe::egui;

/// Skips ahead to step `id`.
fn skip_to(lv: &mut Lv, id: &str) {
    for _ in 0..30 {
        if lv.step() == id {
            return;
        }
        lv.d.app.learn_move(crate::app::learn::Move::Skip);
        lv.frames(1);
    }
    panic!("step `{id}` not reached, at `{}`", lv.step());
}

#[test]
fn see_every_occurrence_with_nothing_selected_does_not_tick() {
    let mut lv = Lv::start("cross-references");
    skip_to(&mut lv, "all");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "nav.all_references", None);
    lv.frames(3);
    assert_eq!(lv.last(), "Select a device that is drawn somewhere first");
    let run = lv.d.app.learn.run.as_ref().unwrap();
    assert!(!run.is_done("all"), "a failed command ticked the step");
    // What the learner did in the step before: the coil is selected.
    let select =
        lv.d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .lesson()
            .steps
            .iter()
            .find(|s| s.id == "select-coil")
            .unwrap()
            .solve
            .clone();
    for op in &select {
        lv.d.replay_op(op).unwrap();
    }
    lv.frames(2);
    lv.d.app.run_command(&ctx, "nav.all_references", None);
    lv.ticked("all");
}

#[test]
fn duplicate_page_from_the_context_menu_ticks_its_step() {
    let mut lv = Lv::start("tags-and-pages");
    skip_to(&mut lv, "duplicate");
    lv.not_yet("duplicate");
    let page = lv.d.doc().project().pages().next().unwrap().id;
    lv.d.app
        .perform(crate::app::outline::tree::Act::DuplicatePage(page));
    lv.ticked("duplicate");
}

/// The steps walk 2 found not ticking, each replayed through the real controls from the lesson's
/// own `solve`: the lamp step of predict-the-starter (a bare tag in a `lit` check), "Current paths"
/// in the live view (its click is told to the lesson), "With fan" saved in the variants window, the
/// feed row that waits for Esc, the keymap sheet and the page duplicated from the context menu.
#[test]
fn the_walk_2_steps_replay_to_a_tick() {
    use crate::app::gate1_tests::Drive;
    for (id, steps) in [
        ("predict-the-starter", vec!["see-lamp"]),
        ("live-view", vec!["current-paths"]),
        ("alu-315-variants", vec!["fan-on"]),
        ("potentials", vec!["row"]),
        ("time-savers", vec!["keymap-sheet"]),
        ("tags-and-pages", vec!["duplicate"]),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.learn.advance_after = std::time::Duration::ZERO;
        let outcomes = d.replay_lesson(id);
        assert!(!outcomes.is_empty(), "{id}: the lesson did not start");
        for want in steps {
            let (_, outcome) = outcomes
                .iter()
                .find(|(s, _)| s == want)
                .unwrap_or_else(|| panic!("{id}: no step {want}"));
            let seen = format!("{outcome:?}");
            // The lamp step has nothing to do: the step before lights the lamp.
            // Now a reading step (the learner presses Next), so it reports Reading.
            let lamp = want == "see-lamp" && (seen == "Unverified" || seen == "Reading");
            // The variants window's Save button is below its fold (a `manual` step).
            let manual = want == "fan-on" && seen.starts_with("Manual");
            assert!(seen == "Ticked" || lamp || manual, "{id}/{want}: {seen}");
        }
    }
}

#[test]
fn jumping_to_the_next_problem_with_none_does_not_report_the_command() {
    // F23-2: the status said "No problems on the drawing" and the step ticked anyway. A lesson
    // that is not about the checks keeps the list empty, so the jump finds nothing.
    let mut lv = Lv::start("tags-and-pages");
    assert!(lv.d.app.learn.quiet_checks());
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "check.next_problem", None);
    lv.frames(3);
    assert_eq!(lv.last(), crate::app::checks::CHECKS_OFF);
    lv.d.app.run_command(&ctx, "check.previous_problem", None);
    lv.frames(3);
    assert_eq!(lv.last(), crate::app::checks::CHECKS_OFF);
    for id in ["check.next_problem", "check.previous_problem"] {
        let seen =
            lv.d.app
                .learn
                .run
                .as_ref()
                .unwrap()
                .has_seen(&novo_learn::Event::Command(id.to_owned()));
        assert!(!seen, "{id}: a jump with nothing to jump to was reported");
    }
}

#[test]
fn a_lesson_about_reviewing_shows_the_problem_list() {
    // F23-1: the lesson ran with the list silenced, so a loose breaker read "No issues".
    let lv = Lv::start("tin201-review-your-own");
    assert!(!lv.d.app.learn.quiet_checks());
}

/// Opening a report from the Reports list ticks the step that waits for the report's command, as
/// Ctrl+K does (re-walk build 4: two kop404 lessons never ticked from the list the text names).
#[test]
fn picking_a_report_in_the_list_ticks_its_command_step() {
    for (lesson, step, report) in [
        (
            "kop404-cables-between-locations",
            "schedule",
            "cableschedule",
        ),
        ("protection-and-single-line", "single-line", "singleline"),
        (
            "kop404-supply-and-space-limits",
            "single-line",
            "singleline",
        ),
        ("kop404-supply-and-space-limits", "copper", "bom"),
        // R2B31-1, R2B34-3: the Tin workshop lessons wait for the same command.
        ("cut-lengths", "cut-list", "cutlist"),
        ("panel-labels", "see-labels", "labels"),
    ] {
        let mut lv = Lv::start(lesson);
        skip_to(&mut lv, step);
        lv.not_yet(step);
        lv.d.app.pick_report(report);
        lv.ticked(step);
    }
}

/// F2 on a device ticks the rename step; without a device selected it does not (R2B68-2).
#[test]
fn renaming_a_device_ticks_its_step_only_with_a_device_selected() {
    let mut lv = Lv::start("tin201-naming-and-tags");
    skip_to(&mut lv, "rename");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "edit.rename", None);
    lv.frames(3);
    let nothing_selected = lv.d.app.learn.run.as_ref().unwrap().is_done("rename");
    let select =
        lv.d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .lesson()
            .steps
            .iter()
            .find(|s| s.id == "select-k1")
            .unwrap()
            .solve
            .clone();
    for op in &select {
        lv.d.replay_op(op).unwrap();
    }
    lv.frames(2);
    if nothing_selected {
        panic!("the rename step ticked with nothing selected");
    }
    lv.d.app.run_command(&ctx, "edit.rename", None);
    lv.ticked("rename");
}

/// The real F2 key opens the box on the drawing, and that ticks the rename step too.
#[test]
fn the_f2_key_on_the_drawing_ticks_the_rename_step() {
    let mut lv = Lv::start("tin201-naming-and-tags");
    skip_to(&mut lv, "select-k1");
    let select =
        lv.d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .lesson()
            .steps
            .iter()
            .find(|s| s.id == "select-k1")
            .unwrap()
            .solve
            .clone();
    for op in &select {
        lv.d.replay_op(op).unwrap();
    }
    skip_to(&mut lv, "rename");
    lv.not_yet("rename");
    lv.key(eframe::egui::Key::F2, eframe::egui::Modifiers::NONE);
    lv.ticked("rename");
}

/// B5-48: the tie step must not tick when the command was refused because nothing was tied.
#[test]
fn a_refused_tie_does_not_tick_the_tie_step() {
    let mut lv = Lv::start("alu-315-variants");
    skip_to(&mut lv, "tie-power");
    let ctx = lv.d.ctx.clone();
    lv.d.app
        .run_command(&ctx, "project.tie", Some("cooling fan"));
    lv.frames(3);
    assert!(
        !lv.d.app.learn.run.as_ref().unwrap().is_done("tie-power"),
        "the tie step ticked on a refused command"
    );
}

/// F16-1: deleting the jumper ticked "stop must stop" without stop ever being pressed: with a
/// live view that was not latched in, no coil is on.
#[test]
fn stop_must_stop_does_not_tick_from_the_edit_alone() {
    for toggle_live in [false, true] {
        let mut lv = Lv::start("motor-wont-stop");
        skip_to(&mut lv, "stop");
        if toggle_live {
            let ctx = lv.d.ctx.clone();
            lv.d.app.run_command(&ctx, "sim.live", None);
            lv.frames(3);
        }
        let solve =
            lv.d.app
                .learn
                .run
                .as_ref()
                .unwrap()
                .lesson()
                .steps
                .iter()
                .find(|s| s.id == "stop")
                .unwrap()
                .solve
                .clone();
        for op in &solve[..2] {
            lv.d.replay_op(op).unwrap();
        }
        lv.frames(10);
        lv.not_yet("stop");
    }
}

/// B7-22: the Problems button on the bottom bar ticks the step that waits for Problems.
#[test]
fn the_problems_button_of_the_bar_ticks_the_problems_step() {
    let mut lv = Lv::start("alu-selfcheck-faults");
    skip_to(&mut lv, "run-checks");
    lv.not_yet("run-checks");
    let ctx = lv.d.ctx.clone();
    lv.d.app.rail_click(&ctx, "check.problems");
    lv.frames(3);
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("run-checks"));
}

/// NEW-IMPORT-TICK: a file the import refuses leaves the import step unticked.
#[test]
fn a_failed_macro_import_does_not_tick_the_import_step() {
    let mut lv = Lv::start("blocks-and-macros");
    skip_to(&mut lv, "import");
    let broken = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/macros-broken/Broken.kcmacro");
    // As the command and the Import button do: report the command, then take the file in.
    lv.d.app.learn_command("macro.import");
    lv.d.app.macro_import_file(&broken);
    lv.frames(3);
    assert!(
        !lv.d.app.learn.run.as_ref().unwrap().is_done("import"),
        "the import step ticked on a refused file"
    );
}

/// The same for any command whose job fails while it runs, such as an export that cannot write.
#[test]
fn a_command_whose_job_fails_does_not_tick_its_step() {
    let mut lv = Lv::start("first-bom");
    skip_to(&mut lv, "open-bom");
    lv.d.app.learn.running = Some("report.bom".to_owned());
    lv.d.app.learn_command("report.bom");
    lv.d.app.job_fail(
        "export",
        "Export failed",
        crate::app::Level::Error,
        "disk full",
    );
    lv.d.app.learn.running = None;
    lv.frames(3);
    assert!(!lv.d.app.learn.run.as_ref().unwrap().is_done("open-bom"));
}

/// The good case still ticks: the same path with a file that reads.
#[test]
fn a_good_macro_import_ticks_the_import_step() {
    let mut lv = Lv::start("blocks-and-macros");
    skip_to(&mut lv, "import");
    let dir = tempfile::tempdir().unwrap();
    lv.d.app.wb.macro_windows.browser = crate::app::macros::browser::MacroBrowser::with_library(
        novo_parts::MacroLibrary::new(dir.path().join("Macros"), "user"),
    );
    let good = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/macros-import/colleague-heater.kcmacro");
    lv.d.app.learn_command("macro.import");
    lv.d.app.macro_import_file(&good);
    lv.frames(3);
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("import"));
}

/// A save dialog that is cancelled writes nothing, so the step stays open; a written file ticks it.
#[test]
fn a_cancelled_save_does_not_tick_and_a_save_does() {
    let mut lv = Lv::start("your-project-file");
    skip_to(&mut lv, "save");
    let ctx = lv.d.ctx.clone();
    // Unit tests cancel every dialog.
    lv.d.app.run_command(&ctx, "file.save", None);
    lv.frames(3);
    assert!(!lv.d.app.learn.run.as_ref().unwrap().is_done("save"));
    let dir = tempfile::tempdir().unwrap();
    lv.d.app.learn_command("file.save");
    assert!(lv.d.app.save_to(&dir.path().join("pump.kopercad")));
    lv.frames(3);
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("save"));
}

/// Laptop walk of 24 December: a cancelled file window ticked "open the file in the import
/// preview", and the next step then asked the learner to read a window that was not there.
#[test]
fn a_cancelled_import_does_not_tick_the_import_step() {
    for (lesson, command) in [
        ("alu-316-eplan", "file.import_eplan"),
        ("alu-316-aml", "file.import_aml"),
        ("alu-316-dxf", "file.import_dxf_background"),
        ("alu-316-parts-table", "parts.import_table"),
    ] {
        let mut lv = Lv::start(lesson);
        let step = if lesson == "alu-316-dxf" {
            "import-background"
        } else {
            "open-import"
        };
        skip_to(&mut lv, step);
        let ctx = lv.d.ctx.clone();
        // In a unit test the file window answers "cancelled".
        lv.d.app.run_command(&ctx, command, None);
        lv.frames(3);
        assert!(
            !lv.d.app.learn.run.as_ref().unwrap().is_done(step),
            "{lesson}: a cancelled import ticked `{step}`"
        );
    }
}

/// B7-46: a cancelled export leaves the step that waits for the pack unticked.
#[test]
fn a_cancelled_macro_export_does_not_tick_the_export_step() {
    let mut lv = Lv::start("kop409-macros-as-products");
    let step = "pack";
    skip_to(&mut lv, step);
    let ctx = lv.d.ctx.clone();
    // In a unit test the file window answers "cancelled".
    lv.d.app.run_command(&ctx, "macro.export_pack", None);
    lv.frames(3);
    assert!(!lv.d.app.learn.run.as_ref().unwrap().is_done(step));
}

/// A question the program asks covers the lesson card, so Next cannot be pressed: the ticked step
/// moves on by itself, and the step that wants the question answered opens with it still there.
#[test]
fn a_covering_question_moves_a_ticked_step_on() {
    let mut lv = Lv::start("first-handover");
    lv.d.app.learn.advance_after = std::time::Duration::MAX;
    lv.d.app.learn_move(crate::app::learn::Move::Next);
    lv.frames(3);
    assert_eq!(lv.step(), "start");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "export.handover", None);
    lv.frames(3);
    assert!(lv.d.app.wb.revisions.handover.is_some(), "no question");
    std::thread::sleep(std::time::Duration::from_millis(1700));
    lv.frames(3);
    assert_eq!(lv.step(), "choose");
    assert!(
        lv.d.app.wb.revisions.handover.is_some(),
        "the question closed"
    );
}

/// One Next click moves at most one step, also when the next step is already
/// true when it opens and when the button is held for a while (walk batch 28).
#[test]
fn one_next_click_moves_one_step() {
    for id in [
        "read-an-example",
        "first-control",
        "first-fault",
        "live-view",
    ] {
        for held in [0, 40] {
            let mut lv = Lv::start(id);
            // As the product does: a ticked step waits for Next.
            lv.d.app.learn.advance_after = std::time::Duration::from_secs(3600);
            for _ in 0..40 {
                let Some(run) = lv.d.app.learn.run.as_ref() else {
                    break;
                };
                let Some(step) = run.step() else { break };
                let (before, solve) = (run.index(), step.solve.clone());
                for op in &solve {
                    let _ = lv.d.replay_op(op);
                    lv.frames(3);
                }
                lv.frames(2);
                let next = lv.widgets().into_iter().find(|(l, _)| {
                    l.trim_end_matches(|c: char| !c.is_alphabetic()).trim() == "Next"
                });
                if let Some((_, rect)) = next {
                    let pos = rect.center();
                    lv.d.frame_with(vec![egui::Event::PointerMoved(pos)]);
                    let button = |pressed| egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    };
                    lv.d.frame_with(vec![button(true)]);
                    lv.frames(held);
                    lv.d.frame_with(vec![button(false)]);
                    lv.frames(8);
                }
                let after = |lv: &Lv| lv.d.app.learn.run.as_ref().map(|r| r.index());
                let moved = after(&lv).unwrap_or(before + 1) - before;
                assert!(
                    moved <= 1,
                    "{id} step {before}: moved {moved} steps (held {held})"
                );
                if moved == 0 {
                    lv.d.app.learn_move(crate::app::learn::Move::Skip);
                    lv.frames(2);
                }
                if after(&lv) == Some(before) {
                    break;
                }
            }
        }
    }
}

/// A step that ticks on opening a menu moves on by itself: Next would close the
/// menu, and the step after it asks for an entry in it.
#[test]
fn an_open_menu_moves_a_ticked_step_on_and_stays_open() {
    let mut lv = Lv::start("alu-322-several-pages");
    lv.d.app.learn.advance_after = std::time::Duration::MAX;
    skip_to(&mut lv, "open-new");
    // The page list folds behind Pages; its New button opens a menu.
    let find = |lv: &mut Lv, name: &str| {
        lv.widgets()
            .into_iter()
            .find(|(l, _)| l.trim_start_matches(|c: char| !c.is_alphabetic()) == name)
            .map(|(_, r)| r)
    };
    if find(&mut lv, "New").is_none() {
        let pages = find(&mut lv, "Pages").expect("Pages");
        lv.click_screen(pages.center());
    }
    let new = find(&mut lv, "New").expect("the New button of the page list");
    lv.click_screen(new.center());
    assert!(egui::Popup::is_any_open(&lv.d.ctx), "no menu");
    std::thread::sleep(std::time::Duration::from_millis(1700));
    lv.frames(3);
    assert_eq!(lv.step(), "several");
    assert!(egui::Popup::is_any_open(&lv.d.ctx), "the menu closed");
}

/// What typing in the Length m box of the wire at `pin` stores.
fn set_length(lv: &mut Lv, pin: &str, metres: f64) {
    let doc = lv.d.app.backend.document_mut().unwrap();
    let project = doc.project();
    let wires: Vec<_> = novo_learn::check::pins_named(project, pin)
        .into_iter()
        .flat_map(|p| project.wires_at(p))
        .collect();
    assert!(!wires.is_empty(), "no wire at {pin}");
    doc.transact("length", |tx| {
        for id in &wires {
            tx.update::<novo_core::Wire>(*id, |w| {
                w.properties
                    .insert("length_m".into(), novo_core::Value::Float(metres));
            })?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn the_cable_length_steps_tick_on_the_length_they_ask_for() {
    for (id, step, pin, metres) in [
        ("tin208-short-circuit", "length", "-Q10:2", 40.0),
        ("tin208-single-line", "length", "-Q1:2", 30.0),
    ] {
        let mut lv = Lv::start(id);
        skip_to(&mut lv, step);
        lv.not_yet(step);
        set_length(&mut lv, pin, metres);
        lv.frames(2);
        lv.ticked(step);
    }
}

#[test]
fn the_renumber_preview_ticks_the_step_that_asks_to_read_it() {
    let mut lv = Lv::start("tin213-numbering-schemes");
    skip_to(&mut lv, "read-preview");
    lv.not_yet("read-preview");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "wires.renumber", None);
    lv.frames(3);
    lv.ticked("read-preview");
}

/// Writing the field results file ticks the step that waits for it (walk of build 8: the file was
/// written and the card stayed, because the export named no file to the lesson).
#[test]
fn writing_the_field_results_ticks_the_export_step() {
    let mut lv = Lv::start("alu-312-field");
    lv.d.app.learn.advance_after = std::time::Duration::MAX;
    for _ in 0..3 {
        lv.d.app.learn_move(crate::app::learn::Move::Skip);
        lv.frames(2);
    }
    assert_eq!(lv.step(), "export");
    lv.d.app.learn_event(novo_learn::Event::Clicked(
        "commissioning.field_export".to_owned(),
    ));
    lv.frames(2);
    lv.not_yet("export");
    let dir = tempfile::tempdir().unwrap();
    let project = lv.d.doc().project();
    let package =
        novo_commissioning::FieldPackage::new("p", "q", "2026-12-25", &Default::default(), project);
    lv.d.app
        .write_field_results(&package, &dir.path().join("p.kcfield"));
    lv.frames(2);
    lv.ticked("export");
}

/// The export step of the variants lesson ticks on a real export: the PDF is written and the
/// message names it (it did not before, so the step never ticked).
#[test]
fn a_real_variant_pdf_export_ticks_the_export_step() {
    let mut lv = Lv::start("alu-315-variants");
    skip_to(&mut lv, "export-variant");
    // The two choices are saved by hand in the steps before, which Skip does not do.
    lv.d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("save", |tx| {
            novo_workflow::options::save_variant(tx, "With fan", "")
        })
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    lv.d.app.set_output_folder(Some(out.path().to_owned()));
    lv.not_yet("export-variant");
    lv.palette("export variant with fan");
    lv.ticked("export-variant");
}

/// B7-262: the live view and the PLC overview of one lesson do not stay on into the next.
#[test]
fn a_new_lesson_starts_with_the_live_view_and_plc_overview_closed() {
    let mut lv = Lv::start("tin206-first-program");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "sim.live", None);
    lv.d.app.run_command(&ctx, "plc.overview", None);
    lv.frames(3);
    assert!(lv.d.app.wb.live.on && lv.d.app.wb.plc.overview);
    lv.d.app.start_lesson("tags-and-pages");
    lv.frames(3);
    assert!(!lv.d.app.wb.live.on, "the live view stayed on");
    assert!(!lv.d.app.wb.plc.overview, "the PLC overview stayed open");
}

/// Batch 32: F8 starts at the warning (on the plate) and goes on from the Cabinet to the next
/// problem on the drawing.
#[test]
fn f8_goes_from_the_most_serious_problem_on_to_the_drawing() {
    let mut lv = Lv::start("first-checks");
    let key = |pressed| eframe::egui::Event::Key {
        key: eframe::egui::Key::F8,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: eframe::egui::Modifiers::NONE,
    };
    lv.frames(5);
    let press = |lv: &mut Lv| {
        lv.d.frame_with(vec![key(true)]);
        lv.d.frame_with(vec![key(false)]);
        lv.frames(4);
    };
    press(&mut lv);
    assert!(lv.last().starts_with("The door of +CAB"), "{}", lv.last());
    assert_eq!(lv.d.app.workspace(), Workspace::Cabinet);
    press(&mut lv);
    assert_eq!(lv.d.app.workspace(), Workspace::Schematic, "{}", lv.last());
    assert!(!lv.last().starts_with("The door of +CAB"));
}

/// PC2-48: setting control on the L- wire beside it used to tick the step, which asks for wire 33.
#[test]
fn only_the_asked_wire_ticks_set_a_class_by_hand() {
    let mut lv = Lv::start("emc-net-classes");
    skip_to(&mut lv, "set-class");
    let ctx = lv.d.ctx.clone();
    if !lv.d.app.wb.emc_sch.on {
        lv.d.app.run_command(&ctx, "view.emc_nets", None);
    }
    lv.frames(3);
    let click = serde_json::from_str(r#"{"ui_click": "emc.nets.set_control"}"#).unwrap();
    for (wire, ticks) in [("-G1:L-~-A1:M", false), ("-G1:L+~-A1:L+", true)] {
        let select =
            serde_json::from_value(serde_json::json!({"select": wire, "pick": true})).unwrap();
        lv.d.replay_op(&select).unwrap();
        lv.frames(2);
        lv.d.replay_op(&click).unwrap();
        lv.frames(3);
        if ticks {
            lv.ticked("set-class");
        } else {
            lv.not_yet("set-class");
        }
    }
}

/// PC2-277: the card of the wire on the field side of X2 used to tick the step that asks for the
/// drive's U wire.
#[test]
fn only_the_drive_u_wire_ticks_why_has_it_this_class() {
    let mut lv = Lv::start("emc-net-classes");
    skip_to(&mut lv, "pick-motor-wire");
    let ctx = lv.d.ctx.clone();
    if !lv.d.app.wb.emc_sch.on {
        lv.d.app.run_command(&ctx, "view.emc_nets", None);
    }
    lv.frames(3);
    // The wire on the field side of X2 carries the same number, 21, and runs on to the motor:
    // the one the walk opened instead.
    let other = {
        let pr = lv.d.doc().project();
        let drive = novo_learn::check::pins_named(pr, "-U1:U");
        let on_drive: Vec<_> = drive.iter().flat_map(|p| pr.wires_at(*p)).collect();
        pr.wires()
            .find(|w| w.number.as_deref() == Some("21") && !on_drive.contains(&w.id))
            .map(|w| (w.id, w.page))
            .expect("the field side of wire 21")
    };
    lv.d.app.solve_page_id(other.1);
    lv.frames(2);
    lv.d.app
        .canvas
        .schematic()
        .unwrap()
        .pick_wire_part(Some(novo_canvas::model::WirePart {
            wire: other.0,
            kind: novo_canvas::model::WirePartKind::Segment(0),
        }));
    lv.frames(3);
    lv.not_yet("pick-motor-wire");
    let select =
        serde_json::from_value(serde_json::json!({"select": "-U1:U~-X2:1", "pick": true})).unwrap();
    lv.d.replay_op(&select).unwrap();
    lv.frames(3);
    lv.ticked("pick-motor-wire");
}

/// The three wires of the motor cable all tick the step that names any of them; another
/// wire does not.
#[test]
fn only_a_motor_cable_wire_ticks_the_repair_pick() {
    for (wire, ticks) in [
        ("-G1:L+~-A1:L+", false),
        ("-U1:U~-X2:1", true),
        ("-U1:V~-X2:2", true),
        ("-U1:W~-X2:3", true),
    ] {
        let mut lv = Lv::start("emc-fix-it");
        skip_to(&mut lv, "pick");
        let ctx = lv.d.ctx.clone();
        if !lv.d.app.wb.emc_sch.on {
            lv.d.app.run_command(&ctx, "view.emc_nets", None);
        }
        lv.frames(3);
        let select =
            serde_json::from_value(serde_json::json!({"select": wire, "pick": true})).unwrap();
        lv.d.replay_op(&select).unwrap();
        lv.frames(3);
        if ticks {
            lv.ticked("pick");
        } else {
            lv.not_yet("pick");
        }
    }
}

/// PC2-278: the panel's own "Close EMC view" button closed the view and left the step open.
#[test]
fn the_panels_close_button_ticks_switch_the_emc_view_off() {
    let mut lv = Lv::start("emc-on-the-plate");
    skip_to(&mut lv, "leave");
    if !lv.d.app.cabinet.emc.on {
        let ctx = lv.d.ctx.clone();
        lv.d.app.run_command(&ctx, "cabinet.emc", None);
        lv.d.app
            .learn
            .run
            .as_mut()
            .unwrap()
            .retract(&novo_learn::Event::Command("cabinet.emc".into()));
    }
    lv.frames(4);
    lv.not_yet("leave");
    // The button is at the foot of the panel: wheel down to it, as a person does.
    let button = lv
        .widgets()
        .into_iter()
        .find(|(l, _)| l == "Close EMC view")
        .expect("the panel's button")
        .1
        .center();
    // Over the panel's upper part, clear of the hot spot list that scrolls by itself.
    let over = egui::pos2(button.x, 240.0);
    lv.d.frame_with(vec![egui::Event::PointerMoved(over)]);
    for _ in 0..4 {
        lv.d.frame_with(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -200.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        }]);
        lv.frames(2);
    }
    lv.click_label("Close EMC view");
    lv.frames(3);
    assert!(!lv.d.app.cabinet.emc.on, "the click closed the view");
    lv.ticked("leave");
}

/// A refusal on another wire, then a click on the asked one, is not the refusal the step asks
/// for.
#[test]
fn a_wire_number_refused_on_another_wire_does_not_tick() {
    let mut lv = Lv::start("tin213-wire-number-locks");
    for op in lesson_solve(&lv, "type-number") {
        skip_to(&mut lv, "type-number");
        lv.d.replay_op(&op).unwrap();
        lv.frames(2);
    }
    skip_to(&mut lv, "refuse");
    let pick = |lv: &mut Lv, wire: &str| {
        let op = serde_json::from_value(serde_json::json!({ "select": wire })).unwrap();
        lv.d.replay_op(&op).unwrap();
        lv.frames(2);
    };
    let number = |lv: &mut Lv| {
        let ctx = lv.d.ctx.clone();
        lv.d.app.run_command(&ctx, "wires.set_number", Some("105"));
        lv.frames(3);
    };
    pick(&mut lv, "-F1:4~-K1:3");
    number(&mut lv);
    lv.not_yet("refuse");
    pick(&mut lv, "-K1:2~-F2:1");
    lv.frames(3);
    lv.not_yet("refuse");
    number(&mut lv);
    lv.ticked("refuse");
}

fn lesson_solve(lv: &Lv, id: &str) -> Vec<novo_learn::lesson::SolveOp> {
    let run = lv.d.app.learn.run.as_ref().unwrap();
    run.lesson()
        .steps
        .iter()
        .find(|s| s.id == id)
        .unwrap()
        .solve
        .clone()
}

/// PC2-165: the do-steps of the report designer lesson wait for the action.
#[test]
fn the_report_designer_steps_tick_on_what_they_ask_for() {
    let mut lv = Lv::start("alu-315-report-designer");
    let click = |lv: &mut Lv, name: &str| {
        let rect = lv
            .widgets()
            .into_iter()
            // The first one in view: a long form has more of them below.
            .find(|(l, r)| {
                r.max.y < 860.0 && l.trim_start_matches(|c: char| !c.is_alphanumeric()) == name
            })
            .map(|(_, r)| r)
            .unwrap_or_else(|| panic!("no `{name}`"));
        lv.click_screen(rect.center());
        lv.frames(3);
    };
    let ctx = lv.d.ctx.clone();
    for (step, name, sql) in [
        (
            "write-query",
            "Devices without a part",
            "SELECT tag, description FROM devices WHERE order_number IS NULL ORDER BY tag",
        ),
        (
            "group-query",
            "Devices per location",
            "SELECT location, count(*) AS devices FROM devices GROUP BY location",
        ),
    ] {
        skip_to(&mut lv, step);
        lv.d.app.run_command(&ctx, "report.queries", None);
        lv.frames(3);
        lv.d.app.reports_view.queries.name = name.to_owned();
        lv.d.app.reports_view.queries.sql = sql.to_owned();
        lv.frames(3);
        lv.not_yet(step);
        click(&mut lv, "Save report");
        lv.ticked(step);
    }
    let out = tempfile::tempdir().unwrap();
    lv.d.app.set_output_folder(Some(out.path().to_owned()));
    skip_to(&mut lv, "duplicate");
    lv.d.app.run_command(&ctx, "report.designer", None);
    lv.frames(3);
    lv.not_yet("duplicate");
    click(&mut lv, "Duplicate");
    lv.ticked("duplicate");
    skip_to(&mut lv, "columns");
    click(&mut lv, "Choose columns");
    lv.not_yet("columns");
    click(&mut lv, "x");
    lv.ticked("columns");
    for (step, button) in [
        ("save-in-project", "Save in project"),
        ("export-pdf", "Export PDF"),
    ] {
        skip_to(&mut lv, step);
        lv.not_yet(step);
        click(&mut lv, button);
        lv.ticked(step);
    }
}

/// PC2-282: in the Reports workspace the step pointed at the menu button, not at the row.
#[test]
fn a_report_command_is_pointed_at_on_its_row_in_the_list() {
    let mut lv = Lv::start("first-generated-pages");
    skip_to(&mut lv, "read-toc");
    // What the step before did: the Reports workspace with the contents open.
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "report.toc", None);
    lv.frames(3);
    // The Reports list is the left column; the menu button the ring used to sit on is at the
    // very top of the window.
    let ring = lv.d.app.learn_anchor("cmd.report.toc").expect("an anchor");
    assert!(
        ring.left() < 300.0 && ring.top() > 50.0,
        "{ring:?} is not on the list row"
    );
}

/// R2B55-2: in the live view a click on a contact that follows its coil selects it.
#[test]
fn a_click_on_a_coil_driven_contact_selects_it_in_the_live_view() {
    let mut lv = Lv::start("ctl-stop-wins");
    skip_to(&mut lv, "find");
    let ctx = lv.d.ctx.clone();
    if !lv.d.app.wb.live.on {
        lv.d.app.run_command(&ctx, "sim.live", None);
    }
    lv.d.app.canvas.zoom_to_sheet();
    lv.frames(5);
    let (contact, origin) = {
        let p = lv.project();
        p.symbols()
            .find(|s| {
                format!("{:?}", s.symbol).contains("iec/contacts/no")
                    && novo_editor::edit::device_of(p, novo_core::AnyId::Symbol(s.id))
                        .and_then(|d| p.device(d))
                        .is_some_and(|d| novo_learn::check::tag_matches(&d.tag, "-K1"))
            })
            .map(|s| (s.id, s.placement.origin))
            .expect("the seal-in contact of -K1")
    };
    lv.click_world(origin.x, origin.y + 8.0);
    lv.frames(3);
    assert_eq!(
        lv.d.app.selection(),
        vec![novo_core::AnyId::Symbol(contact)]
    );
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("find"));
}

/// B7-478: -K1 selected is not enough, Placement has to be open. When it already is (the
/// lesson before asks for it), picking -K1 ticks, and "Do it for me" does not fold it.
#[test]
fn the_placement_step_waits_for_placement_to_be_open() {
    let mut lv = Lv::start("rails-and-ducts");
    skip_to(&mut lv, "select-device");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "view.cabinet", None);
    lv.frames(5);
    lv.d.app.solve_select("-K1", false).expect("-K1");
    lv.frames(5);
    lv.not_yet("select-device");
    let header =
        lv.d.app
            .learn_drawn("cabinet.placement")
            .expect("the Placement header");
    assert!(lv.d.app.learn_drawn("cabinet.placement.open").is_none());
    lv.d.app.learn_skip(&ctx);
    lv.frames(150);
    assert!(
        lv.d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .is_done("select-device"),
        "{header:?}"
    );
    // Again from the start of the step, with Placement left open.
    lv.d.app.solve_select("-F1", false).expect("-F1");
    lv.d.app.learn.run.as_mut().unwrap().restart();
    skip_to(&mut lv, "select-device");
    lv.d.app.run_command(&ctx, "view.cabinet", None);
    lv.frames(5);
    lv.d.app.learn_skip(&ctx);
    lv.frames(150);
    assert!(lv.d.app.learn_drawn("cabinet.placement.open").is_some());
    lv.ticked("select-device");
}

#[test]
fn the_report_language_step_waits_for_a_language_to_be_picked() {
    let mut lv = Lv::start("alu-319-technical-file");
    skip_to(&mut lv, "language");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "project.languages", None);
    lv.frames(5);
    lv.not_yet("language");
    let chip =
        lv.d.app
            .learn_drawn("languages.other")
            .expect("a language not in use");
    lv.d.pointer_click(chip.center(), false);
    lv.frames(3);
    lv.ticked("language");
}

#[test]
fn the_every_place_step_waits_for_a_line_to_be_picked() {
    let mut lv = Lv::start("first-reading");
    skip_to(&mut lv, "all-places");
    let ctx = lv.d.ctx.clone();
    lv.d.app.solve_select("-K1", false).expect("-K1");
    lv.frames(3);
    lv.d.app.run_command(&ctx, "nav.all_references", None);
    lv.frames(5);
    lv.not_yet("all-places");
    let row =
        lv.d.app
            .learn_drawn("occurrences.row")
            .expect("the first place");
    lv.d.pointer_click(row.center(), false);
    lv.frames(3);
    lv.ticked("all-places");
}

#[test]
fn the_loop_budget_step_waits_for_the_problems_list() {
    let mut lv = Lv::start("alu-305-analog-loop");
    skip_to(&mut lv, "state-loop");
    let ctx = lv.d.ctx.clone();
    let id = lv
        .project()
        .devices()
        .find(|d| novo_learn::check::tag_matches(&d.tag, "=PLC+FLD-B6"))
        .map(|d| d.id)
        .expect("the transmitter");
    for (name, value) in [
        ("loop_supply_v", "20"),
        ("loop_min_v", "12"),
        ("loop_max_ma", "20"),
        ("loop_series_ohm", "550"),
    ] {
        lv.d.app.set_device_input(id, name, value);
    }
    lv.frames(5);
    lv.not_yet("state-loop");
    lv.d.app.run_command(&ctx, "check.problems", None);
    lv.frames(5);
    lv.ticked("state-loop");
}

/// Saving whatever "Add parameter" made is not the step: the parameter is `load`, default
/// Pump, which the next step fills in.
#[test]
fn the_macro_parameter_step_waits_for_load_with_its_default() {
    let mut lv = Lv::start("kop409-macros-as-products");
    let ctx = lv.d.ctx.clone();
    for _ in 0..30 {
        if lv.step() == "parameter" {
            break;
        }
        lv.d.app.learn_skip(&ctx);
        lv.frames(60);
    }
    lv.not_yet("parameter");
    lv.d.app.wb.macro_windows.editor.add();
    lv.frames(3);
    lv.click_label("Save");
    lv.not_yet("parameter");
    let draft = lv.d.app.wb.macro_windows.editor.drafts.last_mut();
    let draft = draft.expect("the added parameter");
    draft.name = "load".into();
    draft.default = "Pump".into();
    lv.frames(3);
    lv.click_label("Save");
    lv.ticked("parameter");
}

/// Plate setup with a device still selected shows that device, not the plate: the step
/// waits until "Plate used" is on screen.
#[test]
fn the_plate_step_waits_until_the_plate_used_number_shows() {
    let mut lv = Lv::start("rails-and-ducts");
    skip_to(&mut lv, "plate-card");
    lv.frames(30);
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "view.cabinet", None);
    lv.frames(5);
    let press = |lv: &mut Lv, id: &str| {
        let rect = lv.d.app.learn_drawn(id).expect(id);
        lv.click_screen(rect.center());
        lv.frames(10);
    };
    if lv.d.app.learn_drawn("cabinet.plate").is_none() {
        press(&mut lv, "cabinet.more");
    }
    lv.d.app.solve_select("-K1", false).expect("select -K1");
    lv.frames(5);
    press(&mut lv, "cabinet.plate");
    lv.not_yet("plate-card");
    // A click on an empty spot of the plate.
    lv.d.app.solve_select("", false).expect("clear");
    lv.frames(30);
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("plate-card"));
}

/// B7-462: opening the project rules is not the step; switching a page kind is.
#[test]
fn the_page_rules_step_waits_for_a_page_kind_to_be_switched() {
    let mut lv = Lv::start("alu-319-document-register");
    skip_to(&mut lv, "rules");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "project.rules", None);
    lv.frames(5);
    assert!(!lv.d.app.learn.run.as_ref().unwrap().is_done("rules"));
    let row =
        lv.d.app
            .learn_drawn("rules.page_kind")
            .expect("the first page kind");
    lv.d.pointer_click(row.center(), false);
    lv.frames(3);
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("rules"));
}

#[test]
fn a_type_it_here_note_waits_for_its_field() {
    let mut lv = Lv::start("tin-214-drive-or-throttle");
    skip_to(&mut lv, "profile");
    lv.frames(5);
    let step = lv.d.app.learn.run.as_ref().unwrap().step().unwrap();
    let (note, select) = (step.note[0].target.clone(), step.solve[0].clone());
    assert!(
        !lv.d.app.note_has_its_control(&note),
        "a note for a field that is not drawn yet stood on the search button"
    );
    lv.d.replay_op(&select).unwrap();
    lv.frames(5);
    assert!(lv.d.app.note_has_its_control(&note));
}

/// CHW-221: a lesson's quiet checks must not outlive what the lesson shows.
fn quiet_lesson() -> Lv {
    let lv = Lv::start("tags-and-pages");
    assert!(lv.d.app.learn.quiet_checks());
    lv
}

#[test]
fn closing_the_lesson_card_turns_the_checks_back_on() {
    let mut lv = quiet_lesson();
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "learn.close", None);
    lv.frames(2);
    assert!(!lv.d.app.learn.card_on());
    assert!(!lv.d.app.learn.quiet_checks());
}

#[test]
fn opening_another_project_turns_the_checks_back_on() {
    let mut lv = quiet_lesson();
    lv.d.app.learn_project_changed();
    lv.frames(2);
    assert!(!lv.d.app.learn.quiet_checks());
}

#[test]
fn asking_for_the_checks_turns_them_on_until_the_next_lesson() {
    let mut lv = quiet_lesson();
    lv.d.app.learn.checks_asked = true;
    lv.frames(2);
    assert!(!lv.d.app.learn.quiet_checks());
    lv.d.app.start_lesson_now("tags-and-pages");
    lv.frames(5);
    assert!(lv.d.app.learn.quiet_checks());
}

#[test]
fn the_turn_checks_on_button_turns_them_on() {
    let mut lv = quiet_lesson();
    lv.d.app.show_issues(false);
    lv.frames(3);
    lv.click_label(crate::app::checks::CHECKS_ON);
    assert!(!lv.d.app.learn.quiet_checks());
}

#[test]
fn the_list_with_checks_off_keeps_the_outline_open() {
    let mut lv = quiet_lesson();
    lv.d.app.show_issues(false);
    lv.d.app.outline_open = true;
    lv.frames(3);
    assert!(
        lv.has_label(crate::app::checks::CHECKS_ON),
        "the list is on show"
    );
    // Nothing in it was clicked, so it must not close as after a click on a problem.
    assert!(lv.d.app.outline_open);
}

#[test]
fn nobody_has_asked_for_the_checks_before_the_first_lesson() {
    let lv = Lv::blank();
    assert!(!lv.d.app.learn.checks_asked);
}

#[test]
fn the_end_of_a_lesson_forgets_that_the_checks_were_asked_for() {
    let mut lv = quiet_lesson();
    lv.d.app.learn.checks_asked = true;
    lv.d.app.learn_end();
    assert!(lv.d.app.learn.run.is_none());
    assert!(!lv.d.app.learn.checks_asked);
}
