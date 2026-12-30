//! The "Specification" part of a safety function in the Safety window: the
//! written requirements of the function and what differs from its design
//! (`novo_checks::safety_spec`). Written by the user, compared for agreement.

use eframe::egui;
use novo_checks::safety::{Rating, SafetyFunction};
use novo_checks::safety_spec::{self, MODES, Spec, Weight};
use novo_core::Project;

use super::functions::choice;

/// The specification of a function as text, with what disagrees with the design.
pub(super) fn spec_text(project: &Project, f: &SafetyFunction, rating: &Rating) -> String {
    use std::fmt::Write as _;
    let Some(spec) = f.spec.as_ref() else {
        return String::new();
    };
    let mut out = String::from("  Specification:\n");
    for (k, v) in safety_spec::lines(spec) {
        let _ = writeln!(out, "    {k}: {v}");
    }
    for item in safety_spec::findings(project, f, rating).unwrap_or_default() {
        let _ = writeln!(out, "    Differs: {}", item.text);
    }
    out
}

/// A list of short texts (tags or names), one row each, with Add.
fn text_list(ui: &mut egui::Ui, label: &str, list: &mut Vec<String>) -> bool {
    let mut changed = false;
    let mut remove = None;
    ui.label(label);
    for (i, e) in list.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .add(egui::TextEdit::singleline(e).desired_width(160.0))
                .changed();
            if ui.button("Remove").clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        list.remove(i);
        changed = true;
    }
    if ui.button(format!("Add {}", label.to_lowercase())).clicked() {
        list.push(String::new());
        changed = true;
    }
    changed
}

fn text_row(ui: &mut egui::Ui, label: &str, value: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        changed = ui
            .add(egui::TextEdit::singleline(value).desired_width(360.0))
            .changed();
    });
    changed
}

/// A number that may be absent; zero or less clears it.
fn optional_number(ui: &mut egui::Ui, label: &str, value: &mut Option<f64>, max: f64) -> bool {
    ui.label(label);
    let mut v = value.unwrap_or(0.0);
    if ui
        .add(
            novo_theme::kit::NumberField::new(&mut v)
                .range(0.0..=max)
                .decimals(4),
        )
        .changed()
    {
        *value = (v > 0.0).then_some(v);
        return true;
    }
    false
}

/// The written requirements of the function and what differs from the design.
pub(super) fn spec_section(
    ui: &mut egui::Ui,
    f: &mut SafetyFunction,
    rating: &Rating,
    project: &Project,
) -> bool {
    let mut changed = false;
    if f.spec.is_none() {
        if ui.button("Write specification").clicked() {
            f.spec = Some(Spec {
                required_pl: if f.sil_route() {
                    String::new()
                } else {
                    rating.required.label().to_owned()
                },
                required_sil: f
                    .sil_route()
                    .then(|| rating.required_sil.number())
                    .filter(|n| *n > 0),
                stop_category: f.stop_category,
                reset: if f.kind == "other" && f.stop_category.is_none() {
                    String::new()
                } else {
                    f.reset.clone()
                },
                restart_on_reset: f.restart_on_reset,
                modes: vec!["automatic".to_owned()],
                ..Spec::default()
            });
            return true;
        }
        return false;
    }
    let found = safety_spec::findings(project, f, rating).unwrap_or_default();
    let title = if found.is_empty() {
        "Specification · agrees with the design".to_owned()
    } else {
        format!("Specification · {} to look at", found.len())
    };
    let sil = f.sil_route();
    let sum = novo_checks::safety_response::sum(project, f);
    let sum_text = match sum.total_ms {
        Some(t) => format!("Response time from the parts: {t:.0} ms (estimate)"),
        None => format!(
            "Response time from the parts: not complete, {:.0} ms known",
            sum.known_ms
        ),
    };
    let mut remove = false;
    egui::CollapsingHeader::new(title)
        .id_salt("safety_spec")
        .default_open(true)
        .show(ui, |ui| {
            let Some(spec) = f.spec.as_mut() else {
                return;
            };
            changed |= text_row(ui, "Hazard", &mut spec.hazard);
            changed |= text_row(ui, "Trigger", &mut spec.trigger);
            changed |= text_list(ui, "Input", &mut spec.inputs);
            changed |= text_list(ui, "Output", &mut spec.outputs);
            changed |= text_row(ui, "Reaction", &mut spec.reaction);
            changed |= text_row(ui, "Reaction to a fault", &mut spec.fault_reaction);
            ui.horizontal_wrapped(|ui| {
                if sil {
                    let mut at = spec.required_sil.map_or(0, usize::from);
                    if novo_theme::kit::dropdown_sized(
                        ui,
                        ("safety_spec_sil", 0, 0, "sil"),
                        &mut at,
                        &["Required SIL", "SIL 1", "SIL 2", "SIL 3"],
                        120.0,
                    )
                    .1
                    {
                        spec.required_sil = (at > 0).then_some(at as u8);
                        changed = true;
                    }
                } else {
                    ui.label("Required PL");
                    changed |= choice(ui, "", &mut spec.required_pl, &["a", "b", "c", "d", "e"]);
                }
                let mut at = spec.stop_category.map_or(0, |n| usize::from(n) + 1);
                if novo_theme::kit::dropdown_sized(
                    ui,
                    ("safety_spec_stop", 0, 0, "cat"),
                    &mut at,
                    &["Stop category", "Category 0", "Category 1", "Category 2"],
                    120.0,
                )
                .1
                {
                    spec.stop_category = at.checked_sub(1).map(|n| n as u8);
                    changed = true;
                }
                changed |= choice(ui, "Reset", &mut spec.reset, &["manual", "auto"]);
                changed |= ui
                    .checkbox(&mut spec.restart_on_reset, "Restarts on reset")
                    .changed();
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(&sum_text);
            });
            ui.horizontal_wrapped(|ui| {
                changed |= optional_number(ui, "Response ms", &mut spec.response_ms, 1.0e6);
                changed |= optional_number(ui, "To standstill s", &mut spec.stop_time_s, 86_400.0);
                changed |= optional_number(
                    ui,
                    "Proof test months",
                    &mut spec.test_interval_months,
                    1200.0,
                );
                changed |= optional_number(ui, "Mission years", &mut spec.mission_years, 100.0);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Modes");
                for m in MODES {
                    let mut on = spec.has_mode(m);
                    if ui.checkbox(&mut on, m).changed() {
                        spec.modes.retain(|x| x != m);
                        if on {
                            spec.modes.push(m.to_owned());
                        }
                        changed = true;
                    }
                }
            });
            changed |= text_row(ui, "Priority", &mut spec.priority);
            // Differences are flags on the section, not sentences.
            for (weight, title) in [
                (Weight::Conflict, "Differs from the design"),
                (Weight::Missing, "Not written yet"),
            ] {
                let lines: Vec<&str> = found
                    .iter()
                    .filter(|i| i.weight == weight)
                    .map(|i| i.text.as_str())
                    .collect();
                if !lines.is_empty() {
                    let shown = format!("{title}: {}", lines.len());
                    novo_theme::widgets::flag_chip(
                        ui,
                        weight == Weight::Conflict,
                        &shown,
                        &lines.join("\n"),
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Remove specification").clicked() {
                    remove = true;
                }
            });
            crate::app::dialog_ui::explained(
                ui,
                "Written by you, not proven",
                safety_spec::DISCLAIMER,
            );
        });
    if remove {
        f.spec = None;
        changed = true;
    }
    changed
}
