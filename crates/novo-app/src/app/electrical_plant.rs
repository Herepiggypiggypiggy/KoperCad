//! The plant section of "Electrical inputs" (Check > Electrical inputs):
//! the voltage networks of the project, earthing system, hazardous-area
//! zone, the protection class field devices need, and the table of remote
//! runs with their voltage drop. Everything is written as a project property
//! under the keys of [`novo_checks::plant`]; a device names its network and
//! distance in the Inspector (Calculation inputs).

use std::collections::HashMap;

use eframe::egui;
use novo_checks::plant;
use novo_core::{Project, Value};
use novo_theme::widgets;

/// One edit of a text property: key, label for the undo step, new value.
pub(super) type TextCommit = (&'static str, &'static str, Option<Value>);

fn current(project: &Project, key: &str) -> String {
    match project.info().properties.get(key) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// A choice from a fixed list, with "not stated" first.
fn choice(
    ui: &mut egui::Ui,
    id: &'static str,
    label: &'static str,
    key: &'static str,
    options: &[&'static str],
    project: &Project,
    commits: &mut Vec<TextCommit>,
) {
    let now = current(project, key);
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id)
            .selected_text(if now.is_empty() {
                "not stated"
            } else {
                now.as_str()
            })
            .show_ui(ui, |ui| {
                if ui.selectable_label(now.is_empty(), "not stated").clicked() {
                    commits.push((key, label, None));
                }
                for option in options {
                    if ui.selectable_label(now == *option, *option).clicked() {
                        commits.push((key, label, Some(Value::Text((*option).to_owned()))));
                    }
                }
            });
    });
}

/// The plant section. Edits come back as `commits`.
pub(super) fn plant_section(
    ui: &mut egui::Ui,
    project: &Project,
    buffers: &mut HashMap<&'static str, String>,
    commits: &mut Vec<TextCommit>,
) {
    widgets::section_label(ui, "Plant");
    choice(
        ui,
        "plant_earthing",
        "Earthing system",
        plant::EARTHING,
        &plant::EARTHING_SYSTEMS,
        project,
        commits,
    );
    choice(
        ui,
        "plant_zone",
        "Hazardous zone on site",
        plant::ZONE,
        &plant::ZONES,
        project,
        commits,
    );
    ui.horizontal(|ui| {
        ui.label("Protection class of field devices");
        let shown = current(project, plant::IP_MIN);
        let id = egui::Id::new("plant_ip_min");
        let focused = ui.memory(|m| m.has_focus(id));
        let buffer = buffers.entry(plant::IP_MIN).or_default();
        if !focused {
            buffer.clone_from(&shown);
        }
        let r = ui.add(
            egui::TextEdit::singleline(buffer)
                .id(id)
                .hint_text("IP54")
                .desired_width(70.0),
        );
        if r.lost_focus() && buffer.trim() != shown.trim() {
            let t = buffer.trim();
            let value = (!t.is_empty()).then(|| Value::Text(t.to_owned()));
            commits.push((plant::IP_MIN, "Protection class", value));
        }
    });

    ui.label("Voltage networks (name; volts; hertz or DC; phases)");
    let shown = current(project, plant::NETWORKS);
    let id = egui::Id::new("plant_networks");
    let focused = ui.memory(|m| m.has_focus(id));
    let buffer = buffers.entry(plant::NETWORKS).or_default();
    if !focused {
        buffer.clone_from(&shown);
    }
    let r = ui.add(
        egui::TextEdit::multiline(buffer)
            .id(id)
            .hint_text("Drive; 1000; 50; 3\nBattery; 12; DC")
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    if r.lost_focus() && buffer.trim() != shown.trim() {
        let t = buffer.trim();
        let value = (!t.is_empty()).then(|| Value::Text(t.to_owned()));
        commits.push((plant::NETWORKS, "Voltage networks", value));
    }
    let all = plant::networks(project);
    let main = &all[0];
    let mut line = format!(
        "Main: {}{}",
        main.describe(),
        if main.stated { "" } else { " (default)" }
    );
    for n in all.iter().skip(1) {
        line.push_str(&format!("   {}: {}", n.name, n.describe()));
    }
    ui.weak(line);

    let runs = plant::remote_runs(project);
    if !runs.is_empty() {
        widgets::section_label(ui, "Remote runs (model)");
        egui::Grid::new("plant_remote_runs")
            .num_columns(5)
            .striped(true)
            .show(ui, |ui| {
                for head in ["Device", "Distance", "Section", "Current", "Drop"] {
                    ui.strong(head);
                }
                ui.end_row();
                for r in &runs {
                    ui.label(&r.tag);
                    ui.label(format!("{} m", r.distance_m));
                    ui.label(
                        r.section_mm2
                            .map_or("?".to_owned(), |s| format!("{s} mm\u{b2}")),
                    );
                    match r.current_a {
                        Some((a, from)) => ui.label(format!("{a:.1} A")).on_hover_text(from),
                        None => ui.label("?"),
                    };
                    match r.drop_percent {
                        Some(d) => {
                            let text = format!("{d:.1} % of {}", r.limit_percent);
                            let colour = if d > r.limit_percent {
                                crate::theme::ui_palette().warning
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.colored_label(colour, text)
                                .on_hover_text(format!("{} (estimate)", r.network));
                        }
                        None => {
                            ui.weak(format!("needs {}", r.missing.join(" and ")));
                        }
                    }
                    ui.end_row();
                }
            });
    }
}
