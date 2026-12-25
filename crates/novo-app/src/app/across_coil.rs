//! A part across the coil: the `edit.across_coil` command. Every selected coil gets a varistor, a
//! freewheeling diode or a lamp of its own in parallel, wired to both sides. A window shows the
//! three; one click draws them as one undo step. The work is `novo_editor::suppress`.
//!
//! Where the user finds it: right-click a coil > Arrange > Across the coil..., or Ctrl+K "across the
//! coil".

use eframe::egui;
use novo_core::{AnyId, SymbolId};
use novo_editor::suppress;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn open_across_coil(&mut self) {
        if self.selected_coils().is_empty() {
            self.message(Level::Info, "Select one or more coils on this page first");
            return;
        }
        self.wb.engineering.across_coil = true;
    }

    fn selected_coils(&self) -> Vec<SymbolId> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let symbols: Vec<SymbolId> = self
            .selection()
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        suppress::coils(doc.project(), catalog, &symbols)
    }

    /// Draws one part of the list across every selected coil. Says whether it did.
    fn draw_across_coils(&mut self, part: usize) -> bool {
        let (name, key, _) = suppress::PARTS[part];
        let coils = self.selected_coils();
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        let done = doc.transact("Part across the coil", |tx| {
            suppress::across_each(tx, catalog, &coils, key)
        });
        match done {
            Ok((drawn, changes)) => {
                self.changed_outside_canvas(&changes);
                let text = match drawn {
                    0 => format!("{name}: there is one across the coil already"),
                    1 => format!("{name} across the coil"),
                    n => format!("{name} across each of {n} coils"),
                };
                self.message(Level::Info, text);
                true
            }
            Err(e) => {
                self.refuse(Level::Error, e.to_string());
                false
            }
        }
    }

    pub(super) fn across_coil_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.across_coil {
            return;
        }
        let coils = self.selected_coils().len();
        let mut open = true;
        let mut pick = None;
        super::panel::dialog(ctx, "Across the coil", [320.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Draws the part in parallel with every selected coil, each a device of its \
own. A diode is turned with its cathode to plus, and is refused on a coil that the drawing shows on \
AC. Which part suits the coil and what switches it is in the data sheets of both.",
                );
                if coils == 0 {
                    ui.weak("Select one or more coils");
                    return;
                }
                for (i, (name, _, why)) in suppress::PARTS.iter().enumerate() {
                    let button = egui::Button::new(*name).min_size(egui::vec2(96.0, 28.0));
                    if ui.add(button).clicked() {
                        pick = Some(i);
                    }
                    ui.weak(*why);
                    ui.add_space(4.0);
                }
            });
        if let Some(part) = pick {
            open = !self.draw_across_coils(part);
        }
        self.wb.engineering.across_coil = open;
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn two_selected_coils_get_a_varistor_each_and_one_undo_takes_both_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 80.0);
        d.place("coil", 160.0, 80.0);
        let project = d.app.backend.document().unwrap().project();
        let coils: Vec<novo_core::AnyId> = project.symbols().map(|s| s.id.into()).collect();
        d.app.canvas.schematic().unwrap().select_ids(&coils);
        assert!(crate::app::workbench::app_runs("edit.across_coil"));
        d.app.run_command(&ctx, "edit.across_coil", None);
        d.frame();
        assert!(d.app.wb.engineering.across_coil);
        assert!(d.app.draw_across_coils(0));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), 4);
        assert_eq!(project.wires().count(), 4);
        d.app.run(&ctx, Action::Undo);
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), 2);
        assert_eq!(project.wires().count(), 0);
    }
}
