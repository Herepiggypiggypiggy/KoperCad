//! `run_command`: runs a novo-workflow command by id.

use eframe::egui;
use novo_core::AnyId;
use novo_editor::EditorKey;
use novo_editor::tool::WiringMode;
use novo_plc::link::LinkFormat;
use novo_workflow::centres::Centre;
use novo_workflow::keymap::FAVOURITE_COMMANDS;
use novo_workflow::palette::Mode;

use novo_view3d::camera::ViewPreset;
use novo_view3d::scene::ItemKind;

use super::Drawer;
use crate::actions::Action;
use crate::app::standards::report::StandardsFormat;
use crate::app::view3d::Pending;
use crate::app::view3d::options::ViewOption;
use crate::app::workspace::Workspace;
use crate::app::{Level, NovoApp};

impl NovoApp {
    /// Runs a command by its novo-workflow id, from a key or the command
    /// field. `argument` is what was typed after its verb.
    pub(in crate::app) fn run_command(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        argument: Option<&str>,
    ) {
        // An export's Save dialog opens in the project's chosen output folder
        // while the command runs, and nothing else is moved.
        if id.starts_with("export.") {
            crate::dialogs::set_output_dir(self.chosen_output_folder());
        }
        self.learn.running = Some(id.to_owned());
        let asked = std::time::Instant::now();
        self.run_command_inner(ctx, id, argument);
        self.show_command_answer(asked);
        self.learn.running = None;
        crate::dialogs::set_output_dir(None);
    }

    /// What a command answered stays on the status bar while its device is
    /// selected: the cross references there would otherwise hide it and the
    /// command would read as doing nothing.
    pub(in crate::app) fn show_command_answer(&mut self, asked: std::time::Instant) {
        let Some(symbol) = self.selected_symbol() else {
            return;
        };
        let answer = self.messages.iter().rev().find(|m| {
            m.level == Level::Info && !m.dismissed && m.action.is_none() && m.at >= asked
        });
        if let Some(answer) = answer {
            self.wb.issue_ui.jumped = Some((answer.text.clone(), symbol));
        }
    }

    fn run_command_inner(&mut self, ctx: &egui::Context, id: &str, argument: Option<&str>) {
        crate::diag::note_command(id);
        if id.starts_with("export.") {
            self.wb.exports.command = id.to_owned();
        }
        self.learn_command(id);
        // The other Simulate commands open their own views: the live view
        // does not stay switched on behind them.
        if matches!(
            id,
            "simulate.motor-start" | "view.protection" | "heat.simulate"
        ) {
            self.wb.live.leave();
        }
        if id == "help.learn" || id.starts_with("learn.") {
            self.learn_run_command(id, argument);
            return;
        }
        if let Some(slot) = FAVOURITE_COMMANDS.iter().position(|&c| c == id) {
            let digit = (slot + 1).to_string();
            let target = self.with_field(|field, sources| field.pick_shortcut(&digit, sources));
            if let Some(target) = target {
                self.run_target(ctx, target);
            }
            return;
        }
        if let Some(action) = Action::from_id(id) {
            if action == Action::CommandPalette {
                self.tour_tick("commands");
                self.wb.field.open_search(ctx);
            } else {
                self.run(ctx, action);
            }
            return;
        }
        if id == "edit.duplicate" {
            self.tour_tick("duplicate");
        }
        if self.workspace() == Workspace::Cabinet
            && matches!(id, "edit.rotate" | "edit.delete" | "edit.select_all")
        {
            self.cabinet.keys.push(id.to_owned());
            return;
        }
        let pointer = ctx.pointer_latest_pos();
        match id {
            "view.cabinet_table" if self.is_open() => {
                let showing = self.workspace() == Workspace::Cabinet && self.cabinet.table;
                self.cabinet.table = !showing;
                if showing {
                    // The second press: back from the table to the plate.
                    self.learn_signal("cabinet_table_closed");
                }
                self.switch_workspace(Workspace::Cabinet);
            }
            "view.zoom_selection" => {
                let selection = self.selection();
                if let Some(view) = self.canvas.schematic() {
                    view.canvas
                        .zoom_to(selection.iter().map(|&id| novo_canvas::model::item_id(id)));
                }
            }
            "view.fit_sheet" if self.is_open() => {
                if self.workspace() == Workspace::View3d {
                    self.view3d.pending = Some(crate::app::view3d::Pending::Fit);
                } else {
                    self.canvas.zoom_to_sheet();
                }
            }
            "cabinet.arrange_all"
            | "cabinet.arrange_onto_rail"
            | "cabinet.arrange_rails"
            | "cabinet.arrange_ducts"
            | "cabinet.arrange_group"
            | "cabinet.arrange_group_wiring"
            | "cabinet.arrange_group_heat"
            | "cabinet.arrange_group_both"
            | "cabinet.arrange_tight"
            | "cabinet.arrange_even"
                if self.is_open() =>
            {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.cabinet.keys.push(id.to_owned());
            }
            "cabinet.place-all" if self.is_open() => {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.cabinet.keys.push(id.to_owned());
            }
            "heat.toggle" | "heat.airflow" | "heat.contours" | "heat.simulate"
            | "heat.cooler_layout"
                if self.is_open() =>
            {
                // In the 3D view the Heat command flips the one heat switch
                // in place (`view3d_options`); elsewhere it is the Cabinet's.
                if id == "heat.toggle" && self.workspace() == Workspace::View3d {
                    self.toggle_view3d_option(ViewOption::Heat);
                } else {
                    // Simulate and Cooler layout stay in the 3D view when it is
                    // the one open.
                    let stays = matches!(id, "heat.simulate" | "heat.cooler_layout")
                        && self.workspace() == Workspace::View3d;
                    if !stays {
                        self.switch_workspace(Workspace::Cabinet);
                        self.cabinet.table = false;
                    } else {
                        // The run's progress and stop button live in the panel.
                        self.cabinet.heat.on = true;
                    }
                    self.cabinet.heat.command(id);
                    if id == "heat.contours" && self.cabinet.heat.solution.is_none() {
                        self.message(
                            Level::Info,
                            "Contours show after a heat run: press Simulate",
                        );
                    }
                }
            }
            "heat.show" if self.is_open() => {
                // Unlike the toggle this only ever switches Heat on, so a
                // script or a lesson gets the same view whatever it was.
                if self.workspace() != Workspace::View3d {
                    self.switch_workspace(Workspace::Cabinet);
                    self.cabinet.table = false;
                }
                self.cabinet.heat.on = true;
            }
            "heat.cooling_whatif" if self.is_open() => {
                // The preview is drawn in the 3D view, so the wizard lives there.
                self.switch_workspace(Workspace::View3d);
                self.cabinet.heat.command(id);
            }
            "heat.export_vtk" if self.is_open() => {
                self.export_heat_vtk();
            }
            "heat.open_paraview" if self.is_open() => {
                self.open_heat_in_paraview();
            }
            "heat.cooling_advice" if self.is_open() => {
                // Stays in the 3D view when it is the one open.
                if self.workspace() != Workspace::View3d {
                    self.switch_workspace(Workspace::Cabinet);
                    self.cabinet.table = false;
                }
                self.cabinet.heat.command(id);
            }
            "heat.vents" | "heat.add_filter_fan" | "heat.add_grille" | "heat.add_exhaust_fan"
                if self.is_open() =>
            {
                // The panel adds the opening: it knows the cabinet it is drawn in. It is
                // the same panel in the Cabinet and the 3D view: stay where you are.
                if self.workspace() != Workspace::Cabinet {
                    self.switch_workspace(Workspace::View3d);
                }
                self.cabinet.heat.on = true;
                let preset = match id {
                    "heat.add_grille" => Some(0),
                    "heat.add_filter_fan" => Some(2),
                    "heat.add_exhaust_fan" => Some(4),
                    _ => None,
                };
                if preset.is_some() {
                    self.cabinet.heat.settings.requested = preset;
                }
            }
            // The wheel and the place menu are never open together.
            "tool.place" if self.wb.pointer.wheel.is_some() => {}
            "tool.place" => match argument.filter(|a| !a.trim().is_empty()) {
                Some(text) => self.wb.field.open_with(Mode::Place, text, pointer),
                None => {
                    self.wb.field.open(Mode::Place, pointer);
                    self.learn_signal("place_opened");
                }
            },
            "view.command_field_here" => self.wb.field.open(Mode::All, pointer),
            "tool.connect" => {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.begin_wire();
                }
            }
            "tool.repeat" => {
                let selection = self.selection();
                let done =
                    self.with_editor(|editor, doc| editor.key(doc, EditorKey::Repeat, &selection));
                if done == Some(false) {
                    self.message(
                        Level::Info,
                        "No tool to repeat yet: use a tool once, then repeat it".to_owned(),
                    );
                }
            }
            "tool.cable" => {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.begin_cable();
                }
            }
            "draw.floor_plan" => self.wb.floor_plan = true,
            "draw.text" => {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.begin_text();
                }
            }
            "net.select" => self.select_net(),
            "net.trace" => self.trace_net(),
            "help.keymap_file" => self.open_keymap_file(),
            "help.manual" => self.open_manual(None),
            "help.context" => self.open_manual(Some(self.help_topic())),
            "help.open_log_folder" => self.open_log_folder(),
            "help.copy_problem_report" => self.copy_problem_report(ctx),
            "wire.end_on_part" => {
                let wiring = self
                    .canvas
                    .schematic_ref()
                    .is_some_and(|v| v.editor.is_wiring());
                if wiring {
                    self.editor_key(EditorKey::EndOnPart);
                } else {
                    self.message(Level::Info, "Start a wire first, then point at a part");
                }
            }
            "wire.next_pin" => {
                let wiring = self
                    .canvas
                    .schematic_ref()
                    .is_some_and(|v| v.editor.is_wiring());
                if !wiring {
                    self.message(
                        Level::Info,
                        "Start a wire first, then press Tab for the next point",
                    );
                }
                // Tab must not leave the drawing: egui's own focus move to
                // the next widget is undone, as for the next proposal.
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                self.editor_key(EditorKey::NextPin)
            }
            "edit.rotate" => self.editor_key(EditorKey::Rotate),
            "edit.mirror" => self.editor_key(EditorKey::Mirror),
            "edit.duplicate" if self.workspace() == Workspace::View3d => self.view3d_duplicate(),
            "view.3d_duplicate" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d_duplicate();
            }
            "edit.reset_note" => {
                let selection = self.selection();
                self.with_editor(|editor, doc| editor.reset_notes(doc, &selection));
            }
            "edit.duplicate" => self.duplicate_selection(),
            "edit.snap_to_grid" => self.snap_to_grid_command(),
            "draw.table" => self.open_table(),
            "draw.repeat" => self.open_repeat(),
            "draw.insert_object" => self.wb.engineering.insert_object = true,
            "wire.cut" => self.cut_wires(),
            "wire.join" => self.join_links(),
            "edit.copies" => self.open_copies(),
            "edit.make_room" => self.open_make_room(),
            "draw.shape" => self.open_shapes(argument),
            "draw.text_settings" => self.open_text_settings(),
            "edit.swap_symbol" => self.open_swap_symbol(),
            "draw.picture" => self.insert_picture(),
            "edit.location_frame" => self.toggle_location_frame(),
            "edit.take_out" => self.take_out_selection(),
            "edit.pick_only" => self.set_pick_only(argument),
            "edit.circuit_left" => self.exchange_circuit(false),
            "edit.circuit_right" => self.exchange_circuit(true),
            "edit.across_coil" => self.open_across_coil(),
            "edit.step_back" => self.step_in_line(false),
            "edit.step_on" => self.step_in_line(true),
            "edit.interlock" => self.interlock_coils(),
            "edit.parallel" => self.open_parallel_contact(argument),
            "wire.swap_ends" => self.swap_connections(),
            "edit.flip_contact" => self.flip_contacts(),
            "edit.series" => self.open_series_contact(argument),
            "edit.contacts_order" => self.contacts_in_order(),
            "edit.contact" => self.open_another_contact(argument),
            "edit.select_like" => self.open_select_like(argument),
            "edit.arrange" => self.open_arrange(argument),
            // In Reports the Ctrl+F on the filter box is the find: the drawing is not shown.
            "edit.find_replace"
                if self.workspace() == crate::app::workspace::Workspace::Reports =>
            {
                self.reports_view.focus_filter = true
            }
            "edit.find_replace" => self.open_find_replace(),
            "edit.copy" => self.copy_selection(ctx, false),
            "edit.cut" => self.copy_selection(ctx, true),
            "edit.paste" | "edit.paste_keep_tags" | "edit.paste_in_place" => self.paste_command(id),
            "view.override_marks" => {
                self.wb.override_marks ^= true;
                let said = if self.wb.override_marks {
                    "Override marks shown"
                } else {
                    "Override marks hidden"
                };
                self.message(Level::Info, said.to_owned());
            }
            "view.left_out" => {
                self.wb.ghost_left_out ^= true;
                let said = if self.wb.ghost_left_out {
                    "What the options leave out is ghosted"
                } else {
                    "Left-out parts are no longer ghosted"
                };
                self.message(Level::Info, said.to_owned());
            }
            "macro.save" => self.open_macro_save(argument),
            "macro.place" => self.macro_place_command(argument),
            "macro.edit" => self.open_macro_editor(argument),
            "device.create" => self.open_custom_device(argument),
            "terminal.custom" => self.open_terminal_config(argument),
            "edit.delete" if self.declines_proposal() => self.dismiss_proposal(),
            "edit.delete" => self.editor_key(EditorKey::Delete),
            "nav.next_page" | "nav.previous_page" => {
                let step = if id == "nav.next_page" { 1 } else { -1 };
                if let (Some(doc), Some(page)) = (self.backend.document(), self.current_page) {
                    match novo_editor::pages::neighbour(doc.project(), page, step) {
                        Some(to) => self.show_page(to),
                        None if step < 0 => self.message(Level::Info, "This is the first page"),
                        None => self.message(Level::Info, "This is the last page"),
                    }
                }
            }
            "part.descriptions" => self.toggle_page_descriptions(),
            "part.numbers_show" => self.set_all_part_numbers(true, false),
            "part.numbers_hide" => self.set_all_part_numbers(false, false),
            "part.numbers_show_page" => self.set_all_part_numbers(true, true),
            "part.numbers_hide_page" => self.set_all_part_numbers(false, true),
            "page.new" => self.new_page(),
            "page.rename" | "page.duplicate" | "page.delete" | "page.move_up"
            | "page.move_down" => self.page_command(id),
            "nav.partner" => self.go_partner(),
            "nav.show_schematic" => self.show_in_schematic(),
            "nav.show_cabinet" => self.show_on_plate(Workspace::Cabinet),
            "nav.show_3d" => self.show_on_plate(Workspace::View3d),
            "nav.all_references" => self.list_occurrences(),
            "nav.back" | "nav.forward" => self.go_history(id == "nav.back"),
            "proposal.accept" => self.accept_proposal(),
            "proposal.next" => {
                // Tab is "next proposal" on the drawing: egui's own focus
                // move to the next widget is undone.
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                // Connections proposed after a drop are the editor's; the
                // terminal proposals of the page come after them.
                let moved = self
                    .with_editor(|editor, _| {
                        !editor.proposals().is_empty() && editor.next_proposal()
                    })
                    .unwrap_or(false);
                if !moved {
                    if self.page_proposals().is_empty() {
                        self.message(Level::Info, "No proposals on this page");
                    }
                    self.next_proposal();
                }
            }
            "proposal.accept_all" => self.accept_all_proposals(),
            "edit.select_all" => self.select_all_on_page(),
            "terminal.connect"
            | "terminal.toggle_pe"
            | "terminal.disconnect"
            | "terminal.reset_pe"
            | "terminal.strip_up"
            | "terminal.strip_down"
            | "terminal.strip_lowest" => self.terminal_command(id),
            "terminal.add_spares"
            | "terminal.rename"
            | "terminal.renumber"
            | "terminal.join_duplicates"
            | "terminal.set_kind"
            | "terminal.set_level"
            | "terminal.set_block"
            | "terminal.set_jumper"
            | "terminal.order_up"
            | "terminal.order_down"
            | "terminal.order_potential"
            | "terminal.order_wire"
            | "terminal.rename_strip"
            | "terminal.style"
            | "terminal.restore_declined" => self.terminal_edit_command(id, argument),
            "interruption.renumber" => self.renumber_interruptions(),
            "feeds.number" => self.number_feeds(),
            "wires.autopilot" => self.open_autopilot(),
            "wires.number" => self.number_wires(),
            "wires.numbering" => self.open_numbering(
                novo_numbering::Mode::Fill,
                crate::app::numbering::Tab::Numbers,
            ),
            "wires.renumber" => self.open_numbering(
                novo_numbering::Mode::Renumber,
                crate::app::numbering::Tab::Preview,
            ),
            "wires.check_numbers" => self.open_numbering(
                novo_numbering::Mode::Fill,
                crate::app::numbering::Tab::Conflicts,
            ),
            "wires.set_number" => self.set_wire_number(argument),
            "wires.unlock_number" => self.unlock_wire_number(),
            "cable.rename" => self.rename_cable_command(argument),
            "cable.delete" => self.delete_cable_command(),
            "cable.retype" => self.retype_cable_command(argument),
            "cable.restore_proposals" => self.restore_declined_cables(),
            "view.terminals_drawer" => self.toggle_drawer(Drawer::Terminals),
            "view.cables_drawer" => self.toggle_drawer(Drawer::Cables),
            "view.devices_drawer" => self.toggle_drawer(Drawer::Devices),
            "view.toggle_marks" => self.wb.marks ^= true,
            "view.grid" => self.grid_command(argument),
            "view.touch_layout" => {
                let on = !self.settings.touch_layout();
                self.settings.set_touch_layout(on);
            }
            "view.toggle_references" => self.cycle_xref_view(),
            "view.hide_references_page" => self.toggle_page_references(),
            "view.hide_references_device" => self.toggle_device_references(),
            "view.reports" => self.switch_workspace(crate::app::workspace::Workspace::Reports),
            "view.3d" => self.switch_workspace(Workspace::View3d),
            "view.3d_assembly_next" | "view.3d_assembly_previous" => {
                self.switch_workspace(Workspace::View3d);
                let last = self.view3d.assembly_steps.len();
                let c = &mut self.view3d.controls;
                c.wire_it = None;
                c.assembly = crate::app::view3d::build_order::step_by(
                    c.assembly,
                    last,
                    id == "view.3d_assembly_next",
                );
            }
            "view.3d_wire_it_next" | "view.3d_wire_it_previous" => {
                self.switch_workspace(Workspace::View3d);
                let last = self.view3d.wire_it.len().saturating_sub(1);
                let c = &mut self.view3d.controls;
                c.assembly = None;
                c.wire_it = Some(match c.wire_it {
                    None => crate::app::view3d::wire_it::RESUME,
                    Some(at) => crate::app::view3d::wire_it::step_by(
                        at.min(last),
                        last,
                        id == "view.3d_wire_it_next",
                    ),
                });
            }
            "view.3d_wire_it_done" => {
                self.switch_workspace(Workspace::View3d);
                if let Some(at) = self.view3d.controls.wire_it
                    && let Some(step) = self.view3d.wire_it.step(at)
                {
                    let last = self.view3d.wire_it.len().saturating_sub(1);
                    self.view3d
                        .wire_it
                        .pending
                        .push(crate::app::view3d::wire_it::Tick { step, on: true });
                    self.view3d.controls.wire_it = Some(crate::app::view3d::wire_it::step_by(
                        at.min(last),
                        last,
                        true,
                    ));
                }
            }
            "export.wireit" => {
                self.ask_wire_it();
            }
            "view.3d_quality" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d.view.reset_quality();
            }
            "view.3d_door" => {
                self.switch_workspace(Workspace::View3d);
                let limit = self.view3d_door_limit();
                let controls = &mut self.view3d.controls;
                controls.layers.door = true;
                controls.toggle_door(limit);
            }
            // Every switch of the 3D view is one option with one owner
            // (`view3d_options`): the toolbar, these commands and the menu
            // rows all go through it.
            _ if id != "heat.toggle" && ViewOption::from_command(id).is_some() => {
                if let Some(option) = ViewOption::from_command(id) {
                    if option == ViewOption::Lineup && self.cabinet_sections() < 2 {
                        self.message(Level::Info, "The lineup needs two or more cabinet sections");
                    }
                    self.switch_workspace(Workspace::View3d);
                    self.toggle_view3d_option(option);
                }
            }
            "view.3d_save_view" => {
                // Saved in the view's next frame, once the camera is fitted.
                self.switch_workspace(Workspace::View3d);
                self.view3d.save_view = true;
            }
            "view.3d_align_left"
            | "view.3d_align_hcentre"
            | "view.3d_align_right"
            | "view.3d_align_top"
            | "view.3d_align_vcentre"
            | "view.3d_align_bottom"
            | "view.3d_spread_h"
            | "view.3d_spread_v" => {
                self.switch_workspace(Workspace::View3d);
                if let Some(op) = crate::app::view3d::align::Op::from_command(id) {
                    self.view3d_arrange(op);
                }
            }
            "view.emc_nets" => self.toggle_emc_nets(),
            "view.3d_hints" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d.hints.toggle();
            }
            "view.3d_select_devices" | "view.3d_select_rails" | "view.3d_select_ducts" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d_select_kind(match id {
                    "view.3d_select_devices" => ItemKind::Device,
                    "view.3d_select_rails" => ItemKind::Rail,
                    _ => ItemKind::Duct,
                });
            }
            "view.3d_hide" | "view.3d_isolate" | "view.3d_show_all" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d_visibility(id);
            }
            "view.3d_position" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d.position.toggle();
            }
            "view.3d_place" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d.place.toggle();
            }
            "view.3d_stats" => {
                self.switch_workspace(Workspace::View3d);
                self.view3d.stats.toggle();
            }
            "view.iso" | "view.front" | "view.top" if self.is_open() => {
                self.switch_workspace(Workspace::View3d);
                self.view3d.pending = Some(match id {
                    "view.iso" => Pending::Preset(ViewPreset::Iso),
                    "view.front" => Pending::Preset(ViewPreset::Front),
                    _ => Pending::Preset(ViewPreset::Top),
                });
            }
            "export.bom" => {
                self.export_report("bom", crate::app::reports::view::ReportFormat::Excel);
            }
            "sim.factory" => self.show_or_toggle_site_builder(),
            "sim.pit" => self.toggle_pump_pit(),
            "sim.air_unit" => self.toggle_air_unit(),
            "sim.filter_plant" => self.toggle_filter_plant(),
            "export.reports" => {
                self.export_all_reports();
            }
            "sim.live" | "sim.why" | "sim.plc_program" | "sim.controller" | "sim.defects"
            | "sim.protection" | "sim.cogs" | "sim.recorder" => {
                // The live view and the PLC window draw only over the
                // schematic: go there first so the command is not silent.
                // Live itself also shows on the Cabinet and 3D views, so it stays there.
                let in_cabinet = id == "sim.live"
                    && matches!(self.workspace(), Workspace::Cabinet | Workspace::View3d);
                let elsewhere =
                    self.workspace() != Workspace::Schematic && self.is_open() && !in_cabinet;
                if elsewhere {
                    self.switch_workspace(Workspace::Schematic);
                    self.message(
                        Level::Info,
                        "Simulation runs on the schematic: switched to it",
                    );
                }
                if id == "sim.live" {
                    // Coming from another workspace, a live view that was left on
                    // stays on: the person asked to see it, not to stop it.
                    if !(elsewhere && self.wb.live.on) {
                        self.toggle_live();
                    }
                    // Switching Live on shows its card, also when it was folded up in an
                    // earlier session: a lesson says that the card opens (B7-23).
                    if self.wb.live.on {
                        crate::app::panel_dock::set_folded(ctx, "live_card", false);
                    }
                } else if id == "sim.controller" {
                    self.toggle_controller_panel();
                } else if id == "sim.defects" {
                    self.toggle_defects_panel();
                    // A card left folded from before would make the command seem to do nothing.
                    if self.wb.live.defects.open {
                        crate::app::panel_dock::set_folded(ctx, "defects_card", false);
                    }
                    // The Live card stays open where the stack has room for both; the stack
                    // folds panes itself (Inspector first) when it has not (R2B72-4).
                } else if id == "sim.protection" {
                    self.toggle_protection_panel();
                    if self.wb.live.protect.open {
                        crate::app::panel_dock::set_folded(ctx, "live_card", true);
                    }
                } else if id == "sim.recorder" {
                    self.toggle_recorder(ctx);
                } else if id == "sim.why" {
                    self.ask_why();
                } else if id == "sim.cogs" {
                    self.open_cogs();
                } else {
                    self.open_plc_program();
                }
            }
            _ if crate::app::reports::view::REPORT_COMMANDS
                .iter()
                .any(|(c, _)| *c == id) =>
            {
                if let Some((_, report)) = crate::app::reports::view::REPORT_COMMANDS
                    .iter()
                    .find(|(c, _)| *c == id)
                {
                    self.show_report(report);
                }
            }
            "sim.faults" => self.toggle_faults(),
            "sim.hoist" => self.toggle_hoist_run(),
            "sim.hoist3d" => self.toggle_hoist_3d(),
            "sim.drive_run" => self.toggle_drive_run(),
            "sim.winches" => self.toggle_winch_scenarios(),
            "sim.motor_curves" => self.toggle_motor_curves(),
            "sim.add_fault" => self.begin_add_fault(),
            "view.changes" => self.toggle_changes(argument),
            "view.wire_colours" => self.open_wire_key(argument),
            "view.commissioning" if self.workspace() == Workspace::Commissioning => {
                self.switch_workspace(Workspace::Schematic);
            }
            "view.commissioning" => self.switch_workspace(Workspace::Commissioning),
            "notes.panel" => self.toggle_notes_panel(),
            "notes.add" => self.begin_note(),
            "notes.next" => self.next_note(),
            "check.problems" => self.show_issues(false),
            "check.drawing" => self.toggle_drawing_check(),
            "check.calculations" => self.toggle_calculations(),
            "help.design_review" => self.toggle_design_review(),
            "check.electrical_inputs" => self.toggle_electrical(),
            "check.safety" => self.toggle_safety(),
            "check.risk" => self.toggle_risk(),
            "check.assembly" => self.toggle_assembly_doc(),
            "project.languages" => self.toggle_languages(),
            "project.drawing_style" => self.toggle_drawing_style(),
            "project.wire_texts" => self.wb.project.wire_texts ^= true,
            "project.title_block" => self.toggle_title_block(),
            "check.next_problem" => self.step_problem(true),
            "check.previous_problem" => self.step_problem(false),
            "edit.escape" => {
                // The same ladder Esc climbs on the drawing: the step in
                // progress, then the tool, then the selection.
                if let Some(view) = self.canvas.schematic()
                    && !view.editor.cancel_step()
                    && !view.editor.leave_tool()
                {
                    view.canvas.selection.clear();
                }
            }
            "edit.properties" | "edit.rename" => {
                // The inspector shows with the selection; the cursor goes in
                // its tag.
                let selection = self.selection();
                let device = self
                    .backend
                    .document()
                    .and_then(|d| crate::app::inspector::selected_device(d.project(), &selection));
                let one_wire = matches!(selection.as_slice(), [AnyId::Wire(_)]);
                if device.is_some() {
                    self.learn_signal("device_rename_started");
                    let tag = egui::Id::new("inspector_tag");
                    ctx.memory_mut(|m| m.request_focus(tag));
                    // Typing the new tag replaces the old one.
                    crate::app::inspector::select_all_when_focused(ctx, tag);
                } else if one_wire {
                    // F2 on a wire: the cursor goes in its wire number.
                    let number = egui::Id::new("wire_number");
                    ctx.memory_mut(|m| m.request_focus(number));
                    crate::app::inspector::select_all_when_focused(ctx, number);
                }
            }
            "tool.place_wheel" => self.open_wheel(ctx, Vec::new()),
            "wire.mode" => {
                let mode = match self.settings.wiring_mode() {
                    WiringMode::Corners => WiringMode::Lines,
                    WiringMode::Lines => WiringMode::Corners,
                };
                self.set_wiring_mode(mode, false);
            }
            "export.pdf" => self.export_pdf_command(),
            "export.print_preview" => self.open_print_preview(),
            "export.pdf_options" => self.open_pdf_options(),
            "export.change_report" => {
                self.export_change_report();
            }
            "export.commissioning" => self.export_commissioning_pdf(),
            "export.punch_list" => self.export_punch_list_pdf(),
            "export.standards_report" => {
                self.export_standards_report(StandardsFormat::Pdf);
            }
            "export.standards_xlsx" => {
                self.export_standards_report(StandardsFormat::Excel);
            }
            "export.plate" => {
                self.export_plate_pdf();
            }
            "export.plate_dxf" => {
                self.export_plate_dxf();
            }
            "export.drill_plan" => {
                self.export_drill_plan_pdf();
            }
            "export.pdf_page" => {
                self.export_pdf_page();
            }
            "export.report_pdf" => self.export_report_pdf_command(),
            "report.add_page" => self.add_report_page_command(argument),
            "export.assembly" => {
                self.export_assembly();
            }
            "export.workpack" => {
                self.ask_workpack();
            }
            "export.workpack_step" => {
                if let Some((id, mark)) = self.wb.workpack_step.take() {
                    self.ask_workpack_step(id, &mark);
                }
            }
            "export.safety_sheets" => {
                self.export_safety_sheets();
            }
            "export.handover" => self.ask_handover(),
            "export.workshop" => {
                self.export_workshop();
            }
            "export.scale_check" => {
                self.export_scale_check();
            }
            "export.bench_packet" => {
                self.export_bench_packet();
            }
            "export.kitting" => {
                self.export_kitting();
            }
            "export.sheets" => {
                self.export_spreadsheet();
            }
            "cabinet.routes" => self.toggle_cabinet_routes(),
            "cabinet.emc" => self.toggle_cabinet_emc(),
            "cabinet.rails" => self.toggle_cabinet_rails(),
            "cabinet.rules" if self.is_open() => {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.cabinet.rules.editor_open ^= true;
            }
            "cabinet.entries" if self.is_open() => {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.cabinet.entries_open ^= true;
            }
            "cabinet.cutlist" if self.is_open() => {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.cabinet.rules.cut_open ^= true;
            }
            "cabinet.plate" if self.is_open() => {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.cabinet.keys.push(id.to_owned());
            }
            "cabinet.door" => self.open_cabinet_door(),
            "cabinet.surface" if self.is_open() => {
                self.switch_workspace(Workspace::Cabinet);
                self.cabinet.table = false;
                self.open_cabinet_surfaces();
            }
            "export.wirecut" => {
                self.export_wire_cut();
            }
            "export.wirecut_xlsx" => {
                self.export_wire_production();
            }
            "export.wiring_dxf" => self.export_wiring_dxf_of_panel(),
            "export.lineup_dxf" => {
                self.export_lineup_dxf();
            }
            "export.lineup_pdf" => {
                self.export_lineup_pdf();
            }
            "export.wirecut_page" => self.add_wire_production_page(),
            "view.bench" => self.open_bench(),
            "view.build" => self.open_build_mode(),
            "report.designer" => self.open_designer(),
            "export.bench_cut" => {
                self.export_bench_cut();
            }
            "export.ferrules" => {
                self.export_ferrules();
            }
            "export.labels" => {
                self.export_labels();
            }
            "export.sheets_csv" => {
                self.export_spreadsheet_csv();
            }
            "page.copy_group" => self.open_copy_group(),
            "page.table" => self.toggle_page_table(),
            "project.clean_up" => self.toggle_clean_up(),
            "page.function_row" => self.function_row(argument),
            "page.templates" => self.toggle_page_templates(),
            "file.import_pages" => self.insert_pages(),
            "file.import_dxf_background" => self.import_dxf_background(),
            "view.background" => self.toggle_background(),
            "view.background_place" => self.open_background_panel(),
            "ai.assistant" => self.open_assistant(),
            "file.remove_background" => self.remove_background(),
            "export.dxf_page" => {
                self.export_dxf(crate::app::dxf::DxfScope::CurrentPage);
            }
            "export.svg_page" => {
                self.export_page_picture(crate::app::page_export::Format::Svg);
            }
            "export.png_page" => {
                self.export_page_picture(crate::app::page_export::Format::Png);
            }
            "export.svg_all" => {
                self.export_all_pictures(crate::app::page_export::Format::Svg);
            }
            "export.png_all" => {
                self.export_all_pictures(crate::app::page_export::Format::Png);
            }
            "edit.copy_picture" => self.copy_page_picture(ctx),
            "export.dxf_all" => {
                self.export_dxf(crate::app::dxf::DxfScope::AllPages);
            }
            "import.spreadsheet" => self.import_sheet(),
            "export.step" => {
                self.export_step();
            }
            "export.glb" => {
                self.export_glb();
            }
            "export.eplan" => self.open_eplan_export(),
            "export.aml" => {
                self.export_aml();
            }
            "file.import_aml" => self.import_aml(),
            "file.import_controller" => {
                // Also reached from Ctrl+K and scripts, not only the menu row that greys.
                if self.addon_enabled(crate::app::addons::CONTROLLERS_ADDON) {
                    self.open_controller_import();
                } else {
                    self.message(Level::Info, crate::app::addons::CONTROLLERS_NEEDED);
                }
            }
            "addons.manage" => self.open_addons(),
            "file.export_centre" => self.open_centre(Centre::Export),
            "file.import_centre" => self.open_centre(Centre::Import),
            "file.start_centre" => self.open_centre(Centre::Start),
            "file.project_centre" => self.open_centre(Centre::Project),
            "edit.numbering_centre" => self.open_centre(Centre::Numbering),
            "edit.parts_centre" => self.open_centre(Centre::Parts),
            "file.import_crane" => self.import_crane(),
            "file.import_eplan" => self.import_eplan(),
            "file.import_dwg" => self.import_dwg(),
            "file.choose_dwg_converter" => self.choose_dwg_converter(),
            "file.eplan_export_script" => self.eplan_export_script(),
            "plc.add_card" => self.plc_add_card(argument),
            "plc.to_plc" => self.plc_to_plc(argument),
            "plc.renumber_io" => self.plc_renumber_io(),
            "plc.import_tags" => self.plc_import_tags(),
            "plc.import_list" => self.plc_import_list(),
            "export.plc_csv" => {
                self.export_plc(LinkFormat::Csv);
            }
            "export.plc_plcopen" => {
                self.export_plc(LinkFormat::PlcOpen);
            }
            "export.plc_tia" => {
                self.export_plc(LinkFormat::Tia);
            }
            "export.plc_studio5000" => {
                self.export_plc(LinkFormat::Studio5000);
            }
            "export.plc_address_plan" => {
                self.export_plc(LinkFormat::Hardware);
            }
            "xref.link" => self.xref_link(argument),
            "app.preferences" => {
                // Preferences is a modal: a floating panel left open behind
                // it reads as two windows stacked on a small screen.
                self.sizing.panel_open = false;
                self.wb.shell.preferences = true;
                self.wb.shell.preferences_3d = false;
            }
            "app.preferences_3d" => {
                self.sizing.panel_open = false;
                self.wb.shell.preferences = true;
                self.wb.shell.preferences_3d = true;
            }
            "view.shortcuts" => self.toggle_shortcuts(),
            "view.icon_gallery" => self.toggle_icon_gallery(),
            "view.ui_kit_gallery" => self.toggle_ui_kit_gallery(),
            "view.theme_toggle" => self.toggle_theme(ctx),
            "view.reduce_motion" => self.toggle_reduce_motion(),
            "view.density_next" => self.next_density(),
            "view.frame_time" => self.wb.shell.frame_readout.toggle(),
            "view.drawing_text_next" => self.next_drawing_text_size(),
            "view.high_contrast" => self.toggle_high_contrast(),
            "view.interface_larger" => self.step_interface_size(1),
            "view.interface_smaller" => self.step_interface_size(-1),
            "view.interface_reset" => self.step_interface_size(0),
            "help.show_hints" => self.show_hints_again(),
            "help.whats_new" => self.show_whats_new = true,
            "help.next_lesson" => self.learn_run_command(id, None),
            "help.numbers" => self.show_numbers = true,
            "view.reset_panels" => {
                crate::app::panel::reset_layout(ctx);
                // With nothing moved there is nothing to see, so it says it ran.
                self.message(Level::Info, "Panels are back in their default places");
            }
            "layout.draw" | "layout.cabinet" | "layout.3d" | "layout.review" | "layout.reports"
            | "layout.reset" | "layout.reset_all" => {
                self.run_layout_command(id);
            }
            "parts.browser" => self.toggle_parts_browser(),
            "parts.import_step" => self.import_part_model(),
            "parts.import_eplan" => self.import_eplan_parts(),
            "parts.import_table" => self.import_parts_table(),
            "plc.overview" => self.wb.plc.overview = true,
            "plc.workbench" => self.open_plc_workbench(),
            "sim.training_plant" => self.wb.live.plc.plant.open = true,
            "parts.import_folder" => self.import_parts_folder(),
            "parts.auto_assign" => self.start_auto_assign(),
            "edit.shared_properties" => self.open_selection_sheet(),
            "parts.clear" => self.clear_selected_parts(),
            "parts.describe" => self.open_describe_recipes(),
            "parts.remove_unused" => self.remove_unused_project_parts(),
            "parts.table" => self.open_device_table(),
            "project.standard" => self.wb.project.settings = true,
            "project.rules" => self.wb.project.rules = true,
            "edit.renumber" => self.open_device_renumber(argument),
            "draw.tidy" => self.tidy_selection(),
            "draw.tidy_page" => self.open_tidy_page(),
            "edit.move_to_page" => self.open_move_to_page(argument),
            "macro.browser" => self.wb.macro_windows.browser.show(),
            "macro.import" => self.macro_import(),
            "macro.export_pack" => self.macro_export_pack(),
            "project.options" => self.open_options(),
            "project.variant" => self.switch_variant(argument),
            "project.option" => self.option_command(argument),
            "project.tie" => self.tie_command(argument),
            "project.untie" => self.untie_command(),
            "project.generate" => self.open_generate(),
            "wire.supply" => self.open_supply_each(),
            "wire.terminals" => self.open_wire_terminals(argument),
            "wire.row" => self.open_connect_row(argument),
            "draw.text_circuit" => self.open_text_circuit(),
            "wire.list" => self.open_connect_list(),
            "place.list" => self.open_place_list(),
            "export.variant_pdf" => {
                self.export_variant_pdf(argument);
            }
            "export.spec" => {
                self.export_spec();
            }
            "revision.issue" => self.open_issue_revision(argument),
            "revision.compare" => self.open_compare(argument),
            "revision.matrix" => self.open_revision_matrix(),
            "revision.history" => self.open_revision_history(),
            "file.backups" => self.open_backups(),
            "revision.lock_page" => self.set_page_lock(true),
            "revision.unlock_page" => self.set_page_lock(false),
            "revision.restore_page" => self.restore_page_command(argument),
            other => {
                let label = novo_workflow::commands::get(other).map_or(other, |c| c.label);
                self.message(Level::Info, format!("{label} is not in the app yet"));
            }
        }
    }
}
