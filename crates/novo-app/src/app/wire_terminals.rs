//! Terminals in wires: the `wire.terminals` command. Every selected wire gets a terminal of one
//! strip, in one row, numbered from left to right. A small window asks for the strip, with a new
//! one last. The work is `novo_editor::wire_terminals`.
//!
//! Where the user finds it: select wires, right-click > Terminals in wires..., or Ctrl+K "terminals
//! in wires", with the strip behind it (`terminals in wires X1`) at once.

use eframe::egui;
use novo_core::{AnyId, DeviceId, WireId};
use novo_editor::wire_terminals;

use super::{Level, NovoApp};

impl NovoApp {
    fn wires_for_terminals(&self) -> Vec<WireId> {
        self.selection()
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(*w),
                _ => None,
            })
            .collect()
    }

    /// Every strip with its tag and how many terminals it has.
    fn strips_to_choose(&self) -> Vec<(DeviceId, String, usize)> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        novo_terminals::strips(project)
            .into_iter()
            .filter_map(|id| {
                let tag = project.device(id)?.tag.to_string();
                Some((id, tag, project.terminals_of_strip(id).len()))
            })
            .collect()
    }

    /// Opens the window, or draws at once when `argument` names a strip.
    pub(super) fn open_wire_terminals(&mut self, argument: Option<&str>) {
        if self.wires_for_terminals().is_empty() {
            self.message(Level::Info, "Select one or more wires first");
            return;
        }
        let typed = argument.map(str::trim).filter(|a| !a.is_empty());
        let Some(typed) = typed else {
            self.wb.engineering.wire_terminals = true;
            return;
        };
        let bare = typed.trim_start_matches('-').to_lowercase();
        let named = self.strips_to_choose().into_iter().find(|(_, tag, _)| {
            let tag = tag.to_lowercase();
            tag == typed.to_lowercase() || tag.ends_with(&format!("-{bare}"))
        });
        match named {
            Some((strip, ..)) => {
                self.put_terminals_in_wires(Some(strip));
            }
            None => self.message(Level::Info, format!("There is no terminal strip {typed}")),
        }
    }

    /// Draws the row in the selected wires. Says whether it did.
    fn put_terminals_in_wires(&mut self, strip: Option<DeviceId>) -> bool {
        let wires = self.wires_for_terminals();
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        let done = doc.transact("Terminals in wires", |tx| {
            wire_terminals::add(tx, catalog, &wires, strip)
        });
        match done {
            Ok((new, changes)) => {
                let project = doc.project();
                let names: Vec<String> = new
                    .iter()
                    .map(|s| novo_editor::look_check::name_of(project, catalog, *s))
                    .collect();
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("Terminals drawn: {}", names.join(", ")),
                );
                true
            }
            Err(e) => {
                self.refuse(Level::Error, e.to_string());
                false
            }
        }
    }

    pub(super) fn wire_terminals_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.wire_terminals {
            return;
        }
        let wires = self.wires_for_terminals().len();
        let strips = self.strips_to_choose();
        let mut open = true;
        let mut pick = None;
        super::panel::dialog(ctx, "Terminals in wires", [300.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Puts a terminal of the chosen strip in every selected wire, in one row, with \
the next free numbers from left to right. A wire on earth gets an earth terminal.",
                );
                if wires == 0 {
                    ui.weak("Select one or more wires on the drawing");
                    return;
                }
                let wide = |ui: &egui::Ui| egui::vec2(ui.available_width(), 28.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for (id, tag, count) in &strips {
                            let button = egui::Button::new(tag)
                                .shortcut_text(format!("{count} terminals"))
                                .min_size(wide(ui));
                            if ui.add(button).clicked() {
                                pick = Some(Some(*id));
                            }
                        }
                    });
                let button = egui::Button::new("The strip beside them, or a new one");
                if ui.add(button.min_size(wide(ui))).clicked() {
                    pick = Some(None);
                }
            });
        if pick.is_some_and(|strip| self.put_terminals_in_wires(strip)) {
            open = false;
        }
        self.wb.engineering.wire_terminals = open;
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn two_wires_of_the_starter_example_get_terminals_of_the_named_strip() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        // The wires above the overload relay: the motor's own wires are cores of a cable.
        let relay = project
            .symbols()
            .find(|s| s.symbol.0.ends_with("/overload_relay"))
            .unwrap();
        let y = |p: u16| relay.pin_position(p).unwrap().y;
        let pins = 0..relay.pins.len() as u16;
        let top = pins.clone().map(y).fold(f64::MAX, f64::min);
        let wires: Vec<novo_core::AnyId> = pins
            .filter(|&p| y(p) == top)
            .take(2)
            .flat_map(|p| project.wires_at(novo_core::Endpoint::pin(relay.id, p)))
            .map(Into::into)
            .collect();
        assert_eq!(wires.len(), 2);
        d.app.canvas.schematic().unwrap().select_ids(&wires);
        let count = |d: &Drive| {
            let strips = d.app.strips_to_choose();
            strips.iter().find(|s| s.1.ends_with("-X1")).unwrap().2
        };
        let before = count(&d);
        assert!(crate::app::workbench::app_runs("wire.terminals"));
        d.app.run_command(&ctx, "wire.terminals", Some("X1"));
        d.frame();
        assert_eq!(count(&d), before + 2);
    }
}
