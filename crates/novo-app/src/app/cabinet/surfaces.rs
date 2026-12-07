//! The Cabinet header's Surface picker and cabinet-surface helpers. The
//! surface model itself lives in `novo_layout::surface_summary` (the project
//! tree uses it too); this file keeps the app-side pieces.

pub(in crate::app) use novo_layout::surface_summary::{
    SurfaceRow, SurfaceSummary, summarize, surface_layout,
};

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
            let loc = self.cabinet.location.as_ref();
            project
                .structures()
                .find(|s| s.enclosure && loc == Some(&s.tag))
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
