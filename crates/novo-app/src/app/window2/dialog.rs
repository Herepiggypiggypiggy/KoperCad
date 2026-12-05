//! Dialog rules: Enter confirms, Esc cancels, the button row is pinned at the
//! bottom with the primary action on the right.

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Answer {
    Confirm,
    Cancel,
}

/// What a key press means to a dialog. Enter confirms only when `enter_ok`
/// (false while a multi-line text field has focus); Esc always cancels.
pub(in crate::app) fn key_answer(enter: bool, escape: bool, enter_ok: bool) -> Option<Answer> {
    if escape {
        Some(Answer::Cancel)
    } else if enter && enter_ok {
        Some(Answer::Confirm)
    } else {
        None
    }
}

/// The pinned button row: secondary buttons then the primary at the far right.
/// Call it as the last thing in the dialog body, inside a bottom-up layout:
/// `ui.with_layout(Layout::bottom_up(Align::Min), |ui| buttons(ui, ...))`.
pub(in crate::app) fn buttons(ui: &mut egui::Ui, primary: &str, secondary: &str) -> Option<Answer> {
    let mut answer = None;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(primary).clicked() {
                answer = Some(Answer::Confirm);
            }
            if !secondary.is_empty() && ui.button(secondary).clicked() {
                answer = Some(Answer::Cancel);
            }
        });
    });
    answer
}

/// Read Enter and Esc from the context for the topmost dialog.
pub(in crate::app) fn keys(ctx: &egui::Context, enter_ok: bool) -> Option<Answer> {
    ctx.input(|i| {
        key_answer(
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
            enter_ok,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_cancels_enter_confirms() {
        assert_eq!(key_answer(false, true, true), Some(Answer::Cancel));
        assert_eq!(key_answer(true, false, true), Some(Answer::Confirm));
        assert_eq!(key_answer(false, false, true), None);
    }

    #[test]
    fn enter_is_ignored_in_a_multiline_field() {
        assert_eq!(key_answer(true, false, false), None);
        assert_eq!(key_answer(true, true, false), Some(Answer::Cancel));
    }
}
