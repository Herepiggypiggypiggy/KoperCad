//! Colours that come from data or from a drawing need, not from a palette
//! role: plot series, lamp tints, the ink on a coloured chip, the black and
//! white of overlays drawn on top of any picture, and colours given as bytes.
//! Panels name them here so the UI lint finds no colour literal in them.

use egui::Color32;

/// Series colours, muted and distinguishable on a dark plot.
pub const SERIES: [Color32; 8] = [
    Color32::from_rgb(0xC8, 0x8A, 0x5E),
    Color32::from_rgb(0x8F, 0xA8, 0xC8),
    Color32::from_rgb(0x7F, 0xB0, 0x86),
    Color32::from_rgb(0xD6, 0xA5, 0x5C),
    Color32::from_rgb(0xB6, 0x8F, 0xC8),
    Color32::from_rgb(0x6F, 0xB8, 0xB8),
    Color32::from_rgb(0xE0, 0x76, 0x6C),
    Color32::from_rgb(0xC8, 0xC2, 0x6E),
];

/// Dark ink for text on a light chip.
pub const TEXT_ON_LIGHT: Color32 = Color32::from_rgb(0x14, 0x14, 0x16);
/// Light ink for text on a dark chip.
pub const TEXT_ON_DARK: Color32 = Color32::WHITE;
/// Pure white and black for overlays that must show on any picture.
pub const OVERLAY_WHITE: Color32 = Color32::WHITE;
pub const OVERLAY_BLACK: Color32 = Color32::BLACK;
/// The red and the black lead of the Measure tool, as on a multimeter.
pub const PROBE_RED: Color32 = Color32::from_rgb(214, 48, 48);
pub const PROBE_BLACK: Color32 = Color32::from_rgb(40, 40, 46);
/// Neutral grey of something not classed.
pub const UNCLASSED: Color32 = Color32::from_gray(0x6B);

/// A colour given as three bytes.
pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// A colour given as three bytes with an alpha (not premultiplied).
pub fn rgba(c: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], alpha)
}

/// `colour` with another alpha (not premultiplied).
pub fn with_alpha(colour: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), alpha)
}

/// Black with an alpha, for shadows.
pub fn black_alpha(alpha: u8) -> Color32 {
    Color32::from_black_alpha(alpha)
}

/// The tint of a lamp by its colour name or IEC 60757 code; amber otherwise.
pub fn lamp_tint(name: Option<&str>) -> Color32 {
    match name {
        Some("red" | "rood" | "rd") => Color32::from_rgb(235, 70, 60),
        Some("green" | "groen" | "gn") => Color32::from_rgb(70, 200, 100),
        Some("blue" | "blauw" | "bu") => Color32::from_rgb(80, 140, 240),
        Some("white" | "wit" | "wh") => Color32::from_rgb(240, 240, 235),
        _ => Color32::from_rgb(250, 190, 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_and_alpha_keep_the_channels() {
        let c = rgba([10, 20, 30], 255);
        assert_eq!((c.r(), c.g(), c.b(), c.a()), (10, 20, 30, 255));
        assert_eq!(rgba([10, 20, 30], 40).a(), 40);
        assert_eq!(with_alpha(rgb([10, 20, 30]), 255), rgb([10, 20, 30]));
    }

    #[test]
    fn a_lamp_has_its_own_tint_and_unknown_names_are_amber() {
        assert_ne!(lamp_tint(Some("red")), lamp_tint(None));
        assert_eq!(lamp_tint(Some("rood")), lamp_tint(Some("red")));
        assert_eq!(lamp_tint(Some("pink")), lamp_tint(None));
    }
}
