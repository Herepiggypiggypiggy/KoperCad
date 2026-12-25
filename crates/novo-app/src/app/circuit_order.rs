//! Circuit order: the `edit.circuit_left` and `edit.circuit_right` commands. The circuit that the
//! selected symbol or wire is part of changes places with the one beside it, wires, texts and
//! heading included. The work is `novo_editor::circuit_order`.
//!
//! Where the user finds it: right-click a symbol > Arrange > Circuit to the left or Circuit to the
//! right, or Ctrl+K "circuit left".

use novo_core::{AnyId, PageId};
use novo_editor::circuit_order;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn exchange_circuit(&mut self, right: bool) {
        let seeds: Vec<AnyId> = self.selection_or_picked_wire();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let project = doc.project();
        let page = seeds.iter().find_map(|id| -> Option<PageId> {
            match id {
                AnyId::Symbol(s) => project.symbol(*s).map(|s| s.page),
                AnyId::Wire(w) => project.wire(*w).map(|w| w.page),
                AnyId::Junction(j) => project.junction(*j).map(|j| j.page),
                _ => None,
            }
        });
        let Some(page) = page else {
            self.message(Level::Info, "Select a symbol or wire of the circuit first");
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let done = doc.transact("Circuit order", |tx| {
            circuit_order::exchange(tx, catalog, page, &seeds, right)
        });
        match done {
            Ok((_, changes)) => {
                self.changed_outside_canvas(&changes);
                let side = if right { "right" } else { "left" };
                self.message(
                    Level::Info,
                    format!(
                        "Circuit moved one place to the {side}; device numbers stay as they are"
                    ),
                );
            }
            Err(e) => self.message(Level::Info, e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn two_coils_change_places_and_undo_puts_them_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 80.0);
        d.place("coil", 140.0, 80.0);
        let places = |d: &Drive| -> Vec<(novo_core::SymbolId, f64)> {
            let project = d.app.backend.document().unwrap().project();
            let mut all: Vec<_> = project
                .symbols()
                .map(|s| (s.id, s.placement.origin.x))
                .collect();
            all.sort_by_key(|s| s.0);
            all
        };
        let before = places(&d);
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[before[0].0.into()]);
        d.frame();
        for id in ["edit.circuit_left", "edit.circuit_right"] {
            assert!(crate::app::workbench::app_runs(id));
        }
        d.app.run_command(&ctx, "edit.circuit_right", None);
        d.frame();
        let after = places(&d);
        assert_eq!((after[0].1, after[1].1), (before[1].1, before[0].1));
        // Nothing stands on its right any more.
        d.app.run_command(&ctx, "edit.circuit_right", None);
        d.frame();
        assert_eq!(places(&d), after);
        d.app.run_command(&ctx, "edit.undo", None);
        d.frame();
        assert_eq!(places(&d), before);
    }
}
