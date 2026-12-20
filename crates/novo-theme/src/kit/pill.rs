//! Provenance pill: where a number came from. Neutral colour on purpose;
//! amber stays reserved for real warnings.

use egui::{Frame, Margin, Response, RichText, Stroke, Ui};

use crate::{Palette, radius, space};

/// Where a value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    /// A model result, not an exact one.
    Estimate,
    /// A default the program chose because nothing was given.
    Assumed,
    /// Read from the assigned part's data.
    FromPart,
    /// Entered from a measurement.
    Measured,
}

impl Provenance {
    pub const ALL: [Provenance; 4] = [
        Provenance::Estimate,
        Provenance::Assumed,
        Provenance::FromPart,
        Provenance::Measured,
    ];

    /// The word on the pill.
    pub const fn label(self) -> &'static str {
        match self {
            Provenance::Estimate => "estimate",
            Provenance::Assumed => "assumed",
            Provenance::FromPart => "from part",
            Provenance::Measured => "measured",
        }
    }

    /// One sentence for the tooltip.
    pub const fn meaning(self) -> &'static str {
        match self {
            Provenance::Estimate => "Calculated with a model; not an exact value.",
            Provenance::Assumed => "A default was used because no value was given.",
            Provenance::FromPart => "Taken from the data of the assigned part.",
            Provenance::Measured => "Entered from a measurement.",
        }
    }
}

/// The pill. `source` says exactly where the value came from ("Rittal TS 8
/// data sheet", "heat solver, Balanced"); it follows the meaning in the tooltip.
pub fn provenance_pill(ui: &mut Ui, kind: Provenance, source: &str) -> Response {
    let p = Palette::of(ui);
    let response = Frame::new()
        .fill(p.control)
        .stroke(Stroke::new(1.0, p.border_subtle))
        .corner_radius(radius::PILL)
        .inner_margin(Margin::symmetric(space::M as i8, 0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(kind.label())
                    .size(11.0)
                    .color(p.text_secondary),
            );
        })
        .response;
    let tip = if source.is_empty() {
        kind.meaning().to_owned()
    } else {
        format!("{}\n{source}", kind.meaning())
    };
    response.on_hover_text(tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_lowercase_label_and_a_meaning() {
        for k in Provenance::ALL {
            assert_eq!(k.label(), k.label().to_lowercase());
            assert!(k.meaning().ends_with('.'));
        }
    }

    #[test]
    fn the_pill_never_uses_the_warning_or_accent_colour() {
        for dark in [true, false] {
            let p = Palette::for_mode(dark);
            for c in [p.control, p.border_subtle, p.text_secondary] {
                assert_ne!(c, p.warning);
                assert_ne!(c, p.accent);
            }
        }
    }

    #[test]
    fn the_pills_lay_out_in_both_themes() {
        for theme in [crate::ThemeChoice::Dark, crate::ThemeChoice::Light] {
            super::super::headless(theme, |ui| {
                for k in Provenance::ALL {
                    let r = provenance_pill(ui, k, "test");
                    assert!(r.rect.height() <= ui.spacing().interact_size.y + 2.0);
                }
            });
        }
    }
}
