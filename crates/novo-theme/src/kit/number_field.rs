//! NumberField: drag to change, type to set, Esc reverts, the unit sits
//! outside the editable text, an invalid value is outlined and says why.

use std::ops::RangeInclusive;

use egui::{Color32, DragValue, Frame, Margin, Response, RichText, Stroke, Ui, Widget};

use crate::{Palette, radius, space};

/// Why `value` is not acceptable for `range`, if it is not. The same words
/// are the outline's tooltip.
pub fn number_message(value: f64, range: &RangeInclusive<f64>, unit: &str) -> Option<String> {
    let unit = if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    };
    if !value.is_finite() {
        Some("Not a number".to_owned())
    } else if value < *range.start() {
        Some(format!("At least {}{unit}", range.start()))
    } else if value > *range.end() {
        Some(format!("At most {}{unit}", range.end()))
    } else {
        None
    }
}

/// A number with its unit: `ui.add(NumberField::new(&mut v).unit("mm"))`.
pub struct NumberField<'a> {
    value: &'a mut f64,
    unit: &'a str,
    range: RangeInclusive<f64>,
    step: f64,
    decimals: usize,
    width: f32,
    error: Option<String>,
}

impl<'a> NumberField<'a> {
    pub fn new(value: &'a mut f64) -> Self {
        Self {
            value,
            unit: "",
            range: f64::NEG_INFINITY..=f64::INFINITY,
            step: 0.1,
            decimals: 2,
            width: 96.0,
            error: None,
        }
    }

    /// The unit, shown after the number and never inside the text being edited.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// Smallest and largest accepted value, from the model.
    pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
        self.range = range;
        self
    }

    /// How much one point of dragging changes the value.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Most digits after the point that are shown.
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// A reason from the model that the value is not acceptable; it outlines
    /// the field and becomes its tooltip.
    pub fn error(mut self, error: Option<String>) -> Self {
        self.error = error;
        self
    }
}

impl Widget for NumberField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::of(ui);
        let message = self
            .error
            .clone()
            .or_else(|| number_message(*self.value, &self.range, self.unit));
        let outline = if message.is_some() {
            p.error
        } else {
            p.border_control
        };
        let height = ui.spacing().interact_size.y;
        let frame = Frame::new()
            .fill(p.sunken)
            .stroke(Stroke::new(1.0, outline))
            .corner_radius(radius::CONTROL)
            .inner_margin(Margin::symmetric(space::M as i8, 0));
        let inner = frame.show(ui, |ui| {
            ui.set_width(self.width);
            ui.set_min_height(height - 2.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                let widgets = &mut ui.visuals_mut().widgets;
                for w in [
                    &mut widgets.inactive,
                    &mut widgets.hovered,
                    &mut widgets.active,
                    &mut widgets.open,
                ] {
                    w.weak_bg_fill = Color32::TRANSPARENT;
                    w.bg_fill = Color32::TRANSPARENT;
                    w.bg_stroke = Stroke::NONE;
                }
                ui.style_mut().override_text_style = Some(egui::TextStyle::Monospace);
                let drag = ui.add(
                    DragValue::new(self.value)
                        .range(self.range.clone())
                        .clamp_existing_to_range(false)
                        .speed(self.step)
                        .max_decimals(self.decimals),
                );
                if !self.unit.is_empty() {
                    ui.label(RichText::new(self.unit).color(p.text_secondary));
                }
                drag
            })
            .inner
        });
        let drag = inner.inner;
        let mut response = inner.response;
        if drag.changed() {
            response.mark_changed();
        }
        if drag.has_focus() || drag.dragged() {
            ui.painter().rect_stroke(
                response.rect,
                radius::CONTROL,
                Stroke::new(if p.high_contrast { 2.5 } else { 1.5 }, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        match message {
            Some(m) => response.on_hover_text(m),
            None => response,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_names_the_bound_that_was_broken_with_the_unit() {
        let r = 1.0..=10.0;
        assert_eq!(number_message(5.0, &r, "mm"), None);
        assert_eq!(number_message(1.0, &r, "mm"), None);
        assert_eq!(number_message(10.0, &r, "mm"), None);
        assert_eq!(
            number_message(0.5, &r, "mm").as_deref(),
            Some("At least 1 mm")
        );
        assert_eq!(number_message(11.0, &r, "").as_deref(), Some("At most 10"));
        assert!(number_message(f64::NAN, &r, "mm").is_some());
    }

    #[test]
    fn an_unbounded_field_accepts_any_finite_number() {
        let r = f64::NEG_INFINITY..=f64::INFINITY;
        assert_eq!(number_message(-1.0e9, &r, "A"), None);
        assert!(number_message(f64::INFINITY, &r, "A").is_some());
    }

    #[test]
    fn the_field_lays_out_and_leaves_the_value_alone_without_input() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            let mut v = 12.5;
            super::super::headless(theme, |ui| {
                let r = ui.add(NumberField::new(&mut v).unit("mm").range(0.0..=100.0));
                assert!(!r.changed());
                assert!(r.rect.width() >= 96.0);
            });
            assert_eq!(v, 12.5);
        }
    }
}
