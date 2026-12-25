//! `edit.snap_to_grid` (Edit > Snap to grid, or `snap` in the command field):
//! repairs a drawing whose symbols stand off the grid. Pins of such symbols
//! miss every wire and every facing pin by a fraction of a millimetre, so
//! auto-connect finds nothing and a wire between two of them gets a dog leg.

use super::{Level, NovoApp};

impl NovoApp {
    /// The selection, or the whole shown page when nothing is selected, put on
    /// the grid in one undo step.
    pub(super) fn snap_to_grid_command(&mut self) {
        let Some(page) = self.current_page else {
            self.message(Level::Info, "Open a drawing page first");
            return;
        };
        let selection = self.selection();
        let whole_page = selection.is_empty();
        let done =
            self.with_editor(|editor, doc| editor.snap_selection_to_grid(doc, page, &selection));
        let Some(done) = done else {
            return;
        };
        let scope = if whole_page { "page" } else { "selection" };
        if done.is_empty() {
            self.message(
                Level::Info,
                format!("Everything on the {scope} is on the grid"),
            );
            return;
        }
        let noun =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut parts = Vec::new();
        if done.symbols > 0 {
            parts.push(noun(done.symbols, "symbol", "symbols"));
        }
        if done.junctions > 0 {
            parts.push(noun(done.junctions, "junction", "junctions"));
        }
        if parts.is_empty() {
            parts.push(noun(done.wires, "wire", "wires"));
        }
        self.message(
            Level::Info,
            format!("Snapped {} to the grid", parts.join(" and ")),
        );
    }
}

impl NovoApp {
    /// Lines up or spreads out the selected symbols on the shown page.
    pub(super) fn align_command(&mut self, how: novo_editor::Align) {
        let Some(page) = self.current_page else {
            self.message(Level::Info, "Open a drawing page first");
            return;
        };
        let selection = self.selection();
        let done =
            self.with_editor(|editor, doc| editor.align_selection(doc, page, &selection, how));
        let text = match done.flatten() {
            None if done.is_none() => return,
            None => format!("Select at least {} symbols on this page", how.needs()),
            Some(0) => "They are already in line".to_owned(),
            Some(1) => "Moved 1 symbol".to_owned(),
            Some(n) => format!("Moved {n} symbols"),
        };
        self.message(Level::Info, text);
    }
}
