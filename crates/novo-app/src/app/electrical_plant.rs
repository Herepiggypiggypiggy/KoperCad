//! The plant section of "Electrical inputs" (Check > Electrical inputs):
//! the voltage networks of the project, earthing system, hazardous-area
//! zone, the protection class field devices need, and the table of remote
//! runs with their voltage drop. Everything is written as a project property
//! under the keys of [`novo_checks::plant`]; a device names its network and
//! distance in the Inspector (Calculation inputs).

use std::collections::HashMap;

use eframe::egui;
use novo_checks::plant;
use novo_checks::protection::earth_fault;
use novo_core::{Project, Value};
use novo_theme::widgets;

/// A control the lessons point at: anchor id, where it is, its name.
pub(super) type Anchored = (&'static str, egui::Rect, &'static str);

/// One edit of a text property: key, label for the undo step, new value.
pub(super) type TextCommit = (&'static str, &'static str, Option<Value>);

fn current(project: &Project, key: &str) -> String {
    match project.info().properties.get(key) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// Where the section hands back what happened in it.
pub(super) struct Out<'a> {
    pub commits: &'a mut Vec<TextCommit>,
    pub anchors: &'a mut Vec<Anchored>,
    pub reveal: &'a mut Option<&'static str>,
}

/// A choice from a fixed list, with "not stated" first; `anchor` is also its widget id.
fn choice(
    ui: &mut egui::Ui,
    label: &'static str,
    key: &'static str,
    anchor: &'static str,
    options: &[&'static str],
    project: &Project,
    out: &mut Out<'_>,
) {
    let now = current(project, key);
    ui.horizontal(|ui| {
        ui.label(label);
        let mut names: Vec<&str> = vec!["not stated"];
        names.extend(options.iter().copied());
        let mut at = if now.is_empty() {
            0
        } else {
            options.iter().position(|o| now == *o).map_or(0, |i| i + 1)
        };
        let (response, changed) =
            novo_theme::kit::dropdown_sized(ui, anchor, &mut at, &names, 160.0);
        if *out.reveal == Some(anchor) {
            scroll_to_row(ui, &response);
            *out.reveal = None;
        }
        out.anchors.push((anchor, response.rect, label));
        if changed {
            match at.checked_sub(1).and_then(|i| options.get(i)) {
                None => out.commits.push((key, label, None)),
                Some(option) => {
                    out.commits
                        .push((key, label, Some(Value::Text((*option).to_owned()))))
                }
            }
        }
    });
}

/// A number typed as text; a decimal comma is read as a point.
#[allow(clippy::too_many_arguments)]
fn number_field(
    ui: &mut egui::Ui,
    anchor: Option<&'static str>,
    label: &'static str,
    undo: &'static str,
    key: &'static str,
    hint: &str,
    project: &Project,
    buffers: &mut HashMap<&'static str, String>,
    out: &mut Out<'_>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let shown = match project.info().properties.get(key) {
            Some(Value::Text(t)) => t.clone(),
            Some(Value::Float(f)) => f.to_string(),
            Some(Value::Int(i)) => i.to_string(),
            _ => String::new(),
        };
        let id = egui::Id::new(key);
        let typing = super::inspector::still_typing(ui.ctx(), id);
        let buffer = buffers.entry(key).or_default();
        if !typing {
            buffer.clone_from(&shown);
        }
        let r = ui.add(
            egui::TextEdit::singleline(buffer)
                .id(id)
                .hint_text(hint)
                .desired_width(70.0),
        );
        if let Some(anchor) = anchor {
            if *out.reveal == Some(anchor) {
                r.scroll_to_me(Some(egui::Align::Center));
                *out.reveal = None;
            }
            out.anchors.push((anchor, r.rect, label));
        }
        if r.lost_focus() && buffer.trim() != shown.trim() {
            let t = buffer.trim().replace(',', ".");
            let value = (!t.is_empty()).then_some(Value::Text(t));
            out.commits.push((key, undo, value));
        }
    });
}

/// The plant section. Edits come back as `commits`.
pub(super) fn plant_section(
    ui: &mut egui::Ui,
    project: &Project,
    buffers: &mut HashMap<&'static str, String>,
    out: &mut Out<'_>,
) {
    widgets::section_label(ui, "Plant");
    choice(
        ui,
        "Earthing system",
        plant::EARTHING,
        "electrical.earthing",
        &plant::EARTHING_SYSTEMS,
        project,
        out,
    );
    choice(
        ui,
        "Hazardous zone on site",
        plant::ZONE,
        "electrical.zone",
        &plant::ZONES,
        project,
        out,
    );
    number_field(
        ui,
        None,
        "Supply loop impedance Ze (\u{3a9})",
        "Supply loop impedance",
        earth_fault::SUPPLY_ZE_OHM,
        "0.35",
        project,
        buffers,
        out,
    );
    number_field(
        ui,
        Some("electrical.earth_electrode_ohm"),
        "Earth electrode RA, TT (\u{3a9})",
        "Earth electrode resistance",
        earth_fault::EARTH_ELECTRODE_OHM,
        "100",
        project,
        buffers,
        out,
    );
    number_field(
        ui,
        Some("electrical.it_first_fault_ma"),
        "First-fault current, IT (mA)",
        "First-fault current",
        earth_fault::IT_FIRST_FAULT_MA,
        "20",
        project,
        buffers,
        out,
    );
    choice(
        ui,
        "Building use (turns on RCD rules)",
        earth_fault::BUILDING_FUNCTION,
        "electrical.building_function",
        &earth_fault::BUILDING_FUNCTIONS,
        project,
        out,
    );
    ui.horizontal(|ui| {
        ui.label("Protection class of field devices");
        let shown = current(project, plant::IP_MIN);
        let id = egui::Id::new("plant_ip_min");
        let typing = super::inspector::still_typing(ui.ctx(), id);
        let buffer = buffers.entry(plant::IP_MIN).or_default();
        if !typing {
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
            out.commits.push((plant::IP_MIN, "Protection class", value));
        }
    });

    ui.label("Voltage networks");
    let shown = current(project, plant::NETWORKS);
    let id = egui::Id::new("plant_networks");
    let typing = super::inspector::still_typing(ui.ctx(), id);
    let buffer = buffers.entry(plant::NETWORKS).or_default();
    if !typing {
        buffer.clone_from(&shown);
    }
    let r = ui.add(
        egui::TextEdit::multiline(buffer)
            .id(id)
            .hint_text("Drive; 1000; 50; 3")
            .desired_rows(3)
            .desired_width(f32::INFINITY),
    );
    if r.lost_focus() && buffer.trim() != shown.trim() {
        let t = buffer.trim();
        let value = (!t.is_empty()).then(|| Value::Text(t.to_owned()));
        out.commits
            .push((plant::NETWORKS, "Voltage networks", value));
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
            .spacing([6.0, 4.0])
            .striped(true)
            .show(ui, |ui| {
                for head in ["Device", "m", "mm\u{b2}", "A", "Drop (estimate)"] {
                    ui.strong(head);
                }
                ui.end_row();
                for r in &runs {
                    ui.label(&r.tag);
                    ui.label(format!("{}", r.distance_m));
                    ui.label(r.section_mm2.map_or("?".to_owned(), |s| format!("{s}")));
                    match r.current_a {
                        Some((a, from)) => ui.label(format!("{a:.1}")).on_hover_text(from),
                        None => ui.label("?"),
                    };
                    match r.drop_percent {
                        Some(d) => {
                            let text = format!("{d:.1} %");
                            let colour = if d > r.limit_percent {
                                crate::theme::ui_palette().warning
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.colored_label(colour, text).on_hover_text(format!(
                                "limit {} %, {}",
                                r.limit_percent, r.network
                            ));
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

/// Rewrites the fixture: `cargo test -p novo-app write_plant_fixture -- --ignored`.
/// The Gate 1 motor starter with a motor 400 m away on a 1 kV drive network.
/// Brings a row a lesson step reads into view, up or down only: scrolling sideways as well cut
/// off the start of every label in the docked form (walk PC2-240).
pub(super) fn scroll_to_row(ui: &egui::Ui, row: &egui::Response) {
    let across = ui.clip_rect().x_range();
    let target = egui::Rect::from_x_y_ranges(across, row.rect.y_range());
    ui.scroll_to_rect(target, Some(egui::Align::Center));
}

#[cfg(test)]
#[test]
#[ignore = "writes qa/fixtures/plant-remote-motor.novo"]
fn write_plant_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Remote motor (example)").unwrap();
    let doc = backend.document_mut().unwrap();
    let ms = novo_examples::motor_starter(doc).unwrap();
    doc.transact("Plant", |tx| {
        novo_checks::standards::set_info_property(
            tx,
            plant::NETWORKS,
            Some(Value::Text("Drive; 1000; 50; 3\nBattery; 12; DC".into())),
        )?;
        novo_checks::standards::set_info_property(
            tx,
            plant::EARTHING,
            Some(Value::Text("TN-S".into())),
        )?;
        tx.set_property(ms.m1, "network", Some(Value::Text("Drive".into())))?;
        tx.set_property(ms.m1, "distance_m", Some(400.0.into()))?;
        tx.set_property(ms.m1, "flc_a", Some(40.0.into()))?;
        tx.update::<novo_core::Cable>(ms.w1, |c| c.length_m = None)?;
        tx.update::<novo_core::Wire>(ms.motor_wires[0], |w| w.cross_section_mm2 = Some(6.0))
    })
    .unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/plant-remote-motor.novo");
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}
