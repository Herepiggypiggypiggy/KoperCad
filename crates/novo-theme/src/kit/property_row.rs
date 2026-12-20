//! PropertyRow: a label column on the left with a fixed width per panel, the
//! control on the right, a provenance pill at the end.

use egui::{Align, Label, Layout, Sense, Ui, Vec2};

use super::pill::{Provenance, provenance_pill};
use crate::{Palette, space};

/// Default label column width. A panel that needs another width passes it to
/// every row of the panel, so the controls line up.
pub const LABEL_WIDTH: f32 = 120.0;

/// One labelled value.
///
/// ```ignore
/// PropertyRow::new("Width")
///     .pill(Provenance::FromPart, "TS 8 data sheet")
///     .show(ui, |ui| ui.add(NumberField::new(&mut w).unit("mm")));
/// ```
pub struct PropertyRow<'a> {
    label: &'a str,
    label_width: f32,
    pill: Option<(Provenance, &'a str)>,
}

impl<'a> PropertyRow<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            label_width: LABEL_WIDTH,
            pill: None,
        }
    }

    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = width;
        self
    }

    pub fn pill(mut self, kind: Provenance, source: &'a str) -> Self {
        self.pill = Some((kind, source));
        self
    }

    pub fn show<R>(self, ui: &mut Ui, add_control: impl FnOnce(&mut Ui) -> R) -> R {
        let p = Palette::of(ui);
        let height = ui.spacing().interact_size.y;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            // The label cell is exactly `label_width` wide whatever the text
            // is; a label that does not fit ends in an ellipsis and the full
            // text is in the tooltip.
            let (rect, cell) =
                ui.allocate_exact_size(Vec2::new(self.label_width, height), Sense::hover());
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            let label = child.add(
                Label::new(egui::RichText::new(self.label).color(p.text_secondary)).truncate(),
            );
            if label.rect.width() >= self.label_width - 0.5 {
                cell.on_hover_text(self.label);
            }
            let out = add_control(ui);
            if let Some((kind, source)) = self.pill {
                provenance_pill(ui, kind, source);
            }
            out
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_of_different_rows_start_at_the_same_x() {
        super::super::headless(crate::ThemeChoice::Dark, |ui| {
            let mut xs = Vec::new();
            for label in ["W", "A much longer label than the column holds", "Depth"] {
                PropertyRow::new(label).show(ui, |ui| {
                    xs.push(ui.label("value").rect.left());
                });
            }
            assert!(xs.windows(2).all(|w| (w[0] - w[1]).abs() < 0.5), "{xs:?}");
        });
    }

    #[test]
    fn a_custom_label_width_moves_the_control() {
        super::super::headless(crate::ThemeChoice::Light, |ui| {
            let mut a = 0.0;
            let mut b = 0.0;
            PropertyRow::new("x").show(ui, |ui| a = ui.label("v").rect.left());
            PropertyRow::new("x")
                .label_width(200.0)
                .show(ui, |ui| b = ui.label("v").rect.left());
            assert!((b - a - 80.0).abs() < 0.5);
        });
    }
}
