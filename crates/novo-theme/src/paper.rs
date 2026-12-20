//! Colours of a sheet of paper in a preview: print preview, the report
//! designer, tile plans. Paper is white with dark ink in the dark theme and
//! in the light theme alike, so these do not follow the theme; everything
//! around the paper (outlines of a thumbnail, panels) uses [`crate::Palette`].
//! Naming them here keeps raw colour values out of the app crate
//! (docs/design/design-system.md section 2).

use egui::Color32;

/// The sheet.
pub const PAPER: Color32 = Color32::WHITE;
/// A sheet that is not a drawing (the tile plan's base): a hair off white.
pub const PAPER_TINT: Color32 = Color32::from_gray(250);
/// Ink: lines and text.
pub const INK: Color32 = Color32::BLACK;
/// Text drawn as a short grey stroke in a thumbnail.
pub const INK_FAINT: Color32 = Color32::from_gray(150);
/// The drop shadow under the sheet.
pub const SHADOW: Color32 = Color32::from_black_alpha(70);
/// The outline of a tile plan's sheet.
pub const SHEET_EDGE: Color32 = Color32::from_gray(90);
/// The printable box on the paper (drawn at 60 %).
pub const PRINTABLE_BOX: Color32 = Color32::from_rgb(120, 170, 230);
/// The printable box when the drawing is cut off.
pub const CUT_OFF: Color32 = Color32::from_rgb(220, 120, 30);
/// A tile of a tile plan: fill (drawn at 18 %), outline and number.
pub const TILE_FILL: Color32 = Color32::from_rgb(120, 170, 230);
pub const TILE_EDGE: Color32 = Color32::from_rgb(70, 120, 200);
pub const TILE_TEXT: Color32 = Color32::from_rgb(40, 80, 150);

/// A drawing colour (red, green, blue, alpha, not premultiplied) as an egui colour.
pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32) / 255.0
    }

    #[test]
    fn ink_is_dark_on_a_light_sheet() {
        assert!(lum(PAPER) > 0.95);
        assert!(lum(PAPER_TINT) > 0.95);
        assert!(lum(INK) < 0.05);
        assert!(lum(TILE_TEXT) < 0.4 && lum(TILE_EDGE) < 0.5);
    }

    #[test]
    fn rgba_keeps_the_channels() {
        let c = rgba(10, 20, 30, 255);
        assert_eq!((c.r(), c.g(), c.b(), c.a()), (10, 20, 30, 255));
    }
}
