//! `parts.describe`: writes device and part descriptions from part data by
//! an editable recipe per kind of device (Edit > Part tools > Describe devices
//! from parts). Recipes are saved in the user's profile.

use eframe::egui;
use novo_parts::{CatalogPart, Facts, RecipeSet, describe_devices, describe_parts, recipes_path};

use super::part_picker::selected_devices;
use super::{Level, NovoApp};

/// The recipe editor with its working copy of the recipes.
pub(crate) struct DescribeDialog {
    set: RecipeSet,
    /// The recipes as they were loaded or last saved.
    saved: RecipeSet,
    /// Closing was asked for with edits not saved.
    asking: bool,
    /// Asked for again while already open: unfold it if it is docked and folded.
    bring: bool,
    /// Recipe id being edited.
    kind: String,
    /// Replace descriptions that are already written.
    overwrite: bool,
}

/// A made-up part for the live preview, so the recipe can be judged
/// without a project.
fn sample() -> Facts {
    let mut part = CatalogPart::new("Sample", "S-1");
    part.type_number = "TYPE-09".into();
    for (key, value) in [
        ("poles", novo_core::Value::Int(3)),
        ("ac3_current_a", novo_core::Value::Float(9.0)),
        ("rated_power_kw", novo_core::Value::Float(4.0)),
        ("rated_voltage_v", novo_core::Value::Int(400)),
        ("aux_contacts_no", novo_core::Value::Int(1)),
        ("aux_contacts_nc", novo_core::Value::Int(1)),
        ("coil_voltage_v", novo_core::Value::Int(48)),
        ("coil_frequency_hz", novo_core::Value::Int(50)),
        ("coil_current_type", novo_core::Value::Text("AC".into())),
        ("setting_min_a", novo_core::Value::Float(1.6)),
        ("setting_max_a", novo_core::Value::Float(2.5)),
    ] {
        part.data.insert(key.into(), value);
    }
    Facts::of_catalog(&part)
}

/// The name the window docks under: `panel::modal_fill` prefixes its windows.
const DOCK_NAME: &str = "modal:describe_recipes";

impl NovoApp {
    /// The command `parts.describe`.
    pub(super) fn open_describe_recipes(&mut self) {
        // Loading again would drop the edits of a window that is already open.
        if let Some(dialog) = &mut self.wb.interop.describe {
            dialog.bring = true;
            return;
        }
        let (set, warning) = recipes_path()
            .map(|p| RecipeSet::load_checked(&p))
            .unwrap_or_default();
        if let Some(why) = warning {
            self.job_flag(
                "describe.recipes",
                false,
                "Built-in recipes in use",
                format!("Using the built-in recipes: {why}.\nSaving replaces that file."),
                None,
            );
        } else {
            self.job_ok("describe.recipes");
        }
        let kind = set.recipes.keys().next().cloned().unwrap_or_default();
        self.wb.interop.describe = Some(DescribeDialog {
            saved: set.clone(),
            asking: false,
            bring: false,
            set,
            kind,
            overwrite: false,
        });
    }

    fn apply_descriptions(&mut self, to_parts: bool) {
        let Some(dialog) = &self.wb.interop.describe else {
            return;
        };
        let (set, overwrite) = (dialog.set.clone(), dialog.overwrite);
        let selection = self.selection();
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let command = if to_parts {
            describe_parts(project, &set, overwrite)
        } else {
            // The selection when there is one, otherwise every device.
            let mut devices = selected_devices(project, &selection);
            if devices.is_empty() && overwrite {
                self.message(
                    Level::Info,
                    "Select the devices to rewrite first; Replace is not applied to every device at once",
                );
                return;
            }
            if devices.is_empty() {
                devices = project.devices().map(|d| d.id).collect();
            }
            describe_devices(project, &devices, &set, overwrite)
        };
        let what = if to_parts { "part" } else { "device" };
        let Some(command) = command else {
            let hint = if overwrite {
                ""
            } else {
                " that have none (tick Replace to rewrite existing ones)"
            };
            self.message(
                Level::Info,
                format!("No {what} description to write{hint}: no part of a known kind with data"),
            );
            return;
        };
        let n = match &command {
            novo_core::Command::Batch { commands, .. } => commands.len(),
            _ => 1,
        };
        match self.execute(command) {
            Some(Ok(_)) => self.message(
                Level::Info,
                format!(
                    "Wrote {n} {what} description{} from the recipes",
                    if n == 1 { "" } else { "s" }
                ),
            ),
            Some(Err(e)) => self.job_flag(
                "describe.apply",
                true,
                "Descriptions not written",
                format!("Could not describe: {e}"),
                None,
            ),
            None => {}
        }
    }

    pub(super) fn describe_recipes_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.wb.interop.describe else {
            return;
        };
        let (mut apply_devices, mut apply_parts, mut save, mut close) =
            (false, false, false, false);
        let (mut discard, mut keep) = (false, false);
        // A docked window can be folded, and its question would not be drawn.
        if dialog.asking || std::mem::take(&mut dialog.bring) {
            super::panel_dock::unfold_and_keep(ctx, DOCK_NAME);
        }
        let modal = super::panel::modal_fill(
            ctx,
            "describe_recipes",
            "Describe devices from parts",
            [760.0, 560.0],
            |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "A recipe writes the description of one kind of device from its part data. \
                     [ ] marks a piece that is left out when its data is unknown; nothing is guessed.",
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Presets:");
                    if ui.small_button("English").clicked() {
                        dialog.set = RecipeSet::english();
                    }
                    if ui.small_button("Dutch").clicked() {
                        dialog.set = RecipeSet::dutch();
                    }
                });
                ui.separator();
                let ids: Vec<String> = dialog.set.recipes.keys().cloned().collect();
                // The buttons below take more rows in a narrow (docked) window.
                let below = match ui.available_width() {
                    width if width < 460.0 => 136.0,
                    width if width < 600.0 => 104.0,
                    _ => 76.0,
                };
                super::panel::fill_above(ui, below, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Kind of device");
                        let choices: Vec<(String, String)> = ids
                            .iter()
                            .map(|id| (id.clone(), dialog.set.recipes[id].kind.clone()))
                            .collect();
                        novo_theme::kit::dropdown_of(
                            ui,
                            "describe_kind",
                            &mut dialog.kind,
                            &choices,
                        );
                    });
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.vertical(|ui| {
                            let facts = sample();
                            let Some(recipe) = dialog.set.recipes.get_mut(&dialog.kind) else {
                                return;
                            };
                            ui.horizontal(|ui| {
                                ui.label("Kind word");
                                ui.text_edit_singleline(&mut recipe.kind);
                                ui.checkbox(&mut recipe.unit_space, "Space before units");
                            });
                            ui.horizontal(|ui| {
                                ui.label("Contact letters (main, make, break)");
                                for field in [
                                    &mut recipe.marks.main,
                                    &mut recipe.marks.make,
                                    &mut recipe.marks.brk,
                                ] {
                                    ui.add(egui::TextEdit::singleline(field).desired_width(30.0));
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Between segments");
                                ui.add(
                                    egui::TextEdit::singleline(&mut recipe.separator)
                                        .desired_width(50.0),
                                );
                            });
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Preview on a sample part").strong());
                            ui.monospace(recipe.describe(&facts).text);
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("Segments").strong());
                            let problems = recipe.problems();
                            let mut remove = None;
                            for (at, segment) in recipe.segments.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(segment).desired_width(300.0),
                                    );
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(at);
                                    }
                                    if let Some((_, e)) = problems.iter().find(|(i, _)| *i == at) {
                                        super::flags::shell::inline_flag(
                                            ui,
                                            false,
                                            false,
                                            "Segment",
                                            &e.to_string(),
                                        );
                                    }
                                });
                            }
                            if let Some(at) = remove {
                                recipe.segments.remove(at);
                            }
                            if ui.small_button("Add segment").clicked() {
                                recipe.segments.push("{kind}".into());
                            }
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("Fields").strong());
                            ui.weak(
                                novo_parts::describe::FIELDS
                                    .iter()
                                    .map(|(f, _)| format!("{{{f}}}"))
                                    .collect::<Vec<_>>()
                                    .join("  "),
                            );
                        });
                    });
                });
                ui.add_space(8.0);
                ui.checkbox(
                    &mut dialog.overwrite,
                    "Replace descriptions that are already written",
                );
                if dialog.asking {
                    // Wrapped: the docked strip is too narrow for the whole row.
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Save the changes to the recipes?");
                        save = novo_theme::widgets::primary_button(ui, "Save and close").clicked();
                        discard = ui.button("Discard changes").clicked();
                        keep = ui.button("Keep editing").clicked();
                    });
                    return;
                }
                // Wrapped: docked at 1366 the row cut "Close" off at the window's edge.
                ui.horizontal_wrapped(|ui| {
                    apply_devices =
                        novo_theme::widgets::primary_button(ui, "Describe selected devices")
                            .on_hover_text("With nothing selected, every device")
                            .clicked();
                    apply_parts = ui
                        .button("Describe parts (bill of materials)")
                        .on_hover_text("Fills the description column of the project's parts")
                        .clicked();
                    save = ui.button("Save recipes").clicked();
                    close = novo_theme::widgets::ghost_button(ui, "Close").clicked();
                });
            },
        );
        let saved = save && self.save_recipes();
        if apply_devices {
            self.apply_descriptions(false);
        }
        if apply_parts {
            self.apply_descriptions(true);
        }
        let leaving = close || modal.should_close();
        let Some(dialog) = &mut self.wb.interop.describe else {
            return;
        };
        if discard || (saved && dialog.asking) {
            self.wb.interop.describe = None;
        } else if keep {
            dialog.asking = false;
        } else if leaving && dialog.set != dialog.saved {
            // A click outside, Esc or Close must not drop what was typed (PW-C-095).
            dialog.asking = true;
        } else if leaving {
            self.wb.interop.describe = None;
        }
    }

    /// The window's close button while recipes are not saved: the recipe
    /// window asks first. True when the close has to wait.
    pub(super) fn ask_about_recipes_before_closing(&mut self) -> bool {
        match &mut self.wb.interop.describe {
            Some(dialog) if dialog.set != dialog.saved => {
                dialog.asking = true;
                true
            }
            _ => false,
        }
    }

    /// The open recipe window when it holds edits not saved: a lesson's clean start keeps it.
    pub(super) fn take_edited_recipes(&mut self) -> Option<DescribeDialog> {
        self.wb.interop.describe.take().filter(|d| d.set != d.saved)
    }

    fn save_recipes(&mut self) -> bool {
        let Some(dialog) = &mut self.wb.interop.describe else {
            return false;
        };
        let Some(path) = recipes_path() else {
            self.job_flag(
                "describe.save",
                true,
                "Recipes not saved",
                "There is no profile folder to save the recipes in.",
                None,
            );
            return false;
        };
        match dialog.set.save(&path) {
            Ok(()) => {
                dialog.saved = dialog.set.clone();
                self.job_ok("describe.save");
                self.message(Level::Info, "Recipes saved");
                true
            }
            Err(e) => {
                self.job_flag(
                    "describe.save",
                    true,
                    "Recipes not saved",
                    format!("Could not save the recipes: {e}"),
                    None,
                );
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    /// A project with unsaved work and the recipe window holding an edit.
    fn unsaved_project_and_recipe(dir: &std::path::Path) -> Drive {
        let mut d = Drive::new(&dir.join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.app
            .backend
            .document_mut()
            .expect("a project is open")
            .transact("Add page", |tx| tx.add_page("2"))
            .unwrap();
        assert!(d.app.is_dirty());
        d.app.open_describe_recipes();
        let dialog = d.app.wb.interop.describe.as_mut().expect("the window");
        dialog.set.recipes.clear();
        assert!(dialog.set != dialog.saved);
        d
    }

    /// One frame with the window's close button pressed; what the program told the window.
    fn press_x(d: &mut Drive) -> Vec<egui::ViewportCommand> {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 900.0),
            )),
            ..Default::default()
        };
        let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        root.events.push(egui::ViewportEvent::Close);
        let app = &mut d.app;
        let mut out = d.ctx.run_ui(input, |ui| {
            app.answer_the_close_button(ui.ctx());
            app.show(ui);
        });
        out.textures_delta.clear();
        out.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .clone()
    }

    /// The recipe window goes, and the project's own question must still come.
    fn then_the_project_is_still_asked_about(d: &mut Drive) {
        d.app.wb.interop.describe = None;
        assert!(press_x(d).contains(&egui::ViewportCommand::CancelClose));
        assert!(d.app.leaving.is_some(), "\"Save changes?\" is asked");
    }

    #[test]
    fn asking_for_the_window_again_keeps_the_edits() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = unsaved_project_and_recipe(dir.path());
        d.app.open_describe_recipes();
        let dialog = d.app.wb.interop.describe.as_ref().unwrap();
        assert!(dialog.set.recipes.is_empty(), "the edit is still there");
        assert!(dialog.set != dialog.saved);
    }

    #[test]
    fn starting_a_lesson_keeps_an_edited_recipe_and_drops_a_clean_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = unsaved_project_and_recipe(dir.path());
        d.app.reset_workspace_for_lesson();
        assert!(d.app.wb.interop.describe.is_some());
        let dialog = d.app.wb.interop.describe.as_mut().unwrap();
        dialog.saved = dialog.set.clone();
        d.app.reset_workspace_for_lesson();
        assert!(d.app.wb.interop.describe.is_none());
    }

    #[test]
    fn a_folded_window_unfolds_to_ask() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = unsaved_project_and_recipe(dir.path());
        let ctx = d.ctx.clone();
        use crate::app::panel_dock::{Slot, is_folded, set, set_folded, slot_of};
        set(&ctx, super::DOCK_NAME, Some(Slot::Right));
        d.frame();
        d.frame();
        assert_eq!(slot_of(&ctx, super::DOCK_NAME), Some(Slot::Right));
        set_folded(&ctx, super::DOCK_NAME, true);
        d.frame();
        assert!(is_folded(&ctx, super::DOCK_NAME));
        press_x(&mut d);
        d.frame();
        assert!(!is_folded(&ctx, super::DOCK_NAME));
    }

    #[test]
    fn quit_with_an_edited_recipe_asks_and_leaves_the_close_button_asking() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = unsaved_project_and_recipe(dir.path());
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::Quit);
        assert!(!d.app.quitting);
        assert!(d.app.leaving.is_none(), "the recipes are asked about first");
        assert!(d.app.wb.interop.describe.as_ref().unwrap().asking);
        then_the_project_is_still_asked_about(&mut d);
    }

    #[test]
    fn the_close_button_with_an_edited_recipe_asks_and_asks_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = unsaved_project_and_recipe(dir.path());
        assert!(press_x(&mut d).contains(&egui::ViewportCommand::CancelClose));
        assert!(!d.app.quitting);
        assert!(d.app.leaving.is_none());
        assert!(d.app.wb.interop.describe.as_ref().unwrap().asking);
        then_the_project_is_still_asked_about(&mut d);
    }

    /// Close, and the window's own close button, dropped an edited recipe.
    #[test]
    fn closing_with_an_edited_recipe_asks_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.open_describe_recipes();
        d.ctx.enable_accesskit();
        for _ in 0..10 {
            d.frame();
        }
        let press = |d: &mut Drive, label: &str| {
            let app = &mut d.app;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1600.0, 900.0),
                )),
                ..Default::default()
            };
            let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
            out.textures_delta.clear();
            let update = out.platform_output.accesskit_update.expect("accesskit");
            let r = update
                .nodes
                .iter()
                .find(|(_, n)| n.label() == Some(label))
                .and_then(|(_, n)| n.bounds())
                .unwrap_or_else(|| panic!("no {label}"));
            let pos = egui::pos2((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            d.frame_with(vec![egui::Event::PointerMoved(pos)]);
            d.frame_with(vec![button(true)]);
            d.frame_with(vec![button(false)]);
            for _ in 0..10 {
                d.frame();
            }
        };
        let open = |d: &Drive| d.app.wb.interop.describe.is_some();
        assert!(!d.app.ask_about_recipes_before_closing(), "nothing edited");
        press(&mut d, "Add segment");
        press(&mut d, "Close");
        assert!(open(&d), "asked first");
        press(&mut d, "Keep editing");
        assert!(open(&d));
        assert!(d.app.ask_about_recipes_before_closing());
        d.frame();
        press(&mut d, "Discard changes");
        assert!(!open(&d));
    }
}
