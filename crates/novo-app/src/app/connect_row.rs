//! Connect in a row: the `wire.row` command. The same connection point of every selected device
//! becomes one net, from each device to the next: A2 of all coils, 13 of all contacts. A small
//! window lists the points they share with the number of wires; one click draws them. The work is
//! `novo_editor::chain`.
//!
//! Where the user finds it: select two or more devices, right-click > Connect in a row..., or
//! Ctrl+K "connect in a row", with the point behind it (`connect in a row A2`) at once.

use eframe::egui;
use novo_core::{AnyId, SymbolId};
use novo_editor::chain::{self, Row};

use super::{Level, NovoApp};

fn wires(n: usize) -> String {
    match n {
        0 => "connected".to_owned(),
        1 => "1 wire".to_owned(),
        n => format!("{n} wires"),
    }
}

impl NovoApp {
    /// Opens the window, or connects at once when `argument` names a point.
    pub(super) fn open_connect_row(&mut self, argument: Option<&str>) {
        let rows = self.rows_to_connect();
        if rows.is_empty() {
            self.message(
                Level::Info,
                "Select two or more devices on this page that share a connection point first",
            );
            return;
        }
        let typed = argument.map(str::trim).filter(|a| !a.is_empty());
        let Some(typed) = typed else {
            self.wb.engineering.connect_row = true;
            return;
        };
        match rows.iter().find(|r| r.name.eq_ignore_ascii_case(typed)) {
            Some(row) => {
                self.connect_row(row);
            }
            None => self.message(
                Level::Info,
                format!("Not every selected device has a connection point {typed}"),
            ),
        }
    }

    fn rows_to_connect(&self) -> Vec<Row> {
        let symbols: Vec<SymbolId> = self
            .selection()
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        match self.backend.document() {
            Some(doc) => chain::rows(doc.project(), &symbols),
            None => Vec::new(),
        }
    }

    /// Draws the wires of one row. Says whether it did.
    fn connect_row(&mut self, row: &Row) -> bool {
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        match doc.transact("Connect in a row", |tx| chain::connect(tx, row)) {
            Ok((drawn, changes)) => {
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("{} connected in a row: {}", row.name, wires(drawn)),
                );
                true
            }
            Err(e) => {
                self.refuse(Level::Error, e.to_string());
                false
            }
        }
    }

    pub(super) fn connect_row_window(&mut self, ctx: &egui::Context) {
        if !self.wb.engineering.connect_row {
            return;
        }
        let rows = self.rows_to_connect();
        let mut open = true;
        let mut pick = None;
        super::panel::dialog(ctx, "Connect in a row", [280.0, 0.0])
            .open(super::panel::esc(ctx, &mut open))
            .show(ctx, |ui| {
                crate::app::window_help::add(
                    ui.ctx(),
                    "Connects the same point of every selected device, from each one to the next. \
Points that are connected already get no second wire.",
                );
                if rows.is_empty() {
                    ui.weak("Select two or more devices that share a connection point");
                }
                for (i, row) in rows.iter().enumerate() {
                    let button = egui::Button::new(&row.name)
                        .shortcut_text(wires(row.wires))
                        .min_size(egui::vec2(ui.available_width(), 28.0));
                    if ui.add_enabled(row.wires > 0, button).clicked() {
                        pick = Some(i);
                    }
                }
            });
        if pick.is_some_and(|i| self.connect_row(&rows[i])) {
            open = false;
        }
        self.wb.engineering.connect_row = open;
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a2_of_three_selected_coils_is_connected_and_the_window_then_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        for x in [80.0, 120.0, 160.0] {
            d.place("coil", x, 80.0);
        }
        let project = d.app.backend.document().unwrap().project();
        let coils: Vec<novo_core::AnyId> = project.symbols().map(|s| s.id.into()).collect();
        assert_eq!(coils.len(), 3);
        d.app.canvas.schematic().unwrap().select_ids(&coils);
        assert!(crate::app::workbench::app_runs("wire.row"));
        d.app.run_command(&ctx, "wire.row", Some("A2"));
        d.frame();
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.wires().count(), 2);
        d.app.canvas.schematic().unwrap().select_ids(&coils);
        let rows = d.app.rows_to_connect();
        let left: Vec<(&str, usize)> = rows.iter().map(|r| (r.name.as_str(), r.wires)).collect();
        assert_eq!(left, [("A1", 2), ("A2", 0)]);
    }
}
