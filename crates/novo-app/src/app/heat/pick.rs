//! A choice among named values through the UI kit's dropdown or segmented
//! control, so the heat panels do not build `ComboBox` or radio buttons by hand.

use eframe::egui;

/// A dropdown over `items` (value and label) writing the choice to `current`.
/// Returns whether it changed.
pub(in crate::app) fn pick<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let labels: Vec<&str> = items.iter().map(|(_, l)| *l).collect();
    let mut index = items.iter().position(|(v, _)| v == current).unwrap_or(0);
    let changed = novo_theme::kit::dropdown_sized(ui, id, &mut index, &labels, 96.0).1;
    if changed && let Some((v, _)) = items.get(index) {
        *current = *v;
    }
    changed
}

/// Two to four exclusive choices as a segmented control. Returns whether it changed.
pub(in crate::app) fn segment<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    items: &[(T, &str)],
) -> bool {
    let labels: Vec<&str> = items.iter().map(|(_, l)| *l).collect();
    let mut index = items.iter().position(|(v, _)| v == current).unwrap_or(0);
    let changed = novo_theme::widgets::segmented(ui, &mut index, &labels);
    if changed && let Some((v, _)) = items.get(index) {
        *current = *v;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    #[test]
    fn a_missing_current_shows_the_first_item_and_changes_nothing() {
        let ctx = egui::Context::default();
        let mut v = 9;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            assert!(!pick(ui, "t", &mut v, &[(1, "one"), (2, "two")]));
            assert!(!segment(ui, &mut v, &[(1, "one"), (2, "two")]));
        });
        out.textures_delta.clear();
        assert_eq!(v, 9);
    }
}
