//! "Risk assessment" (Check menu, `check.risk`): the ISO 12100 style hazard
//! register of the machine. Machine limits, hazards by life phase and task,
//! the risk estimated before and after the measures, and the link from a
//! hazard to the safety function that reduces it. The register is kept in
//! the project, prints as a PDF and feeds the required level of a safety
//! function in Check > Safety functions.
//!
//! The numbers are an estimate that supports the judgement of a competent
//! person, not a verdict (`novo_safety::RISK_DISCLAIMER`).

use std::fmt::Write as _;

use eframe::egui;
use novo_checks::risk::{
    HAZARD_KINDS, Hazard, LIFE_PHASES, Measure, MeasureKind, Rating4, RiskAssessment,
    apply_to_function, assessment, encode,
};
use novo_checks::safety::{SafetyFunction, functions};
use novo_core::Project;
use novo_pdf::{ReportFileFormat, ReportPdfOptions};
use novo_reports::risk::{HazardRow, RiskReportInput, risk_report};
use novo_safety::{
    RISK_DISCLAIMER, RiskLevel, avoidance_label, exposure_label, occurrence_label, severity_label,
};
use novo_theme::widgets;

use crate::app::commissioning::report_path_for;
use crate::app::pdf::write_replacing;
use crate::app::{Level, NovoApp, projects_dir};

/// What the window holds: a working copy of the stored assessment.
#[derive(Debug, Default)]
pub(in crate::app) struct RiskWindow {
    pub a: RiskAssessment,
    pub selected: usize,
    /// Edited and not yet written to the project.
    pub dirty: bool,
}

impl RiskWindow {
    /// Takes the stored assessment again when nothing is being edited, so
    /// undo and redo show up in the window.
    pub(in crate::app) fn sync(&mut self, project: &Project) {
        if !self.dirty {
            let stored = assessment(project);
            if stored != self.a {
                self.a = stored;
            }
        }
        if self.selected >= self.a.hazards.len() {
            self.selected = self.a.hazards.len().saturating_sub(1);
        }
    }
}

fn level_color(level: RiskLevel) -> egui::Color32 {
    let p = crate::theme::ui_palette();
    match level {
        RiskLevel::Negligible | RiskLevel::Low => p.success,
        RiskLevel::Medium => p.warning,
        RiskLevel::High | RiskLevel::VeryHigh => p.error,
    }
}

fn code(r: &Rating4) -> String {
    format!(
        "S{} F{} W{} A{}",
        r.severity, r.exposure, r.occurrence, r.avoidance
    )
}

/// One scale as a dropdown of its labelled steps. `values` are the stored answers.
fn scale(
    ui: &mut egui::Ui,
    id: &'static str,
    title: &str,
    value: &mut u8,
    values: &[u8],
    label: fn(u8) -> &'static str,
) -> bool {
    let options: Vec<String> = values
        .iter()
        .map(|&v| format!("{v}  {}", label(v)))
        .collect();
    let refs: Vec<&str> = options.iter().map(String::as_str).collect();
    let mut at = values.iter().position(|&v| v == *value).unwrap_or(0);
    ui.label(title);
    let changed = novo_theme::kit::dropdown_sized(ui, ("risk_scale", id), &mut at, &refs, 190.0).1;
    if changed {
        *value = values[at];
    }
    changed
}

/// The four scales of one estimate in two rows. `tag` keeps the ids apart.
fn estimate_editor(ui: &mut egui::Ui, tag: &'static str, r: &mut Rating4) -> bool {
    let mut changed = false;
    let key = |s: &'static str| -> &'static str {
        match (tag, s) {
            ("before", "s") => "before_s",
            ("before", "f") => "before_f",
            ("before", "w") => "before_w",
            ("before", "a") => "before_a",
            (_, "s") => "after_s",
            (_, "f") => "after_f",
            (_, "w") => "after_w",
            _ => "after_a",
        }
    };
    ui.horizontal_wrapped(|ui| {
        changed |= scale(
            ui,
            key("s"),
            "Severity",
            &mut r.severity,
            &[1, 2, 3, 4],
            severity_label,
        );
        changed |= scale(
            ui,
            key("f"),
            "Exposure",
            &mut r.exposure,
            &[1, 2, 3, 4, 5],
            exposure_label,
        );
    });
    ui.horizontal_wrapped(|ui| {
        changed |= scale(
            ui,
            key("w"),
            "Occurrence",
            &mut r.occurrence,
            &[1, 2, 3, 4, 5],
            occurrence_label,
        );
        changed |= scale(
            ui,
            key("a"),
            "Avoidance",
            &mut r.avoidance,
            &[1, 3, 5],
            avoidance_label,
        );
    });
    changed
}

fn result_line(ui: &mut egui::Ui, r: &Rating4) {
    let e = r.estimate();
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            level_color(e.level()),
            egui::RichText::new(e.level().label()).strong(),
        );
        ui.label(format!(
            "class {} · asks for {} · {} · {} (estimate)",
            e.class(),
            e.requirement().label(),
            e.required_pl(),
            e.required_sil()
        ));
    });
}

/// Text of the whole assessment for "Copy as text".
pub(in crate::app) fn text(a: &RiskAssessment, funcs: &[SafetyFunction]) -> String {
    let mut out = String::from("Risk assessment\n");
    for (k, v) in [
        ("Use", &a.use_limits),
        ("Space", &a.space_limits),
        ("Time", &a.time_limits),
    ] {
        let _ = writeln!(out, "  {k} limits: {v}");
    }
    for h in &a.hazards {
        let _ = writeln!(
            out,
            "{} {} ({}): {} {} -> {} {}",
            h.id,
            h.title,
            h.phase,
            code(&h.before),
            h.before_level(),
            code(&h.after),
            h.after_level()
        );
        for m in &h.measures {
            let _ = writeln!(out, "    {}: {}", m.kind.label(), m.text);
        }
        for f in h.status(funcs) {
            let _ = writeln!(out, "    Open: {}", f.text());
        }
    }
    let _ = writeln!(out, "{RISK_DISCLAIMER}");
    out
}

/// The report input for the stored assessment.
pub(in crate::app) fn report_input(project: &Project, name: &str) -> RiskReportInput {
    let a = assessment(project);
    let funcs = functions(project);
    let hazards = a
        .hazards
        .iter()
        .map(|h| {
            let e = h.before.estimate();
            HazardRow {
                id: h.id.clone(),
                title: h.title.clone(),
                phase: h.phase.clone(),
                task: h.task.clone(),
                kind: h.kind.clone(),
                harm: h.harm.clone(),
                before: code(&h.before),
                before_level: h.before_level().label().to_owned(),
                measures: h
                    .measures
                    .iter()
                    .map(|m| format!("{}: {}", m.kind.label(), m.text))
                    .collect(),
                after: code(&h.after),
                after_level: h.after_level().label().to_owned(),
                required: match h
                    .function
                    .as_ref()
                    .and_then(|n| funcs.iter().find(|f| &f.name == n))
                {
                    Some(f) if f.sil_route() => format!("SIL {}", e.requirement().sil_number()),
                    _ => e.required_pl().to_string(),
                },
                function: h.function.clone().unwrap_or_default(),
                findings: h
                    .status(&funcs)
                    .iter()
                    .map(|f| f.text().to_owned())
                    .collect(),
            }
        })
        .collect();
    RiskReportInput {
        project_name: name.to_owned(),
        use_limits: a.use_limits,
        space_limits: a.space_limits,
        time_limits: a.time_limits,
        hazards,
    }
}

/// What the window asks the app to do after drawing.
#[derive(Default)]
struct Actions {
    copy: bool,
    export: bool,
    /// Apply the selected hazard to the linked function.
    apply: bool,
    /// Make a new safety function from the selected hazard.
    create: bool,
}

fn editor(ui: &mut egui::Ui, win: &mut RiskWindow, funcs: &[SafetyFunction], act: &mut Actions) {
    let selected = win.selected;
    let Some(h) = win.a.hazards.get_mut(selected) else {
        return;
    };
    let mut changed = false;
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(&h.id);
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut h.title)
                    .desired_width(260.0)
                    .hint_text("Hazard"),
            )
            .changed();
        if ui.button("Delete hazard").clicked() {
            remove = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut at = LIFE_PHASES.iter().position(|p| *p == h.phase).unwrap_or(2);
        ui.label("Life phase");
        if novo_theme::kit::dropdown_sized(ui, ("risk_phase", 0), &mut at, &LIFE_PHASES, 210.0).1 {
            h.phase = LIFE_PHASES[at].to_owned();
            changed = true;
        }
        let mut k = HAZARD_KINDS.iter().position(|p| *p == h.kind).unwrap_or(0);
        ui.label("Kind");
        if novo_theme::kit::dropdown_sized(ui, ("risk_kind", 0), &mut k, &HAZARD_KINDS, 260.0).1 {
            h.kind = HAZARD_KINDS[k].to_owned();
            changed = true;
        }
    });
    for (label, text, hint) in [
        ("Task", &mut h.task, "who does what when exposed"),
        ("Source", &mut h.source, "what makes the hazard"),
        ("Harm", &mut h.harm, "what can happen to a person"),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label(label);
            changed |= ui
                .add(
                    egui::TextEdit::singleline(text)
                        .desired_width(420.0)
                        .hint_text(hint),
                )
                .changed();
        });
    }
    ui.separator();
    widgets::section_label(ui, "Risk before the measures");
    changed |= estimate_editor(ui, "before", &mut h.before);
    result_line(ui, &h.before);
    ui.separator();
    widgets::section_label(ui, "Measures");
    let mut drop = None;
    for (i, m) in h.measures.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            let mut at = MeasureKind::ALL
                .iter()
                .position(|k| *k == m.kind)
                .unwrap_or(0);
            let labels: Vec<&str> = MeasureKind::ALL.iter().map(|k| k.label()).collect();
            if novo_theme::kit::dropdown_sized(ui, ("risk_measure", i), &mut at, &labels, 120.0).1 {
                m.kind = MeasureKind::ALL[at];
                changed = true;
            }
            changed |= ui
                .add(egui::TextEdit::singleline(&mut m.text).desired_width(360.0))
                .changed();
            if ui.button("Remove").clicked() {
                drop = Some(i);
            }
        });
    }
    if let Some(i) = drop {
        h.measures.remove(i);
        changed = true;
    }
    if ui.button("Add measure").clicked() {
        // Preferred order: start with a design measure until one is listed.
        let kind = if h.has(MeasureKind::Design) {
            MeasureKind::Safeguard
        } else {
            MeasureKind::Design
        };
        h.measures.push(Measure {
            kind,
            text: String::new(),
        });
        changed = true;
    }
    ui.separator();
    widgets::section_label(ui, "Risk with the measures in place");
    changed |= estimate_editor(ui, "after", &mut h.after);
    result_line(ui, &h.after);
    ui.separator();
    widgets::section_label(ui, "Safety function");
    ui.horizontal_wrapped(|ui| {
        let mut names: Vec<&str> = vec!["None"];
        names.extend(funcs.iter().map(|f| f.name.as_str()));
        let mut at = h
            .function
            .as_ref()
            .and_then(|n| funcs.iter().position(|f| &f.name == n))
            .map_or(0, |i| i + 1);
        if novo_theme::kit::dropdown_sized(ui, ("risk_function", 0), &mut at, &names, 220.0).1 {
            h.function = at.checked_sub(1).map(|i| funcs[i].name.clone());
            changed = true;
        }
        let linked = h.function.is_some();
        if ui
            .add_enabled(linked, egui::Button::new("Set required level from risk"))
            .clicked()
        {
            act.apply = true;
        }
        if ui.button("New function from this hazard").clicked() {
            act.create = true;
        }
    });
    for f in h.status(funcs) {
        let c = if f.blocks() {
            crate::theme::ui_palette().warning
        } else {
            crate::theme::ui_palette().text_secondary
        };
        ui.colored_label(c, f.text());
    }
    if remove {
        win.a.hazards.remove(selected);
        changed = true;
    }
    win.dirty |= changed;
}

fn body(ui: &mut egui::Ui, win: &mut RiskWindow, funcs: &[SafetyFunction], act: &mut Actions) {
    crate::app::window_help::add(
        ui.ctx(),
        "Describe the limits of the machine, then list the hazards by life phase and task. \
         For each hazard answer the four scales before the measures, list the measures \
         (safe design first, then safeguards, then information for use) and answer the \
         scales again with the measures in place. A hazard that needs a safety function \
         is linked to one in Check > Safety functions; Set required level from risk writes \
         severity, exposure and avoidance (and the SIL on the IEC 62061 route) into it. \
         The estimate follows the common method of IEC 62061 Annex A in own words; confirm \
         it in a licensed edition.",
    );
    ui.horizontal_wrapped(|ui| {
        let (before, after) = win.a.worst();
        let n = win.a.hazards.len();
        ui.label(format!("{n} {}", if n == 1 { "hazard" } else { "hazards" }));
        // With no hazard yet there is no worst one to colour (PC2-160).
        if n == 0 {
            ui.label("(estimate)");
            return;
        }
        ui.label("worst before");
        ui.colored_label(level_color(before), before.label());
        ui.label("after");
        ui.colored_label(level_color(after), after.label());
        let open = win.a.open(funcs);
        ui.colored_label(
            if open == 0 {
                crate::theme::ui_palette().success
            } else {
                crate::theme::ui_palette().warning
            },
            format!("{open} open"),
        );
        ui.label("(estimate)");
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Copy as text").clicked() {
            act.copy = true;
        }
        if ui.button("Export PDF").clicked() {
            act.export = true;
        }
    });
    egui::CollapsingHeader::new("Machine limits")
        .default_open(win.a.hazards.is_empty())
        .show(ui, |ui| {
            let mut changed = false;
            for (label, text, hint) in [
                (
                    "Use",
                    &mut win.a.use_limits,
                    "intended use and foreseeable misuse",
                ),
                (
                    "Space",
                    &mut win.a.space_limits,
                    "operator positions, access, footprint",
                ),
                (
                    "Time",
                    &mut win.a.time_limits,
                    "service life, maintenance intervals",
                ),
            ] {
                ui.horizontal_wrapped(|ui| {
                    ui.label(label);
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(text)
                                .desired_rows(2)
                                .desired_width(520.0)
                                .hint_text(hint),
                        )
                        .changed();
                });
            }
            win.dirty |= changed;
        });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for (i, h) in win.a.hazards.iter().enumerate() {
            let title = if h.title.is_empty() {
                "(no title)"
            } else {
                &h.title
            };
            let text = egui::RichText::new(format!("{} {title}", h.id))
                .color(level_color(h.after_level()));
            if ui.selectable_label(win.selected == i, text).clicked() {
                win.selected = i;
            }
        }
        if ui.button("Add hazard").clicked() {
            let id = win.a.next_id();
            win.a.hazards.push(Hazard::new(id, ""));
            win.selected = win.a.hazards.len() - 1;
            win.dirty = true;
        }
    });
    let missing = win.a.phases_without_hazard();
    if !win.a.hazards.is_empty() && !missing.is_empty() {
        crate::app::dialog_ui::hint(ui, &format!("No hazard yet for: {}", missing.join(", ")));
    }
    ui.separator();
    egui::ScrollArea::vertical().show(ui, |ui| editor(ui, win, funcs, act));
}

impl NovoApp {
    pub(in crate::app) fn toggle_risk(&mut self) {
        match self.wb.engineering.risk.take() {
            Some(win) => {
                if win.dirty {
                    self.store_risk(&win.a);
                }
            }
            None if self.is_open() => {
                let mut win = RiskWindow::default();
                if let Some(d) = self.backend.document() {
                    win.a = assessment(d.project());
                }
                self.wb.engineering.risk = Some(win);
            }
            None => {}
        }
    }

    /// Writes the assessment into the project as one undo step.
    pub(in crate::app) fn store_risk(&mut self, a: &RiskAssessment) -> bool {
        let value = encode(a);
        self.edit_project("Risk assessment", |tx| {
            novo_checks::standards::set_info_property(tx, novo_checks::risk::RISK_KEY, value)
        })
    }

    pub(in crate::app) fn risk_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.risk.take() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project().clone()) else {
            return;
        };
        win.sync(&project);
        let funcs = functions(&project);
        let mut open = true;
        let mut act = Actions::default();
        super::super::panel::dialog(ctx, "Risk assessment", [760.0, 700.0])
            .open(super::super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| body(ui, &mut win, &funcs, &mut act));
        if act.copy {
            ctx.copy_text(text(&win.a, &funcs));
            self.message(Level::Info, "Risk assessment copied as text");
        }
        if act.apply || act.create {
            self.risk_to_function(&mut win, &funcs, act.create);
        }
        if act.export {
            if win.dirty && self.store_risk(&win.a) {
                win.dirty = false;
            }
            self.export_risk_report();
        }
        // Write once nothing is being typed or dragged, and always on close.
        let idle = !ctx.input(|i| i.pointer.any_down()) && ctx.memory(|m| m.focused()).is_none();
        if win.dirty && (idle || !open) && self.store_risk(&win.a) {
            win.dirty = false;
        }
        if open {
            self.wb.engineering.risk = Some(win);
        }
    }

    /// Writes the selected hazard's required level into its function, or into
    /// a new one.
    fn risk_to_function(&mut self, win: &mut RiskWindow, funcs: &[SafetyFunction], create: bool) {
        let Some(h) = win.a.hazards.get_mut(win.selected) else {
            return;
        };
        let mut list = funcs.to_vec();
        let idx = if create {
            let name = if h.title.trim().is_empty() {
                format!("Safety function for {}", h.id)
            } else {
                h.title.clone()
            };
            let name = unique_name(&name, &list);
            list.push(SafetyFunction::new(name.clone()));
            h.function = Some(name);
            win.dirty = true;
            list.len() - 1
        } else {
            match h
                .function
                .as_ref()
                .and_then(|n| list.iter().position(|f| &f.name == n))
            {
                Some(i) => i,
                None => return,
            }
        };
        let level = apply_to_function(h, &mut list[idx]);
        let name = list[idx].name.clone();
        if self.store_safety_functions(&list) {
            if let Some(w) = self.wb.engineering.safety.as_mut() {
                w.bound.dirty = false;
            }
            self.message(
                Level::Info,
                format!("Safety function \"{name}\" now requires {level} (estimate)"),
            );
        }
    }

    pub(in crate::app) fn export_risk_report(&mut self) -> Option<std::path::PathBuf> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        let Some(path) = report_path_for(
            "risk assessment",
            file.as_deref(),
            projects_dir().as_deref(),
            &name,
            "pdf",
        ) else {
            self.message(Level::Error, "Could not find the Documents folder");
            return None;
        };
        let project = self.backend.document()?.project();
        let report = risk_report(&report_input(project, &name));
        let options = ReportPdfOptions {
            title: format!("{name}, risk assessment"),
            language: self.report_translator(),
            ..ReportPdfOptions::default()
        };
        let result = novo_pdf::report_bytes(&report, ReportFileFormat::Pdf, &options)
            .map_err(|e| e.to_string())
            .and_then(|bytes| write_replacing(&path, &bytes).map_err(|e| e.to_string()));
        match result {
            Ok(()) => {
                self.message_file(format!("Exported {}", path.display()), &path);
                self.wb.exports.last = Some(path.clone());
                Some(path)
            }
            Err(e) => {
                self.message(Level::Error, format!("Could not export the report: {e}"));
                None
            }
        }
    }
}

/// `name`, or `name 2`, `name 3` while a function already has it.
fn unique_name(name: &str, list: &[SafetyFunction]) -> String {
    if !list.iter().any(|f| f.name == name) {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|c| !list.iter().any(|f| &f.name == c))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names_count_up() {
        let list = vec![SafetyFunction::new("A"), SafetyFunction::new("A 2")];
        assert_eq!(unique_name("B", &list), "B");
        assert_eq!(unique_name("A", &list), "A 3");
    }

    #[test]
    fn text_lists_hazards_findings_and_the_disclaimer() {
        let mut a = RiskAssessment::default();
        let mut h = Hazard::new("H1", "Pinch");
        h.before = Rating4 {
            severity: 4,
            exposure: 4,
            occurrence: 4,
            avoidance: 5,
        };
        h.after = h.before;
        a.hazards.push(h);
        let t = text(&a, &[]);
        assert!(t.contains("H1 Pinch"));
        assert!(t.contains("Open: No measure listed"));
        assert!(t.contains("Estimate only"));
    }
}
