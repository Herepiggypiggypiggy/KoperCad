//! KoperCAD look and feel.
//!
//! One place for the app's themes (dark and light), its design tokens and
//! colour roles, the canvas palettes and the brand assets. The app shell
//! calls [`apply`] once at start-up; screens use the [`Palette`] roles and
//! the [`space`] and [`radius`] sizes by name instead of raw values.
//!
//! See `docs/design/design-system.md` for the spec and how screens use it.

pub mod addon_art;
pub mod brand;
pub mod canvas;
pub mod data;
mod density;
pub mod drawn;
pub mod emc;
pub mod fonts;
#[cfg(test)]
mod golden_tests;
pub mod heat;
pub mod icons;
pub mod kit;
pub mod metals;
mod metrics;
mod palette;
pub mod paper;
pub mod presentation;
mod style;
pub mod table;
pub mod tokens;
pub mod widgets;

pub use canvas::{
    CANVAS_DARK, CANVAS_HIGH_CONTRAST_DARK, CANVAS_HIGH_CONTRAST_LIGHT, CANVAS_LIGHT,
    CanvasPalette, POTENTIALS_DARK, POTENTIALS_HIGH_CONTRAST_DARK, POTENTIALS_HIGH_CONTRAST_LIGHT,
    POTENTIALS_LIGHT, PotentialPalette, canvas_palette, canvas_palette_for, potential_palette,
    potential_palette_for,
};
pub use density::{Density, Metrics, ThemeChoice};
pub use metrics::{dialog_width, icon_size, radius, space};
pub use palette::{Palette, high_contrast, is_dark, set_dark, set_high_contrast, ui_palette};
pub use style::{
    apply, apply_with, apply_with_fonts, set_density, set_density_for, set_theme, style, style_for,
    visuals, visuals_for,
};
