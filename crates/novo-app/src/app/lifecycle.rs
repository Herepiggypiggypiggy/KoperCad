//! Opening, saving, leaving and recovering a project, and the per-frame tick.

use super::*;

impl NovoApp {
    /// Does `next`, after asking "Save changes?" when it would drop unsaved
    /// work. A file the action needs is chosen first, so cancelling the file
    /// dialog never costs the open project its changes.
    pub(super) fn leave_then(&mut self, ctx: &egui::Context, next: Leaving) {
        let next = match next {
            Leaving::Open => match self.pick_project("Open project") {
                Some(path) => Leaving::OpenPath(path),
                None => {
                    self.learn_command_failed("file.open");
                    return;
                }
            },
            Leaving::OpenReadOnly => match self.pick_project("Open project read-only") {
                Some(path) => Leaving::OpenReadOnlyPath(path),
                None => {
                    self.learn_command_failed("file.open_read_only");
                    return;
                }
            },
            Leaving::Recover => {
                match self.pick_project("Recover a damaged project: pick the damaged file") {
                    Some(path) => Leaving::RecoverPath(path),
                    None => return,
                }
            }
            other => other,
        };
        // Quit asks about edited recipes before anything else: asked only when the window
        // closes, `quitting` stayed set and a later close skipped "Save changes?".
        if matches!(next, Leaving::Quit) && self.ask_about_recipes_before_closing() {
            return;
        }
        if self.leave_later(next.clone()) {
            return;
        }
        self.do_leave(ctx, next);
    }

    /// Whether `next` has to wait for "Save changes?": true when it would
    /// drop unsaved work, in which case it is remembered and done after the
    /// answer. False: go ahead now.
    pub(super) fn leave_later(&mut self, next: Leaving) -> bool {
        if self.is_open() && self.is_dirty() {
            self.leaving = Some(next);
            true
        } else {
            false
        }
    }

    pub(super) fn pick_project(&self, title: &str) -> Option<PathBuf> {
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title(title)
            .add_filter("KoperCAD project", &PROJECT_EXTENSIONS);
        if let Some(dir) = projects_dir().filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_file()
    }

    pub(super) fn do_leave(&mut self, ctx: &egui::Context, next: Leaving) {
        match next {
            Leaving::New => self.new_project(),
            // Resolved to a path by `leave_then`.
            Leaving::Open | Leaving::OpenReadOnly | Leaving::Recover => {}
            Leaving::OpenReadOnlyPath(path) => self.open_path_as(&path, true),
            Leaving::RecoverPath(path) => self.recover_path(&path),
            Leaving::OpenPath(path) => self.open_path(&path),
            Leaving::OpenBackupCopy { made, bytes } => self.copy_backup_and_open(made, &bytes),
            Leaving::Finished => {
                self.learn_open_finished();
            }
            Leaving::Example => self.open_example(),
            Leaving::EmcExample => self.open_emc_example(),
            Leaving::MccExample => self.open_mcc_example(),
            Leaving::PlcExample => self.open_plc_example(),
            Leaving::PumpExample => self.open_pump_example(),
            Leaving::DoorExample => self.open_door_example(),
            Leaving::HoistBasicExample => self.open_hoist_basic_example(),
            Leaving::LiveDemoExample => self.open_live_demo_example(),
            Leaving::EstopMachineExample => self.open_estop_machine_example(),
            Leaving::ConveyorExample => self.open_conveyor_example(),
            Leaving::FillingExample => self.open_filling_example(),
            Leaving::SiteExample => self.open_site_example(),
            Leaving::ProcessSiteExample => self.open_process_site_example(),
            Leaving::VentilationExample => self.open_ventilation_example(),
            Leaving::WaterExample => self.open_water_example(),
            Leaving::HallExample => self.open_hall_example(),
            Leaving::PumpTemplate => self.open_plant_options(template::plants::Plant::PumpStation),
            Leaving::MccTemplate => self.open_plant_options(template::plants::Plant::ControlCentre),
            Leaving::AddonTemplate(id) => self.open_addon_template(&id),
            Leaving::Practice => self.start_practice(),
            Leaving::Lesson(id) => self.start_lesson_now(&id),
            Leaving::AddonExample(addon, id) => self.open_addon_example(&addon, &id),
            Leaving::NextCraneProject => self.open_next_crane_project(),
            Leaving::Close => self.close_project(),
            Leaving::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// "Save changes?": asked before an action that would drop unsaved
    /// work. Save writes the file, then goes on; Don't save drops the
    /// changes (the recovery copy too), then goes on; Cancel stays.
    pub(super) fn save_changes_dialog(&mut self, ctx: &egui::Context) {
        if self.leaving.is_none() {
            return;
        }
        // Changing or restarting a lesson replaces the sample the last lesson opened; nothing
        // in it is the learner's own work, so there is nothing to ask about.
        if matches!(self.leaving, Some(Leaving::Lesson(_)))
            && self.in_lesson_sandbox()
            && !self.learn.keep_save_prompt
        {
            self.answer_save_changes(ctx, Some(false));
            return;
        }
        let name = self.project_name().unwrap_or_else(|| "Untitled".into());
        let mut answer = None;
        panel::modal(ctx, "save_changes", "Save changes?", [400.0, 0.0], |ui| {
            ui.label(format!("\"{name}\" has changes that are not saved."));
            if self.project_path.is_some() {
                ui.label("The file on disk stays as it is until you save.");
            } else {
                ui.label("Nothing is saved yet.");
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if primary_button(ui, "Save").clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Don't save").clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(None);
                }
            });
        });
        // No implicit answer on a backdrop click; Escape cancels.
        if answer.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(None);
        }
        if let Some(answer) = answer {
            self.answer_save_changes(ctx, answer);
        }
    }

    /// `Some(true)`: save, then go on. `Some(false)`: don't save, go on.
    /// `None`: cancel.
    pub(super) fn answer_save_changes(&mut self, ctx: &egui::Context, answer: Option<bool>) {
        let Some(next) = self.leaving.take() else {
            return;
        };
        match answer {
            Some(true) => {
                // Not saved (a cancelled dialog or a failure): stay put.
                if self.save() {
                    self.do_leave(ctx, next);
                }
            }
            Some(false) => {
                self.backend.discard_unsaved();
                self.do_leave(ctx, next);
            }
            None => {}
        }
    }

    pub(super) fn new_project(&mut self) {
        match self.backend.new_project("Untitled") {
            Ok(()) => {
                self.project_path = None;
                self.current_page = None;
                self.document_replaced();
                self.fix_current_page();
                self.offer_company_pin_names();
            }
            Err(e) => self.message(Level::Error, format!("Could not create a project: {e}")),
        }
    }

    pub(super) fn open_path(&mut self, path: &Path) {
        self.open_path_as(path, false);
    }

    /// Back to the page and zoom a project was left at.
    pub(super) fn restore_saved_view(&mut self, path: &Path) {
        let Some(saved) = self.settings.saved_view(path).cloned() else {
            return;
        };
        let page = self
            .backend
            .document()
            .and_then(|d| d.project().pages_in_order().get(saved.page).map(|p| p.id));
        if let Some(page) = page {
            self.current_page = Some(page);
        }
        self.canvas.restore_view(saved.view);
    }

    /// Notes where the open project is, for the next time it opens.
    pub(super) fn remember_view(&mut self) {
        let (Some(path), Some(page), Some(view)) = (
            self.project_path.clone(),
            self.current_page,
            self.canvas.view_state(),
        ) else {
            return;
        };
        if !self.is_open() || self.workspace() != workspace::Workspace::Schematic {
            return;
        }
        let Some(index) = self.backend.document().and_then(|d| {
            d.project()
                .pages_in_order()
                .iter()
                .position(|p| p.id == page)
        }) else {
            return;
        };
        if !view.iter().all(|v| v.is_finite()) {
            return;
        }
        // A bottom drawer makes the canvas shorter, so its centre is not where
        // the page should be when it reopens without the drawer (PW-C-013).
        let same_page = self
            .settings
            .saved_view(&path)
            .is_some_and(|saved| saved.page == index);
        if self.wb.drawer.is_some() && same_page {
            return;
        }
        self.settings.remember_view(crate::settings::SavedView {
            path,
            page: index,
            view,
        });
    }

    /// Opens `path`; with `read_only` the project can be looked at but not
    /// changed or written (File > Open read-only).
    pub(super) fn open_path_as(&mut self, path: &Path, read_only: bool) {
        let opened = if read_only {
            self.backend.open_read_only(path)
        } else {
            self.backend.open(path)
        };
        match opened {
            Ok(report) => {
                self.current_page = None;
                self.opening_file = true;
                self.document_replaced();
                self.opening_file = false;
                self.fix_current_page();
                self.land_on_cabinet_when_only_cabinet();
                if self.backend.is_untitled() {
                    self.project_path = None;
                } else {
                    self.project_path = Some(path.to_owned());
                    if !read_only {
                        self.settings.remember_recent(path);
                    }
                    self.restore_saved_view(path);
                    let how = if read_only { " read-only" } else { "" };
                    let legacy = path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case(novo_storage::LEGACY_PROJECT_EXTENSION)
                    });
                    // The hint comes first: the status line is one line wide and a long path
                    // would push it off the end at 1366 px.
                    let note = if legacy {
                        "Older file format: Save As keeps a .kopercad copy. "
                    } else {
                        ""
                    };
                    self.message(Level::Info, format!("{note}Opened {}{how}", path.display()));
                    if read_only {
                        self.learn_file(
                            crate::app::learn::files::FileWork::Read,
                            "file.open_read_only",
                        );
                    }
                }
                if let Some(aside) = report.set_aside {
                    self.message(
                        Level::Warning,
                        format!(
                            "The unsaved work from the last session could not be read. It was kept as {}.",
                            aside.display()
                        ),
                    );
                }
            }
            // A write-protected file or folder opens for looking instead of
            // failing: the title and status bar say read-only and Save as
            // keeps changes in a copy.
            Err(BackendError::Storage(novo_storage::StorageError::ReadOnly(_))) if !read_only => {
                self.open_path_as(path, true);
                // Only when it really opened: a failed retry has already
                // said why, and must not be followed by a claim that it did.
                if self.project_path.as_deref() == Some(path) {
                    self.message(
                        Level::Warning,
                        format!(
                            "{} is write-protected, so it was opened read-only. Use Save as to keep changes in a copy.",
                            path.display()
                        ),
                    );
                }
            }
            // A damaged file is never edited in place. What can be read is
            // written to a recovered copy beside it, and the copy opens.
            Err(BackendError::Storage(novo_storage::StorageError::Corrupt { .. }))
                if !read_only =>
            {
                self.open_salvaged(path);
            }
            Err(e) => {
                if is_not_found(&e) {
                    self.settings.forget_recent(path);
                }
                self.message(Level::Error, describe_error("open", path, &e));
                // Nothing opened: the step that waits for the open command does not tick.
                self.learn_command_failed(if read_only {
                    "file.open_read_only"
                } else {
                    "file.open"
                });
            }
        }
    }

    /// The Recover command: a file that reads fine opens as itself (nothing is
    /// written, nothing is called damaged); only a file that fails as corrupt
    /// goes to salvage. Other failures (not found, locked) report as in Open.
    pub(super) fn recover_path(&mut self, path: &Path) {
        match novo_storage::ProjectFile::read(path) {
            Err(novo_storage::StorageError::Corrupt { .. }) => self.open_salvaged(path),
            Err(_) => self.open_path(path),
            Ok(_) => {
                self.open_path(path);
                if self.project_path.as_deref() == Some(path) {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    self.message(
                        Level::Info,
                        format!(
                            "{name} is not damaged, so it was opened as it is. No copy was written."
                        ),
                    );
                }
            }
        }
    }

    /// Where the kept copies of a file that cannot be opened are, if there are any.
    fn backup_hint(&self, path: &Path) -> String {
        self.backend
            .backups_of(path)
            .first()
            .and_then(|b| b.path.parent())
            .map(|dir| format!(" Kept backups of it are in {}.", dir.display()))
            .unwrap_or_default()
    }

    /// Opens the damaged project at `path` as a recovered copy, and says
    /// plainly what was and was not read back. The damaged file is only read.
    pub(super) fn open_salvaged(&mut self, path: &Path) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        match novo_storage::salvage(path) {
            Ok(salvaged) if salvaged.recovered > 0 => {
                let copy = salvaged.copy.clone();
                self.open_path_as(&copy, false);
                if self.project_path.as_deref() == Some(copy.as_path()) {
                    // Until the person says they checked it, no green
                    // "No issues": the checks only see what survived.
                    self.wb.recovered = Some(salvaged.report_lines());
                    let backups = if self.backend.backups_of(path).is_empty() {
                        ""
                    } else {
                        " Ctrl+K, \"Backups\" lists the copies kept of the original."
                    };
                    self.raise(
                        Level::Warning,
                        format!(
                            "{name} is damaged. {}. In the copy: {}. This is a recovered copy, written beside the original as {}; {name} itself was not changed. Check every page. Ctrl+K, \"Recover a damaged project\" does the same for any file.{backups}",
                            salvaged.summary(),
                            salvaged.kept_text(),
                            copy.file_name().map_or_else(
                                || copy.display().to_string(),
                                |n| n.to_string_lossy().into_owned()
                            )
                        ),
                        Some(copy),
                    );
                }
            }
            Ok(salvaged) => {
                let _ = std::fs::remove_file(&salvaged.copy);
                let backups = self.backup_hint(path);
                self.message(
                    Level::Error,
                    format!("{name} is damaged and nothing could be read back from it. The file was not changed.{backups}"),
                );
            }
            Err(e) => {
                let backups = self.backup_hint(path);
                self.message(
                    Level::Error,
                    format!(
                        "{name} is damaged and could not be recovered: {e}. The file was not changed.{backups}"
                    ),
                );
            }
        }
    }

    /// Offers back an unsaved new project from a session that crashed.
    /// Returns true when it opened one.
    pub(super) fn restore_untitled(&mut self) -> bool {
        match self.backend.restore_untitled() {
            Ok(true) => {
                self.project_path = None;
                self.current_page = None;
                self.document_replaced();
                self.fix_current_page();
                true
            }
            Ok(false) => false,
            Err(e) => {
                self.message(
                    Level::Warning,
                    format!("Could not check for unsaved work from the last session: {e}"),
                );
                false
            }
        }
    }

    /// Start-up: the file named on the command line, else unsaved work a
    /// crash left behind, else the last project, where it was left. There
    /// is no start screen.
    pub(super) fn start(&mut self) {
        if let Some(path) = self.open_on_start.take() {
            // Unsaved new projects from a crash go to the Unsaved list.
            self.backend.shelve_untitled();
            self.open_path(&path);
        } else if !self.restore_untitled()
            && let Some(last) = self.settings.last_open.clone()
            && last.is_file()
        {
            self.open_path(&last);
        }
        self.restore_workspace_at_start();
        if let Some(id) = self.lesson_on_start.take() {
            self.start_lesson_now(&id);
        }
    }

    /// Runs a model command on the open project the way the editor does:
    /// the canvas updates and the change reaches storage. For scripts and
    /// tests that drive the whole window. `None` when no project is open.
    pub fn execute(&mut self, command: Command) -> Option<Result<Outcome, ModelError>> {
        let doc = self.backend.document_mut()?;
        let outcome = match doc.execute(command) {
            Ok(outcome) => outcome,
            Err(e) => return Some(Err(e)),
        };
        self.canvas.document_changed(doc, &outcome.changes);
        self.backend.record(&outcome.changes);
        self.reports_heard(&outcome.changes);
        self.fix_current_page();
        Some(Ok(outcome))
    }

    /// The open project, if any.
    pub fn document(&self) -> Option<&novo_core::Document> {
        self.backend.document()
    }

    /// The page on the canvas.
    pub fn current_page(&self) -> Option<PageId> {
        self.current_page
    }

    /// A different project was opened, created or closed: nothing cached
    /// for the old one carries over.
    pub(super) fn document_replaced(&mut self) {
        // A failed job belongs to the project it failed in: Retry must not run
        // for another one.
        self.forget_jobs();
        // So does a warning or an error: it is about the work it was raised on (B7-18). What
        // opening the new one has to say comes after this.
        for m in &mut self.messages {
            if m.level != Level::Info && m.action.is_none() {
                m.dismissed = true;
            }
        }
        crate::app::safety::forget_open_rows();
        self.reset_motor_curves();
        self.raise_keymap_flag();
        self.drop_commissioning_flags();
        // Flags built from the old project's problems and Cabinet rules.
        self.wb.flags.forget_project();
        self.learn_project_changed();
        // Compare marks and the Changes view describe the old project: a new one starts without
        // the red dashed "removed" boxes and a Changes pane that counts them (build 8).
        self.wb.changes_ui = Default::default();
        self.wb.revisions.compare = None;
        self.ol.forget_project();
        // The cross-reference index is keyed by revision, which two projects can share: the
        // Inspector's Relations of a motor starter showed the roller door's.
        self.wb.xref.invalidate();
        self.canvas.document_replaced();
        self.split_document_replaced();
        self.wb.reports = Default::default();
        // Row counts are keyed by revision, which two projects can share.
        self.reports_view.forget_counts();
        // The EMC layer and its chips belong to the project they were switched on for: a
        // lesson's "Click EMC" must switch it on.
        self.cabinet.emc = Default::default();
        self.view3d.emc = Default::default();
        // The openings of the Heat panel belong to the project's enclosure.
        self.cabinet.heat.settings.load(Vec::new(), None);
        self.cabinet.heat.settings.stored = None;
        // A what-if answer is for the cabinet it was run on: its Apply would move
        // the devices of another file, and a run in flight would land there.
        self.cabinet.heat.whatif.close();
        // The same for the vent and fan sweep: its answer is for the old cabinet.
        self.cabinet.heat.advice.close();
        // And for the heat result itself: it would be drawn over the new plate.
        self.cabinet.heat.forget_results();
        // What the new project's file kept of its last heat result.
        self.load_heat_summary();
        // The live view, an open drawer and a preview belong to the project
        // they were opened on; a lesson (or any project) starts clean.
        self.wb.live = Default::default();
        // The build order belongs to the cabinet it was opened on.
        self.view3d.controls.assembly = None;
        self.view3d.controls.wire_it = None;
        self.view3d.wire_it = Default::default();
        // Turns of maker models belong to the project they were made in.
        self.view3d.models.forget_turns();
        // Classes cached for the old project (keyed by a revision two projects
        // can share) and a focused class do not carry over; the overlay's on/off does.
        self.wb.emc_sch.forget();
        // The last work cards print is of the old project (an unsaved one has no
        // file to tell it apart): a new project starts with none.
        self.wb.workpack_print = None;
        self.wb.workpack_stale = None;
        // A new project is not a fix: the issue count starts over.
        self.wb.issue_ui.last_total = None;
        self.wb.issue_ui.problems = None;
        self.wb.issue_ui.waived = None;
        // What was narrowed to in the old project would hide the new one's problems.
        self.wb.issue_ui.search.clear();
        self.wb.issue_ui.this_page = false;
        self.wb.issue_ui.plate_only = None;
        self.wb.issue_ui.at = None;
        self.wb.issue_ui.walked = None;
        self.wb.issue_ui.here = None;
        self.wb.drawer = None;
        // A part search keeps its matches by the device's id and tag, which another project
        // can share.
        self.wb.inspector.close_picker();
        self.wb.cable_edit.picker.close();
        self.wb.plc.renumber = None;
        self.wb.recovered = None;
        self.wb.field.close();
        self.wb.modes.commissioning = None;
        // The notes belong to the project they are kept in.
        self.wb.notes = Default::default();
        // Changes mode holds a copy of the old project: left on, everything that one had was
        // outlined over the new pages as removed (49 boxes on a lesson page).
        self.wb.changes_ui = Default::default();
        // The revision windows are about the old project's revisions: Issue A would release
        // the new one.
        self.wb.revisions = Default::default();
        // So are the engineering windows about its wires and devices. The design review and the
        // factory builder open projects themselves and stay.
        let windows = std::mem::take(&mut self.wb.engineering);
        self.wb.engineering.design_review = windows.design_review;
        self.wb.engineering.review_scores = windows.review_scores;
        self.wb.engineering.site_builder = windows.site_builder;
        self.wb.sheet_windows.sheet = 0;
        // Build mode takes the whole canvas and the output windows show the old
        // project's numbers: none may sit over the new project (or a lesson card).
        self.wb.modes.build = None;
        self.wb.modes.bench = None;
        self.wb.modes.autopilot = None;
        self.wb.exports.print_preview = None;
        self.protection.open = false;
        self.standards_open = false;
        self.emc = emc::EmcState::default();
        self.cabinet.result = None;
        // Another project's plate is fitted afresh, also one of the same panel name: the
        // view panned on the last one would put it half off the screen.
        self.cabinet.forget_fit();
        // Ticked devices are ids of the old project: a new one starts with none.
        self.wb.devices_checked.clear();
        // Opening a file shows it as it was saved: pages the file lacks are
        // not added behind the person's back (that made a just-saved project
        // open as "Unsaved changes" with more pages than it was saved with).
        // New projects and the other starts still get them.
        if !self.opening_file {
            self.add_generated_pages();
        }
        // A workspace the new project cannot show (nothing open, or 3D without a
        // plate) is not left on screen, greyed: the schematic is.
        if self.workspace_unavailable(self.workspace()).is_some() {
            self.switch_workspace(workspace::Workspace::Schematic);
        }
    }

    pub(super) fn close_project(&mut self) {
        if let Err(e) = self.backend.close() {
            self.message(
                Level::Error,
                format!(
                    "Could not close the project: {e}. Your work is also kept in its recovery file."
                ),
            );
            return;
        }
        self.project_path = None;
        self.current_page = None;
        self.document_replaced();
    }

    /// Gives the backend its chance to autosave, and wakes the app up in
    /// time for the next one even when nothing else repaints.
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        self.keep_heat_summary();
        self.poll_pdf_export(ctx);
        self.poll_example_job(ctx);
        let now = Instant::now();
        if let Some(depth) = self.backend.document().map(|d| d.undo_depth()) {
            self.view3d.models.observe(depth);
        }
        if let Some(since) = self.ol.rows_cache.as_ref().and_then(|c| c.stale_since) {
            // Edits paused: bring the contents rows up to date.
            match outline::ROWS_SETTLE.checked_sub(since.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => {
                    let _ = self.page_rows();
                    ctx.request_repaint();
                }
            }
        }
        if now < self.next_tick {
            ctx.request_repaint_after(self.next_tick - now);
            return;
        }
        let wait = match self.backend.tick() {
            Ok(next) => {
                if self.autosave_failing {
                    self.autosave_failing = false;
                    self.message(Level::Info, "Saving works again");
                }
                next
            }
            Err(e) => {
                if !self.autosave_failing {
                    self.autosave_failing = true;
                    self.message(
                        Level::Warning,
                        format!("Could not keep a recovery copy of your changes: {e}"),
                    );
                }
                Some(AUTOSAVE_RETRY)
            }
        };
        if let Some(wait) = wait {
            self.next_tick = now + wait;
            ctx.request_repaint_after(wait);
        }
    }

    /// Saves to the current file, asking for one if there is none.
    /// Returns true when the project ended up saved.
    pub(super) fn save(&mut self) -> bool {
        if self.backend.is_read_only() {
            self.message(
                Level::Info,
                "This project is open read-only, so it is not saved. Use File > Save as to keep an editable copy.",
            );
            return false;
        }
        match self.project_path.clone() {
            Some(path) => self.save_to(&path),
            None => self.save_as(),
        }
    }

    pub(super) fn save_as(&mut self) -> bool {
        let name = self.project_name().unwrap_or_else(|| "Untitled".into());
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Save project")
            .add_filter("KoperCAD project", &[PROJECT_EXTENSION])
            .set_file_name(project_file_name(&name));
        // A project's first save goes to Documents\KoperCAD (DESIGN.md §3,
        // §6); later "Save as" starts next to the current file.
        let folder = match &self.project_path {
            Some(path) => path.parent().map(Path::to_owned),
            None => projects_dir().filter(|dir| std::fs::create_dir_all(dir).is_ok()),
        };
        if let Some(folder) = folder {
            dialog = dialog.set_directory(folder);
        }
        match dialog.save_file() {
            Some(path) => self.name_and_save(&path),
            None => false,
        }
    }

    /// Naming a project sets its name and its file together (DESIGN.md §3):
    /// a project still called "Untitled", or named after its old file,
    /// takes the new file's name, then is saved there.
    pub(super) fn name_and_save(&mut self, path: &Path) -> bool {
        let old_stem = self.project_path.as_deref().and_then(file_stem);
        // A lesson's copy is named after the lesson until its first save (F12-3).
        let lesson_name = match self.project_path {
            None => self.learn.project_name.clone(),
            Some(_) => None,
        };
        if let (Some(stem), Some(doc)) = (file_stem(path), self.backend.document_mut()) {
            let current = doc.project().info().name.clone();
            if current != stem
                && (is_default_name(&current)
                    || old_stem.as_ref() == Some(&current)
                    || lesson_name.as_ref() == Some(&current))
            {
                match doc.transact(format!("Name project {stem}"), |tx| {
                    tx.set_info(|info| info.name = stem.clone())
                }) {
                    Ok(((), changes)) => self.changed_outside_canvas(&changes),
                    Err(e) => self.message(Level::Error, format!("Could not name it: {e}")),
                }
            }
        }
        self.save_to(path)
    }

    pub(super) fn save_to(&mut self, path: &Path) -> bool {
        // A Heat setting still being edited (a field has focus) is written to
        // the project only when the edit ends; the file must hold it now.
        self.cabinet.heat.settings.end_edit();
        self.sync_openings_now();
        match self.backend.save(path) {
            Ok(()) => {
                self.project_path = Some(path.to_owned());
                self.reveal_problems();
                self.settings.remember_recent(path);
                // An earlier failed save is answered by this one.
                for m in &mut self.messages {
                    if m.level == Level::Error && m.text.starts_with("Could not save") {
                        m.dismissed = true;
                    }
                }
                self.message(Level::Info, format!("Saved {}", path.display()));
                self.learn_file(crate::app::learn::files::FileWork::Saved, "");
                true
            }
            Err(e) => {
                self.message(Level::Error, describe_error("save", path, &e));
                false
            }
        }
    }

    // ------------------------------------------------------------------
    // Frame

    /// Closes the project as the program exits. If the unsaved work cannot
    /// be kept in the recovery file (a full or vanished disk), the person is
    /// told and offered a Save as to somewhere else, until it is kept or
    /// they decline. `ask` shows the message and returns the file chosen.
    pub(super) fn close_for_exit(&mut self, ask: &mut dyn FnMut(&str, &str) -> Option<PathBuf>) {
        let mut earlier: Option<String> = None;
        loop {
            let Err(e) = self.backend.close() else {
                return;
            };
            log::warn!("The project did not close cleanly: {e}");
            let name = self.project_name().unwrap_or_else(|| "Untitled".into());
            let reason = match &e {
                BackendError::NotWritten(inner) => inner.to_string(),
                other => other.to_string(),
            };
            let mut why = format!(
                "\"{name}\" has changes that are not saved, and KoperCAD could not keep them for the next start ({reason})."
            );
            if let Some(earlier) = &earlier {
                why = format!("{earlier}\n\n{why}");
            }
            let Some(path) = ask(&why, &project_file_name(&name)) else {
                return;
            };
            earlier = match self.backend.save(&path) {
                Ok(()) => None,
                Err(e) => {
                    log::warn!("Saving a copy to {} failed: {e}", path.display());
                    Some(format!("Saving to {} failed: {e}.", path.display()))
                }
            };
        }
    }
}
