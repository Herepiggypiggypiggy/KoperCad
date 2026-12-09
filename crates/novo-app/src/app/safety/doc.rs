//! "Safety documentation" (button in Check > Safety functions): what a
//! machine builder owes besides the circuit. Tabs:
//!
//! * **Machine**: the limits the risk assessment is made in.
//! * **Risk**: the hazard register with the risk graph before and after
//!   each measure and the safety function that handles it.
//! * **Requirements**: trigger, reaction, response time, modes, fault
//!   reaction, mission time and proof test interval per safety function.
//! * **Validation**: the generated test list per function and who tested
//!   what, when and with which result; a record goes stale when the
//!   function changes afterwards.
//! * **Pack**: status and findings, the PDF pack (printed in the project's
//!   language), and the KoperCAD safety exchange CSV (export, import,
//!   parts data).
//!
//! Everything is kept in the project (`safety.doc`), one edit is one undo
//! step. Calculation aid and record keeping, never a certification.

use eframe::egui;
use novo_checks::assembly::verification::Outcome;
use novo_checks::safety::functions;
use novo_checks::safety_doc::exchange;
use novo_checks::safety_doc::model::{Hazard, Measure, SafetyDoc, TestRecord};
use novo_checks::safety_doc::pack::{Pack, build, plr_of};
use novo_checks::safety_doc::validation::{State, Status, evaluate, fingerprint};
use novo_core::Project;
use novo_pdf::{ReportFileFormat, ReportPdfOptions};
use novo_reports::safety_doc::{DISCLAIMER, safety_doc_report};
use novo_theme::widgets;

use crate::app::commissioning::report_path_for;
use crate::app::pdf::write_replacing;
use crate::app::{Level, NovoApp, projects_dir};

const TABS: [&str; 5] = ["Machine", "Risk", "Requirements", "Validation", "Pack"];

/// The record form under the test list.
#[derive(Debug, Clone, Default)]
struct Form {
    /// `function/test id` the form was loaded for.
    key: String,
    /// 0 pass, 1 fail, 2 not applicable, 3 not chosen.
    result: usize,
    by: String,
    date: String,
    value: String,
    note: String,
}

#[derive(Debug, Default)]
pub(in crate::app) struct SafetyDocWindow {
    tab: usize,
    doc: SafetyDoc,
    /// Edited and not yet written to the project.
    dirty: bool,
    function: usize,
    hazard: usize,
    test: String,
    form: Form,
}

/// What the window asks the app to do after drawing.
enum Act {
    ExportPdf,
    ExportCsv,
    ImportCsv,
    ImportParts,
}

fn area(ui: &mut egui::Ui, label: &str, v: &mut String, rows: usize) -> bool {
    ui.label(label);
    ui.add(
        egui::TextEdit::multiline(v)
            .desired_rows(rows)
            .desired_width(f32::INFINITY),
    )
    .changed()
}

fn line(ui: &mut egui::Ui, label: &str, v: &mut String) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::TextEdit::singleline(v).desired_width(f32::INFINITY))
            .changed()
    })
    .inner
}

fn graph(ui: &mut egui::Ui, id: &str, v: &mut [String; 3]) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        for (i, opts) in [["S1", "S2"], ["F1", "F2"], ["P1", "P2"]]
            .iter()
            .enumerate()
        {
            let mut at = usize::from(v[i] == opts[1]);
            if widgets::segmented(ui, &mut at, opts) {
                v[i] = opts[at].to_owned();
                changed = true;
            }
        }
        let _ = id;
    });
    changed
}

fn num_opt(ui: &mut egui::Ui, label: &str, v: &mut Option<f64>, max: f64) -> bool {
    ui.label(label);
    let mut x = v.unwrap_or(0.0);
    let changed = ui
        .add(
            novo_theme::kit::NumberField::new(&mut x)
                .range(0.0..=max)
                .decimals(4),
        )
        .changed();
    if changed {
        *v = (x > 0.0).then_some(x);
    }
    changed
}

fn state_color(s: &State) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match s {
        State::Passed => p.success,
        State::Failed => p.error,
        State::NotApplicable => p.text_secondary,
        State::Open | State::Stale(_) | State::Incomplete(_) => p.warning,
    }
}

impl NovoApp {
    pub(in crate::app) fn open_safety_doc(&mut self) {
        if self.wb.engineering.safety_doc.is_none() && self.is_open() {
            self.wb.engineering.safety_doc = Some(SafetyDocWindow::default());
        }
    }

    pub(in crate::app) fn safety_doc_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.safety_doc.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        if !win.dirty {
            let stored = novo_checks::safety_doc::read(&project);
            if stored != win.doc {
                win.doc = stored;
            }
        }
        let list = functions(&project);
        let mut open = true;
        let mut act = None;
        super::super::window_help::scope(ctx, "Safety documentation", || {
            super::super::panel::dialog(ctx, "Safety documentation", [820.0, 640.0])
                .open(super::super::panel::esc(ctx, &mut open))
                .show(ctx, |ui| {
                    show(ui, &mut win, &project, &list, &mut act);
                });
        });
        // Whatever is exported or imported works on what is stored.
        if act.is_some() && win.dirty && self.store_safety_doc(&win.doc) {
            win.dirty = false;
        }
        match act {
            Some(Act::ExportPdf) => {
                self.export_safety_doc();
            }
            Some(Act::ExportCsv) => self.export_safety_exchange(),
            Some(Act::ImportCsv) => self.import_safety_exchange(false),
            Some(Act::ImportParts) => self.import_safety_exchange(true),
            None => {}
        }
        if open {
            let busy = ctx.input(|i| i.pointer.any_down()) || ctx.memory(|m| m.focused()).is_some();
            if win.dirty && !busy && self.store_safety_doc(&win.doc) {
                win.dirty = false;
            }
            self.wb.engineering.safety_doc = Some(win);
        } else if win.dirty {
            self.store_safety_doc(&win.doc);
        }
    }

    fn store_safety_doc(&mut self, doc: &SafetyDoc) -> bool {
        let value = novo_checks::safety_doc::encode(doc);
        self.edit_project("Safety documentation", |tx| {
            novo_checks::standards::set_info_property(tx, novo_checks::safety_doc::DOC_KEY, value)
        })
    }

    /// Writes the pack as a PDF next to the project file.
    pub(in crate::app) fn export_safety_doc(&mut self) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "safety documentation",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return None;
        };
        self.write_safety_doc(&path)
    }

    pub(in crate::app) fn write_safety_doc(
        &mut self,
        path: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let project = self.backend.document()?.project();
        let pack = novo_checks::safety_doc::pack::read_pack(project);
        let report = safety_doc_report(&name, &pack);
        let language = self.report_translator();
        let options = ReportPdfOptions {
            title: format!("{name}, {}", language.tr("Safety documentation")),
            language,
            ..ReportPdfOptions::default()
        };
        let result = novo_pdf::report_bytes(&report, ReportFileFormat::Pdf, &options)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_replacing(path, &bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), path);
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.message(Level::Error, format!("Could not export the pack: {e}"));
                None
            }
        }
    }

    fn export_safety_exchange(&mut self) {
        let Some(name) = self.project_name() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let text = exchange::export(&functions(project));
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "safety exchange",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "csv",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return;
        };
        match write_replacing(&path, text.as_bytes()) {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), &path);
                self.wb.exports.last = Some(path);
            }
            Err(e) => self.message(Level::Error, format!("Could not export: {e}")),
        }
    }

    /// Reads an exchange file (replacing the functions it names, keeping the
    /// others) or a parts data file (setting values on matching parts).
    fn import_safety_exchange(&mut self, parts: bool) {
        let Some(path) = crate::dialogs::FileDialog::new()
            .set_title(if parts {
                "Parts data (CSV)"
            } else {
                "Safety exchange file (CSV)"
            })
            .add_filter("CSV", &["csv"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                self.message(Level::Error, format!("Could not read the file: {e}"));
                return;
            }
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let mut list = functions(project);
        let summary = if parts {
            match exchange::apply_parts_data(&mut list, &text) {
                Ok(done) if done.updated == 0 => {
                    self.message(Level::Warning, "No part matched the file; nothing changed");
                    return;
                }
                Ok(done) => format!(
                    "Set the values of {} parts{}",
                    done.updated,
                    if done.unmatched.is_empty() {
                        String::new()
                    } else {
                        format!("; no part for {}", done.unmatched.join(", "))
                    }
                ),
                Err(e) => {
                    self.message(Level::Error, e);
                    return;
                }
            }
        } else {
            match exchange::import(&text) {
                Ok(got) if got.functions.is_empty() => {
                    self.message(Level::Warning, got.problems.join("; "));
                    return;
                }
                Ok(got) => {
                    let n = got.functions.len();
                    for f in got.functions {
                        match list.iter_mut().find(|x| x.name == f.name) {
                            Some(slot) => *slot = f,
                            None => list.push(f),
                        }
                    }
                    format!(
                        "Imported {n} safety functions{}",
                        if got.problems.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; {} rows skipped ({})",
                                got.problems.len(),
                                got.problems[0]
                            )
                        }
                    )
                }
                Err(e) => {
                    self.message(Level::Error, e);
                    return;
                }
            }
        };
        if self.store_safety_functions(&list) {
            self.message(Level::Info, summary);
        }
        if let Some(w) = self.wb.engineering.safety.as_mut() {
            w.bound.dirty = false;
        }
    }
}

fn show(
    ui: &mut egui::Ui,
    win: &mut SafetyDocWindow,
    project: &Project,
    list: &[novo_checks::safety::SafetyFunction],
    act: &mut Option<Act>,
) {
    super::super::window_help::add(
        ui.ctx(),
        "Calculation aid and record keeping, not a certification. The risk graph choice is yours; \
         KoperCAD gives the required level from it. A validation record belongs to the function as \
         it was when you saved the record: change the function and the record shows as stale. \
         The exchange file is KoperCAD's own CSV layout, not a SISTEMA file.",
    );
    ui.horizontal(|ui| {
        widgets::tabs(ui, &mut win.tab, &TABS);
    });
    ui.separator();
    if novo_checks::safety_doc::unreadable(project) && !win.dirty {
        ui.colored_label(
            crate::theme::ui_palette().error,
            "The stored safety documentation cannot be read. Editing here replaces it.",
        );
    }
    let mut changed = false;
    egui::ScrollArea::vertical().show(ui, |ui| match win.tab {
        0 => changed |= machine(ui, &mut win.doc),
        1 => changed |= risk(ui, win, list),
        2 => changed |= requirements(ui, win, list),
        3 => changed |= validation(ui, win, list),
        _ => pack_tab(ui, win, project, list, act),
    });
    win.dirty |= changed;
}

fn machine(ui: &mut egui::Ui, doc: &mut SafetyDoc) -> bool {
    let l = &mut doc.limits;
    let mut c = false;
    c |= line(ui, "Machine", &mut l.machine);
    c |= area(
        ui,
        "Intended use and operator groups",
        &mut l.intended_use,
        3,
    );
    c |= area(ui, "Foreseeable misuse", &mut l.misuse, 2);
    c |= area(ui, "Space limits", &mut l.space, 2);
    c |= area(ui, "Time limits", &mut l.time, 2);
    c |= line(ui, "Assessed by", &mut l.by);
    c |= line(ui, "Date of assessment", &mut l.date);
    c
}

fn function_picker(
    ui: &mut egui::Ui,
    at: &mut usize,
    list: &[novo_checks::safety::SafetyFunction],
) -> bool {
    if list.is_empty() {
        crate::app::dialog_ui::hint(
            ui,
            "No safety function yet: add one in Check > Safety functions.",
        );
        return false;
    }
    *at = (*at).min(list.len() - 1);
    ui.horizontal_wrapped(|ui| {
        for (i, f) in list.iter().enumerate() {
            if ui.selectable_label(*at == i, &f.name).clicked() {
                *at = i;
            }
        }
    });
    true
}

fn risk(
    ui: &mut egui::Ui,
    win: &mut SafetyDocWindow,
    list: &[novo_checks::safety::SafetyFunction],
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for (i, h) in win.doc.hazards.iter().enumerate() {
            if ui.selectable_label(win.hazard == i, &h.id).clicked() {
                win.hazard = i;
            }
        }
        if ui.button("New hazard").clicked() {
            let id = win.doc.next_hazard_id();
            win.doc.hazards.push(Hazard::new(id));
            win.hazard = win.doc.hazards.len() - 1;
            changed = true;
        }
    });
    let Some(h) = win.doc.hazards.get_mut(win.hazard) else {
        crate::app::dialog_ui::hint(ui, "No hazard yet.");
        return changed;
    };
    let mut remove = false;
    changed |= line(ui, "Task (phase of life)", &mut h.task);
    changed |= area(ui, "Hazard", &mut h.description, 2);
    widgets::section_label(ui, "Risk before the measure");
    let mut before = [h.severity.clone(), h.frequency.clone(), h.avoidance.clone()];
    if graph(ui, "before", &mut before) {
        [h.severity, h.frequency, h.avoidance] = before.clone();
        changed = true;
    }
    ui.label(format!(
        "Required level: {}",
        plr_of(&h.severity, &h.frequency, &h.avoidance)
    ));
    widgets::section_label(ui, "Measure");
    let mut m = Measure::ALL
        .iter()
        .position(|x| *x == h.measure)
        .unwrap_or(0);
    if widgets::segmented(ui, &mut m, &Measure::ALL.map(|x| x.label())) {
        h.measure = Measure::ALL[m];
        changed = true;
    }
    changed |= area(ui, "What is done", &mut h.measure_text, 2);
    ui.horizontal(|ui| {
        ui.label("Safety function");
        let mut names: Vec<&str> = vec!["None"];
        names.extend(list.iter().map(|f| f.name.as_str()));
        let mut at = h
            .function
            .as_deref()
            .and_then(|n| list.iter().position(|f| f.name == n))
            .map_or(0, |i| i + 1);
        if novo_theme::kit::dropdown_sized(
            ui,
            ("safety_doc_fn", win.hazard),
            &mut at,
            &names,
            220.0,
        )
        .1
        {
            h.function = at.checked_sub(1).map(|i| list[i].name.clone());
            changed = true;
        }
    });
    widgets::section_label(ui, "Risk after the measure");
    let mut assessed = h.after.is_some();
    if ui.checkbox(&mut assessed, "Assessed").changed() {
        h.after = assessed.then(|| [h.severity.clone(), h.frequency.clone(), h.avoidance.clone()]);
        changed = true;
    }
    if let Some(a) = h.after.as_mut() {
        changed |= graph(ui, "after", a);
        ui.label(format!("Required level: {}", plr_of(&a[0], &a[1], &a[2])));
    }
    if ui.button("Delete hazard").clicked() {
        remove = true;
    }
    if remove {
        win.doc.hazards.remove(win.hazard);
        changed = true;
    }
    changed
}

fn requirements(
    ui: &mut egui::Ui,
    win: &mut SafetyDocWindow,
    list: &[novo_checks::safety::SafetyFunction],
) -> bool {
    if !function_picker(ui, &mut win.function, list) {
        return false;
    }
    let f = &list[win.function];
    let s = win.doc.srs.entry(f.name.clone()).or_default();
    let mut c = false;
    c |= line(ui, "Trigger", &mut s.trigger);
    c |= line(ui, "Reaction", &mut s.reaction);
    ui.horizontal(|ui| {
        c |= num_opt(ui, "Response time ms", &mut s.response_ms, 1_000_000.0);
        c |= num_opt(ui, "Mission time years", &mut s.mission_years, 100.0);
        c |= num_opt(
            ui,
            "Proof test interval years",
            &mut s.test_interval_years,
            100.0,
        );
    });
    c |= line(ui, "Modes", &mut s.modes);
    c |= line(ui, "Priority", &mut s.priority);
    c |= line(ui, "Fault reaction", &mut s.fault_reaction);
    c |= area(ui, "Notes", &mut s.notes, 2);
    let gaps = s.gaps();
    if !gaps.is_empty() {
        ui.colored_label(
            crate::theme::ui_palette().warning,
            format!("Still missing: {}", gaps.join(", ")),
        );
    }
    c
}

fn validation(
    ui: &mut egui::Ui,
    win: &mut SafetyDocWindow,
    list: &[novo_checks::safety::SafetyFunction],
) -> bool {
    if !function_picker(ui, &mut win.function, list) {
        return false;
    }
    let f = &list[win.function];
    let (rows, status) = evaluate(&win.doc, f);
    let p = crate::theme::ui_palette();
    ui.colored_label(
        match status {
            Status::Validated => p.success,
            Status::Failed => p.error,
            _ => p.warning,
        },
        format!("{}: {}", f.name, status.label()),
    );
    for (t, _, s) in &rows {
        ui.horizontal(|ui| {
            if ui.selectable_label(win.test == t.id, t.title).clicked() {
                win.test = t.id.clone();
            }
            ui.colored_label(state_color(s), s.label());
        });
        if !t.detail.is_empty() {
            crate::app::dialog_ui::hint(ui, &t.detail);
        }
    }
    let Some((t, rec, state)) = rows.iter().find(|(t, _, _)| t.id == win.test) else {
        return false;
    };
    ui.separator();
    ui.label(format!("Expected: {}", t.expected));
    if let State::Incomplete(gaps) = state {
        ui.colored_label(p.warning, format!("Missing: {}", gaps.join(", ")));
    }
    let key = format!("{}/{}", f.name, t.id);
    if win.form.key != key {
        win.form = match rec {
            Some(r) => Form {
                key: key.clone(),
                result: match r.outcome() {
                    Some(Outcome::Pass) => 0,
                    Some(Outcome::Fail) => 1,
                    Some(Outcome::NotApplicable) => 2,
                    None => 3,
                },
                by: r.by.clone(),
                date: r.date.clone(),
                value: r.value.clone(),
                note: r.note.clone(),
            },
            None => Form {
                key: key.clone(),
                result: 3,
                by: win
                    .doc
                    .records
                    .values()
                    .flat_map(|m| m.values())
                    .map(|r| r.by.clone())
                    .next()
                    .unwrap_or_default(),
                date: crate::app::revisions::today(),
                ..Form::default()
            },
        };
    }
    let form = &mut win.form;
    let mut r = form.result.min(2);
    if widgets::segmented(ui, &mut r, &["Pass", "Fail", "Not applicable"]) {
        form.result = r;
    }
    line(ui, "By", &mut form.by);
    line(ui, "Date", &mut form.date);
    if t.measured {
        line(ui, "Measured response time ms", &mut form.value);
    }
    line(ui, "Note", &mut form.note);
    let mut changed = false;
    let mut clear = false;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(form.result < 3, egui::Button::new("Save record"))
            .clicked()
        {
            let srs = win.doc.srs_of(&f.name);
            let rec = TestRecord {
                by: form.by.trim().to_owned(),
                date: form.date.trim().to_owned(),
                result: [Outcome::Pass, Outcome::Fail, Outcome::NotApplicable][form.result]
                    .key()
                    .to_owned(),
                value: form.value.trim().to_owned(),
                note: form.note.trim().to_owned(),
                fingerprint: fingerprint(f, &srs),
            };
            win.doc
                .records
                .entry(f.name.clone())
                .or_default()
                .insert(t.id.clone(), rec);
            changed = true;
        }
        if rec.is_some() && ui.button("Clear record").clicked() {
            if let Some(m) = win.doc.records.get_mut(&f.name) {
                m.remove(&t.id);
            }
            clear = true;
            changed = true;
        }
    });
    if clear {
        win.form.key.clear();
    }
    changed
}

fn pack_tab(
    ui: &mut egui::Ui,
    win: &mut SafetyDocWindow,
    project: &Project,
    list: &[novo_checks::safety::SafetyFunction],
    act: &mut Option<Act>,
) {
    let pack: Pack = build(&win.doc, project, list);
    let p = crate::theme::ui_palette();
    let overall = pack.overall();
    ui.colored_label(
        match overall {
            "Complete" => p.success,
            "Not met" => p.error,
            _ => p.warning,
        },
        format!("Pack: {overall}"),
    );
    ui.colored_label(p.warning, DISCLAIMER);
    for n in &pack.notes {
        ui.colored_label(p.warning, n);
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if widgets::primary_button(ui, "Export pack (PDF)")
            .on_hover_text("Writes <project> safety documentation.pdf next to the project file, in the project's report language")
            .clicked()
        {
            *act = Some(Act::ExportPdf);
        }
        if ui
            .button("Export exchange file (CSV)")
            .on_hover_text("KoperCAD's own layout: every function, block and part with the numbers SISTEMA asks for")
            .clicked()
        {
            *act = Some(Act::ExportCsv);
        }
        if ui
            .button("Import exchange file (CSV)")
            .on_hover_text("Functions in the file replace functions of the same name; others stay")
            .clicked()
        {
            *act = Some(Act::ImportCsv);
        }
        if ui
            .button("Import parts data (CSV)")
            .on_hover_text("Columns name, device, b10d_cycles, mttfd_years: sets the value on matching parts")
            .clicked()
        {
            *act = Some(Act::ImportParts);
        }
    });
}
