//! Make or break contact: the `edit.flip_contact` command. Every selected contact, button or switch
//! that makes becomes one that breaks and the other way round, with its wires. The work is
//! `novo_editor::flip_contact`.
//!
//! Where the user finds it: right-click a contact > Arrange > Make or break contact, or Ctrl+K "make
//! or break contact".

use novo_core::{AnyId, SymbolId};
use novo_editor::flip_contact;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn flip_contacts(&mut self) {
        let symbols: Vec<SymbolId> = self
            .selection()
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        if !flip_contact::possible(doc.project(), catalog, &symbols) {
            self.message(
                Level::Info,
                "Select a make or break contact, a button or a switch first",
            );
            return;
        }
        let done = doc.transact("Make or break contact", |tx| {
            flip_contact::flip(tx, catalog, &symbols)
        });
        match done {
            Ok((done, changes)) => {
                self.changed_outside_canvas(&changes);
                let project = self.backend.document().map(|d| d.project());
                let text = match (&done[..], project) {
                    (&[only], Some(project)) => {
                        let s = project.symbol(only);
                        let pins = s.map(|s| {
                            let names: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
                            names.join("-")
                        });
                        let library = s.and_then(|s| {
                            let c = super::page_picture::catalog_of(self.canvas.schematic_ref());
                            c.get(&s.symbol.0).map(|l| l.name.clone())
                        });
                        format!(
                            "{} now, {}{}",
                            library.unwrap_or_default(),
                            pins.unwrap_or_default(),
                            self.contact_note(only)
                        )
                    }
                    _ => format!("{} contacts changed between make and break", done.len()),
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
    fn a_make_contact_breaks_after_the_command_and_undo_brings_it_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("make contact", 80.0, 80.0);
        let key = |d: &Drive| -> String {
            let project = d.app.backend.document().unwrap().project();
            project.symbols().next().unwrap().symbol.0.clone()
        };
        assert_eq!(key(&d), "iec/contacts/no");
        d.app.run_command(&ctx, "edit.select_all", None);
        d.frame();
        assert!(crate::app::workbench::app_runs("edit.flip_contact"));
        d.app.run_command(&ctx, "edit.flip_contact", None);
        d.frame();
        assert_eq!(key(&d), "iec/contacts/nc");
        d.app.run_command(&ctx, "edit.undo", None);
        d.frame();
        assert_eq!(key(&d), "iec/contacts/no");
    }
}
