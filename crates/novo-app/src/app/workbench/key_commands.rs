//! Who has the keyboard, key claims and key commands.

use eframe::egui;

use novo_workflow::keymap::{FAVOURITE_COMMANDS, Focus};

use crate::actions::Action;
use crate::app::NovoApp;
use crate::app::workspace::Workspace;
use crate::keys;

use super::command_table::EDITOR_KEYS;

impl NovoApp {
    // Keys and the command field

    /// Who has the keyboard, for the keymap.
    pub(in crate::app) fn key_focus(&self, ctx: &egui::Context) -> Focus {
        if let Some(focus) = self.wb.field.focus() {
            focus
        } else if ctx.text_edit_focused() {
            Focus::TextField
        } else if self.is_open()
            && self.workspace() != Workspace::Reports
            && !self.panel_has_focus(ctx)
        {
            // The Reports table has the keyboard, not the hidden drawing.
            Focus::Canvas
        } else {
            Focus::Panel
        }
    }

    /// A button or other widget outside the drawing has the keyboard, so
    /// Enter, Tab and G go to it rather than to the canvas.
    fn panel_has_focus(&self, ctx: &egui::Context) -> bool {
        let Some(id) = ctx.memory(|m| m.focused()) else {
            return false;
        };
        let Some(widget) = ctx.read_response(id) else {
            return false;
        };
        match self.wb.pointer.canvas_area {
            Some((layer, rect)) => widget.layer_id != layer || !rect.contains_rect(widget.rect),
            None => true,
        }
    }

    /// Enter, Tab and Delete belong to the editor's wire proposals while it
    /// has any; otherwise to the terminal proposals shown on this page.
    pub(in crate::app) fn terminal_proposals_have_keys(&self) -> bool {
        let wires = self
            .canvas
            .schematic_ref()
            .is_some_and(|v| !v.editor.proposals().is_empty());
        !wires && self.wb.marks && !self.page_proposals().is_empty()
    }

    /// Delete with the pointer on the highlighted terminal proposal
    /// declines it rather than deleting anything; elsewhere Delete deletes
    /// (as the editor does for wire proposals).
    pub(super) fn declines_proposal(&self) -> bool {
        self.terminal_proposals_have_keys() && self.pointer_on_proposal()
    }

    /// Where the pointer is on the drawing, in millimetres, for the keys
    /// that act on what is under it.
    pub(in crate::app) fn track_pointer(&mut self, ctx: &egui::Context) {
        let at = ctx.pointer_hover_pos();
        self.wb.pointer.world = match (at, self.wb.pointer.canvas_area, self.canvas.schematic_ref())
        {
            // Not through a window or the lesson card lying over the drawing.
            (Some(at), Some((layer, rect)), Some(view))
                if rect.contains(at) && ctx.layer_id_at(at).is_none_or(|l| l == layer) =>
            {
                let local = at - rect.min;
                let w = view
                    .canvas
                    .viewport
                    .screen_to_world(novo_canvas::Vec2::new(local.x, local.y));
                Some(novo_core::Point::new(f64::from(w.x), f64::from(w.y)))
            }
            _ => None,
        };
        if let (Some(at), Some(page)) = (self.wb.pointer.world, self.current_page) {
            self.wb.pointer.last = Some((page, at));
        }
        self.keep_macro_ghost_on_sheet();
        // O on a circuit ghost: the form, from the keyboard.
        if self.wb.macro_windows.place.ghost.is_some()
            && self.key_focus(ctx) == Focus::Canvas
            && ctx.input(|i| i.key_pressed(egui::Key::O) && !i.modifiers.any())
        {
            self.macro_place_command(None);
        }
        // A circuit ghost remembers where it was on screen.
        if let (Some(ghost), Some(at), Some((_, rect))) = (
            self.wb.macro_windows.place.ghost.as_mut(),
            at,
            self.wb.pointer.canvas_area,
        ) && self.wb.pointer.world.is_some()
            && rect.contains(at)
        {
            ghost.screen = Some(at);
        }
    }

    /// Whether the shell runs `command` from a key press itself.
    pub(in crate::app) fn claims_key(&self, command: &str) -> bool {
        // Delete with the pointer on the highlighted terminal proposal
        // declines it (DESIGN.md §5); otherwise it is the editor's.
        // The Cabinet has no editor to read these keys itself, so the shell
        // takes them and hands them to the plate (the 3D view edits the same plate).
        if matches!(self.workspace(), Workspace::Cabinet | Workspace::View3d)
            && matches!(command, "edit.rotate" | "edit.delete" | "edit.mirror")
        {
            return true;
        }
        if command == "edit.delete" {
            return self.declines_proposal();
        }
        // The editor reads the page keys and W only while the pointer is on the
        // drawing; with it on the lesson card or a panel nobody would.
        if matches!(
            command,
            "nav.next_page" | "nav.previous_page" | "tool.connect"
        ) && self.workspace() == Workspace::Schematic
            && self.wb.pointer.world.is_none()
        {
            return self.is_open();
        }
        if EDITOR_KEYS.contains(&command) {
            return false;
        }
        match command {
            // Enter and Tab belong to the editor's wire proposals while it
            // has any; otherwise to the terminal proposals on this page.
            // Tab on the drawing is claimed here for the editor's proposals
            // too: egui moves focus off the drawing on Tab before the
            // editor could read the key.
            "proposal.next" => {
                self.terminal_proposals_have_keys()
                    || (self.wb.pointer.world.is_some()
                        && self
                            .canvas
                            .schematic_ref()
                            .is_some_and(|v| !v.editor.proposals().is_empty()))
            }
            "proposal.accept" => self.terminal_proposals_have_keys(),
            id if FAVOURITE_COMMANDS.contains(&id) => true,
            id => match Action::from_id(id) {
                Some(action) => self.is_enabled(action),
                None => novo_workflow::commands::is_known(id),
            },
        }
    }

    /// Escape closes the command field, a list or the outline flyout over
    /// the canvas first. Taken before the canvas runs, which would read it
    /// as its own Escape ladder while the pointer is over the drawing.
    pub(in crate::app) fn escape_popups(&mut self, ctx: &egui::Context) {
        // A menu that was open when this frame began owns this Escape: egui closes it while the
        // frame is drawn, and a window drawn after it would otherwise see the same key.
        crate::app::panel::note_popup_at_frame_start(ctx);
        let open = self.wb.field.is_open()
            || self.wb.jump.occurrences.is_some()
            || self.wb.flags.open.is_some()
            || self.outline_open;
        if open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            if self.wb.field.is_open() {
                self.wb.field.close();
            } else if self.wb.jump.occurrences.is_some() {
                self.wb.jump.occurrences = None;
            } else if self.wb.flags.open.is_some() {
                self.wb.flags.open = None;
            } else {
                self.outline_open = false;
            }
        }
        // Escape belongs to a window floating on top, not the drawing, even
        // with the pointer over it (the drawing would take the key first).
        let window_on_top = crate::app::panel::dialog_on_top(ctx)
            || crate::app::panel::docked_form_takes_escape(ctx);
        let modal = self.modal_open();
        // Live is left (or its Why? mode dropped) before the drawing sees the
        // key: the drawing consumes Escape while it has the keyboard.
        if self.wb.live.on
            && !window_on_top
            && !modal
            && !self.wb.field.is_open()
            && !self.outline_open
            && !ctx.text_edit_focused()
            && !egui::Popup::is_any_open(ctx)
            && !self.wb.live.popup_at_start
            && !self.wb.live.tool_at_start
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.live_step_back();
        }
        if let Some(view) = self.canvas.schematic() {
            view.yield_escape = window_on_top || modal;
        }
    }

    /// The commands this frame's key presses run, taken out of the input.
    pub(in crate::app) fn key_commands(&self, ctx: &egui::Context) -> Vec<&'static str> {
        let focus = self.key_focus(ctx);
        // A wire being drawn gives Q and Tab their own meaning.
        let wiring = self
            .canvas
            .schematic_ref()
            .is_some_and(|v| v.editor.is_wiring());
        // Tab with the pointer on the drawing and wire proposals waiting is
        // "next proposal" whatever has focus: egui has already moved focus
        // to the first widget by now, which would make this key a panel key.
        let mut commands = Vec::new();
        if self.wb.pointer.world.is_some()
            && self
                .canvas
                .schematic_ref()
                .is_some_and(|v| !v.editor.proposals().is_empty())
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
        {
            commands.push("proposal.next");
        }
        commands.extend(keys::take_commands(
            ctx,
            &self.wb.keymap,
            focus,
            wiring,
            |c| self.claims_key(c),
        ));
        commands
    }

    /// Runs a command from a key press. Space only arms the command field:
    /// it opens on the release, unless the pointer moved more than 4 px in
    /// between (a held Space pans); every other key runs its command.
    pub(in crate::app) fn run_key_command(&mut self, ctx: &egui::Context, id: &str) {
        crate::diag::note_command(id);
        if id == "tool.place" {
            self.learn_command(id);
            self.hint_command_run(id);
            self.tour_tick("place");
            self.arm_place_hold(ctx);
        } else if id == "view.command_field_here" {
            if self.controller_owns_space() {
                return;
            }
            self.wb.pointer.space_down = ctx.pointer_latest_pos().or(Some(egui::Pos2::ZERO));
        } else {
            self.run_command(ctx, id, None);
        }
    }
}
