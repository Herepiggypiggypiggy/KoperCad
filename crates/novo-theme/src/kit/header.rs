//! Panel header: title on the left, actions on the right, a hairline below.
//! One look for docked and floating panels (window framework v2 builds on it).

use egui::{Align, Layout, Response, RichText, Sense, Ui, Vec2};

use crate::{Palette, fonts, space};

/// Draws the header across the available width. `add_actions` runs right to
/// left, so the first widget it adds is the rightmost (the close button).
pub fn panel_header(ui: &mut Ui, title: &str, add_actions: impl FnOnce(&mut Ui)) -> Response {
    let p = Palette::of(ui);
    let height = ui.spacing().interact_size.y + space::L;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let inner = rect.shrink2(Vec2::new(space::M, 0.0));
    // The actions are laid out first, at the right; the title gets what is
    // left, cut with an ellipsis, so a long title never runs under a button.
    let mut actions = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::right_to_left(Align::Center)),
    );
    add_actions(&mut actions);
    let used = actions.min_rect();
    let title_rect = egui::Rect::from_min_max(
        inner.left_top(),
        egui::pos2((used.left() - space::S).max(inner.left()), inner.bottom()),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(title_rect.intersect(ui.clip_rect()));
    child.add(
        egui::Label::new(
            RichText::new(title)
                .family(fonts::strong_family())
                .color(p.text_primary),
        )
        .truncate(),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, p.border_subtle),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_spans_the_width_and_has_one_height() {
        super::super::headless(crate::ThemeChoice::Dark, |ui| {
            let w = ui.available_width();
            let a = panel_header(ui, "Heat", |_| {});
            let b = panel_header(ui, "A very long title ".repeat(20).as_str(), |ui| {
                let _ = ui.button("x");
            });
            assert_eq!(a.rect.width(), w);
            assert_eq!(a.rect.height(), b.rect.height());
        });
    }
}
