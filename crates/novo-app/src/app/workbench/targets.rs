//! Command field picks, select all, new page and editor access.

use eframe::egui;
use novo_core::{AnyId, Document};
use novo_editor::EditorKey;

use novo_workflow::palette::Target;
use novo_xref::Place;

use crate::app::addons::addon_example_key;
use crate::app::state::Leaving;
use crate::app::workbench::Drawer;
use crate::app::{Level, NovoApp};

/// Unfolds the pane of an open card, so that asking for it shows it.
fn unfold_card(ctx: &egui::Context, id: &str) {
    let pane = match id {
        "sim.defects" => "defects_card",
        "sim.controller" => "controller_card",
        _ => return,
    };
    crate::app::panel_dock::set_folded(ctx, pane, false);
}

impl NovoApp {
    /// Selects everything drawn on the current page (Ctrl+A). Selection is
    /// not a model edit, so there is nothing to undo.
    pub(in crate::app) fn select_all_on_page(&mut self) {
        let (Some(page), Some(doc)) = (self.current_page, self.backend.document()) else {
            return;
        };
        let project = doc.project();
        let ids: Vec<AnyId> = project
            .symbols()
            .filter(|s| s.page == page)
            .map(|s| AnyId::Symbol(s.id))
            .chain(
                project
                    .junctions()
                    .filter(|j| j.page == page)
                    .map(|j| AnyId::Junction(j.id)),
            )
            .chain(
                project
                    .wires()
                    .filter(|w| w.page == page)
                    .map(|w| AnyId::Wire(w.id)),
            )
            .chain(
                project
                    .texts()
                    .filter(|t| t.page == page)
                    .map(|t| AnyId::Text(t.id)),
            )
            .collect();
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(&ids);
        }
    }

    /// Does what picking a command field row asks.
    pub(in crate::app) fn run_target(&mut self, ctx: &egui::Context, target: Target) {
        match target {
            Target::Command(id) => {
                self.settings.remember_action(id);
                if self.card_is_open(id) {
                    // Asked for by name, an open card stays: only its toggle
                    // button or key closes it.
                    self.learn_command(id);
                    unfold_card(ctx, id);
                } else {
                    self.run_command(ctx, id, None);
                }
            }
            Target::Run { command, argument } => {
                self.settings.remember_action(command);
                self.run_command(ctx, command, Some(&argument));
            }
            Target::Block(id) => self.place_terminal_block(ctx, id),
            Target::Page(page) => self.show_page(page),
            Target::Device(device) => {
                let to = self.device_main(device);
                match to {
                    Some(place) => self.jump(place, true),
                    None => self.message(Level::Info, "That device is not drawn on any page"),
                }
            }
            Target::Location { symbol, .. } => {
                let page = self
                    .backend
                    .document()
                    .and_then(|d| d.project().symbol(symbol))
                    .map(|s| s.page);
                if let Some(page) = page {
                    self.jump(
                        Place {
                            page,
                            symbol: Some(symbol),
                        },
                        true,
                    );
                }
            }
            Target::Lesson(id) => self.learn_run_command_lesson(&id),
            // The circuit follows the pointer; a click places it.
            Target::Macro(name) => self.begin_macro_ghost(&name),
            Target::MacroRun {
                name,
                count,
                values,
            } => self.begin_macro_ghost_with(&name, count, &values),
            Target::Addon(id) if id == crate::app::addons::CRANE_NEXT_ID => {
                self.leave_then(ctx, Leaving::NextCraneProject);
            }
            Target::Addon(id) => match addon_example_key(&id) {
                Some((addon, example)) => {
                    self.leave_then(ctx, Leaving::AddonExample(addon, example));
                }
                None => self.run_addon_command(&id),
            },
            Target::Cable(cable) => self.show_cable(cable),
            Target::Wire(wire) => self.go_to_wire(wire),
            Target::Symbol(symbol) => self.begin_place(&symbol, None),
            Target::Child { symbol, device } => {
                let tag = self
                    .backend
                    .document()
                    .and_then(|d| d.project().device(device))
                    .map(|d| d.tag.to_string());
                self.begin_place(&symbol, tag.as_deref());
            }
        }
    }

    pub(in crate::app) fn begin_place(&mut self, symbol: &str, parent: Option<&str>) {
        if self.current_page.is_none() {
            return;
        }
        self.ensure_custom_in_project(symbol);
        if let Some(view) = self.canvas.schematic() {
            view.editor.begin_place(symbol, parent);
        }
    }

    pub(in crate::app) fn editor_key(&mut self, key: EditorKey) {
        let selection = self.selection();
        self.with_editor(|editor, doc| editor.key(doc, key, &selection));
    }

    pub(in crate::app) fn new_page(&mut self) {
        let Some(after) = self.current_page else {
            return;
        };
        if let Some(Some(page)) = self.with_editor(|editor, doc| editor.new_page(doc, after)) {
            self.show_page(page);
        }
    }

    /// Runs an editor edit from outside the canvas frame (a command or a
    /// key the shell handles) and records what it changed at once: storage
    /// and the views hear about it now, so a save or autosave before the
    /// next frame cannot miss it. `None` without an editor or a project.
    pub(in crate::app) fn with_editor<R>(
        &mut self,
        edit: impl FnOnce(&mut novo_editor::Editor, &mut Document) -> R,
    ) -> Option<R> {
        let view = self.canvas.schematic()?;
        let doc = self.backend.document_mut()?;
        let result = edit(&mut view.editor, doc);
        let changes = view.editor.take_changes();
        self.changed_outside_canvas(&changes);
        Some(result)
    }

    /// Whether the card or window that command `id` opens and closes is on the
    /// screen already.
    fn card_is_open(&mut self, id: &str) -> bool {
        use crate::app::workspace::Workspace;
        let live = &mut self.wb.live;
        if !live.on {
            // The live cards open with the live view; a card left open when
            // it went away is not on screen, and opening must not close it.
            live.defects.open = false;
            live.ctl.open = false;
            live.protect.open = false;
            live.recorder.open = false;
        }
        let cabinet = self.workspace() == Workspace::Cabinet && !self.cabinet.table;
        let wb = &self.wb;
        match id {
            "sim.defects" => wb.live.defects.open,
            "sim.controller" => wb.live.ctl.open,
            "sim.protection" => wb.live.protect.open,
            "sim.recorder" => wb.live.recorder.open,
            "sim.faults" => wb.sim_windows.faults.is_some(),
            "sim.hoist" => wb.sim_windows.hoist.open,
            "sim.hoist3d" => wb.sim_windows.hoist.three_d.open,
            "sim.winches" => wb.sim_windows.winches.open,
            "sim.motor_curves" => wb.sim_windows.motor_freq.open,
            "sim.pit" => wb.sim_windows.pump_pit.open,
            "sim.air_unit" => wb.sim_windows.air_unit.open,
            "sim.filter_plant" => wb.sim_windows.filter_plant.open,
            "sim.factory" => wb.engineering.site_builder.is_some(),
            "check.calculations" => wb.engineering.calculations.is_some(),
            "help.design_review" => wb.engineering.design_review.is_some(),
            "check.electrical_inputs" => wb.engineering.electrical.is_some(),
            "check.safety" => wb.engineering.safety.is_some(),
            "check.risk" => wb.engineering.risk.is_some(),
            "check.assembly" => wb.engineering.assembly_doc.is_some(),
            "project.languages" => wb.project.languages.is_some(),
            "project.title_block" => wb.project.title_block.is_some(),
            "notes.panel" => wb.notes.open,
            "view.changes" => wb.changes_ui.mode.is_some(),
            "view.shortcuts" => wb.shell.shortcuts.open,
            "view.terminals_drawer" => wb.drawer == Some(Drawer::Terminals),
            "view.cables_drawer" => wb.drawer == Some(Drawer::Cables),
            "view.devices_drawer" => wb.drawer == Some(Drawer::Devices),
            "cabinet.rules" => cabinet && self.cabinet.rules.editor_open,
            "cabinet.entries" => cabinet && self.cabinet.entries_open,
            "cabinet.cutlist" => cabinet && self.cabinet.rules.cut_open,
            _ => false,
        }
    }
}
