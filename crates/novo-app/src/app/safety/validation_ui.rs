//! The "Validation plan" part of a safety function (Check > Safety functions): the tests to run
//! on the built machine, a record per test (result, by, date, measured, note) and a simulated
//! pre-test with fault injection. The pre-test is a rehearsal of the drawing, not a validation;
//! the section says so.

use eframe::egui;
use novo_checks::safety::SafetyFunction;
use novo_checks::validation::{
    self, Outcome, PRE_TEST_NOTE, PreTest, Record, Status, TestCase, VALIDATION_KEY, Validation,
};
use novo_core::Project;
use novo_theme::widgets;

use crate::app::NovoApp;

/// The working copy of the stored validation records and the last pre-test run.
#[derive(Debug, Default)]
pub(in crate::app) struct ValidationState {
    pub list: Vec<Validation>,
    /// Edited and not yet written to the project.
    pub dirty: bool,
    /// Function name, fingerprint of the function and one result per test of the last run.
    pub pre: Option<(String, String, Vec<PreTest>)>,
    /// "Export validation record" was pressed; the window handles it after drawing.
    pub export_requested: bool,
    /// The anchor a lesson step points at; the window scrolls to it until it shows.
    pub reveal: Option<&'static str>,
    /// The anchor `reveal` was last set for, so a step scrolls the window once and not on every
    /// frame (a window that jumps back after the person scrolled misses their clicks).
    pub revealed_for: Option<&'static str>,
    /// The test whose header was opened last: the result and record controls of this test carry
    /// the lesson anchors, so with several tests open a step points at the right one.
    pub focus: Option<String>,
}

/// The anchors of the Safety window that can sit below the fold, which a lesson step brings into
/// view (see [`reveal`]).
pub(in crate::app) const REVEALED: [&str; 17] = [
    "safety.doc_pack",
    "safety.validation_plan",
    "safety.run_pretests",
    "safety.test.trigger",
    "safety.test.reset",
    "safety.test.response",
    "safety.test.fault",
    "safety.test.fault_weld",
    "safety.test.drive",
    "safety.result",
    "safety.result.pass",
    "safety.result.fail",
    "safety.result.na",
    "safety.record_by",
    "safety.record_measured",
    "safety.record_note",
    "safety.export_validation",
];

/// A row just unfolded moves to the top of the view, so what it holds is in sight without
/// scrolling (R2B43-5). Its body grows over a few frames, so it is asked for that long; a person
/// who scrolls is left alone.
fn bring_up(ui: &egui::Ui, header: egui::Rect, id: egui::Id, opened: bool) {
    let key = id.with("bring_up");
    let ctx = ui.ctx();
    let left: u8 = if opened {
        16
    } else {
        ctx.data(|d| d.get_temp(key)).unwrap_or(0)
    };
    if left == 0 {
        return;
    }
    let scrolled = ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO);
    if !scrolled {
        ui.scroll_to_rect(header, Some(egui::Align::TOP));
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(key, if scrolled { 0 } else { left - 1 }));
}

/// Scrolls the window to `rect` when a lesson step points at `id` and the control is clipped.
/// Gives up after a few hundred frames so it never fights the person's scrolling.
pub(in crate::app) fn reveal(
    ui: &egui::Ui,
    slot: &mut Option<&'static str>,
    id: &'static str,
    rect: egui::Rect,
) {
    if *slot != Some(id) {
        return;
    }
    let ctx = ui.ctx();
    let key = egui::Id::new(("safety_reveal", id));
    let tries: u32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0);
    // The person took over the scrolling: leave it to them.
    let scrolled = ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO);
    // A test opening above pushes the target on down after it came into view: it has arrived
    // only when it is visible and has stopped moving.
    let at = egui::Id::new(("safety_reveal_at", id));
    let still = ctx.data(|d| d.get_temp::<egui::Rect>(at)) == Some(rect);
    let shown = ui.clip_rect().contains_rect(rect);
    if (shown && still) || tries >= 300 || scrolled {
        *slot = None;
        ctx.data_mut(|d| {
            d.remove::<u32>(key);
            d.remove::<egui::Rect>(at);
        });
        return;
    }
    ctx.data_mut(|d| {
        d.insert_temp(key, tries + 1);
        d.insert_temp(at, rect);
    });
    if !shown {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
    ctx.request_repaint();
}

impl ValidationState {
    /// Takes the stored records again when nothing is being edited (undo and redo show up).
    pub(in crate::app) fn sync(&mut self, project: &Project) {
        if !self.dirty {
            let stored = validation::validations(project);
            if stored != self.list {
                self.list = stored;
            }
        }
    }

    fn entry(&mut self, function: &str) -> &mut Validation {
        if let Some(i) = self.list.iter().position(|v| v.function == function) {
            return &mut self.list[i];
        }
        self.list.push(Validation {
            function: function.to_owned(),
            ..Validation::default()
        });
        self.list.last_mut().expect("just pushed")
    }
}

fn status_color(status: Status) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match status {
        Status::Passed => p.success,
        Status::Failed => p.error,
        Status::Outdated => p.warning,
        Status::Open | Status::NotApplicable => p.text_secondary,
    }
}

/// The pre-test in the function's title. The orange lines inside are a loss
/// the category allows: named, so "none would fail" is not read as "all hold".
fn pre_summary(failing: usize, allowed: usize) -> String {
    let fails = match failing {
        0 => "none".to_owned(),
        n => n.to_string(),
    };
    let allowed = match allowed {
        0 => String::new(),
        n => format!(", {n} with an allowed loss"),
    };
    format!("pre-test: {fails} would fail{allowed}")
}

fn pre_color(pre: &PreTest) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match pre {
        PreTest::Holds(_) => p.success,
        PreTest::Lost(_) => p.error,
        PreTest::LostAllowed(_) => p.warning,
        PreTest::NotSimulated(_) => p.text_secondary,
    }
}

const OUTCOMES: [Outcome; 4] = [
    Outcome::Pending,
    Outcome::Pass,
    Outcome::Fail,
    Outcome::NotApplicable,
];

/// Draws the validation plan of `function`. Returns after editing `state`.
pub(in crate::app) fn section(
    ui: &mut egui::Ui,
    project: &Project,
    function: &SafetyFunction,
    state: &mut ValidationState,
    copy: &mut Option<String>,
) {
    let tests = validation::plan(project, function);
    let basis = validation::fingerprint(function);
    let current = state
        .list
        .iter()
        .find(|v| v.function == function.name)
        .cloned()
        .unwrap_or_default();
    let p = validation::progress(&tests, &current, function);
    let title = format!(
        "Validation plan · {} of {} passed{}{}{}",
        p.passed,
        p.total,
        if p.not_applicable > 0 {
            format!(" · {} not applicable", p.not_applicable)
        } else {
            String::new()
        },
        if p.failed > 0 {
            format!(" · {} failed", p.failed)
        } else {
            String::new()
        },
        if p.outdated > 0 {
            format!(" · {} outdated", p.outdated)
        } else {
            String::new()
        },
    );
    // The last pre-test run, when it still fits the function, in the title too: the lines of
    // the individual tests sit inside rows that are folded.
    let pre_run = state
        .pre
        .as_ref()
        .filter(|(n, b, _)| *n == function.name && *b == basis)
        .map(|(_, _, r)| r);
    let pre_failing = pre_run.map(|r| r.iter().filter(|r| r.is_problem()).count());
    // The orange lines are in the title too, or it says "none would fail" above one.
    let pre_lost_allowed = pre_run.map_or(0, |r| {
        r.iter()
            .filter(|r| matches!(r, PreTest::LostAllowed(_)))
            .count()
    });
    let title = match pre_failing {
        Some((failing, allowed)) => format!("{title} · {}", pre_summary(failing, allowed)),
        None => title,
    };
    let title = match pre_lost_allowed {
        0 => title,
        1 => format!("{title}, 1 loses the function (the category allows it)"),
        n => format!("{title}, {n} lose the function (the category allows it)"),
    };
    // A failed test turns the whole title red, so it shows while the rows are folded.
    let title_color = if p.failed > 0 || pre_failing.is_some_and(|n| n > 0) {
        Some(status_color(Status::Failed))
    } else if p.outdated > 0 {
        Some(status_color(Status::Outdated))
    } else {
        None
    };
    let mut title = egui::RichText::new(title).strong();
    if let Some(c) = title_color {
        title = title.color(c);
    }
    let was_open = row_is_open(ui, ("safety_validation", &function.name));
    let header = egui::CollapsingHeader::new(title)
        .id_salt(("safety_validation", &function.name, super::open_epoch()))
        .default_open(false)
        .show(ui, |ui| {
            crate::app::dialog_ui::explained(ui, "Pre-test is a rehearsal", PRE_TEST_NOTE);
            let mut changed = false;
            let mut start_text = state
                .list
                .iter()
                .find(|v| v.function == function.name)
                .and_then(|v| v.start.as_ref())
                .map_or_else(String::new, |s| s.join(", "));
            ui.horizontal(|ui| {
                crate::app::dialog_ui::setting(
                    ui,
                    "Start with",
                    "Devices pressed one after the other to start the machine in the pre-test. Empty: the hand devices that are open at rest and not part of this function.",
                );
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut start_text)
                            .hint_text("automatic")
                            .desired_width(200.0),
                    )
                    .changed()
                {
                    let list: Vec<String> = start_text
                        .split(',')
                        .map(|s| s.trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .collect();
                    state.entry(&function.name).start = (!list.is_empty()).then_some(list);
                    changed = true;
                }
                let run = ui
                    .button("Run pre-tests")
                    .on_hover_text("Plays each test on the drawing with the fault injected");
                reveal(ui, &mut state.reveal, "safety.run_pretests", run.rect);
                crate::app::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "safety.run_pretests",
                    "Run pre-tests",
                    &run,
                );
                if run.clicked() {
                    let start = state
                        .list
                        .iter()
                        .find(|v| v.function == function.name)
                        .and_then(|v| v.start.clone());
                    let results =
                        validation::pre_test_all(project, function, &tests, start.as_deref());
                    state.pre = Some((function.name.clone(), basis.clone(), results));
                }
            });
            let pre_owned: Option<Vec<PreTest>> = state
                .pre
                .as_ref()
                .filter(|(n, b, _)| *n == function.name && *b == basis)
                .map(|(_, _, r)| r.clone());
            let pre: Option<&[PreTest]> = pre_owned.as_deref();
            if let Some(results) = pre {
                let failing: Vec<String> = results
                    .iter()
                    .zip(&tests)
                    .filter(|(r, _)| r.is_problem())
                    .map(|(r, t)| format!("{}: {}", t.title, r.text()))
                    .collect();
                if !failing.is_empty() {
                    crate::app::flags::inline::note_row(
                        ui,
                        novo_flags::Severity::Red,
                        false,
                        &format!("{} pre-test(s) would fail", failing.len()),
                        &failing,
                    );
                }
            }
            let mut seen: Vec<validation::TestKind> = Vec::new();
            let mut weld_seen = false;
            for (i, test) in tests.iter().enumerate() {
                let first_of_kind = !seen.contains(&test.kind);
                seen.push(test.kind);
                // The welded-contactor test of a device (not of one contact of the stop button).
                let first_weld = !weld_seen && is_device_weld(&test.id);
                weld_seen |= first_weld;
                let record = current.records.iter().find(|r| r.id == test.id);
                let st = validation::status(record, function);
                let pt = pre.and_then(|r| r.get(i));
                changed |= test_ui(
                    ui,
                    state,
                    function,
                    test,
                    &basis,
                    st,
                    pt,
                    (first_of_kind, first_weld),
                );
            }
            ui.horizontal(|ui| {
                if ui
                    .button("Copy record as text")
                    .on_hover_text("Plan, expected results, recorded results and pre-test, for the technical file")
                    .clicked()
                {
                    let results: Vec<PreTest> = pre.map(<[PreTest]>::to_vec).unwrap_or_default();
                    *copy = Some(validation::to_markdown(function, &tests, &current, &results));
                }
                let export = ui
                    .button("Export validation record (PDF)")
                    .on_hover_text(
                        "One page per safety function with the tests, recorded results and sign-off lines: <project> validation.pdf next to the project file (Documents\\KoperCAD until the project is saved)",
                    );
                reveal(ui, &mut state.reveal, "safety.export_validation", export.rect);
                crate::app::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "safety.export_validation",
                    "Export validation record",
                    &export,
                );
                if export.clicked() {
                    state.export_requested = true;
                }
            });
            state.dirty |= changed;
        });
    let opened = header.header_response.clicked() && !was_open;
    bring_up(
        ui,
        header.header_response.rect,
        header.header_response.id,
        opened,
    );
    reveal(
        ui,
        &mut state.reveal,
        "safety.validation_plan",
        header.header_response.rect,
    );
    crate::app::cabinet::bar::note_rect_in(
        ui,
        "safety.validation_plan",
        "Validation plan",
        header.header_response.rect,
        // The step ticks while the row is open, also when it was open from the start: a learner
        // who obeys must not end with it closed (the window remembers which rows were open).
        // The logical state, not `body_returned`: the body is still drawn while a row closes.
        was_open != header.header_response.clicked(),
    );
}

#[allow(clippy::too_many_arguments)]
fn test_ui(
    ui: &mut egui::Ui,
    state: &mut ValidationState,
    function: &SafetyFunction,
    test: &TestCase,
    basis: &str,
    st: Status,
    pre: Option<&PreTest>,
    (first_of_kind, first_weld): (bool, bool),
) -> bool {
    let mut changed = false;
    let header = format!("{} · {} · {}", test.kind.label(), test.title, st.label());
    let (anchor, anchor_label) = test_anchor(test.kind);
    let was_open = row_is_open(ui, ("safety_validation_test", &function.name, &test.id));
    let shown = egui::CollapsingHeader::new(egui::RichText::new(header).color(status_color(st)))
        .id_salt((
            "safety_validation_test",
            &function.name,
            &test.id,
            super::open_epoch(),
        ))
        .default_open(false)
        .show(ui, |ui| {
            for (n, s) in test.steps.iter().enumerate() {
                let text = ui.visuals().text_color();
                crate::app::dialog_ui::wrapped_line(ui, text, format!("{}. {s}", n + 1));
            }
            let text = ui.visuals().text_color();
            crate::app::dialog_ui::wrapped_line(ui, text, format!("Expected: {}", test.expected));
            if let Some(pt) = pre {
                ui.colored_label(pre_color(pt), format!("Pre-test: {}", pt.text()));
            }
            let mut slot = state.reveal;
            let mine = state.focus.as_deref().is_none_or(|f| f == test.id);
            let entry = state.entry(&function.name);
            let at = match entry.records.iter().position(|r| r.id == test.id) {
                Some(at) => at,
                None => {
                    entry.records.push(Record {
                        id: test.id.clone(),
                        ..Record::default()
                    });
                    entry.records.len() - 1
                }
            };
            let rec = &mut entry.records[at];
            let mut chosen = OUTCOMES.iter().position(|o| *o == rec.outcome).unwrap_or(0);
            let labels: Vec<&str> = OUTCOMES.iter().map(|o| o.label()).collect();
            let result_row = ui.horizontal(|ui| {
                ui.label("Result on the machine");
                let (picked, rects) = widgets::segmented_with_rects(ui, &mut chosen, &labels);
                for ((id, name), (rect, _)) in RESULT_ANCHORS
                    .iter()
                    .zip(rects.iter().skip(1))
                    .filter(|_| mine)
                {
                    reveal(ui, &mut slot, id, *rect);
                    crate::app::cabinet::bar::note_rect_in(ui, id, name, *rect, false);
                }
                if picked {
                    rec.outcome = OUTCOMES[chosen];
                    rec.basis = basis.to_owned();
                    if rec.date.is_empty() {
                        rec.date = crate::app::revisions::today();
                    }
                    changed = true;
                }
            });
            if mine {
                reveal(ui, &mut slot, "safety.result", result_row.response.rect);
                crate::app::cabinet::bar::note_rect_in(
                    ui,
                    "safety.result",
                    "Result on the machine",
                    result_row.response.rect,
                    false,
                );
            }
            // One field per row, as wide as the window allows: three boxes on one line shrank to a
            // few characters in a narrow window, and a click into the wrong one lost the typing.
            let box_width = (ui.available_width() - 90.0).clamp(160.0, 420.0);
            egui::Grid::new(("safety_record_fields", &function.name, &test.id))
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("By");
                    let by =
                        ui.add(egui::TextEdit::singleline(&mut rec.by).desired_width(box_width));
                    if mine {
                        reveal(ui, &mut slot, "safety.record_by", by.rect);
                        crate::app::cabinet::bar::note_ctx(
                            ui.ctx(),
                            "safety.record_by",
                            "By box",
                            &by,
                        );
                    }
                    changed |= by.changed();
                    ui.end_row();
                    ui.label("Date");
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut rec.date).desired_width(box_width))
                        .changed();
                    ui.end_row();
                    ui.label("Measured");
                    let measured = ui.add(
                        egui::TextEdit::singleline(&mut rec.measured).desired_width(box_width),
                    );
                    if mine {
                        reveal(ui, &mut slot, "safety.record_measured", measured.rect);
                        crate::app::cabinet::bar::note_ctx(
                            ui.ctx(),
                            "safety.record_measured",
                            "Measured box",
                            &measured,
                        );
                    }
                    changed |= measured.changed();
                    ui.end_row();
                    ui.label("Note");
                    let note =
                        ui.add(egui::TextEdit::singleline(&mut rec.note).desired_width(box_width));
                    if mine {
                        reveal(ui, &mut slot, "safety.record_note", note.rect);
                        crate::app::cabinet::bar::note_ctx(
                            ui.ctx(),
                            "safety.record_note",
                            "Note box",
                            &note,
                        );
                    }
                    changed |= note.changed();
                    ui.end_row();
                });
            let gaps = rec.gaps();
            if !gaps.is_empty() {
                let gaps: Vec<String> = gaps.iter().map(|g| (*g).to_owned()).collect();
                crate::app::flags::inline::note_row_wrapped(
                    ui,
                    novo_flags::Severity::Yellow,
                    false,
                    "The record is not complete",
                    &gaps,
                );
            }
            state.reveal = slot;
        });
    let opened = shown.header_response.clicked() && !was_open;
    bring_up(
        ui,
        shown.header_response.rect,
        shown.header_response.id,
        opened,
    );
    if shown.header_response.clicked() {
        if shown.body_returned.is_some() {
            state.focus = Some(test.id.clone());
        } else if state.focus.as_deref() == Some(test.id.as_str()) {
            state.focus = None;
        }
    }
    if first_of_kind {
        reveal(ui, &mut state.reveal, anchor, shown.header_response.rect);
        crate::app::cabinet::bar::note_rect_in(
            ui,
            anchor,
            anchor_label,
            shown.header_response.rect,
            was_open != shown.header_response.clicked(),
        );
    }
    if first_weld {
        reveal(
            ui,
            &mut state.reveal,
            "safety.test.fault_weld",
            shown.header_response.rect,
        );
        crate::app::cabinet::bar::note_rect_in(
            ui,
            "safety.test.fault_weld",
            "Welded contactor test",
            shown.header_response.rect,
            was_open != shown.header_response.clicked(),
        );
    }
    changed
}

/// Whether the collapsing row with this id salt is open, read before the row is drawn.
fn row_is_open(ui: &egui::Ui, salt: impl egui::AsIdSalt) -> bool {
    let id = ui.make_persistent_id(salt);
    egui::collapsing_header::CollapsingState::load(ui.ctx(), id).is_some_and(|s| s.is_open())
}

/// Whether a test id is the welded-output test of a device (`fault:weld:<device>`), not the stuck
/// contact of a sensor (`fault:weld:<device>:<pin>`).
fn is_device_weld(id: &str) -> bool {
    id.starts_with("fault:weld:") && id.matches(':').count() == 2
}

/// The anchor of a test's header, per kind of test (the first test of a kind draws it).
fn test_anchor(kind: validation::TestKind) -> (&'static str, &'static str) {
    use validation::TestKind;
    match kind {
        TestKind::Nominal => ("safety.test.trigger", "Trigger test"),
        TestKind::Reset => ("safety.test.reset", "Reset test"),
        TestKind::Response => ("safety.test.response", "Response time test"),
        TestKind::Fault => ("safety.test.fault", "Fault test"),
        TestKind::Drive => ("safety.test.drive", "Drive and brake test"),
    }
}

/// The anchors of the Passed, Failed and Not applicable segments of a result.
const RESULT_ANCHORS: [(&str, &str); 3] = [
    ("safety.result.pass", "Passed segment"),
    ("safety.result.fail", "Failed segment"),
    ("safety.result.na", "Not applicable segment"),
];

impl NovoApp {
    /// Writes the edited validation records into the project as one undo step.
    pub(in crate::app) fn store_safety_validation(&mut self, list: &[Validation]) -> bool {
        let value = validation::encode(list);
        self.edit_project("Safety validation", |tx| {
            novo_checks::standards::set_info_property(tx, VALIDATION_KEY, value)
        })
    }
}

/// The validation record of every stored safety function as report input. `pre` holds the last
/// pre-test run (function name, fingerprint, results), shown for the function it belongs to when
/// the function has not changed since.
pub(in crate::app) fn report_input(
    project: &Project,
    name: &str,
    pre: Option<&(String, String, Vec<PreTest>)>,
) -> novo_reports::validation::ValidationReportInput {
    use novo_reports::validation::{FunctionValidation, TestRow, ValidationReportInput};
    let functions = novo_checks::safety::functions(project)
        .iter()
        .map(|f| {
            let tests = validation::plan(project, f);
            let v = validation::validation_of(project, &f.name);
            let basis = validation::fingerprint(f);
            let pre = pre.filter(|(n, b, _)| *n == f.name && *b == basis);
            FunctionValidation {
                name: f.name.clone(),
                tests: tests
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        let r = v.records.iter().find(|r| r.id == t.id);
                        let st = validation::status(r, f);
                        TestRow {
                            kind: t.kind.label().to_owned(),
                            title: t.title.clone(),
                            steps: t.steps.clone(),
                            expected: t.expected.clone(),
                            pre_test: pre
                                .and_then(|(_, _, p)| p.get(i))
                                .map(|p| p.text().to_owned())
                                .unwrap_or_default(),
                            status: st.label().to_owned(),
                            by: r.map(|r| r.by.clone()).unwrap_or_default(),
                            date: r.map(|r| r.date.clone()).unwrap_or_default(),
                            measured: r.map(|r| r.measured.clone()).unwrap_or_default(),
                            note: r.map(|r| r.note.clone()).unwrap_or_default(),
                        }
                    })
                    .collect(),
            }
        })
        .collect();
    ValidationReportInput {
        project_name: name.to_owned(),
        functions,
    }
}

impl NovoApp {
    /// Writes the validation record as a PDF next to the project file.
    pub(in crate::app) fn export_safety_validation(&mut self) -> Option<std::path::PathBuf> {
        if self
            .backend
            .document()
            .is_none_or(|d| novo_checks::safety::functions(d.project()).is_empty())
        {
            self.message(
                crate::app::Level::Info,
                "No safety function yet, so no validation record was written",
            );
            return None;
        }
        let path = self.safety_export_path("validation", "validation record")?;
        let name = self.project_name()?;
        let pre = self
            .wb
            .engineering
            .safety
            .as_ref()
            .and_then(|w| w.bound.validation.pre.clone());
        let project = self.backend.document()?.project();
        let report = novo_reports::validation::validation_report(&report_input(
            project,
            &name,
            pre.as_ref(),
        ));
        self.write_report_output(
            &path,
            &report,
            format!("{name}, safety validation record"),
            "the validation record",
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_allowed_loss_is_named_beside_none_would_fail() {
        assert_eq!(super::pre_summary(0, 0), "pre-test: none would fail");
        assert_eq!(
            super::pre_summary(0, 1),
            "pre-test: none would fail, 1 with an allowed loss"
        );
        assert_eq!(super::pre_summary(2, 0), "pre-test: 2 would fail");
    }
}
