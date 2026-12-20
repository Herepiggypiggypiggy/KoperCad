//! Interruption points and PE terminals in the app: the commands behind the
//! context-menu rows and the override diamond on PE terminals set by hand
//! (novo-terminals, novo-xref; WS-10, WS-11).

use novo_canvas::model::item_id;
use novo_canvas::{Mark, MarkKind};
use novo_core::{AnyId, PageId, SymbolId, SymbolRole};

use super::{Level, NovoApp};

impl NovoApp {
    /// Interruption points among the selected symbols.
    fn selected_interruptions(&self) -> Vec<SymbolId> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        self.selection()
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .filter(|&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::Interruption { .. }))
            })
            .collect()
    }

    /// "Number automatically": renumbers the selected interruption points,
    /// or every point in the project when none is selected. A pair keeps
    /// one name. One undo step.
    pub(super) fn renumber_interruptions(&mut self) {
        let picked = self.selected_interruptions();
        let selection = self.selection();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        // Selected feeds are numbered L1, L2, L3 instead.
        let feeds: Vec<SymbolId> = selection
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .filter(|&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
            })
            .collect();
        if picked.is_empty() && !feeds.is_empty() {
            match doc.transact("Number feeds", |tx| {
                novo_editor::potential::renumber_feeds(tx, &feeds)
            }) {
                Ok((0, _)) => self.message(Level::Info, "Feeds are already in order"),
                Ok((n, changes)) => {
                    self.changed_outside_canvas(&changes);
                    self.message(Level::Info, format!("Numbered {n} feeds L1, L2, ..."));
                }
                Err(e) => self.refuse(Level::Error, format!("Number feeds: {e}")),
            }
            return;
        }
        let result = doc.transact("Number interruption points", |tx| {
            novo_xref::renumber_interruptions(tx, &picked)
        });
        match result {
            Ok((0, _)) => self.message(Level::Info, "Interruption points are already in order"),
            Ok((n, changes)) => {
                self.changed_outside_canvas(&changes);
                let what = if n == 1 { "point" } else { "points" };
                self.message(Level::Info, format!("Numbered {n} interruption {what}"));
            }
            Err(e) => self.refuse(Level::Error, format!("Number interruption points: {e}")),
        }
    }

    /// "Number feeds" (Shift+N, right-click a feed): the selected feeds are
    /// named L1, L2, L3, then PE, and N before PE when there are five. One
    /// undo step.
    pub(super) fn number_feeds(&mut self) {
        let selection = self.selection();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let feeds: Vec<SymbolId> = selection
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(s),
                _ => None,
            })
            .filter(|&s| {
                doc.project()
                    .symbol(s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
            })
            .collect();
        if feeds.is_empty() {
            self.refuse(Level::Info, "Select the feeds to number first");
            return;
        }
        let Some(result) = self.with_editor(|editor, doc| editor.number_feeds(doc, &feeds)) else {
            return;
        };
        match result {
            Ok(0) => self.message(Level::Info, "Feeds are already numbered"),
            Ok(n) => self.message(Level::Info, format!("Numbered {n} feeds")),
            Err(e) => self.refuse(Level::Error, format!("Number feeds: {e}")),
        }
    }

    /// The override diamond on each terminal of `page` whose PE state was
    /// chosen by hand; shown while Shift+O is held (DESIGN.md §5).
    pub(super) fn pe_override_marks(&self, page: PageId) -> Vec<Mark> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        project
            .terminals()
            .filter(|t| !t.pe_override.is_auto())
            .flat_map(|t| project.symbols_of_terminal(t.id))
            .filter(|s| s.page == page)
            .map(|s| {
                Mark::on(MarkKind::Override, item_id(AnyId::Symbol(s.id)))
                    .with_text("PE set by hand")
            })
            .collect()
    }
}
