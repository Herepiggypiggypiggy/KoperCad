//! The Cabinet header's Surface picker and cabinet-surface helpers. The
//! surface model itself lives in `novo_layout::surface_summary` (the project
//! tree uses it too); this file keeps the app-side pieces.

use novo_core::{DeviceTag, Project};
use novo_layout::model::{panel_enclosure, panel_of};
pub(in crate::app) use novo_layout::surface_summary::{
    SurfaceRow, SurfaceSummary, summarize, surface_layout,
};

/// The panels of a project: every location with pages, plus every enclosure,
/// each named by its location alone (no plant tag).
pub(in crate::app) fn panel_locations(project: &Project) -> Vec<DeviceTag> {
    let mut locations: Vec<DeviceTag> = project.panels().into_iter().map(|p| p.location).collect();
    for s in project.structures().filter(|s| s.enclosure) {
        let panel = panel_of(&s.tag);
        if !locations.contains(&panel) {
            locations.push(panel);
        }
    }
    locations.retain(|l| !l.is_empty());
    locations
}

/// The panel the Cabinet view shows when none is chosen: the first that is a
/// cabinet, before a field location.
pub(in crate::app) fn default_panel(
    project: &Project,
    locations: &[DeviceTag],
) -> Option<DeviceTag> {
    locations
        .iter()
        .find(|l| panel_enclosure(project, l).is_some())
        .or_else(|| locations.first())
        .cloned()
}

impl crate::app::cabinet::CabinetState {
    /// Shows `surface` (`None` is the mounting plate). What was selected
    /// belongs to the surface that was shown, so the selection is cleared.
    pub(in crate::app) fn pick_surface(&mut self, surface: Option<String>) {
        if surface != self.surface {
            self.view.selection.clear();
        }
        self.surface = surface;
    }
}

impl crate::app::NovoApp {
    /// `cabinet.surface`: opens the header's picker, or says why there is
    /// none when the shown cabinet has only its mounting plate.
    pub(in crate::app) fn open_cabinet_surfaces(&mut self) {
        let many = self.backend.document().is_some_and(|doc| {
            let project = doc.project();
            // Run from another workspace the Cabinet view has not chosen its panel yet.
            let loc = self
                .cabinet
                .location
                .as_ref()
                .map(panel_of)
                .or_else(|| default_panel(project, &panel_locations(project)));
            loc.as_ref()
                .and_then(|l| panel_enclosure(project, l))
                .and_then(|s| summarize(project, s.id))
                .is_some_and(|sum| sum.rows.len() > 1)
        });
        if many {
            self.cabinet.surface_open = true;
        } else {
            self.message(
                crate::app::Level::Info,
                "This cabinet has only its mounting plate; add an enclosure in Door and depth to get more surfaces.",
            );
        }
    }
}
