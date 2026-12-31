//! Supply at each device: the `wire.supply` command. Every selected device gets a supply symbol of
//! its own at the same connection point, such as 0 V at A2 of each coil. A window asks for the point
//! and the potential; one click draws them as one undo step. The work is `novo_editor::supply`.
//!
//! Where the user finds it: select one or more devices, right-click > More > Supply..., or Ctrl+K
//! "supply at each".

use eframe::egui;
use novo_core::{AnyId, SymbolId};
use novo_editor::chain::{self, Row};
use novo_editor::potential::PotentialSpec;
use novo_editor::supply;

use super::{Level, NovoApp};
use novo_theme::widgets;

/// The window while it is open.
#[derive(Default)]
pub(crate) struct SupplyEach {
    /// Which connection point, by its place in the list.
    point: usize,
}

impl NovoApp {
    pub(super) fn open_supply_each(&mut self) {
        if self.points_to_supply().is_empty() {
            self.message(
                Level::Info,
                "Select one or more devices on this page that share a connection point first",
            );
            return;
        }
        self.wb.engineering.supply_each = Some(SupplyEach::default());
    }

    fn points_to_supply(&self) -> Vec<Row> {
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
        chain::shared_points(doc.project(), &symbols)
    }

    /// Draws the supply symbols of `spec` at the points of `row`. Says whether it did.
    fn supply_row(&mut self, row: &Row, spec: &PotentialSpec) -> bool {
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        let done = doc.transact("Supply at each device", |tx| {
            supply::feed_each(tx, catalog, &row.points, spec)
        });
        match done {
            Ok((drawn, changes)) => {
                self.changed_outside_canvas(&changes);
                let text = match drawn {
                    0 => format!("{} has {} already", row.name, spec.name),
                    1 => format!("{} at {}", spec.name, row.name),
                    n => format!("{} at {} of {n} devices", spec.name, row.name),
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

    pub(super) fn supply_each_window(&mut self, ctx: &egui::Context) {
        let Some(mut win) = self.wb.engineering.supply_each.take() else {
            return;
        };
        let rows = self.points_to_supply();
        let specs = match self.backend.document() {
            Some(doc) => supply::choices(doc.project()),
            None => Vec::new(),
        };
        win.point = win.point.min(rows.len().saturating_sub(1));
        let mut open = true;
        let mut pick = None;
        super::panel::dialog(ctx, "Supply at each device", [320.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Draws a supply symbol at the chosen point of every selected device. A point \
that has this potential already gets none, and one on another potential is refused.",
                );
                if rows.is_empty() {
                    ui.weak("Select one or more devices that share a connection point");
                    return;
                }
                ui.strong("Connection point");
                let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
                widgets::segmented(ui, &mut win.point, &names);
                ui.add_space(6.0);
                ui.strong("Supply");
                ui.horizontal_wrapped(|ui| {
                    for (i, spec) in specs.iter().enumerate() {
                        let button = egui::Button::new(&spec.name).min_size(egui::vec2(56.0, 28.0));
                        if ui.add(button).clicked() {
                            pick = Some(i);
                        }
                    }
                });
            });
        if let (Some(i), Some(row)) = (pick, rows.get(win.point)) {
            open = !self.supply_row(row, &specs[i]);
        }
        if open {
            self.wb.engineering.supply_each = Some(win);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn two_selected_coils_get_their_own_zero_volt() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 80.0);
        d.place("coil", 120.0, 80.0);
        let project = d.app.backend.document().unwrap().project();
        let coils: Vec<novo_core::AnyId> = project.symbols().map(|s| s.id.into()).collect();
        d.app.canvas.schematic().unwrap().select_ids(&coils);
        assert!(crate::app::workbench::app_runs("wire.supply"));
        d.app.run_command(&ctx, "wire.supply", None);
        d.frame();
        assert!(d.app.wb.engineering.supply_each.is_some());
        let row = d.app.points_to_supply().remove(1);
        assert_eq!(row.name, "A2");
        let zero = novo_editor::potential_menu::chips().pop().unwrap();
        assert!(d.app.supply_row(&row, &zero));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.symbols().count(), 4);
        assert_eq!(project.wires().count(), 2);
    }
}
