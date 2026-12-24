//! Frame hooks: changes outside the canvas, jumps, marks, Space pan.

use eframe::egui;
use novo_canvas::SelectOp;
use novo_canvas::model::item_id;
use novo_core::{AnyId, ChangeSet};

use novo_workflow::palette::Mode;
use novo_xref::Place;

use crate::app::NovoApp;
use crate::app::workspace::Workspace;

impl NovoApp {
    /// Records a change made by the shell (not the canvas): the canvas and
    /// storage hear about it, and the shown page stays valid.
    pub(in crate::app) fn changed_outside_canvas(&mut self, changes: &ChangeSet) {
        if changes.is_empty() {
            return;
        }
        if let Some(doc) = self.backend.document() {
            self.canvas.document_changed(doc, changes);
            for parked in self.split.parked_canvases() {
                parked.document_changed(doc, changes);
            }
        }
        self.backend.record(changes);
        self.reports_heard(changes);
        self.sync_source_outputs(changes);
        self.sync_plc_address_texts(changes);
        self.fix_current_page();
    }

    /// Jumps to a place: opens its page, then selects and centres its
    /// symbol. `record` puts where we were in the back history.
    pub(in crate::app) fn jump(&mut self, to: Place, record: bool) {
        if record && let Some(here) = self.here() {
            self.wb.jump.nav.history.record(here);
        }
        self.show_page(to.page);
        self.wb.jump.pending = Some(to);
    }

    /// After the canvas showed its page: selects and centres a pending
    /// jump target, and lights up what the selection is linked to.
    pub(in crate::app) fn after_canvas_frame(&mut self) {
        if let Some(place) = self.wb.jump.pending
            && Some(place.page) == self.current_page
        {
            self.wb.jump.pending = None;
            if let (Some(symbol), Some(view)) = (place.symbol, self.canvas.schematic()) {
                let item = item_id(AnyId::Symbol(symbol));
                view.canvas.selection.clear();
                view.canvas.selection.apply([item], SelectOp::Replace);
                view.canvas.reveal([item]);
            }
        }
        if let Some((page, id)) = self.wb.jump.item
            && Some(page) == self.current_page
        {
            self.wb.jump.item = None;
            if let Some(view) = self.canvas.schematic() {
                let item = item_id(id);
                view.canvas.selection.clear();
                view.canvas.selection.apply([item], SelectOp::Replace);
                view.canvas.reveal([item]);
            }
        }
        if let Some((_, ids)) = self
            .wb
            .jump
            .items
            .take_if(|(p, _)| Some(*p) == self.current_page)
            && let Some(view) = self.canvas.schematic()
        {
            let items: Vec<_> = ids.iter().map(|&id| item_id(id)).collect();
            view.canvas.selection.clear();
            view.canvas
                .selection
                .apply(items.iter().copied(), SelectOp::Replace);
            view.canvas.reveal(items);
        }
        self.notes_after_canvas_frame();
        self.highlight_related();
    }

    /// Fills the canvas marks for the shown page before it draws: terminal
    /// proposals and problems. Shift+P hides them (the counters stay).
    pub(in crate::app) fn update_marks(&mut self) {
        let Some(page) = self.current_page else {
            return;
        };
        let mut list =
            crate::app::terminals::proposal_marks(&self.page_proposals(), self.wb.jump.proposal);
        list.extend(self.problem_marks(page));
        if self.wb.override_marks {
            list.extend(self.pe_override_marks(page));
        }
        list.extend(self.changes_marks(page));
        list.extend(self.commissioning_marks(page));
        list.extend(self.notes_marks(page));
        if self.wb.ghost_left_out {
            list.extend(self.left_out_marks(page));
        }
        let hidden = !self.wb.marks;
        // Cross references are printed drawing content: they go into the
        // page scene, like the tags, so the PDF shows them the same way.
        if crate::theme::set_part_numbers_default(!self.settings.part_numbers_off) {
            self.canvas.restyle();
        }
        let notes = self.xref_notes(page);
        if let Some(view) = self.canvas.schematic() {
            view.canvas.marks.list = list;
            view.canvas.marks.hidden = hidden;
            view.set_notes(notes);
        }
    }

    /// Space held and dragged more than 4 px pans the drawing with the
    /// pointer (DESIGN.md §4); a tap opens the field on release.
    pub(in crate::app) fn space_pan(&mut self, ctx: &egui::Context) {
        let Some(down) = self.wb.pointer.space_down else {
            self.wb.pointer.space_pan = None;
            return;
        };
        let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let from = match self.wb.pointer.space_pan {
            Some(from) => from,
            None if pointer.distance(down) > 4.0 => down,
            None => return,
        };
        let delta = pointer - from;
        let by = novo_canvas::Vec2::new(delta.x, delta.y);
        match self.workspace() {
            Workspace::Cabinet => self.cabinet.view.viewport.pan_by_screen(by),
            Workspace::Reports | Workspace::View3d => {}
            _ => {
                if let Some(view) = self.canvas.schematic() {
                    view.canvas.viewport.pan_by_screen(by);
                }
            }
        }
        self.wb.pointer.space_pan = Some(pointer);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        ctx.request_repaint();
    }

    /// Opens the field for a tapped Space once it is released.
    pub(in crate::app) fn space_released(&mut self, ctx: &egui::Context) {
        let Some(down) = self.wb.pointer.space_down else {
            return;
        };
        let (released, pointer) = ctx.input(|i| {
            let up = i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::Space,
                        pressed: false,
                        ..
                    }
                )
            });
            (up, i.pointer.latest_pos())
        });
        // A Space let go while another window had the keyboard sends no
        // release; it is no longer down either way.
        let held = ctx.input(|i| i.key_down(egui::Key::Space));
        if !released && held {
            return;
        }
        self.wb.pointer.space_down = None;
        let panned = self.wb.pointer.space_pan.take().is_some();
        let moved = pointer.map_or(0.0, |p| p.distance(down));
        if released && !panned && moved <= 4.0 {
            // At the cabinet a tap of Space ticks the wire in front of you.
            if !self.build_space() && !self.commissioning_space() {
                self.wb.field.open(Mode::All, pointer.or(Some(down)));
            }
        }
    }
}
