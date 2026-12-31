//! Step bar: the four steps every suite window walks through (Start, Design,
//! Check, Deliver). Any step can be clicked at any time; nothing is locked.

use egui::{CornerRadius, Response, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType};

use crate::{Palette, radius, space};

/// The steps of a suite, in order.
pub const SUITE_STEPS: [&str; 4] = ["Start", "Design", "Check", "Deliver"];

const HEIGHT: f32 = 28.0;
const DOT: f32 = 18.0;

fn step(ui: &mut Ui, number: usize, name: &str, on: bool, count: Option<usize>) -> Response {
    let p = Palette::of(ui);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let text = match count {
        Some(n) if n > 0 => format!("{name} ({n})"),
        _ => name.to_owned(),
    };
    let galley = ui.painter().layout_no_wrap(
        text,
        font.clone(),
        if on { p.text_strong } else { p.text_secondary },
    );
    let size = Vec2::new(space::M * 3.0 + DOT + galley.size().x, HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, name));
    let rounding = CornerRadius::same(radius::CONTROL);
    if on {
        ui.painter().rect_filled(rect, rounding, p.accent_wash);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, rounding, p.hover);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(2.0, p.border_strong),
            egui::StrokeKind::Inside,
        );
    }
    let centre = egui::pos2(rect.left() + space::M + DOT / 2.0, rect.center().y);
    let (fill, ink) = if on {
        (p.accent, p.on_accent)
    } else {
        (p.control, p.text_secondary)
    };
    ui.painter().circle_filled(centre, DOT / 2.0, fill);
    ui.painter().text(
        centre,
        egui::Align2::CENTER_CENTER,
        number.to_string(),
        egui::FontId::proportional(11.0),
        ink,
    );
    ui.painter().galley(
        egui::pos2(
            centre.x + DOT / 2.0 + space::M,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        p.text_primary,
    );
    response
}

/// Draws the step bar. `counts` puts a number after a step's name (findings on
/// Check, say); it may be shorter than `steps`. Returns true when the step changed.
pub fn step_bar(
    ui: &mut Ui,
    steps: &[&str],
    current: &mut usize,
    counts: &[Option<usize>],
) -> bool {
    let before = *current;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::M;
        for (i, name) in steps.iter().enumerate() {
            let count = counts.get(i).copied().flatten();
            if step(ui, i + 1, name, i == *current, count).clicked() {
                *current = i;
            }
        }
    });
    before != *current
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_bar_without_input_keeps_its_step_in_both_themes() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            let mut current = 2;
            super::super::headless(theme, |ui| {
                assert!(!step_bar(
                    ui,
                    &SUITE_STEPS,
                    &mut current,
                    &[None, None, Some(3)]
                ));
            });
            assert_eq!(current, 2);
        }
    }
}
