//! Preset card and card grid: every "pick a starting point" choice in the suites.
//! The top of a card is a picture of what you get, drawn by the caller from the
//! preset itself (never a stored bitmap), below it a title, one line of purpose
//! and a few facts. One click selects, a double click or Enter uses it, arrow
//! keys move.

use egui::{
    CornerRadius, Key, Painter, Rect, Response, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
    WidgetType,
};

use super::{Provenance, provenance_pill};
use crate::{Palette, radius, space};

/// The size of a card in points.
pub const CARD_SIZE: Vec2 = Vec2::new(232.0, 168.0);
/// The height of the picture at the top of a card.
pub const PICTURE_HEIGHT: f32 = 104.0;

/// What a card says about one preset.
pub struct PresetCard<'a> {
    title: &'a str,
    purpose: &'a str,
    facts: &'a [String],
    estimated: bool,
    selected: bool,
}

impl<'a> PresetCard<'a> {
    pub fn new(title: &'a str, purpose: &'a str) -> Self {
        Self {
            title,
            purpose,
            facts: &[],
            estimated: false,
            selected: false,
        }
    }

    /// Up to three short facts ("11 machines", "4 rooms").
    pub fn facts(mut self, facts: &'a [String]) -> Self {
        self.facts = facts;
        self
    }

    /// Marks figures that are planning estimates.
    pub fn estimated(mut self, estimated: bool) -> Self {
        self.estimated = estimated;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Draws the card; `picture` paints inside the rectangle it is given (the
    /// painter is clipped to it).
    pub fn show(self, ui: &mut Ui, picture: impl FnOnce(&Painter, Rect)) -> Response {
        let p = Palette::of(ui);
        let (rect, response) = ui.allocate_exact_size(CARD_SIZE, Sense::click());
        let (title, selected) = (self.title, self.selected);
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, title));
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let rounding = CornerRadius::same(radius::SURFACE);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, rounding, p.raised);
        let art = Rect::from_min_size(rect.min, Vec2::new(rect.width(), PICTURE_HEIGHT));
        painter.rect_filled(art.shrink(1.0), rounding, p.sunken);
        picture(&ui.painter_at(art.shrink(space::M)), art.shrink(space::M));
        let width = rect.width() - 2.0 * space::L;
        let line = |text: &str, size: f32, colour: egui::Color32, y: f32| {
            let mut job = egui::text::LayoutJob::simple_singleline(
                text.to_owned(),
                egui::FontId::proportional(size),
                colour,
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(width);
            let galley = ui.painter().layout_job(job);
            painter.galley(egui::pos2(rect.left() + space::L, y), galley, colour);
        };
        line(title, 13.0, p.text_strong, art.bottom() + space::M);
        line(
            self.purpose,
            11.0,
            p.text_secondary,
            art.bottom() + space::M + 18.0,
        );
        let facts = self
            .facts
            .iter()
            .take(3)
            .map(String::as_str)
            .collect::<Vec<_>>();
        line(
            &facts.join(" \u{b7} "),
            11.0,
            p.text_tertiary,
            art.bottom() + space::M + 34.0,
        );
        if self.estimated {
            let corner = Rect::from_min_size(
                egui::pos2(rect.right() - 72.0, rect.top() + space::M),
                Vec2::new(68.0, 16.0),
            );
            let mut child = ui.new_child(UiBuilder::new().max_rect(corner));
            provenance_pill(&mut child, Provenance::Estimate, "planning values");
        }
        let stroke = if selected {
            Stroke::new(2.0, p.accent)
        } else if response.hovered() || response.has_focus() {
            Stroke::new(1.0, p.border_strong)
        } else {
            Stroke::new(1.0, p.border_subtle)
        };
        painter.rect_stroke(rect, rounding, stroke, egui::StrokeKind::Inside);
        response
    }
}

/// How many cards fit side by side in `width` points (at least one).
pub fn card_columns(width: f32) -> usize {
    (((width + space::L) / (CARD_SIZE.x + space::L)).floor() as usize).max(1)
}

/// Where an arrow key moves the selection; stays inside the grid.
fn moved(selected: usize, count: usize, columns: usize, key: Key) -> usize {
    let last = count.saturating_sub(1);
    match key {
        Key::ArrowLeft => selected.saturating_sub(1),
        Key::ArrowRight => (selected + 1).min(last),
        Key::ArrowUp => selected.checked_sub(columns).unwrap_or(selected),
        Key::ArrowDown if selected + columns <= last => selected + columns,
        _ => selected,
    }
}

/// Lays `count` cards out in as many columns as fit. `card` draws card `i` (told
/// whether it is selected) and returns its response. Returns the card to use
/// (double click or Enter).
pub fn card_grid(
    ui: &mut Ui,
    count: usize,
    selected: &mut usize,
    mut card: impl FnMut(&mut Ui, usize, bool) -> Response,
) -> Option<usize> {
    let columns = card_columns(ui.available_width());
    let mut used = None;
    let mut focused = false;
    ui.spacing_mut().item_spacing = Vec2::splat(space::L);
    for row in 0..count.div_ceil(columns) {
        ui.horizontal(|ui| {
            for i in row * columns..count.min((row + 1) * columns) {
                let r = card(ui, i, i == *selected);
                if r.clicked() {
                    *selected = i;
                    r.request_focus();
                }
                if r.double_clicked() {
                    used = Some(i);
                }
                focused |= r.has_focus();
            }
        });
    }
    // Keys count only while a card has the focus, so typing elsewhere is left alone.
    if focused {
        for key in [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
        ] {
            if ui.input(|i| i.key_pressed(key)) {
                *selected = moved(*selected, count, columns, key);
            }
        }
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            used = Some(*selected);
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_follow_the_width_and_arrows_stay_in_the_grid() {
        assert_eq!(card_columns(100.0), 1);
        assert_eq!(card_columns(CARD_SIZE.x * 3.0 + space::L * 2.0), 3);
        assert_eq!(moved(0, 7, 3, Key::ArrowLeft), 0);
        assert_eq!(moved(6, 7, 3, Key::ArrowRight), 6);
        assert_eq!(moved(4, 7, 3, Key::ArrowUp), 1);
        assert_eq!(moved(1, 7, 3, Key::ArrowUp), 1);
        assert_eq!(moved(4, 7, 3, Key::ArrowDown), 4);
        assert_eq!(moved(3, 7, 3, Key::ArrowDown), 6);
    }

    #[test]
    fn a_card_takes_its_size_and_draws_its_picture_in_both_themes() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            let mut drawn = false;
            let facts = ["4 rooms".to_owned()];
            super::super::headless(theme, |ui| {
                let r = PresetCard::new("A very long title that has to be cut off", "Purpose")
                    .facts(&facts)
                    .estimated(true)
                    .show(ui, |_, rect| {
                        drawn = rect.height() < PICTURE_HEIGHT;
                    });
                assert_eq!(r.rect.size(), CARD_SIZE);
            });
            assert!(drawn);
        }
    }
}
