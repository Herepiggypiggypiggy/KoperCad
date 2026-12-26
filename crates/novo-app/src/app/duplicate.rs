//! Ctrl+D in the app: smart duplicate (novo-workflow, WS-08; DESIGN §3).

use novo_core::Point;
use novo_workflow::duplicate::{TagMode, duplicate};

use super::{Level, NovoApp};

/// Gap between the selection and its copy, in grid steps.
const GAP_STEPS: f64 = 2.0;
/// How many grid steps further right a copy looks for a place clear of other devices.
const CLEAR_TRIES: u32 = 40;

impl NovoApp {
    /// Copies the selection to the right of itself with the next free tags,
    /// as one undo step, and selects the copy so Ctrl+D can be repeated.
    pub(super) fn duplicate_selection(&mut self) {
        let selection = self.selection();
        let Some(page) = self.current_page else {
            return;
        };
        let Some(view) = self.canvas.schematic_ref() else {
            return;
        };
        let (Some((width, _)), grid) = (view.selection_size(), view.editor.grid) else {
            self.message(Level::Info, "Select something to duplicate");
            return;
        };
        let catalog = &view.editor.catalog;
        let step = if grid > 0.0 { grid } else { 2.5 };
        let dx = ((width / step).ceil() + GAP_STEPS) * step;
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let place = |tx: &mut novo_core::Tx<'_>, dx: f64, avoid: bool| {
            let copy = duplicate(tx, &selection, page, Point::new(dx, 0.0), TagMode::NextFree)?;
            // The copy is on the grid even when its original was not.
            novo_editor::edit::snap_to_grid(tx, &copy.new_ids(), grid)?;
            // The copy keeps to the sheet like any placed symbol: not past the frame, not on
            // the title block (the whole edit is rolled back with the reason).
            let symbols: Vec<_> = copy
                .new_ids()
                .into_iter()
                .filter_map(|id| match id {
                    novo_core::AnyId::Symbol(s) => Some(s),
                    _ => None,
                })
                .collect();
            if let Some(why) = novo_editor::row::sheet_clash(tx.project(), catalog, page, &symbols)
            {
                return Err(novo_core::ModelError::Format(why));
            }
            if avoid
                && novo_editor::row::device_within(tx.project(), catalog, page, &symbols, step)
                    .is_some()
            {
                return Err(novo_core::ModelError::Format("on another device".into()));
            }
            Ok(copy)
        };
        // A copy does not land on another device: it moves on to the right until it is
        // clear. With no clear place on the sheet it goes where it always did.
        let free = (0..CLEAR_TRIES)
            .map(|k| dx + f64::from(k) * step)
            .find_map(|dx| doc.transact("Duplicate", |tx| place(tx, dx, true)).ok());
        let done = match free {
            Some(done) => Ok(done),
            None => doc.transact("Duplicate", |tx| place(tx, dx, false)),
        };
        match done {
            Ok((copy, changes)) => {
                self.changed_outside_canvas(&changes);
                if let Some(view) = self.canvas.schematic() {
                    view.select_ids(&copy.new_ids());
                }
            }
            Err(e) => {
                // The model's lead is for the log: the person reads the reason.
                let said = e.to_string();
                let why = said.strip_prefix("invalid project data: ").unwrap_or(&said);
                self.refuse(Level::Error, format!("Could not duplicate: {why}"));
            }
        }
    }
}
