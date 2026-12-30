//! "Standards check…" (Ctrl+K): choose the standards the project is built to
//! and read the compliance report from novo-checks. The report can be saved
//! as a PDF or an HTML page to hand to a customer. The rules are in our own
//! words with clause pointers; the engineer reads the clauses in their own
//! licensed copy.

use eframe::egui;
use novo_checks::standards::{self, ComplianceReport, StandardSet, keys};
use novo_core::Value;

use super::NovoApp;
use report::StandardsFormat;

mod limits;
pub(in crate::app) mod report;

impl NovoApp {
    pub(super) fn standards_window(&mut self, ctx: &egui::Context) {
        if !self.standards_open {
            return;
        }
        let Some(doc) = self.backend.document() else {
            self.standards_open = false;
            return;
        };
        let project = doc.project();
        let selected = standards::selected(project);
        let report: ComplianceReport = standards::compliance(project);
        let markdown = standards::to_markdown(project, &report);
        let lines = standards::lines(project, &report);
        let mut chosen = selected.clone();
        let text_of = |key: &str| match project.info().properties.get(key) {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let method = text_of(keys::DEFAULT_INSTALLATION_METHOD);
        let mut new_method = method.clone();
        let ambient = match project.info().properties.get(keys::AMBIENT_C) {
            Some(Value::Float(f)) => *f,
            Some(Value::Int(i)) => *i as f64,
            _ => 40.0,
        };
        // A drag is kept here until it ends: one drag, one undo step.
        let ambient_id = egui::Id::new("standards_ambient_pending");
        let mut new_ambient = ctx
            .data(|d| d.get_temp::<f64>(ambient_id))
            .unwrap_or(ambient);
        let mut ambient_done = false;
        let mut save: Option<StandardsFormat> = None;
        let (mut to_inputs, mut to_calc) = (false, false);
        // Controls a lesson points at: registered after the window, when the
        // project is no longer borrowed.
        let mut marks: Vec<(&'static str, egui::Rect, &'static str, bool)> = Vec::new();
        let mut limit_edits = Vec::new();
        let mut open = true;
        super::panel::dialog(ctx, "Standards check", [640.0, 1000.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                // The pane's body can be wider than what shows (the scroll area gives
                // its content unlimited width), so lines never wrapped and ran off
                // the edge: everything wraps at the visible width.
                let wrap_at = (ui.clip_rect().right() - ui.min_rect().left() - 20.0)
                    .min(ui.available_width())
                    .max(120.0);
                ui.set_max_width(wrap_at);
                crate::app::window_help::add(ui.ctx(),
                    "Choose the standards the project is built to and read the compliance \
report. Save it as PDF or HTML for a customer. The rules are in our own words with clause pointers: \
read the clauses in your own licensed copy.",
                );
                novo_theme::widgets::section_label(ui, "Check against");
                ui.horizontal(|ui| {
                    for set in StandardSet::ALL {
                        let mut on = chosen.contains(&set);
                        let check = ui.checkbox(&mut on, set.short());
                        marks.push((
                            match set {
                                StandardSet::Iec60204 => "standards.iec60204",
                                StandardSet::Nfpa79 => "standards.nfpa79",
                                StandardSet::Ul508a => "standards.ul508a",
                            },
                            check.rect,
                            set.short(),
                            check.changed() && on,
                        ));
                        if check.changed() {
                            if on {
                                chosen.push(set);
                            } else {
                                chosen.retain(|s| *s != set);
                            }
                        }
                    }
                });
                super::dialog_ui::explained(ui, "Ticked standards", "Each standard you tick adds its findings to the Issues list and to the count in the top bar.");
                ui.add_space(6.0);
                novo_theme::widgets::section_label(ui, "Assumptions");
                // Wrapped: a row of fixed-width widgets wider than the pane would
                // stretch the pane's body and every line below it with it.
                let assumptions = ui.horizontal_wrapped(|ui| {
                    ui.label("Wires with no installation method:");
                    let choices = [
                        (String::new(), "not stated"),
                        ("B1".to_owned(), "B1: single cores in conduit"),
                        ("B2".to_owned(), "B2: multicore in conduit"),
                        ("C".to_owned(), "C: clipped or on a tray"),
                    ];
                    let mut picked = method.clone();
                    if novo_theme::kit::dropdown_of_sized(ui, "standards_default_method", &mut picked, &choices, 220.0) {
                        new_method = picked;
                    }
                    ui.label("Ambient °C:");
                    let r = ui.add(
                        novo_theme::kit::NumberField::new(&mut new_ambient)
                            .range(10.0..=60.0)
                            .step(0.5)
                            .width(72.0),
                    );
                    ambient_done = novo_theme::kit::number_committed(ui, &r);
                });
                marks.push((
                    "standards.assumptions",
                    assumptions.response.rect,
                    "Assumptions",
                    false,
                ));
                ui.horizontal_wrapped(|ui| {
                    let inputs = ui
                        .button("Electrical inputs...")
                        .on_hover_text("Supply short-circuit current, panel SCCR, machine data and e-stop: the numbers the rules below are unknown without");
                    marks.push(("standards.inputs", inputs.rect, "Electrical inputs", inputs.clicked()));
                    if inputs.clicked() {
                        to_inputs = true;
                    }
                    let calc = ui
                        .button("Calculations...")
                        .on_hover_text("Cable rating, voltage drop, short circuit and starter sizing with the numbers");
                    marks.push(("standards.calculations", calc.rect, "Calculations", calc.clicked()));
                    if calc.clicked() {
                        to_calc = true;
                    }
                });
                if report.sets.is_empty() {
                    super::dialog_ui::explained(ui, "Choose a standard", "Choose a standard to add its clause rules. The saved report lists the design checks (wire sizing, protection, colours, safety functions, heat) either way.");
                }
                ui.horizontal_wrapped(|ui| {
                    let pdf = novo_theme::widgets::primary_button(ui, "Save report as PDF");
                    marks.push(("standards.save_pdf", pdf.rect, "Save report as PDF", pdf.clicked()));
                    if pdf.clicked() {
                        save = Some(StandardsFormat::Pdf);
                    }
                    if ui.button("Save as web page").clicked() {
                        save = Some(StandardsFormat::Html);
                    }
                    if ui.button("Copy as Markdown").clicked() {
                        ctx.copy_text(markdown.clone());
                    }
                });
                ui.add(
                    egui::Label::new(egui::RichText::new(
                        "The report assists the engineer: the rules are a subset of the standard, not a certification. IEC 60204-1 clause numbers were read in the 2018 edition; NFPA 79 and UL 508A clause numbers are unverified, and verdicts marked planning value rest on numbers not yet checked against your licensed standard.",
                    ).weak())
                    .wrap(),
                );
                ui.add_space(6.0);
                // A scroll area hands its content unlimited width, so the lines
                // never wrapped and ran off the pane's edge: they get the width
                // the pane has (less the scroll bar).
                let wrap_at = (ui.available_width() - 14.0).max(120.0);
                let mut report_body = |ui: &mut egui::Ui| {
                    ui.set_max_width(wrap_at);
                    let (edits, limit_marks) = limits::section(ui, project, &selected);
                    limit_edits = edits;
                    for (id, rect) in limit_marks {
                        let label = match id {
                            "standards.limit_value" => "New value",
                            "standards.limit_reason" => "Reason",
                            _ => "Limits of the standard",
                        };
                        marks.push((id, rect, label, false));
                    }
                    for (bold, text) in &lines {
                        if *bold {
                            ui.add_space(4.0);
                            novo_theme::widgets::section_label(ui, text);
                        } else {
                            ui.add(egui::Label::new(text.as_str()).wrap());
                        }
                    }
                };
                // Docked, the pane already scrolls as a whole: a scroll area of its own
                // here was a strip of two or three lines under the settings above.
                if super::panel::is_docked(ctx, "Standards check") {
                    report_body(ui);
                } else {
                    egui::ScrollArea::vertical().show(ui, report_body);
                }
            });
        for (id, rect, label, clicked) in marks {
            self.anchor_clicked(id, rect, label, clicked);
        }
        if chosen != selected {
            let added = chosen.iter().any(|s| !selected.contains(s));
            self.edit_project("Select standards", |tx| standards::select(tx, &chosen));
            if added {
                self.learn_signal("standards_chosen");
            }
        }
        if new_method != method {
            self.edit_project("Default installation method", |tx| {
                standards::set_info_property(
                    tx,
                    keys::DEFAULT_INSTALLATION_METHOD,
                    (!new_method.is_empty()).then(|| Value::Text(new_method.clone())),
                )
            });
        }
        for edit in &limit_edits {
            self.apply_limit_edit(edit);
        }
        if ambient_done {
            ctx.data_mut(|d| d.remove::<f64>(ambient_id));
        } else if (new_ambient - ambient).abs() > 1e-9 {
            ctx.data_mut(|d| d.insert_temp(ambient_id, new_ambient));
        }
        if ambient_done && (new_ambient - ambient).abs() > 1e-9 {
            self.edit_project("Ambient temperature", |tx| {
                standards::set_info_property(tx, keys::AMBIENT_C, Some(Value::Float(new_ambient)))
            });
        }
        if to_inputs {
            self.toggle_electrical_open();
        }
        if to_calc && self.wb.engineering.calculations.is_none() {
            self.learn_command("check.calculations");
            self.toggle_calculations();
        }
        if let Some(format) = save {
            self.export_standards_report(format);
        }
        self.standards_open = open;
    }
}

#[cfg(test)]
mod tests {
    mod report;
    mod wrap;
}
