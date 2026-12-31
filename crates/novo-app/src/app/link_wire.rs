//! A long wire as two links and back: the `wire.cut` and `wire.join` commands. The work is
//! `novo_editor::link_wire`.
//!
//! Where the user finds it: right-click a wire > Cut into two links, right-click one of the
//! links > Join into one wire, or Ctrl+K "cut wire" and "join links".

use novo_core::AnyId;
use novo_editor::link_wire;

use super::{Level, NovoApp};

impl NovoApp {
    pub(super) fn cut_wires(&mut self) {
        let wires: Vec<_> = self
            .selection_or_picked_wire()
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(w),
                _ => None,
            })
            .collect();
        if wires.is_empty() {
            self.message(Level::Info, "Select a wire first");
            return;
        }
        let Some(catalog) = self.canvas.schematic_ref().map(|v| &v.editor.catalog) else {
            return;
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Cut into two links", |tx| {
            link_wire::cut(tx, catalog, &wires)
        }) {
            Ok((pairs, changes)) => {
                self.changed_outside_canvas(&changes);
                let points: Vec<AnyId> = pairs
                    .iter()
                    .flat_map(|(_, pair)| pair.iter().map(|&s| s.into()))
                    .collect();
                if let Some(view) = self.canvas.schematic() {
                    view.select_ids(&points);
                }
                let names: Vec<&str> = pairs.iter().map(|(name, _)| name.as_str()).collect();
                self.message(
                    Level::Info,
                    format!("Still one connection, through {}", names.join(", ")),
                );
            }
            Err(e) => self.refuse(Level::Error, e.to_string()),
        }
    }

    pub(super) fn join_links(&mut self) {
        let points = self.selected_interruptions();
        if points.is_empty() {
            self.message(Level::Info, "Select an interruption point first");
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Join into one wire", |tx| link_wire::join(tx, &points)) {
            Ok((wires, changes)) => {
                self.changed_outside_canvas(&changes);
                let wires: Vec<AnyId> = wires.into_iter().map(Into::into).collect();
                if let Some(view) = self.canvas.schematic() {
                    view.select_ids(&wires);
                }
            }
            Err(e) => self.refuse(Level::Error, e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;
    use novo_core::{AnyId, Endpoint};

    #[test]
    fn a_wire_is_cut_and_joined_from_the_selection() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let top = d.place("coil", 60.0, 60.0);
        let bottom = d.place("coil", 60.0, 160.0);
        let page = d.app.current_page.unwrap();
        let doc = d.app.backend.document_mut().unwrap();
        for (id, _) in doc
            .project()
            .wires()
            .map(|w| (w.id, ()))
            .collect::<Vec<_>>()
        {
            doc.transact("clear", |tx| tx.remove(id)).unwrap();
        }
        let (wire, changes) = doc
            .transact("wire", |tx| {
                tx.connect_on(page, Endpoint::pin(top, 1), Endpoint::pin(bottom, 0))
            })
            .unwrap();
        d.app.changed_outside_canvas(&changes);
        d.frame();
        d.app.canvas.schematic().unwrap().select_ids(&[wire.into()]);
        d.frame();
        for id in ["wire.cut", "wire.join"] {
            assert!(crate::app::workbench::app_runs(id));
        }
        d.app.run_command(&ctx, "wire.cut", None);
        d.frame();
        let count = |d: &Drive| {
            let p = d.app.backend.document().unwrap().project();
            (p.symbols().count(), p.wires().count())
        };
        assert_eq!(count(&d), (4, 2), "{:?}", d.app.messages());
        assert_eq!(d.app.selection().len(), 2, "the two links are selected");
        d.app.run_command(&ctx, "wire.join", None);
        d.frame();
        assert_eq!(count(&d), (2, 1));
        assert!(matches!(d.app.selection().as_slice(), [AnyId::Wire(_)]));
    }
}
