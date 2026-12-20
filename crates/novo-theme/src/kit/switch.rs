//! Switch: a setting that is on or off and takes effect at once.

use egui::{CornerRadius, Rect, Response, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType};

use crate::{Palette, radius, space};

const TRACK: Vec2 = Vec2::new(28.0, 16.0);

/// A labelled switch. Returns the response; `changed()` is true when it was
/// toggled this frame.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let p = Palette::of(ui);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, p.text_primary);
    let height = ui.spacing().interact_size.y.max(TRACK.y);
    let gap = if label.is_empty() { 0.0 } else { space::M };
    let size = Vec2::new(TRACK.x + gap + galley.size().x, height);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let value = *on;
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, value, label));
    let track = Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - TRACK.y / 2.0),
        TRACK,
    );
    let rounding = CornerRadius::same(radius::PILL);
    let (fill, outline, thumb) = if value {
        (p.accent, p.accent, p.on_accent)
    } else {
        (p.control, p.border_control, p.text_secondary)
    };
    ui.painter().rect(
        track,
        rounding,
        fill,
        Stroke::new(1.0, outline),
        egui::StrokeKind::Inside,
    );
    let travel = TRACK.x - TRACK.y;
    let x = track.left() + TRACK.y / 2.0 + if value { travel } else { 0.0 };
    ui.painter()
        .circle_filled(egui::pos2(x, track.center().y), TRACK.y / 2.0 - 3.0, thumb);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            track.expand(1.0),
            rounding,
            Stroke::new(
                if response.has_focus() { 2.0 } else { 1.0 },
                p.border_strong,
            ),
            egui::StrokeKind::Outside,
        );
    }
    if !label.is_empty() {
        ui.painter().galley(
            egui::pos2(
                rect.left() + TRACK.x + gap,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            p.text_primary,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_is_as_wide_as_its_track_and_label_and_leaves_the_value() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            let mut on = true;
            super::super::headless(theme, |ui| {
                let bare = switch(ui, &mut on, "");
                assert_eq!(bare.rect.width(), TRACK.x);
                let labelled = switch(ui, &mut on, "Auto");
                assert!(labelled.rect.width() > TRACK.x);
                assert!(!labelled.changed());
            });
            assert!(on);
        }
    }
}
