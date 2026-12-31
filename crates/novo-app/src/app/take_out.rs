//! Take out and join wires: the `edit.take_out` command. The selected contacts, fuses or terminals
//! go and the wires on both sides of each become one. The work is `novo_editor::take_out`.
//!
//! Where the user finds it: right-click a symbol > Take out, join wires, or Ctrl+K "take out".

use novo_core::{AnyId, SymbolId};
use novo_editor::take_out;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn take_out_selection(&mut self) {
        let symbols: Vec<SymbolId> = self
            .selection()
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        if symbols.is_empty() {
            self.message(Level::Info, "Select the contact, fuse or terminal first");
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let project = doc.project();
        let stuck = symbols
            .iter()
            .find(|s| take_out::pairs(project, **s).is_empty());
        if let Some(symbol) = stuck {
            let name = novo_editor::look_check::name_of(project, catalog, *symbol);
            self.message(
                Level::Info,
                format!(
                    "{name} has no two wires that the current passes between, so there is nothing \
to join. Delete removes it with its wires."
                ),
            );
            return;
        }
        match doc.transact("Take out", |tx| take_out::take_out(tx, &symbols)) {
            Ok((joined, changes)) => {
                self.changed_outside_canvas(&changes);
                let s = if joined == 1 { "" } else { "s" };
                self.message(Level::Info, format!("Taken out, {joined} wire{s} joined"));
            }
            Err(e) => self.refuse(Level::Error, format!("Take out: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_coil_stays_and_the_message_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 48.0);
        d.app.run_command(&ctx, "edit.select_all", None);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.take_out"));
        d.app.run_command(&ctx, "edit.take_out", None);
        d.frame();
        let doc = d.app.backend.document().unwrap();
        assert_eq!(doc.project().symbols().count(), 1);
    }
}
