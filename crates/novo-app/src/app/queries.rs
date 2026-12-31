//! What the open project looks like to the shell (open, dirty, pages) and the action dispatcher (`run`, `is_enabled`, undo).

use super::*;

impl NovoApp {
    pub(super) fn is_open(&self) -> bool {
        self.backend.document().is_some()
    }

    pub(super) fn is_dirty(&self) -> bool {
        self.backend.is_dirty()
    }

    /// The project's name; a named file still called "Untitled" inside
    /// (saved before naming set the name) shows its file name.
    pub(super) fn project_name(&self) -> Option<String> {
        self.backend.document().map(|d| {
            let name = &d.project().info().name;
            if !is_default_name(name) {
                return name.clone();
            }
            self.project_path
                .as_deref()
                .and_then(file_stem)
                .unwrap_or_else(|| "Untitled".to_owned())
        })
    }

    #[cfg(test)]
    pub(super) fn pages(&self) -> Vec<(PageId, String)> {
        self.backend
            .document()
            .map(crate::backend::page_labels)
            .unwrap_or_default()
    }

    /// The project panel's rows: each page, and each sheet of a generated
    /// page, from the live reports.
    pub(super) fn page_rows(&mut self) -> Vec<PageRow> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let project = doc.project();
        let pages = project.pages().count();
        let key = (project.revision(), pages, self.machine_generation());
        // Worked out once per change of the project. In a big project the
        // contents page is rebuilt only once the edits pause: until then its
        // rows stay as they were, so an edit or a delete does not wait for it.
        let settled = |c: &outline::RowsCache| {
            c.stale_since
                .is_none_or(|t| t.elapsed() >= outline::ROWS_SETTLE)
        };
        if let Some(c) = &self.ol.rows_cache
            && c.key == key
            && !settled(c)
        {
            return c.rows.clone();
        }
        if let Some(c) = &self.ol.rows_cache
            && c.key == key
            && c.stale_since.is_none()
        {
            return c.rows.clone();
        }
        let previous = self.ol.rows_cache.take();
        let reuse =
            pages > outline::BIG_PROJECT_PAGES && previous.as_ref().is_some_and(|c| c.key != key);
        let (rows, kept) = page_rows_reusing(
            project,
            self.wb.reports.live(project),
            previous
                .as_ref()
                .filter(|_| reuse)
                .map(|c| c.rows.as_slice()),
        );
        if previous
            .as_ref()
            .is_some_and(|c| c.stale_since.is_some() && c.key == key)
        {
            // The settled rebuild: the Pages list takes the new labels.
            self.ol.rows_epoch += 1;
        }
        let out = rows.clone();
        self.ol.rows_cache = Some(outline::RowsCache {
            key,
            rows,
            stale_since: kept.then(Instant::now),
        });
        out
    }

    /// Keeps the shown page valid after undo, redo or a reload removed it.
    /// Without one, shows the first drawing page rather than the contents.
    pub(super) fn fix_current_page(&mut self) {
        let pages: Vec<(PageId, bool)> = self
            .backend
            .document()
            .map(|doc| {
                doc.project()
                    .pages_in_order()
                    .into_iter()
                    .map(|p| (p.id, matches!(p.kind, PageKind::Generated { .. })))
                    .collect()
            })
            .unwrap_or_default();
        if !pages.iter().any(|(id, _)| Some(*id) == self.current_page) {
            self.current_page = pages
                .iter()
                .find(|(_, generated)| !generated)
                .or(pages.first())
                .map(|(id, _)| *id);
        }
    }

    /// Undoes an edit that is not allowed, and leaves nothing for Redo to make it with.
    pub(super) fn take_back_the_edit(&mut self) {
        self.undo_redo(false);
        if let Some(doc) = self.backend.document_mut() {
            doc.forget_redo();
        }
    }

    pub(super) fn undo_redo(&mut self, redo: bool) {
        // A turn of a maker model is a step of its own, in order with the
        // project's steps.
        let depth = self.backend.document().map_or(0, |d| d.undo_depth());
        self.view3d.models.observe(depth);
        if self.view3d.models.turn_waits(redo, depth) {
            let said = self.view3d.models.undo_turn(redo);
            if !said.is_empty() {
                self.message(Level::Info, said);
            }
            return;
        }
        let pages_before = self.page_ids();
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let result = if redo { doc.redo() } else { doc.undo() };
        let moved_to = doc.undo_depth();
        match result {
            Ok(Some(changes)) => {
                self.view3d.models.history_moved(moved_to);
                self.canvas.document_changed(doc, &changes);
                self.backend.record(&changes);
                self.reports_heard(&changes);
                self.message(Level::Info, if redo { "Redone" } else { "Undone" });
                self.retire_parts_card();
                // What All panels said no longer holds after a step back or forward.
                self.cabinet.result = None;
                // The undo has said what happened: the "No errors or warnings
                // left" line of the check that follows must not replace it.
                self.wb.issue_ui.last_total = None;
            }
            Ok(None) => {}
            Err(e) => {
                let what = if redo { "redo" } else { "undo" };
                self.message(Level::Error, format!("Could not {what}: {e}"));
            }
        }
        self.fix_current_page();
        // A page that came back (undo of Delete page) or was made again (redo of a new or
        // duplicated page) is shown, so the step can be seen (PW-C-006, PW-C-033).
        if self.workspace() == workspace::Workspace::Schematic {
            let mut back = self.page_ids();
            back.retain(|id| !pages_before.contains(id));
            if let [page] = back[..] {
                self.show_page(page);
            }
        }
    }

    fn page_ids(&self) -> Vec<PageId> {
        self.backend
            .document()
            .map(|d| d.project().pages_in_order().iter().map(|p| p.id).collect())
            .unwrap_or_default()
    }

    pub fn is_enabled(&self, action: Action) -> bool {
        let open = self.is_open();
        let doc = self.backend.document();
        match action {
            Action::SaveProject => open && !self.backend.is_read_only(),
            Action::SaveProjectAs
            | Action::CloseProject
            | Action::ZoomToFit
            | Action::SizeEnclosure
            | Action::StandardsCheck
            | Action::EmcCheck
            | Action::EnclosureList
            | Action::Protection => open,
            Action::MotorStart => open,
            Action::ShowCabinet => self
                .workspace_unavailable(workspace::Workspace::Cabinet)
                .is_none(),
            Action::Undo => {
                !self.commissioning_locks_edits()
                    && !self.backend.is_read_only()
                    && doc.is_some_and(|d| {
                        d.can_undo() || self.view3d.models.turn_waits(false, d.undo_depth())
                    })
            }
            Action::Redo => {
                !self.commissioning_locks_edits()
                    && !self.backend.is_read_only()
                    && doc.is_some_and(|d| {
                        d.can_redo() || self.view3d.models.turn_waits(true, d.undo_depth())
                    })
            }
            _ => true,
        }
    }

    /// Runs an action as if the user had picked it.
    pub fn run(&mut self, ctx: &egui::Context, action: Action) {
        if !self.is_enabled(action) {
            // A key that does nothing says why.
            if self.is_open() && self.backend.is_read_only() && action == Action::SaveProject {
                self.message(
                    Level::Info,
                    "This project is open read-only. Use File > Save as to keep an editable copy.",
                );
            }
            return;
        }
        self.learn_command(action.id());
        if action != Action::CommandPalette {
            self.settings.remember_action(action.id());
        } else {
            self.tour_tick("commands");
        }
        match action {
            Action::NewProject => self.leave_then(ctx, Leaving::New),
            Action::OpenProject => self.leave_then(ctx, Leaving::Open),
            Action::OpenReadOnly => self.leave_then(ctx, Leaving::OpenReadOnly),
            Action::RecoverProject => self.leave_then(ctx, Leaving::Recover),
            // Every "open example" entry point shows the same window.
            Action::OpenExample => self.open_centre(novo_workflow::centres::Centre::Start),
            Action::OpenStarterExample => self.leave_then(ctx, Leaving::Example),
            Action::OpenEmcExample => self.leave_then(ctx, Leaving::EmcExample),
            Action::OpenMccExample => self.leave_then(ctx, Leaving::MccExample),
            Action::OpenPlcExample => self.leave_then(ctx, Leaving::PlcExample),
            Action::OpenPumpExample => self.leave_then(ctx, Leaving::PumpExample),
            Action::OpenDoorExample => self.leave_then(ctx, Leaving::DoorExample),
            Action::OpenHoistBasicExample => self.leave_then(ctx, Leaving::HoistBasicExample),
            Action::OpenLiveDemoExample => self.leave_then(ctx, Leaving::LiveDemoExample),
            Action::OpenEstopMachineExample => self.leave_then(ctx, Leaving::EstopMachineExample),
            Action::OpenConveyorExample => self.leave_then(ctx, Leaving::ConveyorExample),
            Action::OpenFillingExample => self.leave_then(ctx, Leaving::FillingExample),
            Action::OpenSiteExample => self.leave_then(ctx, Leaving::SiteExample),
            Action::OpenProcessSiteExample => self.leave_then(ctx, Leaving::ProcessSiteExample),
            Action::OpenVentilationExample => self.leave_then(ctx, Leaving::VentilationExample),
            Action::OpenWaterExample => self.leave_then(ctx, Leaving::WaterExample),
            Action::OpenHallExample => self.leave_then(ctx, Leaving::HallExample),
            Action::NewPumpProject => self.leave_then(ctx, Leaving::PumpTemplate),
            Action::NewMccProject => self.leave_then(ctx, Leaving::MccTemplate),
            Action::TryFastKeys => self.leave_then(ctx, Leaving::Practice),
            Action::ShowWalkthrough => self.show_walkthrough(),
            Action::Learn => self.learn_run_command("help.learn", None),
            Action::SaveProject => {
                // A cancelled dialog or a refused write saved nothing: a lesson step that waits
                // for the command does not tick (F12-1).
                if !self.save() {
                    self.learn_command_failed("file.save");
                }
            }
            Action::SaveProjectAs => {
                if !self.save_as() {
                    self.learn_command_failed("file.save_as");
                }
            }
            Action::CloseProject => self.leave_then(ctx, Leaving::Close),
            Action::Quit => self.leave_then(ctx, Leaving::Quit),
            Action::Undo => self.undo_redo(false),
            Action::Redo => self.undo_redo(true),
            Action::ZoomToFit if self.workspace() == workspace::Workspace::View3d => {
                self.view3d.pending = Some(view3d::Pending::Fit);
            }
            Action::ZoomToFit => self.canvas.zoom_to_fit(),
            Action::ShowSchematic => self.switch_workspace(workspace::Workspace::Schematic),
            Action::ShowCabinet => {
                // Asking for the Cabinet again from its table face (Ctrl+2,
                // the Cabinet tab) goes back to the plate drawing.
                if self.workspace() == workspace::Workspace::Cabinet {
                    self.cabinet.table = false;
                } else if self.workspace() == workspace::Workspace::Schematic {
                    self.cabinet_follow_schematic();
                }
                self.switch_workspace(workspace::Workspace::Cabinet);
            }
            Action::SizeEnclosure => {
                self.switch_workspace(workspace::Workspace::Cabinet);
                self.sizing.panel_open = true;
            }
            Action::EnclosureList => {
                self.switch_workspace(workspace::Workspace::Cabinet);
                self.sizing.editor_open = true;
            }
            Action::StandardsCheck => self.standards_open = true,
            Action::EmcCheck => self.emc.open = true,
            Action::Protection => self.protection.open = true,
            Action::MotorStart => self.open_motor_start(),
            Action::PinOutline => {
                let pinned = !self.outline_pinned();
                self.settings.outline_pinned = Some(pinned);
                self.outline_open = false;
            }
            Action::FocusMode => {
                self.focus_mode ^= true;
                self.outline_open = false;
            }
            Action::FullScreen => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            Action::CommandPalette => {
                // The palette gives way to nothing and the wheel to the palette: Enter belongs to
                // the one opened last.
                self.wb.pointer.wheel = None;
                self.wb.field.open_search(ctx);
            }
            Action::About => self.show_about = true,
        }
    }
}
