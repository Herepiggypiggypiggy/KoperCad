//! Anchors for single text fields in panels that draw without the app in hand
//! (the Inspector rows, the Wire panel rows). A row notes its rectangle here
//! while it draws; the frame hands the notes to `NovoApp::anchor`, so a QA walk
//! or a lesson can click the field and type into it (W-ANCH).

use eframe::egui;

use super::NovoApp;

fn key() -> egui::Id {
    egui::Id::new("field_anchor_notes")
}

/// Notes that `id` is on screen at `rect` this frame.
pub(super) fn note(ctx: &egui::Context, id: &'static str, rect: egui::Rect) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(&'static str, egui::Rect)>>(key())
            .push((id, rect));
    });
}

impl NovoApp {
    /// Registers what the panels noted since the last call.
    pub(super) fn flush_field_anchors(&mut self, ctx: &egui::Context) {
        let notes = ctx
            .data_mut(|d| d.remove_temp::<Vec<(&'static str, egui::Rect)>>(key()))
            .unwrap_or_default();
        for (id, rect) in notes {
            let label = super::learn::labels::anchor_label(id).unwrap_or(id);
            self.anchor(id, rect, label);
        }
    }
}
