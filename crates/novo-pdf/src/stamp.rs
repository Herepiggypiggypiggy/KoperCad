//! The word across a page that says what the print is for: `DRAFT`, `FOR APPROVAL`.

use novo_canvas::text::ADVANCE_BOLD;
use novo_canvas::{Anchor, Color, Label};

use crate::DrawOp;

/// Pale enough to read every line and text over it, dark enough to survive a copier.
const INK: Color = Color::rgb(222, 222, 222);

/// `text` along the rising diagonal of a page of `size` mm, as large as fits. It is drawn first,
/// so the drawing lies over it.
pub(crate) fn op(text: &str, size: (f32, f32)) -> Option<DrawOp> {
    let text = text.trim();
    let (w, h) = size;
    if text.is_empty() || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let letters = text.chars().count() as f32;
    let height = (0.7 * w.hypot(h) / (letters * ADVANCE_BOLD)).min(0.25 * w.min(h));
    let mut label = Label::new((w / 2.0, h / 2.0), text, height);
    label.color = INK;
    label.anchor = Anchor::Center;
    label.rotation = -h.atan2(w);
    label.keep_color = true;
    label.bold = true;
    Some(DrawOp::Label(label))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_fits_the_page_whatever_its_length() {
        for (text, size) in [
            ("DRAFT", (420.0, 297.0)),
            ("FOR APPROVAL", (297.0, 210.0)),
            (
                "Not for construction, waiting for the customer",
                (210.0, 297.0),
            ),
        ] {
            let Some(DrawOp::Label(label)) = op(text, size) else {
                panic!("{text} has a stamp");
            };
            let long = label.text.chars().count() as f32 * label.height * ADVANCE_BOLD;
            let (sin, cos) = label.rotation.sin_cos();
            assert!(
                long * cos + label.height * sin.abs() <= size.0,
                "{text} is too wide"
            );
            assert!(
                long * sin.abs() + label.height * cos <= size.1,
                "{text} is too high"
            );
            assert!(label.rotation < 0.0, "it rises to the right");
        }
        assert!(op("  ", (420.0, 297.0)).is_none());
    }
}
