//! A press on the lesson card is not a press "elsewhere": Next must not cancel the question or
//! close the command field that the next step goes on with.

use eframe::egui;

fn id() -> egui::Id {
    egui::Id::new("lesson_card_rect")
}

/// Remembers where the running lesson's card was drawn in this frame.
pub(crate) fn note(ctx: &egui::Context, card: egui::Rect) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(id(), (frame, card)));
}

/// Whether `at` is on the lesson card, as it was drawn in this frame or the one before.
pub(crate) fn on_card(ctx: &egui::Context, at: egui::Pos2) -> bool {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(u64, egui::Rect)>(id()))
        .is_some_and(|(drawn, card)| frame.saturating_sub(drawn) <= 1 && card.contains(at))
}
