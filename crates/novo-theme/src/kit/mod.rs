//! The UI kit: the one set of controls every KoperCAD panel is built from
//! (readiness plan section 5.1, milestone M1).
//!
//! | Need | Use |
//! | --- | --- |
//! | A number | [`NumberField`] |
//! | 2 to 4 choices | [`segmented`](crate::widgets::segmented) |
//! | 5 or more choices | [`dropdown`] |
//! | On or off, takes effect at once | [`switch`] |
//! | Inclusion in a list or set | `egui::Checkbox`, in lists and tables only |
//! | A range over time or a display level | `egui::Slider`, never an engineering value |
//! | The main action of a window | [`primary_button`](crate::widgets::primary_button) |
//! | Where a value came from | [`provenance_pill`] |
//! | A labelled value | [`PropertyRow`] |
//! | Many records | [`table`](crate::table) |
//! | Right-click actions | [`menu`] / [`context_menu`] |
//! | A panel's top line | [`panel_header`] |
//! | A tooltip with a key and a picture | [`Tooltip`] |
//! | The steps of a suite window | [`step_bar`] |
//! | A starting point to pick, with a picture | [`PresetCard`] in a [`card_grid`] |
//! | A section of a simulation panel | [`sim_section`] |
//! | The Run section of a simulation panel | [`sim_run_bar`] |
//!
//! The gallery window (`view.ui_kit_gallery`, Ctrl K "UI kit gallery") shows
//! every component in both themes, and the lint test in `novo-app`
//! (`ui_kit_lint`) reports code that builds these by hand instead.

mod dropdown;
mod header;
mod menu;
mod number_field;
mod pill;
mod preset_card;
mod property_row;
mod sim_run;
mod sim_section;
mod step_bar;
mod switch;
mod tab_fit;
mod tooltip;

pub use dropdown::{
    SEARCH_FROM, dropdown, dropdown_clipped, dropdown_entry_rects, dropdown_of, dropdown_of_sized,
    dropdown_order, dropdown_sized,
};
pub use header::panel_header;
pub use menu::{MAX_ROWS, MenuRow, context_menu, menu, overflow_start};
pub use number_field::{
    DragUi, NumberField, count_field, integer_field, integer_field_sized, number_committed,
    number_message,
};
pub use pill::{Provenance, provenance_pill};
pub use preset_card::{CARD_SIZE, PICTURE_HEIGHT, PresetCard, card_columns, card_grid};
pub use property_row::{LABEL_WIDTH, PropertyRow};
pub use sim_run::{SimQuality, SimRunOut, SimRunState, sim_run_bar};
pub use sim_section::{SimSection, sim_section};
pub use step_bar::{SUITE_STEPS, step_bar};
pub use switch::switch;
pub use tab_fit::{TabFit, tab_fit};
pub use tooltip::{MAX_WIDTH, PICTURE, Picture, Tooltip, pictures};

/// Runs `add` in a fresh headless frame in the given theme; used by the
/// component tests.
#[cfg(test)]
pub(crate) fn headless(
    theme: crate::ThemeChoice,
    mut add: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let ctx = egui::Context::default();
    crate::apply_with(&ctx, theme, crate::Density::ALL[0]);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| add(ui));
    out.textures_delta.clear();
    out
}
