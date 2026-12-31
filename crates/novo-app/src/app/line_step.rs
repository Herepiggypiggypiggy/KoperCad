//! One place up or down in its line: the `edit.step_back` and `edit.step_on` commands. The selected
//! contact, breaker or terminal changes places with its neighbour in the same line, and the wires
//! stay as they are drawn. The work is `novo_editor::step`.
//!
//! Where the user finds it: right-click a symbol > Arrange > One place up / One place down, or
//! Ctrl+K "one place".

use novo_core::AnyId;
use novo_editor::step;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn step_in_line(&mut self, on: bool) {
        let [AnyId::Symbol(symbol)] = self.selection()[..] else {
            self.message(Level::Info, "Select one contact or other symbol first");
            return;
        };
        let catalog = super::page_picture::catalog_of(self.canvas.schematic_ref());
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let done = doc.transact("Change the order in a line", |tx| {
            step::step(tx, catalog, symbol, on)
        });
        match done {
            Ok((next, changes)) => {
                let name = |id| {
                    let project = doc.project();
                    let device = project.symbol(id).and_then(|s| s.device());
                    device
                        .and_then(|d| project.device(d))
                        .map_or_else(|| "The symbol".to_owned(), |d| d.tag.to_string())
                };
                let text = format!("{} and {} changed places", name(symbol), name(next));
                self.changed_outside_canvas(&changes);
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
    fn a_contact_above_a_coil_does_not_pass_the_end_but_two_contacts_change_places() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("no contact", 80.0, 60.0);
        d.place("no contact", 80.0, 100.0);
        let project = d.app.backend.document().unwrap().project();
        let mut ids: Vec<_> = project
            .symbols()
            .map(|s| (s.placement.origin.y, s.id))
            .collect();
        ids.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(ids.len(), 2);
        if project.wires().count() == 0 {
            let doc = d.app.backend.document_mut().unwrap();
            let ends = [(ids[0].1, 1), (ids[1].1, 0)].map(|(s, i)| novo_core::Endpoint::pin(s, i));
            let changes = doc.transact("wire", |tx| tx.connect(ends[0], ends[1]));
            d.app.changed_outside_canvas(&changes.unwrap().1);
        }
        let any = |i: usize| novo_core::AnyId::from(ids[i].1);
        d.app.canvas.schematic().unwrap().select_ids(&[any(0)]);
        for id in ["edit.step_on", "edit.step_back"] {
            assert!(crate::app::workbench::app_runs(id));
        }
        let height = |d: &Drive, i: usize| {
            let project = d.app.backend.document().unwrap().project();
            project.symbol(ids[i].1).unwrap().placement.origin.y
        };
        d.app.run_command(&ctx, "edit.step_back", None);
        assert_eq!(height(&d, 0), 60.0, "nothing above it");
        d.app.run_command(&ctx, "edit.step_on", None);
        assert_eq!((height(&d, 0), height(&d, 1)), (100.0, 60.0));
        d.app.run(&ctx, Action::Undo);
        assert_eq!((height(&d, 0), height(&d, 1)), (60.0, 100.0));
    }
}
