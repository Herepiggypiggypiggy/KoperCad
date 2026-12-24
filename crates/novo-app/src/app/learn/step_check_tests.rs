//! Steps tick from what really happened (walk 2 of 2026-12-17): a command that answered "nothing
//! to do" does not tick its step; the context menu and the card's own check boxes tick the steps
//! that name them.

use crate::app::lesson::verify_cables_tests::Lv;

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
    assert_eq!(lv.last(), "No problems on the drawing");
    let seen =
        lv.d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .has_seen(&novo_learn::Event::Command("check.next_problem".to_owned()));
    assert!(!seen, "a jump with nothing to jump to was reported");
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

/// The Parts window steps tick on the tab and chip the learner clicks, not on Next alone.
#[test]
fn the_parts_tab_steps_tick_on_real_clicks() {
    let mut lv = Lv::start("alu-314-one-part-per-job");
    skip_to(&mut lv, "quality");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "parts.browser", None);
    lv.frames(5);
    let done = |lv: &Lv, id: &str| lv.d.app.learn.run.as_ref().unwrap().is_done(id);
    lv.click_label("Quality");
    lv.frames(3);
    assert!(!done(&lv, "quality"), "the tab alone is half the step");
    // The chip's text ends in the number of parts.
    let chip = lv
        .widgets()
        .into_iter()
        .find(|(l, _)| l.starts_with("Price "))
        .expect("the Price chip")
        .1
        .center();
    lv.click_screen(chip);
    lv.frames(3);
    assert!(done(&lv, "quality"));
    skip_to(&mut lv, "duplicates");
    assert!(!done(&lv, "duplicates"));
    lv.click_label("Duplicates");
    lv.frames(3);
    assert!(done(&lv, "duplicates"));
}

/// The report editor and designer steps tick on what the learner does there.
#[test]
fn the_report_designer_steps_tick_on_saving_and_duplicating() {
    let mut lv = Lv::start("alu-315-report-designer");
    let ctx = lv.d.ctx.clone();
    let done = |lv: &Lv, id: &str| lv.d.app.learn.run.as_ref().unwrap().is_done(id);
    skip_to(&mut lv, "write-query");
    lv.d.app.run_command(&ctx, "report.queries", None);
    lv.frames(3);
    assert!(!done(&lv, "write-query"));
    lv.d.app.reports_view.queries.name = "Devices without a part".into();
    lv.d.app.reports_view.queries.sql =
        "SELECT tag, description FROM devices WHERE order_number IS NULL ORDER BY tag".into();
    lv.frames(2);
    lv.click_label("Save report");
    lv.frames(3);
    assert!(done(&lv, "write-query"));
    skip_to(&mut lv, "duplicate");
    lv.d.app.run_command(&ctx, "report.designer", None);
    lv.frames(5);
    assert!(!done(&lv, "duplicate"));
    lv.click_label("Duplicate");
    lv.frames(3);
    assert!(done(&lv, "duplicate"));
}
