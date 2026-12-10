//! The Map tab of the Protection window: every pair of a chain with its
//! selectivity limit against the fault current behind it, and the coordination
//! row of each motor starter (novo-checks `protection::map`).

use eframe::egui::{self, Color32};
use novo_checks::protection::map::{CellClass, StarterVerdict};
use novo_checks::protection::model::Study;
use novo_checks::protection::selectivity::Backup;
use novo_theme::tokens;

use super::{ProtectionState, Tab, fmt_current};

fn class_color(class: CellClass) -> Color32 {
    let p = crate::theme::ui_palette();
    match class {
        CellClass::Selective => p.success,
        CellClass::Cascading => p.info,
        CellClass::Gap => p.warning,
        CellClass::Never => p.error,
    }
}

fn class_word(class: CellClass) -> &'static str {
    match class {
        CellClass::Selective => "Selective",
        CellClass::Cascading => "Cascading",
        CellClass::Gap => "Gap",
        CellClass::Never => "Never",
    }
}

/// The upstream-by-downstream map of the whole project and the starters.
pub(super) fn map_tab(ui: &mut egui::Ui, state: &mut ProtectionState, study: &Study) {
    let Some(results) = &state.results else {
        return;
    };
    let map = &results.map;
    let mut show_pair: Option<(usize, usize)> = None;
    egui::ScrollArea::both()
        .id_salt("protection_map")
        .show(ui, |ui| {
            if map.cells.is_empty() {
                ui.label("No device sits behind another protective device.");
            } else {
                ui.horizontal(|ui| {
                    for class in [
                        CellClass::Selective,
                        CellClass::Cascading,
                        CellClass::Gap,
                        CellClass::Never,
                    ] {
                        let n = map.count(class);
                        ui.colored_label(class_color(class), format!("{} {n}", class_word(class)));
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(4.0);
                let cols = map.columns();
                egui::Grid::new("protection_map_grid")
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("");
                        for &c in &cols {
                            ui.label(
                                egui::RichText::new(&study.devices[c].tag)
                                    .color(crate::theme::ui_palette().text_secondary)
                                    .size(tokens::FONT_SMALL),
                            );
                        }
                        ui.end_row();
                        for r in map.rows() {
                            ui.label(&study.devices[r].tag);
                            for &c in &cols {
                                let Some(cell) = map.get(r, c) else {
                                    ui.label("");
                                    continue;
                                };
                                let color = class_color(cell.class);
                                let head = match cell.class {
                                    CellClass::Selective if cell.is_tight() => {
                                        "Selective, no margin".to_owned()
                                    }
                                    CellClass::Selective => "Selective".to_owned(),
                                    _ => format!(
                                        "{} of {}",
                                        fmt_current(cell.selectivity.limit_a),
                                        cell.ik_ka.map_or("?".into(), |k| fmt_current(k * 1000.0))
                                    ),
                                };
                                let sub = match (cell.is_estimate(), cell.by_delay) {
                                    _ if cell.table_below_v.is_some() => {
                                        "table below this voltage (estimate)"
                                    }
                                    (true, true) => "by time delay (estimate)",
                                    (true, false) => "(estimate)",
                                    (false, _) => "maker table",
                                };
                                let text = egui::RichText::new(format!("{head}\n{sub}"))
                                    .color(color)
                                    .size(tokens::FONT_SMALL);
                                let hover = format!(
                                    "{} behind {}: {}. Fault current {}{}. Back-up: {}.{}{}",
                                    study.devices[c].tag,
                                    study.devices[r].tag,
                                    class_word(cell.class),
                                    cell.ik_ka
                                        .map_or("not known".into(), |k| fmt_current(k * 1000.0)),
                                    if cell.ik_assumed {
                                        " (not known here: analysed up to the breaking capacity)"
                                    } else {
                                        ""
                                    },
                                    match &cell.backup {
                                        Backup::NotNeeded => "not needed".to_owned(),
                                        Backup::Covered(_) => "covered".to_owned(),
                                        Backup::NotCovered(why) => format!("not covered, {why}"),
                                    },
                                    match cell.table_below_v {
                                        Some(v) => format!(
                                            " The maker's table is tested at {v:.0} V at most, the feeder is {:.0} V: it does not apply.",
                                            study.voltage_v
                                        ),
                                        None => String::new(),
                                    },
                                    match (cell.by_delay, cell.icw_ka) {
                                        (false, _) => String::new(),
                                        (true, Some(k)) => format!(
                                            " {} waits on a short-time delay, relied on up to its withstand of {}.",
                                            study.devices[r].tag,
                                            fmt_current(k * 1000.0)
                                        ),
                                        (true, None) => format!(
                                            " {} waits on a short-time delay; its withstand (icw_ka) is not entered, so the delay is trusted at every current.",
                                            study.devices[r].tag
                                        ),
                                    },
                                );
                                if ui
                                    .add(egui::Button::new(text).fill(color.gamma_multiply(0.12)))
                                    .on_hover_text(hover)
                                    .clicked()
                                {
                                    show_pair = Some((r, c));
                                }
                            }
                            ui.end_row();
                        }
                    });
            }
            ui.add_space(10.0);
            novo_theme::widgets::section_label(ui, "STARTERS");
            if results.starters.is_empty() {
                ui.weak("No motor starter found.");
            } else {
                egui::Grid::new("protection_starters")
                    .num_columns(6)
                    .striped(true)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for h in ["Starter", "Motor", "Fault current", "Needed", "Stated", ""] {
                            ui.label(
                                egui::RichText::new(h)
                                    .color(crate::theme::ui_palette().text_secondary)
                                    .size(tokens::FONT_SMALL),
                            );
                        }
                        ui.end_row();
                        for row in &results.starters {
                            ui.label(&row.scpd_tag);
                            ui.label(row.motors.join(", "));
                            ui.label(row.ik_ka.map_or("-".into(), |k| fmt_current(k * 1000.0)));
                            ui.label(format!(
                                "Type {}{}",
                                row.needed,
                                if row.needed_assumed { " (default)" } else { "" }
                            ));
                            ui.label(match &row.claim {
                                Some(c) => format!(
                                    "Type {}{}",
                                    c.kind,
                                    c.ka.map_or(String::new(), |k| format!(
                                        " to {}",
                                        fmt_current(k * 1000.0)
                                    ))
                                ),
                                None => "-".to_owned(),
                            });
                            let p = crate::theme::ui_palette();
                            match row.verdict {
                                StarterVerdict::Meets => ui.colored_label(p.success, "Meets"),
                                StarterVerdict::TypeTooLow => {
                                    ui.colored_label(p.warning, "Type too low")
                                }
                                StarterVerdict::BelowIk => {
                                    ui.colored_label(p.warning, "Tested below fault current")
                                }
                                StarterVerdict::BelowVoltage => {
                                    ui.colored_label(p.warning, "Tested at lower voltage")
                                }
                                StarterVerdict::NotInTable => {
                                    ui.colored_label(p.warning, "Not in maker table")
                                }
                                StarterVerdict::NoData => ui.weak("No maker data"),
                            }
                            .on_hover_text(row.text());
                            ui.end_row();
                        }
                    });
            }
        });
    if let Some((a, b)) = show_pair {
        state.shown = [study.devices[a].id, study.devices[b].id]
            .into_iter()
            .collect();
        state.tab = Tab::Curves;
    }
}
