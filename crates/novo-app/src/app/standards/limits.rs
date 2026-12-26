//! "Limits of the standard" in the Standards check: replace a number the rules
//! use with the project's own, with a reason. The report states each change.

use eframe::egui;
use novo_checks::standards::{self, StandardSet, thresholds};
use novo_core::{Project, Value};

/// A limit being edited: what is typed, kept until it is saved or left.
#[derive(Clone)]
struct Draft {
    key: String,
    value: String,
    reason: String,
}

/// What the person asked for.
pub(super) struct Edit {
    set: StandardSet,
    name: &'static str,
    /// The value and reason, or `None` to go back to the built-in value.
    to: Option<(f64, String)>,
}

/// A typed number above zero; a decimal comma is read too.
fn typed(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}

pub(super) fn section(
    ui: &mut egui::Ui,
    project: &Project,
    sets: &[StandardSet],
) -> (Vec<Edit>, Vec<(&'static str, egui::Rect)>) {
    let mut edits = Vec::new();
    let mut marks = Vec::new();
    if sets.is_empty() {
        return (edits, marks);
    }
    let draft_id = egui::Id::new("standards_limit_draft");
    let mut draft: Option<Draft> = ui.data(|d| d.get_temp(draft_id));
    let header = egui::CollapsingHeader::new("Limits of the standard")
        .id_salt("standards_limits")
        .show(ui, |ui| {
            ui.label("Change a limit only when a specification or the risk assessment asks for it. The report states each change and its reason.");
            for set in sets {
                let changes = thresholds::changes(project, *set);
                for limit in thresholds::of(project, *set) {
                    let key = thresholds::value_key(*set, limit.name);
                    let change = changes.iter().find(|c| c.threshold.name == limit.name);
                    let clause = standards::rule(limit.rule_id).map_or("", |r| r.clause);
                    let value = change.map_or(limit.default, |c| c.value);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{} {clause}: {} {value} {}",
                            set.short(),
                            limit.label,
                            limit.unit
                        ));
                        if change.is_some() {
                            ui.strong("(changed)");
                        }
                        if ui.small_button("Change...").clicked() {
                            draft = Some(Draft {
                                key: key.clone(),
                                value: value.to_string(),
                                reason: change.map_or_else(String::new, |c| c.reason.clone()),
                            });
                        }
                        if change.is_some()
                            && ui
                                .small_button(format!("Back to {} {}", limit.default, limit.unit))
                                .clicked()
                        {
                            edits.push(Edit {
                                set: *set,
                                name: limit.name,
                                to: None,
                            });
                        }
                    });
                    let Some(open) = draft.as_mut().filter(|d| d.key == key) else {
                        continue;
                    };
                    let mut close = false;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("New value, {}", limit.unit));
                        let value = ui
                            .add(egui::TextEdit::singleline(&mut open.value).desired_width(60.0));
                        marks.push(("standards.limit_value", value.rect));
                        ui.label("Reason");
                        let reason = ui.add(
                            egui::TextEdit::singleline(&mut open.reason)
                                .hint_text("e.g. customer specification 4.2")
                                .desired_width(200.0),
                        );
                        marks.push(("standards.limit_reason", reason.rect));
                        let number = typed(&open.value);
                        let ready = number.is_some() && !open.reason.trim().is_empty();
                        if ui
                            .add_enabled(ready, egui::Button::new("Save limit"))
                            .on_disabled_hover_text("Give a number above zero and a reason")
                            .clicked()
                            && let Some(v) = number
                        {
                            edits.push(Edit {
                                set: *set,
                                name: limit.name,
                                to: Some((v, open.reason.trim().to_owned())),
                            });
                            close = true;
                        }
                        close |= ui.button("Cancel").clicked();
                    });
                    if close {
                        draft = None;
                    }
                }
            }
        });
    marks.push(("standards.limits", header.header_response.rect));
    ui.data_mut(|d| match draft {
        Some(draft) => {
            d.insert_temp(draft_id, draft);
        }
        None => d.remove::<Draft>(draft_id),
    });
    (edits, marks)
}

impl crate::app::NovoApp {
    pub(super) fn apply_limit_edit(&mut self, edit: &Edit) {
        let (value, reason) = match &edit.to {
            Some((v, r)) => (Some(Value::Float(*v)), Some(Value::Text(r.clone()))),
            None => (None, None),
        };
        let key = thresholds::value_key(edit.set, edit.name);
        let why = thresholds::reason_key(edit.set, edit.name);
        self.edit_project("Limit of a standard", |tx| {
            standards::set_info_property(tx, &key, value)?;
            standards::set_info_property(tx, &why, reason)
        });
    }
}
