//! Small helpers so the dialogs share one look: captioned sections, a setting with its help and a segmented
//! choice, and one primary "Done" button (docs/design/direction.md §6).

use eframe::egui;
use novo_theme::widgets;

/// A caption-caps section label with space above it (less for the first).
pub(super) fn section(ui: &mut egui::Ui, text: &str, first: bool) {
    ui.add_space(if first { 4.0 } else { 14.0 });
    widgets::section_label(ui, text);
    ui.add_space(4.0);
}

/// A small, quiet, wrapping line of help.
pub(super) fn hint(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .size(egui::TextStyle::Small.resolve(ui.style()).size.max(12.0))
                .weak(),
        )
        .wrap(),
    )
}

/// Explanation of a form: it lives behind the "?" of the window, never in the body.
pub(super) fn note(ui: &mut egui::Ui, text: &str) {
    super::window_help::note(ui, text);
}

/// A "?" that opens the explanation in a popup: long help stays out of the window body.
pub(super) fn help(ui: &mut egui::Ui, text: &str) {
    widgets::help_mark(ui, text);
}

/// A short label with its explanation behind a "?" on the same row.
pub(super) fn explained(ui: &mut egui::Ui, label: &str, text: &str) {
    widgets::labeled_help(ui, label, text);
}

/// A setting's name with its help behind a "?".
pub(super) fn setting(ui: &mut egui::Ui, label: &str, help: &str) {
    widgets::labeled_help(ui, label, help);
    ui.add_space(4.0);
}

/// One setting with its choices as a segmented control.
pub(super) fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    help: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    setting(ui, label, help);
    let mut index = options.iter().position(|(v, _)| v == value).unwrap_or(0);
    let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
    if widgets::segmented(ui, &mut index, &labels) {
        *value = options[index].0;
    }
    ui.add_space(8.0);
}

/// A plain button that overwrites something the person typed. With
/// `needs_confirm` the first click only asks ("`ask`", Replace / Cancel);
/// true when the overwrite is confirmed (or needs no asking).
pub(super) fn confirm_button(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    ask: &str,
    needs_confirm: bool,
) -> bool {
    let key = ui.id().with(id);
    let armed = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) && needs_confirm;
    if !armed {
        if novo_theme::widgets::ghost_button(ui, label).clicked() {
            if !needs_confirm {
                return true;
            }
            ui.data_mut(|d| d.insert_temp(key, true));
        }
        return false;
    }
    ui.label(ask);
    let yes = novo_theme::widgets::danger_button(ui, "Replace").clicked();
    let cancel = novo_theme::widgets::ghost_button(ui, "Cancel").clicked();
    if yes || cancel {
        ui.data_mut(|d| d.insert_temp(key, false));
    }
    yes
}

/// The primary "Done" button at the right under the dialog; true when
/// clicked.
pub(super) fn done(ui: &mut egui::Ui) -> bool {
    ui.add_space(8.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        widgets::primary_button(ui, "Done").clicked()
    })
    .inner
}

/// A one-line text box that already has the keyboard in the frame it is clicked in. A box that
/// is focused only after it is drawn ignores the text of that frame, so a fast typist (or a
/// robot) that clicks and types in one batch lost the first character: "480 ms" became "80 ms"
/// in a safety record. `id_salt` names the box.
pub(super) fn click_typed_box(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    text: &mut String,
    width: f32,
) -> egui::Response {
    let key = {
        use std::hash::Hasher;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        id_salt.hash(&mut h);
        h.finish()
    };
    let id = ui.id().with(key);
    let at = ui.next_widget_position();
    let rect = egui::Rect::from_min_size(at, egui::vec2(width, ui.spacing().interact_size.y));
    let clicked_here = ui.input(|i| {
        i.pointer.any_released() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
    });
    if clicked_here {
        ui.memory_mut(|m| m.request_focus(id));
    }
    ui.add(egui::TextEdit::singleline(text).id(id).desired_width(width))
}
