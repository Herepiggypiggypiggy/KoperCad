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
    /// The control a lesson step points at, so the window scrolls to it once (the plan sits
    /// below the fold of the window at 1366x768).
    pub reveal: Option<&'static str>,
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
        "Validation plan · {} of {} passed{}{}",
        p.passed + p.not_applicable,
        p.total,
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
    let header = egui::CollapsingHeader::new(title)
        .id_salt(("safety_validation", &function.name))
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
                crate::app::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "safety.run_pretests",
                    "Run pre-tests",
                    &run,
                );
                reveal_once(ui, state.reveal, "safety.run_pretests", &run);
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
            for (i, test) in tests.iter().enumerate() {
                let record = current.records.iter().find(|r| r.id == test.id);
                let st = validation::status(record, function);
                let pt = pre.and_then(|r| r.get(i));
                changed |= test_ui(ui, state, function, test, &basis, st, pt, i);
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
                        "One page per safety function with the tests, recorded results and sign-off lines: <project> validation.pdf next to the project file",
                    );
                crate::app::cabinet::bar::note_ctx(
                    ui.ctx(),
                    "safety.export_validation",
                    "Export validation record",
                    &export,
                );
                reveal_once(ui, state.reveal, "safety.export_validation", &export);
                if export.clicked() {
                    state.export_requested = true;
                }
            });
            state.dirty |= changed;
        });
    reveal_once(
        ui,
        state.reveal,
        "safety.validation_plan",
        &header.header_response,
    );
    crate::app::cabinet::bar::note_rect_in(
        ui,
        "safety.validation_plan",
        "Validation plan",
        header.header_response.rect,
        header.header_response.clicked(),
    );
}

/// Scrolls `response` into view the first time a lesson step points at `id`.
pub(super) fn reveal_once(
    ui: &egui::Ui,
    reveal: Option<&'static str>,
    id: &'static str,
    response: &egui::Response,
) {
    let seen = egui::Id::new("safety_validation_revealed");
    if reveal == Some(id)
        && ui.ctx().data(|d| d.get_temp::<Option<&'static str>>(seen)) != Some(reveal)
    {
        response.scroll_to_me(Some(egui::Align::Center));
        ui.ctx().data_mut(|d| d.insert_temp(seen, reveal));
    } else if reveal.is_none() {
        ui.ctx().data_mut(|d| d.insert_temp(seen, reveal));
    }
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
    index: usize,
) -> bool {
    let mut changed = false;
    let header = format!("{} · {} · {}", test.kind.label(), test.title, st.label());
    egui::CollapsingHeader::new(egui::RichText::new(header).color(status_color(st)))
        .id_salt(("safety_validation_test", &function.name, &test.id))
        .default_open(false)
        .show(ui, |ui| {
            for (n, s) in test.steps.iter().enumerate() {
                ui.label(format!("{}. {s}", n + 1));
            }
            ui.label(format!("Expected: {}", test.expected));
            if let Some(pt) = pre {
                ui.colored_label(pre_color(pt), format!("Pre-test: {}", pt.text()));
            }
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
                if widgets::segmented(ui, &mut chosen, &labels) {
                    rec.outcome = OUTCOMES[chosen];
                    rec.basis = basis.to_owned();
                    if rec.date.is_empty() {
                        rec.date = crate::app::revisions::today();
                    }
                    changed = true;
                }
            });
            crate::app::cabinet::bar::note_rect_in(
                ui,
                "safety.result",
                "Result on the machine",
                result_row.response.rect,
                false,
            );
            ui.horizontal(|ui| {
                ui.label("By");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut rec.by).desired_width(110.0))
                    .changed();
                ui.label("Date");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut rec.date).desired_width(90.0))
                    .changed();
                ui.label("Measured");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut rec.measured).desired_width(90.0))
                    .changed();
            });
            ui.horizontal(|ui| {
                ui.label("Note");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut rec.note).desired_width(380.0))
                    .changed();
            });
            let _ = index;
        });
    changed
}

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
