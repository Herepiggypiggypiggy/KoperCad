//! The frame: `show`, the canvas, read-only enforcement and the title.

use super::*;
use novo_workflow::keymap::{Focus, Keymap};

impl NovoApp {
    /// Lays out one frame of the whole window.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        // Before any widget is drawn: the control a lesson step points at comes into view.
        if let Some(id) = self.learn.scroll_next.take() {
            crate::app::learn::ui::scroll_into_view(ui.ctx(), id);
        }
        let ctx = ui.ctx().clone();
        // Escape that puts a drawing tool away (Connect, Place, ...) is the tool's, not the
        // live view's (walk R2B65-2).
        self.wb.live.tool_at_start = self
            .canvas
            .schematic_ref()
            .is_some_and(|v| !matches!(v.editor.tool(), novo_editor::Tool::Select));
        if !self.started {
            self.started = true;
            self.start();
        }
        hold_typing_behind_a_click(&ctx);
        self.keep_typed_values(&ctx);
        tips::publish_keys(&ctx, &self.wb.keymap);
        self.learn_shortcut(&ctx);
        self.sync_appearance(&ctx);
        self.touch_hint(&ctx);
        self.fix_current_page();
        self.tick(&ctx);
        self.settings.last_open = self.backend.file();
        self.remember_view();
        self.update_title(&ctx);

        let mut picked: Vec<Action> = Vec::new();
        // Esc with the finished lesson's panel up closes the panel and nothing else.
        self.learn_cheer_escape(&ctx);
        self.escape_popups(&ctx);
        self.space_pan(&ctx);
        self.space_released(&ctx);
        self.track_pointer(&ctx);
        if !self.modal_open() {
            self.outline_keys(&ctx);
        }
        if !self.modal_open() {
            self.clipboard_events(&ctx);
        }
        // The controller's keys are read before the shell's key commands, which would take the
        // press (Space, W, S, the arrows) out of the input first.
        if !self.modal_open() {
            self.controller_keys_early(&ctx);
        }
        let mut commands = if self.modal_open() {
            // While the wheel is up no key opens the place menu: the two
            // are never open together, so every key waits for the wheel.
            Vec::new()
        } else {
            self.key_commands(&ctx)
        };
        // The editor reads Delete only while the pointer is on the drawing; with
        // it on a tab or a panel the key would be dropped without a word.
        if self.workspace() == workspace::Workspace::Schematic
            && !self.modal_open()
            && !ctx.text_edit_focused()
            && self.wb.field.focus().is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Delete))
            && !self.selection().is_empty()
        {
            if self.wb.pointer.world.is_none() {
                self.message(
                    Level::Info,
                    "Delete acts on the drawing: move the pointer over the page, or use Edit > Delete",
                );
            } else if !commands.contains(&"edit.delete") {
                // The editor reads this key itself, so a lesson waiting for it hears it here.
                self.learn_command("edit.delete");
            }
        }
        // Shift+D swings the 3D door; elsewhere it is not a command.
        let in_3d = self.workspace() == workspace::Workspace::View3d;
        commands.retain(|id| {
            in_3d
                || !matches!(
                    *id,
                    "view.3d_door" | "view.3d_hide" | "view.3d_isolate" | "view.3d_show_all"
                )
        });
        if self.workspace() != workspace::Workspace::Schematic {
            // The schematic's keys must not edit the hidden page: rotate
            // and delete go to the Cabinet, the rest keep only the view,
            // file and undo actions.
            let cabinet = matches!(
                self.workspace(),
                workspace::Workspace::Cabinet | workspace::Workspace::View3d
            );
            for id in &commands {
                if cabinet
                    && matches!(
                        *id,
                        "edit.rotate"
                            | "edit.delete"
                            | "edit.select_all"
                            | "terminal.strip_up"
                            | "terminal.strip_down"
                    )
                {
                    self.cabinet.keys.push((*id).to_owned());
                } else if cabinet && *id == "edit.mirror" {
                    self.message(
                        Level::Info,
                        "Mirror does not apply on the plate: a device only turns a quarter (R).",
                    );
                }
            }
            let reports = self.workspace() == workspace::Workspace::Reports;
            commands.retain(|id| {
                Action::from_id(id).is_some()
                    // Ctrl+F in Reports goes to the filter box (run_command redirects it).
                    || (reports && *id == "edit.find_replace")
                    || *id == "view.cabinet_table"
                    // F8 goes on from the plate: the first problem may be there.
                    || matches!(*id, "check.next_problem" | "check.previous_problem")
                    || matches!(
                        *id,
                        "view.terminals_drawer" | "view.cables_drawer" | "view.devices_drawer"
                    )
                    || *id == "cabinet.place-all"
                    || id.starts_with("cabinet.arrange_")
                    || *id == "cabinet.rails"
                    || *id == "cabinet.door"
                    || *id == "cabinet.surface"
                    || *id == "view.command_field_here"
                    || matches!(*id, "help.manual" | "help.context")
                    || *id == "view.3d"
                    // Live shows on the plate and the 3D view too.
                    // Live goes to the schematic from anywhere: a lesson step says
                    // "press Shift+L" whatever workspace the last lesson left (PC2-175).
                    || *id == "sim.live"
                    || *id == "view.commissioning"
                    || id.starts_with("layout.")
                    || *id == "view.3d_door"
                    || id.starts_with("view.3d_align")
                    || id.starts_with("view.3d_spread")
                    || *id == "view.3d_wire_runs"
                    || *id == "view.emc"
                    || *id == "view.emc_nets"
                    || *id == "view.3d_duplicate"
                    || (*id == "edit.duplicate" && in_3d)
                    || *id == "view.3d_position"
                    || *id == "view.3d_place"
                    || *id == "view.3d_stats"
                    || *id == "view.3d_measure"
                    || *id == "view.3d_section"
                    || *id == "view.3d_hints"
                    || matches!(*id, "view.3d_hide" | "view.3d_isolate" | "view.3d_show_all")
                    || id.starts_with("heat.")
                    // Live goes to the schematic by itself (PC2-175).
                    || *id == "sim.live"
            });
        }

        self.window_width = ctx.content_rect().width();
        self.window_height = ctx.content_rect().height();
        self.sync_panels(&ctx);
        if panel_dock::take_changed(&ctx) {
            // The canvas got another size. The drawing stays where it is (the canvas keeps
            // its top-left fixed); a view that is still the opening fit follows the new size
            // by itself (`settle_fit`), so no fit is asked for here.
            // The 3D view refits too (it frames the cabinet in its own rectangle): the whole
            // cabinet, not the selection (a pick opens the Position panel, which docks).
            self.view3d.pending = Some(view3d::Pending::FitScene);
        }
        panel::splitters_reset(&ctx);
        self.follow_window(self.window_width, self.window_height);
        let pinned = self.outline_pinned() && !self.focus_mode;
        if pinned {
            self.outline_open = false;
        }

        self.breadcrumb_link = None;
        self.outline_toggle = None;
        egui::Panel::top("top_bar")
            .exact_size(TOP_BAR)
            .show(ui, |ui| self.top_bar(ui, &mut picked));
        self.status_bar(ui);
        let reports = self.workspace() == workspace::Workspace::Reports
            && self.is_open()
            && !self.learn.window;
        // Pages docked as a pane of a strip is drawn below, with the strips; not
        // at the Commissioning tablet view, whose wide touch column stays a column.
        let pages_docked = pinned
            && self.is_open()
            && !self.learn.window
            && !reports
            && !self.commissioning_tablet()
            && panel_dock::pages_docked(&ctx).is_some();
        // The tool rail: the leftmost panel of the Schematic, Cabinet, 3D,
        // Reports and Commissioning workspaces.
        let rail_workspace = self.workspace();
        if !self.focus_mode
            && self.is_open()
            && !self.learn.window
            && matches!(
                rail_workspace,
                workspace::Workspace::Schematic
                    | workspace::Workspace::Cabinet
                    | workspace::Workspace::View3d
                    | workspace::Workspace::Reports
                    | workspace::Workspace::Commissioning
            )
        {
            match rail_workspace {
                workspace::Workspace::Schematic => self.schematic_rail_show(ui),
                workspace::Workspace::Cabinet => self.cabinet_rail_show(ui),
                workspace::Workspace::Reports => self.reports_rail_show(ui),
                workspace::Workspace::Commissioning => self.commissioning_rail_show(ui),
                _ => self.view3d_rail_show(ui),
            }
        } else {
            self.wb.rail_rect = None;
            // Dialogs open beside the rail only while there is one.
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_rail_right"), 0.0_f32));
            rail::close_flyout(&ctx);
        }
        let reports_docked = reports && panel_dock::reports_docked(&ctx).is_some();
        if reports_docked {
            // A pane of a strip, drawn below with the strips.
        } else if reports {
            let right = panel_dock::navigator_right(&ctx);
            let panel = if right {
                egui::Panel::right("reports_list_right")
            } else {
                egui::Panel::left("reports_list")
            };
            panel
                .default_size(OUTLINE_WIDTH)
                .size_range(OUTLINE_MIN_WIDTH..=OUTLINE_MAX_WIDTH)
                .resizable(true)
                .show(ui, |ui| self.reports_list(ui));
        } else if pinned && self.is_open() && !pages_docked && !self.learn.window {
            // The edge is dragged to the width the person wants; the Commissioning
            // tablet view keeps its wide touch column.
            // (The tablet column has an id of its own, so the width the person
            // dragged the desktop column to is not carried into it or back.)
            let tablet = self.commissioning_tablet();
            let panel = if tablet {
                egui::Panel::left("outline_tablet")
                    .exact_size(self.outline_width())
                    .resizable(false)
            } else {
                let base = if panel_dock::navigator_right(&ctx) {
                    egui::Panel::right("outline_right")
                } else {
                    egui::Panel::left("outline")
                };
                base.default_size(OUTLINE_WIDTH)
                    .size_range(OUTLINE_MIN_WIDTH..=OUTLINE_MAX_WIDTH)
                    .resizable(true)
            };
            let shown = panel.show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                self.outline(ui, &mut picked)
            });
            if !tablet {
                self.wb.outline_shown = Some(shown.response.rect.width().round());
            }
        }
        self.sync_commissioning_workspace();
        self.open_strip_for_clicked_terminal(ui.ctx());
        // The side docks come before the drawer, so they run the whole height beside it.
        #[cfg(not(test))]
        panel_dock::set_dialogs_dock_by_default(ui.ctx(), true);
        panel_dock::spacers_sides(ui);
        if !self.learn.window {
            self.drawer(ui);
        }
        // Panels the person docked at an edge of the canvas take their strip here, so
        // the canvas is what is left.
        // Command windows dock at the right edge when they open (the unit
        // tests of single windows look at floating ones and leave this off).
        #[cfg(not(test))]
        panel_dock::set_dialogs_dock_by_default(ui.ctx(), true);
        panel_dock::spacers_bottom(ui);
        if pages_docked && let Some(slot) = panel_dock::pages_docked(&ctx) {
            let shown = panel_dock::show_docked(
                &ctx,
                egui::Id::new("pages_pane"),
                panel_dock::PAGES,
                self.outline_mode.label(),
                slot,
                panel_dock::PaneOptions {
                    closable: false,
                    float_tip: "Back to the Pages column",
                    scrolls: false,
                },
                |ui| self.outline(ui, &mut picked),
            );
            if let Some(shown) = shown {
                self.wb.outline_shown = Some(shown.response.rect.width().round());
            }
        }
        if reports_docked && let Some(slot) = panel_dock::reports_docked(&ctx) {
            panel_dock::show_docked(
                &ctx,
                egui::Id::new("reports_pane"),
                panel_dock::REPORTS,
                "Reports",
                slot,
                panel_dock::PaneOptions {
                    closable: false,
                    float_tip: "Back to the Reports column",
                    scrolls: true,
                },
                |ui| self.reports_list(ui),
            );
        }
        // The canvases paint their own ground; the Reports tables and the
        // Cabinet toolbar sit on the theme's surfaces, not on the bare window.
        let pal = novo_theme::Palette::of_ctx(&ctx);
        let ground = if reports {
            Some(pal.sunken)
        } else if self.is_open() && self.workspace() == workspace::Workspace::Cabinet {
            Some(pal.panel)
        } else {
            None
        };
        // Live in the cabinet and 3D views: advanced before they paint. The
        // schematic advances it itself.
        if matches!(
            self.workspace(),
            workspace::Workspace::Cabinet | workspace::Workspace::View3d
        ) && self.is_open()
        {
            self.live_tick(&ctx);
        }
        let central = match ground {
            Some(fill) => egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(fill)),
            None => egui::CentralPanel::no_frame(),
        };
        let mut focused_pane = None;
        let central_rect = central
            .show(ui, |ui| {
                if self.learn.window {
                    // The Learn space takes the whole area.
                    self.learn_space(ui);
                } else if self.centre_canvas(ui) {
                    // A centre replaces the canvas area while it is open.
                } else if self.is_open() && self.split.active() {
                    focused_pane = Some(self.split_show(ui, &mut picked));
                } else {
                    self.workspace_view(ui, &mut picked);
                }
            })
            .response
            .rect;
        self.split_drag(&ctx, central_rect);
        // Split, the canvas cards stand on the focused pane.
        let canvas_rect = focused_pane.unwrap_or(central_rect);

        self.expire_refusal(&ctx);
        self.flag_popover(&ctx);
        if !self.focus_mode && !pinned && !reports && self.is_open() {
            self.outline_flyout(&ctx, canvas_rect, &mut picked);
            self.wb.issue_ui.outline_asked = false;
        } else {
            self.wb.issue_ui.outline_asked = false;
            // No flyout this frame (pinned, Reports, focus mode): the width
            // stored by an earlier frame must not keep panels pushed aside.
            panel::reserve_left(&ctx, 0.0);
        }
        // A dialog opens beside the pinned Issues list, not over it.
        let issues_dock =
            pinned && !reports && self.is_open() && self.outline_mode == OutlineMode::Issues;
        panel::reserve_dock(
            &ctx,
            if issues_dock {
                self.outline_width() + 8.0
            } else {
                0.0
            },
        );
        if !self.focus_mode
            && !self.learn.window
            && self.workspace() == workspace::Workspace::Schematic
        {
            self.hud(&ctx, canvas_rect);
            self.sync_wiring_mode();
            self.sync_connect_mode();
            self.sync_menu_keys();
            self.sync_catalog();
            self.empty_sheet_ghost(&ctx, canvas_rect);
            self.inspector(&ctx, canvas_rect);
            self.live_view(&ctx, canvas_rect);
            self.emc_schematic(&ctx, canvas_rect);
            self.plc_window(&ctx);
            self.plant_window(&ctx);
            self.cogs_window(&ctx);
            self.site_builder_window(&ctx);
            self.tour_watch(&ctx);
            self.walkthrough_card(&ctx, canvas_rect);
            self.changes_card(&ctx, canvas_rect);
            self.notes_panel(&ctx, canvas_rect);
        }
        if !self.focus_mode
            && !self.learn.window
            && self.is_open()
            && matches!(
                self.workspace(),
                workspace::Workspace::Cabinet | workspace::Workspace::View3d
            )
        {
            self.live_cabinet_cards(&ctx, canvas_rect);
        }
        self.learn_watch(&ctx);
        self.learn_step(&ctx);
        self.learn_overlay(&ctx, canvas_rect);
        self.build_mode(&ctx, canvas_rect);
        self.toasts(&ctx, canvas_rect);
        self.frame_readout(&ctx, canvas_rect);

        self.occurrences_popup(&ctx, canvas_rect);
        self.command_field(&ctx, canvas_rect);
        self.recovery_dialog(&ctx);
        self.save_changes_dialog(&ctx);
        self.crash_dialog(&ctx);
        self.about_dialog(&ctx);
        self.standards_window(&ctx);
        self.emc_window(&ctx);
        self.emc_whatif_sync(&ctx);
        self.learn_window(&ctx);
        self.motor_start_window(&ctx);
        self.renumber_dialog(&ctx);
        self.plc_card_dialog(&ctx);
        self.plc_overview_window(&ctx);
        self.plc_workbench_window(&ctx);
        // While a meter is out a click on a pin is a lead, not the start of a wire.
        let reading = self
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .and_then(|s| s.expect.as_ref())
            .is_some_and(|c| c.has_measured());
        if let Some(view) = self.canvas.schematic() {
            view.probing = self.wb.live.on && self.wb.live.measure.on;
            view.no_drag_edits = self.wb.live.on;
            view.meter_wanted = reading && !view.probing;
        }
        self.eplan_parts_dialog(&ctx);
        self.parts_table_dialog(&ctx);
        self.eplan_export_dialog(&ctx);
        self.plc_import_dialog(&ctx);
        self.plc_list_dialog(&ctx);
        self.preferences_dialog(&ctx);
        self.shortcuts_window(&ctx);
        self.icon_gallery_window(&ctx);
        self.ui_kit_gallery_window(&ctx);
        self.whats_new_window(&ctx);
        self.numbers_window(&ctx);
        self.background_panel(&ctx);
        self.floor_plan_panel(&ctx, canvas_rect);
        self.assistant_window(&ctx);
        self.bench_window(&ctx);
        self.autopilot_window(&ctx);
        self.pdf_options_window(&ctx);
        self.print_preview_window(&ctx);
        self.designer_window(&ctx);
        self.parts_window(&ctx);
        self.parts_bulk_dialog(&ctx);
        self.dxf_report_dialog(&ctx);
        self.auto_assign_dialog(&ctx);
        self.pin_offer_dialog(&ctx);
        self.company_pin_offer_dialog(&ctx);
        self.describe_recipes_dialog(&ctx);
        self.project_settings_dialog(&ctx);
        self.plant_options_dialog(&ctx);
        self.project_rules_dialog(&ctx);
        self.device_renumber_dialog(&ctx);
        self.tidy_page_window(&ctx);
        self.find_replace_window(&ctx);
        self.arrange_window(&ctx);
        self.select_like_window(&ctx);
        self.another_contact_window(&ctx);
        self.connect_row_window(&ctx);
        self.supply_each_window(&ctx);
        self.across_coil_window(&ctx);
        self.copy_group_window(&ctx);
        self.wire_terminals_window(&ctx);
        self.parallel_contact_window(&ctx);
        self.swap_symbol_window(&ctx);
        self.drawing_check_window(&ctx);
        self.insert_pages_window(&ctx);
        self.location_frame_window(&ctx);
        self.page_templates_window(&ctx);
        self.shapes_window(&ctx);
        self.table_window(&ctx);
        self.repeat_window(&ctx);
        self.wire_key_window(&ctx);
        self.copies_window(&ctx);
        self.make_room_window(&ctx);
        self.insert_object_window(&ctx);
        self.dropped_on_drawing(&ctx);
        self.text_settings_window(&ctx);
        self.move_to_page_window(&ctx);
        self.selection_sheet_window(&ctx);
        self.macro_browser_window(&ctx);
        self.macro_save_dialog(&ctx);
        self.macro_place_window(&ctx);
        self.macro_editor_window(&ctx);
        self.custom_device_window(&ctx);
        self.terminal_config_window(&ctx);
        self.device_table_window(&ctx);
        self.options_window(&ctx);
        self.generate_window(&ctx);
        self.place_list_window(&ctx);
        self.connect_list_window(&ctx);
        self.text_circuit_window(&ctx);
        self.issue_revision_dialog(&ctx);
        self.restore_ask_dialog(&ctx);
        self.handover_ask_dialog(&ctx);
        self.revision_history_window(&ctx);
        self.backups_window(&ctx);
        self.compare_window(&ctx);
        self.revision_matrix_window(&ctx);
        self.aml_import_dialog(&ctx);
        self.eplan_import_dialog(&ctx);
        self.eplan_guide_dialog(&ctx);
        self.controller_import_dialog(&ctx);
        self.addons_windows(&ctx);
        self.poll_dwg(&ctx);
        self.example_job_overlay(&ctx);
        self.protection_window(&ctx);
        self.faults_window(&ctx);
        self.hoist_window(&ctx);
        self.hoist_3d_window(&ctx);
        self.crane_model_parts_window(&ctx);
        self.drive_run_window(&ctx);
        self.winch_scenarios_window(&ctx);
        self.motor_freq_window(&ctx);
        self.pump_pit_window(&ctx);
        self.air_unit_window(&ctx);
        self.filter_plant_window(&ctx);
        self.add_fault_window(&ctx);
        self.calculations_window(&ctx);
        self.design_review_window(&ctx);
        self.electrical_window(&ctx);
        self.safety_window(&ctx);
        self.risk_window(&ctx);
        self.assembly_doc_window(&ctx);
        self.languages_window(&ctx);
        self.title_block_window(&ctx);
        self.wire_texts_window(&ctx);
        self.drawing_style_window(&ctx);
        self.page_table_window(&ctx);
        self.clean_up_window(&ctx);
        self.numbering_window(&ctx);
        self.number_prompt_window(&ctx);
        self.net_trace_window(&ctx);
        self.terminal_edit_windows(&ctx);
        self.page_form_dialog(&ctx);
        self.sheet_import_dialog(&ctx);
        self.outline_dialogs(&ctx);
        for id in std::mem::take(&mut self.cabinet.heat.ran) {
            self.learn_command(id);
        }
        let asked = std::mem::take(&mut self.cabinet.heat.app_commands);
        self.wb.queued.extend(asked);
        for id in std::mem::take(&mut self.wb.queued) {
            self.run_command(&ctx, id, None);
        }
        if let Some(place) = self.wb.jump.deferred.take() {
            self.jump(place, true);
        }
        self.place_hold_tick(&ctx);
        self.place_wheel(&ctx);
        self.keep_wheel_and_place_menu_apart();

        for action in picked {
            self.run(&ctx, action);
        }
        for command in commands {
            self.run_key_command(&ctx, command);
        }
        self.enforce_read_only();
        // Controls of windows and panels that note their place from the
        // context (the cabinet's cards, Safety, Parts, Wiring...).
        for a in cabinet::bar::take_noted(&ctx) {
            self.anchor_clicked(a.id, a.rect, a.label, a.clicked);
        }
        self.learn_end_frame();
    }

    /// A project opened read-only is never changed. Every edit path goes
    /// through the document, so whatever got through this frame (a canvas
    /// gesture, an outline rename, a menu command) is undone at once, and
    /// the user is told once how to get an editable copy. Nothing is
    /// recorded, so nothing reaches the file.
    pub(super) fn enforce_read_only(&mut self) {
        if !self.backend.is_read_only() {
            return;
        }
        let mut undone = false;
        for _ in 0..10_000 {
            if !self.backend.document().is_some_and(|d| d.can_undo()) {
                break;
            }
            self.undo_redo(false);
            undone = true;
        }
        if undone {
            self.message(
                Level::Info,
                "This project is open read-only, so the change was taken back. Use File > Save as to keep an editable copy.",
            );
        }
    }

    /// Draws the current workspace's view into `ui`.
    pub(super) fn workspace_view(&mut self, ui: &mut egui::Ui, picked: &mut Vec<Action>) {
        if self.is_open() && self.workspace() == workspace::Workspace::Cabinet {
            self.cabinet_show(ui);
            self.live_plate_apply(ui.ctx());
            self.touch_bar(ui.ctx(), ui.min_rect());
        } else if self.is_open() && self.workspace() == workspace::Workspace::View3d {
            self.view3d_show(ui);
            self.touch_bar(ui.ctx(), ui.min_rect());
            for a in cabinet::bar::take_noted(ui.ctx()) {
                self.anchor_clicked(a.id, a.rect, a.label, a.clicked);
            }
        } else if self.is_open() && self.workspace() == workspace::Workspace::Reports {
            self.reports_central(ui);
        } else if self.is_open() {
            self.update_marks();
            self.update_sheet();
            self.update_underlay();
            let pointed = self.learn_pointed_area();
            if let Some(view) = self.canvas.schematic() {
                view.canvas.set_pointed(pointed);
            }
            let open = self
                .current_page
                .and_then(|page| OpenPage::new(&mut *self.backend, page));
            self.canvas.show(ui, open);
            self.wb.clip.shift_held = ui.input(|i| i.modifiers.shift);
            self.after_canvas();
            self.after_canvas_frame();
            self.flag_click();
            self.wb.pointer.canvas_area = Some((ui.layer_id(), ui.min_rect()));
            self.flag_corner(ui.ctx());
            self.touch_bar(ui.ctx(), ui.min_rect());
        } else {
            self.start_screen(ui, picked);
        }
    }

    /// Follows up on what the canvas did this frame: its edits reach the
    /// other views, and a page it asked for is opened.
    pub(super) fn after_canvas(&mut self) {
        let changes = self.canvas.take_changes();

        if self.backend.is_read_only() {
            self.enforce_read_only();
        } else if !changes.is_empty() && self.commissioning_locks_edits() {
            // Commissioning mode checks the drawing against the machine; a
            // stray touch must not move a wire. One undo takes it back.
            self.undo_redo(false);
            let asked = std::time::Instant::now();
            self.message(
                Level::Info,
                "Commissioning is read-only. Close it (Ctrl+K, Commissioning) to edit.",
            );
            self.show_command_answer(asked);
        } else if !changes.is_empty() {
            self.reports_heard(&changes);
            self.mark_earthed_terminals(&changes);
            self.sync_source_outputs(&changes);
            self.sync_plc_address_texts(&changes);
            self.fix_current_page();
        }
        if let Some(page) = self.canvas.take_page_request() {
            self.show_page(page);
        }
        // Page Up and Page Down with the pointer on the drawing are read by the editor: a lesson
        // step that waits for the command hears them too.
        if let Some(command) = self.canvas.schematic().and_then(|v| v.take_page_key()) {
            self.learn_command(command);
        }
        self.after_paste_click(self.wb.clip.shift_held);
        let asked = self.canvas.take_commands();
        self.wb.queued.extend(asked);
        self.follow_note_jump();
        if let Some(said) = self
            .canvas
            .schematic()
            .and_then(|v| v.editor.take_dropped_note())
        {
            self.message(Level::Info, said);
        }
        self.floor_plan_routes();
        let cable = self
            .canvas
            .schematic()
            .and_then(|v| v.editor.take_cable_request());
        if let Some(wires) = cable {
            self.make_cable(&wires);
        }
    }

    /// A wire drawn to ground or a PE potential earths the terminals on
    /// its net (DESIGN.md §4, PE terminals). Runs only when a wire was
    /// added or reconnected, never on every edit, and joins the edit's undo
    /// step; a terminal toggled by hand is left alone.
    pub(super) fn mark_earthed_terminals(&mut self, changes: &novo_core::ChangeSet) {
        if !changes
            .added
            .iter()
            .chain(&changes.modified)
            .any(|id| matches!(id, novo_core::AnyId::Wire(_)))
        {
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let netlist = novo_core::Netlist::build(doc.project());
        if novo_terminals::earthed_terminals(doc.project(), &netlist).is_empty() {
            return;
        }
        if let Ok((_, extra)) = doc.amend_last("Mark PE terminals", novo_terminals::mark_earthed) {
            self.changed_outside_canvas(&extra);
        }
    }

    /// A power supply or transformer names its output nets after the device
    /// (`-T1:L+`) and carries the output voltage of the device or its part.
    /// When a tag, a typed voltage or a chosen part changes, the nets follow
    /// in the same undo step. Does nothing, and adds no step, when none is
    /// stale.
    pub(in crate::app) fn sync_source_outputs(&mut self, changes: &novo_core::ChangeSet) {
        use novo_core::AnyId;
        let added: Vec<novo_core::SymbolId> = changes
            .added
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .collect();
        let touches = !added.is_empty()
            || changes.modified.iter().any(|id| {
                matches!(
                    id,
                    AnyId::Device(_) | AnyId::Part(_) | AnyId::Symbol(_) | AnyId::Wire(_)
                )
            });
        if !touches {
            return;
        }
        let builtin;
        let catalog = match self.canvas.schematic_ref() {
            Some(view) => &view.editor.catalog,
            None => {
                builtin = novo_editor::Catalog::builtin();
                &builtin
            }
        };
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let new_sources = added.iter().any(|&s| {
            doc.project().symbol(s).is_some_and(|i| {
                matches!(i.role, novo_core::SymbolRole::Device { .. })
                    && i.feeds.is_empty()
                    && catalog
                        .get(&i.symbol.0)
                        .is_some_and(|d| !novo_editor::sources::outputs(d, None, None).is_empty())
            })
        });
        if !new_sources && novo_editor::sources::pending(doc.project(), catalog).is_empty() {
            return;
        }
        if let Ok((_, extra)) = doc.amend_last("Update source nets", |tx| {
            novo_editor::sources::declare_symbols(tx, catalog, &added)?;
            novo_editor::sources::refresh(tx, catalog).map(|_| ())
        }) {
            self.changed_outside_canvas(&extra);
        }
    }

    pub(super) fn modal_open(&self) -> bool {
        self.wb.pointer.wheel.is_some() || self.modal_open_but_wheel()
    }

    pub(super) fn modal_open_but_wheel(&self) -> bool {
        self.show_about
            || self.show_whats_new
            || self.show_numbers
            || self.wb.plc.renumber.is_some()
            || self.wb.sheet_windows.page_form.is_some()
            || self.wb.sheet_windows.import.is_some()
            || self.wb.plc.list.is_some()
            || self.ol.dialog_open()
            || self.backend.recovery_offer().is_some()
            || self.leaving.is_some()
            || self.crash_report.is_some()
    }

    pub(super) fn update_title(&mut self, ctx: &egui::Context) {
        let title = match self.project_name() {
            Some(name) => {
                let ro = if self.backend.is_read_only() {
                    " (read-only)"
                } else {
                    ""
                };
                // A copy carries the project's name, so say which file this is.
                let copy = self
                    .project_path
                    .as_deref()
                    .and_then(|p| p.file_stem()?.to_str())
                    .filter(|s| s.contains(" (backup "))
                    .map_or("", |_| " (backup copy)");
                format!("{name}{copy}{ro}{} - {APP_NAME}", self.standard_suffix())
            }
            None => APP_NAME.to_owned(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    // ------------------------------------------------------------------
    // Workbench chrome

    /// Whether the outline takes space beside the canvas: the user's
    /// choice, otherwise only on wide windows.
    pub(super) fn outline_pinned(&self) -> bool {
        if self.commissioning_pins_panel() {
            return true;
        }
        self.settings
            .outline_pinned
            .unwrap_or(self.window_width >= PIN_OUTLINE_FROM)
    }

    /// The outline's width: wider in the Commissioning workspace at a tablet
    /// window, where the touch targets need the room.
    pub(super) fn outline_width(&self) -> f32 {
        if self.commissioning_tablet() {
            commissioning::TABLET_PANEL_WIDTH
        } else {
            // What the pinned column was dragged to, else the usual width.
            self.wb.outline_shown.unwrap_or(OUTLINE_WIDTH)
        }
    }

    /// Shows `page` on the canvas.
    pub(super) fn show_page(&mut self, page: PageId) {
        if self.current_page != Some(page) {
            self.wb.sheet_windows.sheet = 0;
        }
        self.current_page = Some(page);
        if self.wb.jump.pending.is_some_and(|p| p.page != page) {
            self.wb.jump.pending = None;
        }
        // A page is a schematic page: picking one leaves the Cabinet, the
        // Reports and the 3D view. Commissioning is the schematic page, so
        // a jump inside it stays there.
        if self.workspace() != workspace::Workspace::Commissioning {
            self.switch_workspace(workspace::Workspace::Schematic);
        }
    }

    /// Shows sheet `sheet` of a generated page (0 for any other page).
    pub(crate) fn show_sheet(&mut self, page: PageId, sheet: usize) {
        self.show_page(page);
        self.wb.sheet_windows.sheet = sheet;
    }

    /// Autosave state for the top bar.
    pub(super) fn saved_state(&self) -> &'static str {
        if !self.is_open() {
            ""
        } else if self.backend.is_read_only() {
            "Read-only"
        } else if self.project_path.is_none() {
            "Not saved yet"
        } else if self.is_dirty() {
            "Unsaved changes"
        } else if self.wb.recovered.is_some() {
            // Saved, yes, but the file is a rebuilt copy: not the same claim.
            "Saved (recovered copy)"
        } else {
            "Saved"
        }
    }
}

/// The text or number box that has the keyboard, if one has.
fn box_typed_in(ctx: &egui::Context) -> Option<egui::Id> {
    let id = ctx.memory(|m| m.focused())?;
    egui::TextEdit::load_state(ctx, id).map(|_| id)
}

/// Where input waits, and the box it waits for, while that box is left.
/// A box's frame reaches this far round its text.
const FRAME: egui::Vec2 = egui::vec2(6.0, 4.0);
const HELD: &str = "input_held_until_the_box_is_left";
const TO_LEAVE: &str = "the_box_to_leave";
const CLOSE_AGAIN: &str = "close_once_the_box_is_left";
const KEYMAP: &str = "keymap_for_the_box_typed_in";

/// Keys a text box handles itself, or that end the typing in it.
fn edits_text(key: egui::Key) -> bool {
    use egui::Key as K;
    matches!(
        key,
        K::A | K::C | K::V | K::X | K::Y | K::Z | K::Enter | K::Escape | K::Tab | K::Backspace
    ) || matches!(
        key,
        K::Delete | K::Home | K::End | K::ArrowLeft | K::ArrowRight | K::ArrowUp | K::ArrowDown
    )
}

/// Holds back the input that would take away the box being typed in, until the box has
/// been left: a press outside it, or the key of a command.
///
/// A box commits when it is drawn again after losing the keyboard. A press on the drawing
/// changes the selection as the button goes down, a press on a window's close button closes
/// it, and a command key can switch pages or save: each could come before the box was drawn,
/// and what was typed was thrown away without a word (CHW-89, PW-C-094). So the box is left
/// first and drawn once on the unchanged project, and the input arrives one frame later.
/// A press on a popup (a list of suggestions under a box) keeps the focus.
///
/// This works on the raw input, before egui reads it, so no window or panel needs its own
/// rule, whatever order they are drawn in. It is an egui plugin so that it also sees the
/// input of the QA runner, which arrives after the window system's.
#[derive(Default)]
struct LeaveTheBoxFirst {
    /// Where the box being typed in was drawn last.
    at: Option<(egui::Id, egui::Rect)>,
}

impl egui::Plugin for LeaveTheBoxFirst {
    fn debug_name(&self) -> &'static str {
        "kopercad-leave-the-box-first"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        hold_what_would_take_the_box_away(ctx, self.at, input);
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        // Where the text box with the keyboard says it is. `Context::read_response` is not
        // used: it acts on the last click, and takes the focus from a box it did not hit.
        let drawn = output
            .platform_output
            .ime
            .map(|ime| ime.rect.expand2(FRAME));
        self.at = box_typed_in(ctx).zip(drawn);
    }
}

fn hold_what_would_take_the_box_away(
    ctx: &egui::Context,
    at: Option<(egui::Id, egui::Rect)>,
    raw: &mut egui::RawInput,
) {
    let store = egui::Id::new(HELD);
    if let Some(mut held) = ctx.data_mut(|d| d.remove_temp::<Vec<egui::Event>>(store)) {
        held.append(&mut raw.events);
        raw.events = held;
        return;
    }
    let Some(id) = box_typed_in(ctx) else { return };
    let rect = at.filter(|(noted, _)| *noted == id).map(|(_, rect)| rect);
    // Asked only when a key needs it: most frames have none.
    let keymap = || ctx.data(|d| d.get_temp::<Keymap>(egui::Id::new(KEYMAP)));
    let takes_the_box = |event: &egui::Event| match event {
        egui::Event::PointerButton {
            pos, pressed: true, ..
        } => {
            let inside = rect.is_some_and(|r| r.contains(*pos));
            let on_popup = ctx
                .layer_id_at(*pos)
                .is_some_and(|l| !matches!(l.order, egui::Order::Background | egui::Order::Middle));
            !inside && !on_popup
        }
        egui::Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } => {
            // Ctrl with Alt is AltGr, which types characters.
            !edits_text(*key)
                && !(modifiers.ctrl && modifiers.alt)
                && crate::keys::chord_of(*key, *modifiers)
                    .zip(keymap())
                    .is_some_and(|(chord, keys)| keys.resolve(chord, Focus::TextField).is_some())
        }
        _ => false,
    };
    let Some(at) = raw.events.iter().position(takes_the_box) else {
        return;
    };
    let held = raw.events.split_off(at);
    ctx.data_mut(|d| {
        d.insert_temp(store, held);
        d.insert_temp(egui::Id::new(TO_LEAVE), id);
    });
    ctx.request_repaint();
}

/// Takes the keyboard from the box that input is waiting for, before anything is drawn.
fn leave_the_box_input_waits_for(ctx: &egui::Context) {
    let waiting = egui::Id::new(TO_LEAVE);
    if let Some(id) = ctx.data_mut(|d| {
        let id = d.get_temp::<egui::Id>(waiting);
        d.remove::<egui::Id>(waiting);
        id
    }) {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
}

impl NovoApp {
    /// Sets up the rule that a box is left before anything can take it away.
    fn keep_typed_values(&self, ctx: &egui::Context) {
        // Added once; egui ignores the later calls.
        ctx.add_plugin(LeaveTheBoxFirst::default());
        if ctx.text_edit_focused() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(KEYMAP), self.wb.keymap.clone()));
        }
        leave_the_box_input_waits_for(ctx);
    }

    /// The window's close button asks like File > Quit does, once a value still being
    /// typed has been taken in: it counts as an unsaved change.
    pub(super) fn answer_the_close_button(&mut self, ctx: &egui::Context) {
        let again = egui::Id::new(CLOSE_AGAIN);
        if ctx.data_mut(|d| d.remove_temp::<bool>(again)).is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.quitting || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        // Edited recipes are asked about first; the project's own question waits for the next
        // press, so that two windows never ask at once.
        if self.ask_about_recipes_before_closing() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }
        if let Some(id) = box_typed_in(ctx) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.memory_mut(|m| m.surrender_focus(id));
            ctx.data_mut(|d| d.insert_temp(again, true));
            ctx.request_repaint();
        } else if self.is_open() && self.is_dirty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave_then(ctx, Leaving::Quit);
        }
    }
}

/// Typing that arrives in the same input batch as a mouse release waits one frame.
///
/// A text box that the click focuses is focused only while it is drawn, so it ignores the text
/// of that frame: "480 ms" typed right behind a click became "80 ms" in a safety record, and the
/// same hit every other box (tags, values, sizes). Held for one frame, the characters reach
/// the box that the click focused. The same keys would otherwise also run as shortcuts, because
/// no box has the focus yet. Only plain characters wait; commands (with Ctrl, Alt or Cmd) and
/// keys like Enter and Escape go through at once.
pub(super) fn hold_typing_behind_a_click(ctx: &egui::Context) {
    let key = egui::Id::new("typing_held_behind_a_click");
    let held: Vec<egui::Event> = ctx
        .data_mut(|d| d.remove_temp::<Vec<egui::Event>>(key))
        .unwrap_or_default();
    let later = ctx.input_mut(|i| {
        let released = i
            .events
            .iter()
            .position(|e| matches!(e, egui::Event::PointerButton { pressed: false, .. }));
        let mut later = Vec::new();
        if let Some(at) = released {
            let tail = i.events.split_off(at + 1);
            for e in tail {
                let plain = match &e {
                    egui::Event::Text(_) => true,
                    egui::Event::Key { key, modifiers, .. } => {
                        !modifiers.command
                            && !modifiers.ctrl
                            && !modifiers.alt
                            && (key.symbol_or_name().chars().count() == 1)
                    }
                    _ => false,
                };
                if plain {
                    later.push(e);
                } else {
                    i.events.push(e);
                }
            }
        }
        if !held.is_empty() {
            let rest = std::mem::take(&mut i.events);
            i.events = held.into_iter().chain(rest).collect();
        }
        later
    });
    if !later.is_empty() {
        ctx.data_mut(|d| d.insert_temp(key, later));
        ctx.request_repaint();
    }
}
