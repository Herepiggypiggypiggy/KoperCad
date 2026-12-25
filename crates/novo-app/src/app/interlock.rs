//! Interlock two coils: the `edit.interlock` command. In the line of each of the two selected coils
//! comes a break contact of the other, as one undo step. The work is `novo_editor::interlock`.
//!
//! Where the user finds it: select two coils, right-click > Arrange > Interlock, or Ctrl+K
//! "interlock".

use novo_core::{AnyId, SymbolId};
use novo_editor::interlock;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn interlock_coils(&mut self) {
        let symbols: Vec<SymbolId> = self
            .selection()
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(coils) = interlock::pair(doc.project(), catalog, &symbols) else {
            self.message(
                Level::Info,
                "Select the coils of two contactors or relays first",
            );
            return;
        };
        let done = doc.transact("Interlock", |tx| interlock::interlock(tx, catalog, coils));
        match done {
            Ok((drawn, changes)) => {
                self.changed_outside_canvas(&changes);
                let text = match drawn {
                    0 => "The two lock each other out already",
                    1 => "Interlocked: the missing break contact is drawn",
                    _ => "Interlocked: a break contact of each in the line of the other",
                };
                self.message(Level::Info, text);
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
    fn two_selected_coils_lock_each_other_out_in_one_undo_step() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let text = "L1, S1 pushbutton no, K1 contactor coil, N\nL1, S2 pushbutton no, K2 contactor coil, N";
        d.app.draw_text_circuit(text).unwrap();
        assert!(crate::app::workbench::app_runs("edit.interlock"));
        let count = |d: &Drive| {
            let project = d.app.backend.document().unwrap().project();
            project.symbols().count()
        };
        let before = count(&d);
        d.app.run_command(&ctx, "edit.interlock", None);
        assert_eq!(count(&d), before + 2);
        d.app.run_command(&ctx, "edit.interlock", None);
        assert_eq!(count(&d), before + 2, "locked already");
        d.app.run(&ctx, Action::Undo);
        assert_eq!(count(&d), before);
    }
}
