//! "Assembly (IEC 61439)" (File > Project settings centre and Ctrl+K, `check.assembly`): the documents and
//! records a panel builder owes besides the drawing. Four tabs:
//!
//! * **Ratings**: the rated values and the rating plate (clause 6), what the
//!   plate still lacks.
//! * **Design**: the design verification record, one line per item of clause
//!   10, with what KoperCAD calculated (labelled an estimate) and what a
//!   person recorded (name, date, route, reference).
//! * **Routine**: the routine verification of each unit (clause 11), with the
//!   dielectric test values.
//! * **Short-circuit**: the short-circuit rating against the prospective current
//!   (Icw, Icc, peak) and the built-in devices (Icu, Ics, Icm, Icw).
//!
//! Everything is kept in the project (`assembly.*` properties), one edit is
//! one undo step. "Export PDF" writes the whole sheet beside the project file.
//! The engine is `novo_checks::assembly`, the sheet `novo_reports::assembly_doc`.
//! Calculation and record, never a declaration of conformity.

use std::collections::BTreeMap;

use eframe::egui;
use novo_checks::Severity;
use novo_checks::assembly::analysis::{Analysis, analyse, routine_rows};
use novo_checks::assembly::ratings::{FIELDS, Field, key_of};
use novo_checks::assembly::routine;
use novo_checks::assembly::store::{self, DESIGN_PREFIX};
use novo_checks::assembly::verification::{Outcome, Record, Route, Status};
use novo_core::{Project, Value};
use novo_theme::widgets;

use super::NovoApp;

mod export;

const TABS: [&str; 4] = ["Ratings", "Design", "Routine", "Short-circuit"];

/// The record form under the item list.
#[derive(Debug, Clone, PartialEq)]
struct Form {
    route: usize,
    by: String,
    date: String,
    reference: String,
    /// 0 pass, 1 fail, 2 not applicable, [`UNSET`] until chosen.
    result: usize,
    value: String,
    note: String,
}

/// No result chosen yet: no segment lit, nothing to save.
const UNSET: usize = 3;

impl Form {
    fn blank(by: &str) -> Form {
        Form {
            route: 0,
            by: by.to_owned(),
            date: super::revisions::today(),
            reference: String::new(),
            result: UNSET,
            value: String::new(),
            note: String::new(),
        }
    }

    fn from(r: &Record) -> Form {
        Form {
            route: r
                .route
                .and_then(|x| Route::ALL.iter().position(|y| *y == x))
                .unwrap_or(0),
            by: r.by.clone(),
            date: r.date.clone(),
            reference: r.reference.clone(),
            result: match r.result {
                Outcome::Pass => 0,
                Outcome::Fail => 1,
                Outcome::NotApplicable => 2,
            },
            value: r.value.clone(),
            note: r.note.clone(),
        }
    }

    fn record(&self, design: bool) -> Record {
        Record {
            route: design.then(|| Route::ALL[self.route.min(2)]),
            by: self.by.clone(),
            date: self.date.clone(),
            reference: self.reference.clone(),
            result: [Outcome::Pass, Outcome::Fail, Outcome::NotApplicable][self.result.min(2)],
            value: self.value.clone(),
            note: self.note.clone(),
        }
    }
}

/// An edit the window asks for; applied after the frame as one undo step.
enum Edit {
    Set(String, Option<Value>, &'static str),
    Export,
    /// Run the assembly heat calculation and keep its verdict (10.10).
    HeatCalc,
}

/// What the window remembers.
#[derive(Default)]
pub(in crate::app) struct AssemblyDocWindow {
    tab: usize,
    bufs: BTreeMap<&'static str, String>,
    loaded_rev: Option<u64>,
    /// Project revision, the heat fingerprint it was computed with, the study.
    cache: Option<(u64, Option<String>, Analysis)>,
    design_sel: Option<&'static str>,
    routine_sel: Option<&'static str>,
    form: Option<Form>,
    form_for: Option<(bool, String, &'static str)>,
    unit: String,
    last_by: String,
    /// Lesson anchors seen this frame: id, rect, label, clicked.
    marks: Vec<(&'static str, egui::Rect, &'static str, bool)>,
}

impl AssemblyDocWindow {
    /// A lesson step names an item of the Design tab: show that tab.
    pub(in crate::app) fn show_design_tab(&mut self) {
        self.tab = 1;
    }
}

impl NovoApp {
    pub(super) fn toggle_assembly_doc(&mut self) {
        if self.wb.engineering.assembly_doc.take().is_none() && self.is_open() {
            self.wb.engineering.assembly_doc = Some(AssemblyDocWindow::default());
        }
    }

    pub(super) fn assembly_doc_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.assembly_doc.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let rev = project.revision();
        let heat_now = heat_now(self.wb.engineering.calculations.as_ref(), project);
        if win
            .cache
            .as_ref()
            .is_none_or(|(r, h, _)| *r != rev || *h != heat_now)
        {
            let a = analyse(project, heat_now.as_deref());
            win.cache = Some((rev, heat_now, a));
        }
        if win.loaded_rev != Some(rev) && ctx.memory(|m| m.focused()).is_none() {
            for f in FIELDS {
                let t = store::read_ratings(project)
                    .entered(f.key)
                    .unwrap_or("")
                    .to_owned();
                win.bufs.insert(f.key, t);
            }
            win.loaded_rev = Some(rev);
        }
        if win.unit.is_empty() {
            win.unit = store::routine_units(project)
                .into_iter()
                .next()
                .or_else(|| {
                    store::read_ratings(project)
                        .entered("serial")
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "1".into());
        }
        let mut open = true;
        let mut edits: Vec<Edit> = Vec::new();
        let analysis = win.cache.as_ref().map(|(_, _, a)| a.clone());
        let Some(analysis) = analysis else { return };
        super::panel::dialog(ctx, "Assembly (IEC 61439)", [860.0, 660.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                win.marks.clear();
                show(ui, &mut win, project, &analysis, &mut edits)
            });
        for (id, rect, label, clicked) in std::mem::take(&mut win.marks) {
            self.anchor_clicked(id, rect, label, clicked);
        }
        for e in edits {
            match e {
                Edit::Set(key, value, label) => {
                    self.edit_project(label, |tx| {
                        novo_checks::standards::set_info_property(tx, &key, value)
                    });
                }
                Edit::Export => {
                    self.export_assembly_doc(&win.unit);
                }
                Edit::HeatCalc => self.keep_heat_result(),
            }
        }
        if open {
            self.wb.engineering.assembly_doc = Some(win);
        }
    }
}

/// The heat calculation form as it stands: the live one of the Calculations
/// window when it is open, else the one kept with the stored result, else the
/// defaults.
fn effective_heat_form(
    calc: Option<&crate::app::calculations::CalcWindow>,
    project: &Project,
) -> crate::app::calculations::assembly_heat::AssemblyForm {
    use crate::app::calculations::assembly_heat::AssemblyForm;
    if let Some(c) = calc {
        return c.assembly_form().clone();
    }
    novo_checks::assembly::heat::read(project)
        .map(|h| AssemblyForm::from_text(&h.form))
        .unwrap_or_default()
}

/// Fingerprint of the heat calculation input as it stands now (`None`: no
/// input can be built), for the stale check of the stored result.
pub(in crate::app) fn heat_now(
    calc: Option<&crate::app::calculations::CalcWindow>,
    project: &Project,
) -> Option<String> {
    let form = effective_heat_form(calc, project);
    crate::app::calculations::assembly_heat::current_hash(project, &form)
}

impl NovoApp {
    /// Runs the Assembly heat calculation with the form of the Calculations
    /// window (or its defaults) and stores the verdict as `assembly.heat`.
    fn keep_heat_result(&mut self) {
        use crate::app::calculations::assembly_heat as heat;
        use novo_checks::assembly::heat::{HeatResult, KEY, Verdict as V};
        use novo_thermal::assembly::{self, Verdict};
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let form = effective_heat_form(self.wb.engineering.calculations.as_ref(), project);
        let result = heat::build_input(project, &form).map(|input| {
            let r = assembly::verify(&input);
            let id = form
                .enclosure
                .or_else(|| heat::enclosures(project).first().map(|e| e.0));
            let enclosure = heat::enclosures(project)
                .into_iter()
                .find(|e| Some(e.0) == id)
                .map(|e| e.1)
                .unwrap_or_default();
            HeatResult {
                verdict: match r.verdict {
                    Verdict::VerifiedByCalculation => V::Within,
                    Verdict::Fails => V::Fails,
                    Verdict::Incomplete => V::Incomplete,
                },
                total_w: r.total_w,
                rise_top_k: r.rise_top_k,
                surface_rise_k: r.surface_rise_k,
                input_hash: heat::input_hash(&input),
                enclosure,
                form: form.to_text(),
            }
        });
        match result {
            Ok(h) => {
                self.edit_project("Keep assembly heat result", |tx| {
                    novo_checks::standards::set_info_property(
                        tx,
                        KEY,
                        Some(Value::Text(h.to_text())),
                    )
                });
            }
            Err(e) => self.message(super::Level::Error, format!("No heat result: {e}")),
        }
    }
}

fn color(s: Severity) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match s {
        Severity::Error => p.error,
        Severity::Warning => p.warning,
        Severity::Info => p.success,
    }
}

fn status_color(s: Status) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match s {
        Status::Failed => p.error,
        Status::Open | Status::Incomplete => p.warning,
        Status::Calculated | Status::Recorded => p.success,
        Status::NotApplicable => p.text_secondary,
    }
}

fn show(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    project: &Project,
    a: &Analysis,
    edits: &mut Vec<Edit>,
) {
    super::window_help::add(
        ui.ctx(),
        "Calculated lines are estimates from the drawing and the values entered. \
         Recorded lines are the statement of the person named, with date and reference. \
         The sheet is not a declaration of conformity. Peak factors and test voltages \
         are KoperCAD's own copy of the table values: check them against your licensed \
         edition of IEC 61439-1 before signing. The prospective short-circuit current \
         comes from the Protection window.",
    );
    ui.horizontal(|ui| {
        widgets::tabs(ui, &mut win.tab, &TABS);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::primary_button(ui, "Export PDF").clicked() {
                edits.push(Edit::Export);
            }
        });
    });
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| match win.tab {
        0 => ratings(ui, win, a, edits),
        1 => design(ui, win, a, edits),
        2 => routine_tab(ui, win, project, a, edits),
        _ => devices(ui, a),
    });
}

fn ratings(ui: &mut egui::Ui, win: &mut AssemblyDocWindow, a: &Analysis, edits: &mut Vec<Edit>) {
    for p in &a.ratings_problems {
        ui.colored_label(crate::theme::ui_palette().error, p);
    }
    if a.plate.complete() {
        ui.colored_label(crate::theme::ui_palette().success, "Rating plate: complete");
    } else {
        ui.colored_label(
            crate::theme::ui_palette().warning,
            format!("Rating plate lacks: {}", a.plate.missing.join(", ")),
        );
    }
    ui.add_space(4.0);
    egui::Grid::new("assembly_ratings")
        .num_columns(3)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            for f in FIELDS {
                field_row(ui, win, a, f, edits);
            }
        });
}

fn field_row(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    a: &Analysis,
    f: &'static Field,
    edits: &mut Vec<Edit>,
) {
    let label = ui.label(f.label);
    let buf = win.bufs.entry(f.key).or_default();
    let hint = a.ratings.text(f.key);
    let hint = if buf.is_empty() { hint } else { String::new() };
    let r = ui.add_sized(
        [240.0, 22.0],
        egui::TextEdit::singleline(buf).hint_text(hint),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, f.label));
    let _ = label;
    if r.lost_focus() {
        let now = buf.trim().to_owned();
        let before = a.ratings.entered(f.key).unwrap_or("");
        if now != before {
            edits.push(Edit::Set(
                key_of(f),
                (!now.is_empty()).then_some(Value::Text(now)),
                "Set assembly rating",
            ));
        }
    }
    ui.label(f.unit);
    ui.end_row();
}

fn record_form(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    design: bool,
    key: String,
    edits: &mut Vec<Edit>,
) {
    let Some(mut form) = win.form.take() else {
        return;
    };
    let mut result = form.result;
    ui.horizontal(|ui| {
        ui.label("Result");
        widgets::segmented(ui, &mut result, &["Pass", "Fail", "Not applicable"]);
    });
    form.result = result;
    if design {
        let mut route = form.route;
        ui.horizontal(|ui| {
            ui.label("Route");
            widgets::segmented(ui, &mut route, &["Test", "Comparison", "Assessment"]);
        });
        form.route = route;
    }
    egui::Grid::new("assembly_form")
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label("Name");
            ui.add_sized(
                [field_w(ui), 22.0],
                egui::TextEdit::singleline(&mut form.by),
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Record name")
            });
            ui.end_row();
            ui.label("Date");
            ui.add_sized([120.0, 22.0], egui::TextEdit::singleline(&mut form.date));
            ui.end_row();
            if design {
                ui.label("Reference");
                ui.add_sized(
                    [field_w(ui), 22.0],
                    egui::TextEdit::singleline(&mut form.reference),
                )
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Record reference")
                });
                ui.end_row();
            } else {
                ui.label("Value");
                ui.add_sized([120.0, 22.0], egui::TextEdit::singleline(&mut form.value))
                    .widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Record value")
                    });
                ui.end_row();
            }
            ui.label("Note");
            ui.add_sized(
                [field_w(ui), 22.0],
                egui::TextEdit::singleline(&mut form.note),
            )
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Record note")
            });
            ui.end_row();
        });
    ui.horizontal(|ui| {
        let can_save = form.result < UNSET;
        if ui
            .add_enabled_ui(can_save, |ui| widgets::primary_button(ui, "Save record"))
            .inner
            .clicked()
        {
            win.last_by = form.by.clone();
            edits.push(Edit::Set(
                key.clone(),
                Some(Value::Text(form.record(design).to_text())),
                "Record assembly verification",
            ));
        }
        if widgets::ghost_button(ui, "Clear record").clicked() {
            edits.push(Edit::Set(key.clone(), None, "Clear assembly verification"));
            form.result = UNSET;
        }
    });
    win.form = Some(form);
}

/// A record field: 250 wide, less in a narrow pane (the label column stands beside it).
fn field_w(ui: &egui::Ui) -> f32 {
    (ui.clip_rect().width() - 110.0).clamp(120.0, 250.0)
}

const LIST_W: f32 = 450.0;
const FORM_W: f32 = 370.0;

/// Narrower than the two columns side by side (a docked pane): the picked item opens under its
/// own row instead, so what it asks and its buttons stay where the person is looking.
fn narrow(ui: &egui::Ui) -> bool {
    ui.available_width() < LIST_W + FORM_W
}

fn design(ui: &mut egui::Ui, win: &mut AssemblyDocWindow, a: &Analysis, edits: &mut Vec<Edit>) {
    ui.label(novo_checks::assembly::verification::summary(&a.design));
    ui.add_space(4.0);
    if narrow(ui) {
        design_list(ui, win, a, edits, true);
        if win.design_sel.is_none() {
            ui.label("Pick an item to record it");
        }
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST_W);
            design_list(ui, win, a, edits, false);
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.set_width(FORM_W);
            if win.design_sel.is_none() {
                ui.label("Pick an item to record it");
                return;
            }
            design_detail(ui, win, a, edits);
        });
    });
}

fn design_list(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    a: &Analysis,
    edits: &mut Vec<Edit>,
    inline: bool,
) {
    for r in &a.design {
        let selected = win.design_sel == Some(r.item.id);
        let row = widgets::row(ui, selected, |ui| {
            ui.label(format!("{}  {}", r.item.clause, r.item.title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.colored_label(status_color(r.status), r.status.label());
            });
        });
        if r.item.id == "temperature" {
            win.marks.push((
                "assembly.design.temperature",
                row.rect,
                "Temperature rise item",
                row.clicked(),
            ));
        }
        if row.clicked() {
            win.design_sel = Some(r.item.id);
        }
        if let Some(e) = &r.evidence {
            ui.colored_label(
                color(e.severity),
                format!("calculated (estimate): {}", e.text),
            );
        }
        if !r.gaps.is_empty() {
            ui.colored_label(
                crate::theme::ui_palette().warning,
                format!("record lacks {}", r.gaps.join(", ")),
            );
        }
        if inline && win.design_sel == Some(r.item.id) {
            ui.indent(("assembly_detail", r.item.id), |ui| {
                design_detail(ui, win, a, edits);
            });
        }
    }
}

/// What the picked design item asks, and its record.
fn design_detail(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    a: &Analysis,
    edits: &mut Vec<Edit>,
) {
    let Some(id) = win.design_sel else {
        return;
    };
    let Some(row) = a.design.iter().find(|r| r.item.id == id) else {
        return;
    };
    widgets::section_label(ui, &format!("{}  {}", row.item.clause, row.item.title));
    ui.label(row.item.asks);
    if id == "temperature" {
        let b = ui.button("Calculate heat rise and keep");
        b.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Calculate heat rise")
        });
        win.marks.push((
            "assembly.heat.keep",
            b.rect,
            "Calculate heat rise and keep",
            b.clicked(),
        ));
        if b.clicked() {
            edits.push(Edit::HeatCalc);
        }
    }
    let tag = (true, String::new(), id);
    if win.form_for.as_ref() != Some(&tag) {
        win.form = Some(
            row.record
                .as_ref()
                .map_or_else(|| Form::blank(&win.last_by), Form::from),
        );
        win.form_for = Some(tag);
    }
    record_form(ui, win, true, format!("{DESIGN_PREFIX}{id}"), edits);
}

fn routine_tab(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    project: &Project,
    a: &Analysis,
    edits: &mut Vec<Edit>,
) {
    let units = store::routine_units(project);
    ui.horizontal(|ui| {
        ui.label("Unit (serial)");
        ui.add_sized([140.0, 22.0], egui::TextEdit::singleline(&mut win.unit));
        for u in &units {
            if widgets::chip(ui, u, *u == win.unit).clicked() {
                win.unit = u.clone();
            }
        }
    });
    let rows = routine_rows(project, win.unit.trim());
    let (done, total, failed) = routine::unit_complete(&rows);
    ui.label(format!(
        "{done} of {total} items done for unit {}{}",
        win.unit.trim(),
        if failed { ", a failed item" } else { "" }
    ));
    if let Some(un) = a.ratings.number("un") {
        let ui_v = a.ratings.number("ui").unwrap_or(un);
        let test = routine::dielectric_test_v(ui_v)
            .map_or("above the table".to_owned(), |v| format!("{v} V"));
        ui.label(format!(
            "Dielectric test {test}, or at least {} MΩ at 500 V where allowed (estimate)",
            routine::MIN_INSULATION_MOHM
        ));
    }
    ui.add_space(4.0);
    let unit = win.unit.trim().to_owned();
    if narrow(ui) {
        routine_list(ui, win, &rows, &unit, edits, true);
        if win.routine_sel.is_none() {
            ui.label("Pick an item to record it");
        }
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(LIST_W);
            routine_list(ui, win, &rows, &unit, edits, false);
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.set_width(FORM_W);
            if win.routine_sel.is_none() {
                ui.label("Pick an item to record it");
                return;
            }
            routine_detail(ui, win, &rows, &unit, edits);
        });
    });
}

fn routine_list(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    rows: &[(&'static routine::Item, Option<Record>)],
    unit: &str,
    edits: &mut Vec<Edit>,
    inline: bool,
) {
    for (item, rec) in rows {
        let selected = win.routine_sel == Some(item.id);
        let p = crate::theme::ui_palette();
        let (txt, col) = match rec {
            None => ("Open".to_owned(), p.warning),
            Some(r) if r.result == Outcome::Fail => ("Failed".to_owned(), p.error),
            Some(r) if !r.gaps(false).is_empty() => (
                format!("Incomplete: {}", r.gaps(false).join(", ")),
                p.warning,
            ),
            Some(r) => (r.result.label().to_owned(), p.success),
        };
        let row = widgets::row(ui, selected, |ui| {
            ui.label(format!("{}  {}", item.clause, item.title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.colored_label(col, txt);
            });
        });
        if row.clicked() {
            win.routine_sel = Some(item.id);
        }
        if inline && win.routine_sel == Some(item.id) {
            ui.indent(("assembly_routine_detail", item.id), |ui| {
                routine_detail(ui, win, rows, unit, edits);
            });
        }
    }
}

/// What the picked routine item checks, and its record for the unit.
fn routine_detail(
    ui: &mut egui::Ui,
    win: &mut AssemblyDocWindow,
    rows: &[(&'static routine::Item, Option<Record>)],
    unit: &str,
    edits: &mut Vec<Edit>,
) {
    let Some(id) = win.routine_sel else {
        return;
    };
    let Some((item, rec)) = rows.iter().find(|(i, _)| i.id == id) else {
        return;
    };
    widgets::section_label(ui, &format!("{}  {}", item.clause, item.title));
    ui.label(item.checks);
    let tag = (false, unit.to_owned(), id);
    if win.form_for.as_ref() != Some(&tag) {
        win.form = Some(
            rec.as_ref()
                .map_or_else(|| Form::blank(&win.last_by), Form::from),
        );
        win.form_for = Some(tag);
    }
    record_form(ui, win, false, store::routine_key(unit, id), edits);
}

fn devices(ui: &mut egui::Ui, a: &Analysis) {
    let sc = &a.short_circuit;
    widgets::section_label(ui, "Short-circuit rating (calculated)");
    match sc.ik_ka {
        Some(ik) => ui.label(format!(
            "Prospective current {ik} kA, peak {:.1} kA (n {})",
            sc.peak_ka.unwrap_or(0.0),
            sc.peak_factor.unwrap_or(0.0)
        )),
        None => ui.label("Prospective current: not entered (Protection window)"),
    };
    if let Some(w) = &sc.exempt_why {
        ui.label(format!("No verification needed: {w}"));
    }
    for (s, m) in &sc.findings {
        ui.colored_label(color(*s), m);
    }
    ui.add_space(6.0);
    widgets::section_label(ui, "Built-in protective devices (calculated)");
    if a.devices.is_empty() {
        ui.label("No protective devices with a rated current in the project.");
    }
    egui::Grid::new("assembly_devices")
        .num_columns(10)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            for h in [
                "Device",
                "In (A)",
                "Icu (kA)",
                "Ics (kA)",
                "Ik max (kA)",
                "Ik min (kA)",
                "Ik earth min (kA)",
                "Earth fault clears (s)",
                "Motors (kA)",
                "Ik basis",
            ] {
                ui.strong(h);
            }
            ui.end_row();
            let n = |v: Option<f64>| {
                v.map_or("-".to_owned(), |v| {
                    format!("{:.2}", v)
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned()
                })
            };
            for r in &a.devices {
                ui.label(&r.tag);
                ui.label(format!("{}", r.rated_a));
                ui.label(n(r.icu_ka));
                ui.label(n(r.ics_ka));
                ui.label(n(r.ik_ka));
                ui.label(n(r.ik_min_ka));
                ui.label(n(r.ik_earth_min_ka));
                ui.label(match r.clear_s {
                    Some(t) if t.is_finite() => n(Some(t)),
                    Some(_) => "not certain".to_owned(),
                    None => "-".to_owned(),
                });
                ui.label(n(r.motor_ka));
                let basis = match r.ik_how.as_str() {
                    "typed" => "typed".to_owned(),
                    "supply" => "at the supply".to_owned(),
                    "calculated" if r.ik_gaps.is_empty() => "calculated (estimate)".to_owned(),
                    "calculated" => {
                        format!("calculated (estimate), no cable {}", r.ik_gaps.join(", "))
                    }
                    _ => "-".to_owned(),
                };
                ui.label(basis);
                ui.end_row();
            }
        });
    for f in &a.breaker_findings {
        ui.colored_label(color(f.severity), format!("{}: {}", f.tag, f.message));
    }
    if a.loss_w > 0.0 {
        ui.label(format!(
            "Device losses stated: {} W",
            novo_util::fmt::trim_decimals(a.loss_w, 1)
        ));
        if a.loss_unconfirmed > 0 {
            ui.weak(format!(
                "{} of these figures are not confirmed: no second reader has checked them.",
                a.loss_unconfirmed
            ));
        }
    }
}

#[cfg(test)]
mod tests;
