//! The crane model controls of the Machine view window (Simulate > Machine view): the button that
//! picks a STEP file of the person's own crane, the name of the model in use, and the "Crane model
//! parts" window where the file's axes and the role of each solid are set.

use super::state::{ModelSlot, Status};
use crate::app::NovoApp;
use eframe::egui;
use novo_view3d::crane_model::{Orientation, PartRole, UpAxis};

/// The model buttons of the window's top row.
pub(in crate::app) fn bar(ui: &mut egui::Ui, slot: &mut ModelSlot) {
    match slot.status() {
        Status::None => {}
        Status::Reading {
            name,
            fraction,
            what,
        } => {
            match fraction {
                Some(f) => {
                    ui.add(
                        egui::ProgressBar::new(f)
                            .fill(crate::theme::ui_palette().accent)
                            .desired_width(120.0),
                    );
                }
                None => {
                    ui.add(egui::Spinner::new());
                }
            }
            ui.weak(format!("{name} \u{b7} {what}"));
            if ui.button("Stop").clicked() {
                slot.clear();
                ui.ctx().request_repaint();
                return;
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        }
        Status::Failed(name, why) => {
            ui.weak(format!("{name} not read"));
            crate::app::window_help::add(ui.ctx(), format!("{name} could not be used: {why}"));
        }
        Status::Ready { name, .. } => {
            ui.weak(name);
        }
    }
    let has = slot.want().is_some();
    let label = if has {
        "Change model\u{2026}"
    } else {
        "Crane model\u{2026}"
    };
    if ui
        .button(label)
        .on_hover_text("Show your own crane from a STEP file")
        .clicked()
        && let Some(path) = crate::dialogs::FileDialog::new()
            .set_title("Choose your crane model (STEP)")
            .add_filter("STEP model", &["stp", "step", "p21"])
            .pick_file()
    {
        slot.pick(&path);
    }
    if has {
        if slot.shown() && ui.button("Parts").clicked() {
            slot.parts_open ^= true;
        }
        if ui
            .button("Generic crane")
            .on_hover_text("Go back to the generic crane")
            .clicked()
        {
            slot.clear();
            slot.parts_open = false;
        }
    }
}

const TURNS: [&str; 4] = ["0\u{b0}", "90\u{b0}", "180\u{b0}", "270\u{b0}"];

impl NovoApp {
    /// The "Crane model parts" window: which axis of the file is up, the turn about it, and a role
    /// for every solid of the model.
    pub(in crate::app) fn crane_model_parts_window(&mut self, ctx: &egui::Context) {
        let slot = &mut self.wb.sim_windows.hoist.three_d.model;
        if !slot.parts_open {
            slot.set_highlight(None);
            return;
        }
        let (
            Some(want),
            Status::Ready {
                parts, triangles, ..
            },
        ) = (slot.want().cloned(), slot.status())
        else {
            slot.parts_open = false;
            return;
        };
        let rows = slot.rows();
        let mut orientation = want.orientation;
        let mut set_role: Option<(usize, PartRole)> = None;
        let mut reset = false;
        let mut hover: Option<usize> = None;
        let mut open = true;
        let mut show_hover = true;
        // Floats beside the picture: a pane docked in the right strip would fold the list away.
        crate::app::panel::dialog(ctx, "Crane model parts", [510.0, 440.0])
            .floating()
            .default_pos([ctx.content_rect().min.x + 60.0, 110.0])
            .open(crate::app::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                novo_theme::kit::sim_section(ui, "crane_model", novo_theme::kit::SimSection::Setup, true, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Up");
                        novo_theme::kit::dropdown_of_sized(
                            ui,
                            "crane_model_up",
                            &mut orientation.up,
                            &[(UpAxis::Z, "Z"), (UpAxis::Y, "Y")],
                            56.0,
                        );
                        ui.label("Turn");
                        let turns: Vec<(u8, &str)> =
                            TURNS.iter().enumerate().map(|(t, l)| (t as u8, *l)).collect();
                        orientation.turns %= 4;
                        novo_theme::kit::dropdown_of_sized(ui, "crane_model_turn", &mut orientation.turns, &turns, 100.0);
                        let changed = rows.iter().any(|r| r.role != r.guessed);
                        if ui
                            .add_enabled(changed, egui::Button::new("Guess from names"))
                            .clicked()
                        {
                            reset = true;
                        }
                    });
                });
                novo_theme::kit::sim_section(ui, "crane_model", novo_theme::kit::SimSection::Result, true, |ui| {
                    ui.weak(format!("{parts} parts \u{b7} {triangles} triangles"));
                    let height = ui.text_style_height(&egui::TextStyle::Body) + 8.0;
                    // Leave room under the list for the Display section.
                    let list_height = (ui.available_height() - 80.0).max(90.0);
                    egui::ScrollArea::vertical().max_height(list_height).auto_shrink([false; 2]).show_rows(
                        ui,
                        height,
                        rows.len(),
                        |ui, range| {
                            egui::Grid::new("crane_model_rows")
                                .striped(true)
                                .num_columns(4)
                                .show(ui, |ui| {
                                    for n in range {
                                        let r = &rows[n];
                                        let name = ui.allocate_ui_with_layout(
                                            egui::vec2(210.0, height - 4.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(egui::Label::new(&r.name).truncate());
                                            },
                                        );
                                        if ui.rect_contains_pointer(name.response.rect) {
                                            hover = Some(n);
                                        }
                                        let mut role = r.role;
                                        let roles: Vec<(PartRole, &str)> =
                                            PartRole::ALL.iter().map(|c| (*c, c.label())).collect();
                                        let names: Vec<&str> = roles.iter().map(|c| c.1).collect();
                                        let mut at = roles.iter().position(|c| c.0 == role).unwrap_or(0);
                                        let (combo, picked) = novo_theme::kit::dropdown_sized(
                                            ui,
                                            ("crane_model_role", n),
                                            &mut at,
                                            &names,
                                            96.0,
                                        );
                                        if picked {
                                            role = roles[at].0;
                                        }
                                        let combo = combo
                                            .on_hover_text(format!(
                                                "Guessed from the name: {}",
                                                r.guessed.label()
                                            ));
                                        if combo.hovered() {
                                            hover = Some(n);
                                        }
                                        if role != r.role {
                                            set_role = Some((n, role));
                                        }
                                        ui.weak(r.moves_with.label());
                                        let [x, y, z] = r.size_mm;
                                        ui.weak(format!("{x:.0} \u{d7} {y:.0} \u{d7} {z:.0}"));
                                        ui.end_row();
                                    }
                                });
                        },
                    );
                });
                novo_theme::kit::sim_section(ui, "crane_model", novo_theme::kit::SimSection::Display, true, |ui| {
                    let id = egui::Id::new("crane_model_hover_highlight");
                    let mut on = ui.data_mut(|d| *d.get_persisted_mut_or(id, true));
                    novo_theme::kit::switch(ui, &mut on, "Show solid on hover");
                    ui.data_mut(|d| d.insert_persisted(id, on));
                    show_hover = on;
                });
                crate::app::window_help::add(
                    ui.ctx(),
                    "Point at a row to see its solid in the picture. A solid's role is a guess from its name. Change it here: the colour follows the role, and in the moving picture so does the motion (wheels turn, the drum turns, the hook block and hook follow the rope). \
                     Up is the axis of your file that points up; Turn lays the runway along the picture's long side. The third column says what the solid moves with: the bridge, the trolley, the hook, or nothing (the frame). Sizes are in millimetres along the runway, up and across the span.",
                );
            });
        let slot = &mut self.wb.sim_windows.hoist.three_d.model;
        slot.set_highlight(if open && show_hover { hover } else { None });
        if !open {
            slot.parts_open = false;
        }
        if orientation != want.orientation {
            slot.set_orientation(Orientation {
                up: orientation.up,
                turns: orientation.turns % 4,
            });
        }
        if let Some((n, role)) = set_role {
            slot.set_role(n, role);
        }
        if reset {
            slot.reset_roles();
        }
    }
}
