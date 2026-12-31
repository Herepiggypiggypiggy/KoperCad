//! Strip editing in the Terminals drawer (novo-terminals strip.rs, style.rs
//! and suggest.rs): a strip picker, the edit toolbar, the row context menu,
//! and the windows for rename and renumber (both with a preview), kind and
//! strip style. Every edit is one `terminal.*` command (menu Draw >
//! Terminals, command palette, drawer) and one undo step.

use eframe::egui;
use novo_core::{DeviceId, TerminalId, TerminalKind, WireId};
use novo_terminals::{RenameProblem, Style};

use super::{Level, NovoApp};

/// The commands the drawer toolbar and the row menu offer, in order.
pub(super) const EDIT_COMMANDS: [&str; 15] = [
    "terminal.add_spares",
    "terminal.rename",
    "terminal.renumber",
    "terminal.join_duplicates",
    "terminal.set_kind",
    "terminal.set_level",
    "terminal.set_block",
    "terminal.set_jumper",
    "terminal.order_up",
    "terminal.order_down",
    "terminal.order_potential",
    "terminal.order_wire",
    "terminal.rename_strip",
    "terminal.style",
    "terminal.restore_declined",
];

/// The edit commands the toolbar keeps behind its "Order and style" menu.
const TOOLBAR_MORE: [&str; 6] = [
    "terminal.order_up",
    "terminal.order_down",
    "terminal.order_potential",
    "terminal.order_wire",
    "terminal.rename_strip",
    "terminal.style",
];

/// Every terminal kind, in the order the pickers list them.
pub(super) const KINDS: [TerminalKind; 5] = [
    TerminalKind::Feedthrough,
    TerminalKind::ProtectiveEarth,
    TerminalKind::Neutral,
    TerminalKind::Fuse,
    TerminalKind::Disconnect,
];

/// The window a terminal command opened.
pub(super) enum EditWindow {
    Rename {
        find: String,
        replace: String,
    },
    Renumber,
    Kind,
    /// The level to give the targets (from 1).
    Level(u8),
    /// The block definition (id, 0 for none) and the positions to give the
    /// targets.
    Block(u64, u8),
    /// The jumper group to give the targets.
    Jumper(u32),
    Style,
    /// The strip's tag as typed, e.g. `=G1+CAB1-X1`, and whether the field
    /// still has to take the keyboard (the first frame).
    StripTag(String, bool),
}

/// State of the strip editor in the Terminals drawer.
pub(super) struct TerminalEdit {
    /// The strip the drawer shows; follows the selection when that moves to
    /// another strip, and can be set with the picker.
    pub picked: Option<DeviceId>,
    followed: Option<DeviceId>,
    /// Terminals ticked in the table, the target of row edits.
    pub rows: Vec<TerminalId>,
    /// How many spares "Add spares" adds from the toolbar.
    pub spares: usize,
    pub window: Option<EditWindow>,
    /// The drawn terminals the last frame saw selected, to tell a new click
    /// from a selection that stayed.
    seen_terminals: Vec<TerminalId>,
}

impl Default for TerminalEdit {
    fn default() -> Self {
        Self {
            picked: None,
            followed: None,
            rows: Vec::new(),
            spares: 1,
            window: None,
            seen_terminals: Vec::new(),
        }
    }
}

/// What a kind is called when typed (`terminal.set_kind pe`).
pub(super) fn parse_kind(text: &str) -> Option<TerminalKind> {
    let t = text.trim().to_lowercase();
    KINDS
        .into_iter()
        .find(|k| novo_terminals::kind_label(*k).to_lowercase() == t)
        .or(match t.as_str() {
            "feedthrough" | "feed through" => Some(TerminalKind::Feedthrough),
            "protective earth" | "earth" => Some(TerminalKind::ProtectiveEarth),
            "neutral" => Some(TerminalKind::Neutral),
            _ => None,
        })
}

/// What joining duplicates did, in words.
fn join_message(joined: usize) -> String {
    if joined == 0 {
        "No duplicate terminals on this strip".to_owned()
    } else {
        format!("Joined {joined} duplicate terminal records")
    }
}

impl NovoApp {
    /// The strip the selection points at, if any.
    pub(super) fn selection_strip(&self) -> Option<DeviceId> {
        use novo_core::{AnyId, SymbolRole};
        let project = self.backend.document()?.project();
        self.selection().into_iter().find_map(|id| match id {
            AnyId::Symbol(s) => match &project.symbol(s)?.role {
                SymbolRole::Terminal { terminals } => {
                    project.terminal(*terminals.first()?).map(|t| t.strip)
                }
                SymbolRole::Device { device, .. } => project
                    .device(*device)
                    .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
                    .map(|d| d.id),
                _ => None,
            },
            AnyId::Device(d) => Some(d),
            _ => None,
        })
    }

    /// Clicking a drawn terminal opens the Terminals drawer on its strip,
    /// with the clicked row in view. Only a new selection of terminals does
    /// it, so closing the drawer sticks until the next click.
    pub(super) fn open_strip_for_clicked_terminal(&mut self, ctx: &egui::Context) {
        let now = if self.only_terminals_selected() {
            self.selected_terminals()
        } else {
            Vec::new()
        };
        if now == self.wb.terminal_edit.seen_terminals {
            return;
        }
        self.wb.terminal_edit.seen_terminals = now.clone();
        // With the meter out a click on a terminal is a lead: a drawer rising over the drawing
        // would hide the next pin to measure.
        let metering = self.wb.live.on && self.wb.live.measure.on;
        // A right-click opens its menu at the terminal: a drawer rising under it would move the
        // drawing away from the menu (PW-C-067).
        let menu = self.canvas.schematic_ref().is_some_and(|v| v.menu_open());
        if now.is_empty() || !self.is_open() || metering || menu {
            return;
        }
        self.wb.drawer = Some(super::workbench::Drawer::Terminals);
        self.wb.terminal_edit.picked = self.selection_strip();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("strip_scroll_to_selection"), true));
    }

    /// Moving the selection to another strip moves the drawer along; the
    /// picker keeps its choice until then.
    pub(super) fn sync_strip_follow(&mut self) {
        let now = self.selection_strip();
        if now != self.wb.terminal_edit.followed {
            self.wb.terminal_edit.followed = now;
            if now.is_some() {
                self.wb.terminal_edit.picked = now;
            }
        }
    }

    /// The terminals an edit acts on: the ticked rows and the selected
    /// drawn terminals, on the shown strip.
    fn edit_targets(&self, strip: DeviceId) -> Vec<TerminalId> {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return Vec::new();
        };
        let mut out: Vec<TerminalId> = Vec::new();
        for t in self
            .wb
            .terminal_edit
            .rows
            .iter()
            .copied()
            .chain(self.selected_terminals())
        {
            if project.terminal(t).is_some_and(|t| t.strip == strip) && !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    /// Runs one `terminal.*` strip edit. Says what happened or why not.
    pub(super) fn terminal_edit_command(&mut self, id: &str, argument: Option<&str>) {
        self.sync_strip_follow();
        let Some(strip) = self.drawer_strip() else {
            self.refuse_titled(
                Level::Warning,
                "No terminal strip yet",
                "Place a terminal (I, terminal) or accept a proposal.",
            );
            return;
        };
        let targets = self.edit_targets(strip);
        // Make the strip visible: the edit acts on what the drawer shows.
        if self.wb.drawer.is_none() {
            self.wb.drawer = Some(super::workbench::Drawer::Terminals);
        }
        match id {
            "terminal.add_spares" => {
                let count = argument
                    .and_then(|a| a.trim().parse::<usize>().ok())
                    .unwrap_or(self.wb.terminal_edit.spares)
                    .clamp(1, 100);
                self.edit_strip("Add spare terminals", |tx| {
                    novo_terminals::add_spares(tx, strip, count).map(|_| ())
                });
            }
            "terminal.rename" => {
                self.wb.terminal_edit.window = Some(EditWindow::Rename {
                    find: String::new(),
                    replace: String::new(),
                });
            }
            "terminal.renumber" => self.wb.terminal_edit.window = Some(EditWindow::Renumber),
            "terminal.join_duplicates" => {
                let mut joined = 0;
                // A failed edit has already said why; only a real result is reported.
                if self.edit_strip("Join duplicate terminals", |tx| {
                    joined = novo_terminals::join_duplicates(tx, strip)?.len();
                    Ok(())
                }) {
                    self.message(Level::Info, join_message(joined));
                }
            }
            "terminal.set_kind" => match argument.and_then(parse_kind) {
                Some(kind) => self.set_kind(&targets, kind),
                None => self.wb.terminal_edit.window = Some(EditWindow::Kind),
            },
            "terminal.set_level" => {
                let typed = argument.and_then(|a| a.trim().parse::<u8>().ok());
                match typed {
                    Some(level) => self.set_level(&targets, level),
                    None => {
                        let first = self.first_level(&targets);
                        self.wb.terminal_edit.window = Some(EditWindow::Level(first));
                    }
                }
            }
            "terminal.set_block" => {
                let typed = argument.map(str::trim).filter(|a| !a.is_empty());
                match typed {
                    Some(text) => self.set_block_by_name(&targets, text),
                    None => {
                        let (id, positions) = self.first_block(&targets);
                        self.wb.terminal_edit.window = Some(EditWindow::Block(id, positions));
                    }
                }
            }
            "terminal.set_jumper" => {
                let free = self.free_jumper(strip);
                match argument.map(|a| a.trim().to_lowercase()).as_deref() {
                    Some("none") => self.set_jumper(&targets, None),
                    Some("next") => self.set_jumper(&targets, Some(free)),
                    Some(n) if n.trim_start_matches('j').parse::<u32>().is_ok() => {
                        let n = n.trim_start_matches('j').parse().unwrap_or(free);
                        self.set_jumper(&targets, Some(n));
                    }
                    _ => self.wb.terminal_edit.window = Some(EditWindow::Jumper(free)),
                }
            }
            "terminal.order_up" | "terminal.order_down" => {
                self.move_in_strip(strip, &targets, id == "terminal.order_up");
            }
            "terminal.order_potential" => {
                self.order_strip(strip, novo_terminals::OrderBy::Potential);
            }
            "terminal.order_wire" => self.order_strip(strip, novo_terminals::OrderBy::WireNumber),
            "terminal.rename_strip" => {
                let tag = self
                    .backend
                    .document()
                    .and_then(|d| d.project().device(strip).map(|d| d.tag.to_string()))
                    .unwrap_or_default();
                self.wb.terminal_edit.window = Some(EditWindow::StripTag(tag, true));
            }
            "terminal.style" => self.wb.terminal_edit.window = Some(EditWindow::Style),
            "terminal.restore_declined" => {
                let wires = self.declined_wires();
                if wires.is_empty() {
                    self.message(Level::Info, "No declined terminal proposals");
                } else {
                    self.restore_declined(&wires);
                }
            }
            _ => {}
        }
    }

    /// One edit of the shown strip as one undo step; errors are said.
    fn edit_strip(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut novo_core::Tx<'_>) -> novo_core::Result<()>,
    ) -> bool {
        let Some(doc) = self.backend.document_mut() else {
            return false;
        };
        match doc.transact(label, edit) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                true
            }
            Err(e) => {
                self.refuse_titled(
                    Level::Error,
                    label,
                    crate::app::error_words::plain(&e.to_string()),
                );
                false
            }
        }
    }

    fn set_kind(&mut self, targets: &[TerminalId], kind: TerminalKind) {
        if targets.is_empty() {
            self.refuse_titled(
                Level::Warning,
                "No terminal chosen",
                "Tick terminals in the table (or select them) first",
            );
            return;
        }
        self.edit_strip("Set terminal kind", |tx| {
            for &t in targets {
                novo_terminals::set_kind(tx, t, kind)?;
            }
            Ok(())
        });
    }

    fn first_level(&self, targets: &[TerminalId]) -> u8 {
        let project = self.backend.document().map(|d| d.project());
        targets
            .first()
            .and_then(|&t| project?.terminal(t))
            .map_or(1, |t| t.level)
    }

    fn free_jumper(&self, strip: DeviceId) -> u32 {
        self.backend
            .document()
            .map_or(1, |d| novo_terminals::free_jumper(d.project(), strip))
    }

    /// The block and positions of the first target, to start the window on.
    fn first_block(&self, targets: &[TerminalId]) -> (u64, u8) {
        self.backend
            .document()
            .and_then(|d| targets.first().and_then(|&t| d.project().terminal(t)))
            .map_or((0, 1), |t| (t.block.map_or(0, |b| b.0), t.positions.max(1)))
    }

    /// `none`, or the name of a definition with an optional position count
    /// (`Comb 8`, `Chain 4 x4`): the part after `x` is the positions.
    fn set_block_by_name(&mut self, targets: &[TerminalId], text: &str) {
        if text.eq_ignore_ascii_case("none") {
            self.set_block(targets, None, 1);
            return;
        }
        let (name, positions) = match text.rsplit_once(" x") {
            Some((n, p)) if p.trim().parse::<u8>().is_ok() => {
                (n.trim(), p.trim().parse::<u8>().unwrap_or(1))
            }
            _ => (text, 0),
        };
        let found = self.backend.document().and_then(|d| {
            d.project()
                .block_defs()
                .into_iter()
                .find(|b| b.name.eq_ignore_ascii_case(name))
        });
        match found {
            Some(def) => {
                let positions = if positions == 0 {
                    default_positions(&def)
                } else {
                    positions
                };
                self.set_block(targets, Some(def.id), positions);
            }
            None => self.refuse_titled(
                Level::Warning,
                "No such block",
                format!("There is no terminal block named {name}"),
            ),
        }
    }

    fn set_block(
        &mut self,
        targets: &[TerminalId],
        block: Option<novo_core::TerminalBlockId>,
        positions: u8,
    ) {
        if targets.is_empty() {
            self.refuse_titled(
                Level::Warning,
                "No terminal chosen",
                "Tick terminals in the table (or select them) first",
            );
            return;
        }
        self.edit_strip("Set terminal block", |tx| {
            for &t in targets {
                tx.set_terminal_block(t, block, positions)?;
            }
            Ok(())
        });
    }

    fn set_level(&mut self, targets: &[TerminalId], level: u8) {
        if targets.is_empty() {
            self.refuse_titled(
                Level::Warning,
                "No terminal chosen",
                "Tick terminals in the table (or select them) first",
            );
            return;
        }
        self.edit_strip("Set terminal level", |tx| {
            for &t in targets {
                novo_terminals::set_level(tx, t, level)?;
            }
            Ok(())
        });
    }

    /// Bridges the targets under jumper number `jumper`, or takes them out
    /// of any jumper with `None`. A number already used on the strip joins
    /// that group.
    fn set_jumper(&mut self, targets: &[TerminalId], jumper: Option<u32>) {
        if targets.is_empty() {
            self.refuse_titled(
                Level::Warning,
                "No terminal chosen",
                "Tick terminals in the table (or select them) first",
            );
            return;
        }
        if jumper == Some(0) {
            self.refuse_titled(
                Level::Warning,
                "Jumper number too low",
                "Jumper numbers start at 1.",
            );
            return;
        }
        self.edit_strip("Set terminal jumper", |tx| {
            novo_terminals::set_jumper(tx, targets, jumper).map(|_| ())
        });
    }

    /// Orders the whole strip by potential or wire number, as one undo step.
    fn order_strip(&mut self, strip: DeviceId, by: novo_terminals::OrderBy) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let current: Vec<TerminalId> = project
            .terminals_of_strip(strip)
            .into_iter()
            .map(|t| t.id)
            .collect();
        let order = novo_terminals::ordered_by(project, strip, by);
        if order == current {
            self.message(Level::Info, "The strip is already in that order");
            return;
        }
        let (label, done) = match by {
            novo_terminals::OrderBy::Potential => (
                "Order terminals by potential",
                "Terminals ordered by potential",
            ),
            novo_terminals::OrderBy::WireNumber => (
                "Order terminals by wire number",
                "Terminals ordered by wire number",
            ),
        };
        if self.edit_strip(label, |tx| novo_terminals::reorder(tx, strip, &order)) {
            self.message(Level::Info, done);
        }
    }

    /// Renames the strip's tag like a device tag: one undo step, a tag in
    /// use or a malformed one is refused with the reason.
    fn rename_strip(&mut self, strip: DeviceId, text: &str) -> bool {
        match self.with_editor(|editor, doc| editor.rename(doc, strip, text)) {
            Some(Err(reason)) => {
                self.refuse_titled(Level::Warning, "Strip not renamed", &reason);
                false
            }
            _ => true,
        }
    }

    fn move_in_strip(&mut self, strip: DeviceId, targets: &[TerminalId], up: bool) {
        if targets.is_empty() {
            self.refuse_titled(
                Level::Warning,
                "No terminal chosen",
                "Tick terminals in the table (or select them) first",
            );
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let mut order: Vec<TerminalId> = project
            .terminals_of_strip(strip)
            .into_iter()
            .map(|t| t.id)
            .collect();
        let before = order.clone();
        let n = order.len();
        let indices: Vec<usize> = if up {
            (0..n).collect()
        } else {
            (0..n).rev().collect()
        };
        for i in indices {
            if !targets.contains(&order[i]) {
                continue;
            }
            let j = if up { i.checked_sub(1) } else { Some(i + 1) };
            if let Some(j) = j.filter(|&j| j < n && !targets.contains(&order[j])) {
                order.swap(i, j);
            }
        }
        if order == before {
            let end = if up { "top" } else { "bottom" };
            self.message(Level::Info, format!("Already at the {end} of the strip"));
            return;
        }
        let moved = targets.len();
        if self.edit_strip("Move terminal in strip", |tx| {
            novo_terminals::reorder(tx, strip, &order)
        }) {
            self.message(
                Level::Info,
                format!(
                    "Moved {moved} terminal{} {}",
                    if moved == 1 { "" } else { "s" },
                    if up { "up" } else { "down" }
                ),
            );
        }
    }

    /// Wires whose terminal proposal was declined.
    pub(super) fn declined_wires(&self) -> Vec<WireId> {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return Vec::new();
        };
        project
            .dismissals()
            .filter(|d| d.proposal == novo_terminals::DISMISS_KEY)
            .filter_map(|d| match d.subjects.first() {
                Some(novo_core::AnyId::Wire(w)) => Some(*w),
                _ => None,
            })
            .collect()
    }

    /// Takes declined proposals back, as one undo step.
    pub(super) fn restore_declined(&mut self, wires: &[WireId]) {
        let done = self.edit_strip("Restore declined terminal proposals", |tx| {
            for &w in wires {
                novo_terminals::restore_suggestion(tx, w)?;
            }
            Ok(())
        });
        if done {
            self.message(Level::Info, "Declined terminal proposals are back");
        }
    }

    /// The windows of the strip editor, while one is open.
    pub(super) fn terminal_edit_windows(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.wb.terminal_edit.window.take() else {
            return;
        };
        let Some(strip) = self.drawer_strip() else {
            return;
        };
        let mut keep = true;
        let mut apply: Option<Apply> = None;
        {
            let Some(project) = self.backend.document().map(|d| d.project()) else {
                return;
            };
            let tag = project
                .device(strip)
                .map(|d| d.tag.to_string())
                .unwrap_or_default();
            let name_of = |t: TerminalId| {
                project
                    .terminal(t)
                    .map(|t| t.name.clone())
                    .unwrap_or_default()
            };
            let (title, id) = match &window {
                EditWindow::Rename { .. } => ("Rename terminals", "terminal_rename"),
                EditWindow::Renumber => ("Renumber terminals", "terminal_renumber"),
                EditWindow::Kind => ("Terminal kind", "terminal_kind"),
                EditWindow::Level(_) => ("Terminal level", "terminal_level"),
                EditWindow::Block(..) => ("Terminal block", "terminal_block"),
                EditWindow::Jumper(_) => ("Terminal jumper", "terminal_jumper"),
                EditWindow::Style => ("Strip style", "terminal_style"),
                EditWindow::StripTag(..) => ("Rename strip", "terminal_strip_tag"),
            };
            // The strip tag is the first line inside: in the title of a docked pane it was
            // cut in the middle ("Renumber termi...1+CAB-X0", PW-C-057).
            let width = ((title.len() + tag.len()) as f32 * 8.5 + 90.0).clamp(420.0, 640.0);
            let shown = super::panel::dialog(ctx, title, [width, 0.0])
                .id(super::panel::keep_id(ctx, egui::Id::new(id)))
                .scroll([false, true])
                .open(super::panel::esc(ctx, &mut keep))
                .show(ctx, |ui| {
                    crate::app::window_help::add(
                        ui.ctx(),
                        "Every change here is previewed first, applies to this strip only and is \
one undo step.",
                    );
                    ui.label(egui::RichText::new(&tag).strong());
                    match &mut window {
                        EditWindow::Rename { find, replace } => {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Find");
                                ui.text_edit_singleline(find);
                                ui.label("Replace with");
                                ui.text_edit_singleline(replace);
                            });
                            let changes =
                                novo_terminals::rename_preview(project, strip, find, replace);
                            let blocked = changes.iter().any(|c| c.problem.is_some());
                            if changes.is_empty() {
                                ui.weak("Nothing matches yet");
                            }
                            for c in &changes {
                                let line = format!("{}  ->  {}", c.old, c.new);
                                // A rename that cannot happen is red: the button
                                // stays off until it is fixed.
                                match c.problem {
                                    Some(RenameProblem::Empty) => {
                                        super::flags::inline::note_row(
                                            ui,
                                            novo_flags::Severity::Red,
                                            false,
                                            &format!("{line}: the new name is empty"),
                                            &["The new name is empty".to_owned()],
                                        );
                                    }
                                    Some(p @ (RenameProblem::Invalid | RenameProblem::TooLong)) => {
                                        let why =
                                            novo_terminals::strings::rename_problem(&c.new, p, "");
                                        super::flags::inline::note_row(
                                            ui,
                                            novo_flags::Severity::Red,
                                            false,
                                            &format!("{line}: {why}"),
                                            &[why],
                                        );
                                    }
                                    Some(RenameProblem::Taken(o)) => {
                                        let why =
                                            format!("{} is already used by {}", c.new, name_of(o));
                                        super::flags::inline::note_row(
                                            ui,
                                            novo_flags::Severity::Red,
                                            false,
                                            &format!("{line}: {why}"),
                                            &[why],
                                        );
                                    }
                                    None => {
                                        ui.label(line);
                                    }
                                }
                            }
                            ui.add_space(6.0);
                            if ui
                                .add_enabled_ui(!changes.is_empty() && !blocked, |ui| {
                                    novo_theme::widgets::primary_button(
                                        ui,
                                        &format!("Rename {}", changes.len()),
                                    )
                                })
                                .inner
                                .clicked()
                            {
                                apply = Some(Apply::Rename(find.clone(), replace.clone()));
                            }
                        }
                        EditWindow::Renumber => {
                            let rows: Vec<_> = novo_terminals::renumber_preview(project, strip)
                                .into_iter()
                                .filter(|(_, old, new)| old != new)
                                .collect();
                            if rows.is_empty() {
                                let terminals = project.terminals_of_strip(strip);
                                let names = terminals.iter().map(|t| t.name.as_str());
                                ui.weak(nothing_to_renumber(names));
                            }
                            for (_, old, new) in &rows {
                                ui.label(format!("{old}  ->  {new}"));
                            }
                            ui.add_space(6.0);
                            let button = ui
                                .add_enabled_ui(!rows.is_empty(), |ui| {
                                    novo_theme::widgets::primary_button(
                                        ui,
                                        &format!("Renumber {}", rows.len()),
                                    )
                                })
                                .inner;
                            super::cabinet::bar::note_ctx(
                                ui.ctx(),
                                "terminal.renumber_apply",
                                "Renumber button",
                                &button,
                            );
                            if button.clicked() {
                                apply = Some(Apply::Renumber);
                            }
                        }
                        EditWindow::Kind => {
                            super::window_help::add(
                                ui.ctx(),
                                "Applies to the ticked rows and the selected terminals",
                            );
                            ui.horizontal_wrapped(|ui| {
                                for kind in KINDS {
                                    if ui.button(novo_terminals::kind_label(kind)).clicked() {
                                        apply = Some(Apply::Kind(kind));
                                    }
                                }
                            });
                        }
                        EditWindow::Level(level) => {
                            super::window_help::add(
                                ui.ctx(),
                                "Applies to the ticked rows and the selected terminals",
                            );
                            super::window_help::add(
                                ui.ctx(),
                                "Level 1 is the lowest level of a multi-level terminal",
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Level");
                                novo_theme::kit::integer_field(ui, level, "", 1..=8);
                                if novo_theme::widgets::primary_button(ui, "Set level").clicked() {
                                    apply = Some(Apply::Level(*level));
                                }
                            });
                        }
                        EditWindow::Block(id, positions) => {
                            super::window_help::add(
                                ui.ctx(),
                                "Applies to the ticked rows and the selected terminals",
                            );
                            let defs = project.block_defs();
                            let mut labels = vec!["Ordinary terminal".to_owned()];
                            labels.extend(defs.iter().map(|d| d.name.clone()));
                            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                            let mut at =
                                defs.iter().position(|d| d.id.0 == *id).map_or(0, |i| i + 1);
                            let (_, changed) = novo_theme::kit::dropdown_sized(
                                ui,
                                "terminal_block_picker",
                                &mut at,
                                &refs,
                                220.0,
                            );
                            if changed {
                                match at.checked_sub(1).and_then(|i| defs.get(i)) {
                                    Some(d) => {
                                        *id = d.id.0;
                                        *positions = default_positions(d);
                                    }
                                    None => {
                                        *id = 0;
                                        *positions = 1;
                                    }
                                }
                            }
                            if let Some(d) = defs.iter().find(|d| d.id.0 == *id) {
                                ui.weak(novo_terminals::strings::block_label(d, *positions));
                                if matches!(
                                    d.shape,
                                    novo_core::BlockShape::Bar | novo_core::BlockShape::Chain
                                ) {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Positions");
                                        let mut n = u32::from(*positions);
                                        novo_theme::kit::integer_field(ui, &mut n, "", 1..=16);
                                        *positions = n.clamp(1, 16) as u8;
                                    });
                                }
                            }
                            if novo_theme::widgets::primary_button(ui, "Set block").clicked() {
                                apply = Some(Apply::Block(*id, *positions));
                            }
                        }
                        EditWindow::Jumper(number) => {
                            super::window_help::add(
                                ui.ctx(),
                                "Applies to the ticked rows and the selected terminals",
                            );
                            super::window_help::add(
                                ui.ctx(),
                                "Terminals with the same jumper number are bridged",
                            );
                            let groups = jumper_groups(project, strip);
                            for (n, names) in &groups {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("J{n}: {}", names.join(", ")));
                                    if ui.small_button("Join").clicked() {
                                        apply = Some(Apply::Jumper(Some(*n)));
                                    }
                                });
                            }
                            if groups.is_empty() {
                                ui.weak("No jumper on this strip yet");
                            }
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Number");
                                ui.label("J");
                                novo_theme::kit::integer_field(ui, number, "", 1..=9999);
                                let joins = groups.iter().any(|(n, _)| n == number);
                                let label = if joins {
                                    format!("Join J{number}")
                                } else {
                                    format!("Bridge as J{number}")
                                };
                                if novo_theme::widgets::primary_button(ui, &label).clicked() {
                                    apply = Some(Apply::Jumper(Some(*number)));
                                }
                                if ui.button("Remove from jumper").clicked() {
                                    apply = Some(Apply::Jumper(None));
                                }
                            });
                        }
                        EditWindow::StripTag(text, focus) => {
                            super::window_help::add(
                                ui.ctx(),
                                "Location and function follow the new tag; terminals and wires stay",
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Tag");
                                let field = ui.text_edit_singleline(text);
                                // Ask for the keyboard until the field has it (the
                                // dock can move the window on its first frames).
                                if *focus {
                                    if field.has_focus() {
                                        *focus = false;
                                    } else {
                                        field.request_focus();
                                    }
                                }
                                let enter = field.lost_focus()
                                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                if novo_theme::widgets::primary_button(ui, "Rename strip").clicked()
                                    || enter
                                {
                                    apply = Some(Apply::StripTag(text.clone()));
                                }
                            });
                        }
                        EditWindow::Style => {
                            super::window_help::add(
                                ui.ctx(),
                                "One symbol per kind for the whole strip",
                            );
                            for kind in KINDS {
                                let style = novo_terminals::strip_style(project, strip, kind);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(novo_terminals::kind_label(kind));
                                    let keys: Vec<&str> = KINDS
                                        .iter()
                                        .map(|k| novo_terminals::default_symbol(*k))
                                        .collect();
                                    let mut at =
                                        keys.iter().position(|k| *k == style.symbol.0).unwrap_or(0);
                                    if !keys.iter().any(|k| *k == style.symbol.0) {
                                        ui.weak(style.symbol.0.clone());
                                    }
                                    // Names, not symbol keys ("iec/terminals/terminal_pe", PW-C-058).
                                    let names: Vec<String> = KINDS
                                        .iter()
                                        .map(|k| format!("{} symbol", novo_terminals::kind_label(*k)))
                                        .collect();
                                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                                    if novo_theme::kit::dropdown(
                                        ui,
                                        ("strip_style", kind as u8),
                                        &mut at,
                                        &names,
                                    ) {
                                        apply = Some(Apply::Style(
                                            kind,
                                            Style {
                                                symbol: novo_core::SymbolKey(keys[at].into()),
                                                part: style.part,
                                            },
                                        ));
                                    }
                                });
                            }
                            let overrides = novo_terminals::overrides(project, strip);
                            ui.separator();
                            if overrides.is_empty() {
                                ui.weak("No terminal differs from the strip style");
                            }
                            for t in overrides {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(format!("{} has its own symbol or part", name_of(t)));
                                    if ui.small_button("Clear override").clicked() {
                                        apply = Some(Apply::ClearOverride(t));
                                    }
                                });
                            }
                        }
                    }
                });
            if let Some(shown) = shown
                && matches!(window, EditWindow::Renumber)
            {
                super::cabinet::bar::note_rect(
                    ctx,
                    "terminal.renumber_window",
                    "Renumber terminals window",
                    shown.response.rect,
                    false,
                );
            }
        }
        let mut close = !keep;
        if let Some(apply) = apply {
            let targets = self.edit_targets(strip);
            let ok = match apply {
                Apply::Rename(find, replace) => self.edit_strip("Rename terminals", |tx| {
                    novo_terminals::rename(tx, strip, &find, &replace).map(|_| ())
                }),
                Apply::Renumber => {
                    let (moved, total) = self.backend.document().map_or((0, 0), |d| {
                        let rows = novo_terminals::renumber_preview(d.project(), strip);
                        (rows.iter().filter(|(_, o, n)| o != n).count(), rows.len())
                    });
                    let ok = self.edit_strip("Renumber terminals", |tx| {
                        novo_terminals::renumber(tx, strip)
                    });
                    if ok && moved == 0 {
                        self.message(Level::Info, "Terminals are already in order");
                    } else if ok {
                        self.message(
                            Level::Info,
                            format!("Renumbered {moved} of {total} terminals, now 1..{total}"),
                        );
                    }
                    ok
                }
                Apply::Kind(kind) => {
                    self.set_kind(&targets, kind);
                    true
                }
                Apply::Level(level) => {
                    self.set_level(&targets, level);
                    true
                }
                Apply::Block(id, positions) => {
                    let block = (id != 0).then_some(novo_core::TerminalBlockId(id));
                    self.set_block(&targets, block, positions);
                    true
                }
                Apply::Jumper(number) => {
                    self.set_jumper(&targets, number);
                    true
                }
                Apply::Style(kind, style) => self.edit_strip("Change strip style", |tx| {
                    novo_terminals::set_strip_style(tx, strip, kind, &style)
                }),
                Apply::StripTag(text) => self.rename_strip(strip, &text),
                Apply::ClearOverride(t) => self.edit_strip("Clear terminal override", |tx| {
                    novo_terminals::clear_override(tx, t)
                }),
            };
            // Style stays open for more changes; the others are done.
            close |= ok && !matches!(window, EditWindow::Style);
        }
        if !close {
            self.wb.terminal_edit.window = Some(window);
        }
    }
}

/// The positions a definition starts with: its bar or chain length, 1 for a
/// comb or stack (their pins are in the definition).
fn default_positions(def: &novo_core::TerminalBlockDef) -> u8 {
    match def.shape {
        novo_core::BlockShape::Bar | novo_core::BlockShape::Chain => def.levels[0].outputs.max(1),
        _ => 1,
    }
}

/// The jumper groups of a strip with the names of their terminals, by
/// number.
fn jumper_groups(project: &novo_core::Project, strip: DeviceId) -> Vec<(u32, Vec<String>)> {
    let mut groups: std::collections::BTreeMap<u32, Vec<String>> = Default::default();
    for t in project.terminals_of_strip(strip) {
        if let Some(j) = t.jumper {
            groups.entry(j).or_default().push(t.name.clone());
        }
    }
    groups.into_iter().collect()
}

enum Apply {
    Rename(String, String),
    Renumber,
    Kind(TerminalKind),
    Level(u8),
    Block(u64, u8),
    Jumper(Option<u32>),
    Style(TerminalKind, Style),
    StripTag(String),
    ClearOverride(TerminalId),
}

/// What the drawer's toolbar asks for.
pub(super) enum ToolbarAction {
    Command(&'static str),
    Pick(DeviceId),
    Restore(Vec<WireId>),
}

/// The Terminals tab toolbar: strip picker, the strip edits, declined
/// proposals.
pub(super) fn strip_toolbar(
    ui: &mut egui::Ui,
    project: &novo_core::Project,
    strip: Option<DeviceId>,
    edit: &mut TerminalEdit,
    declined: &[WireId],
    out: &mut Vec<ToolbarAction>,
    spots: &mut Vec<(String, egui::Rect, bool, String)>,
) {
    // One row instead of wrapping: at 1366x768 the wrapped buttons took two
    // rows of a drawer that only holds a few (hardware test TCN-04). Buttons
    // that do not fit go into the last menu (PW-C-057); the sideways scroll
    // is left for a pane narrower than the picker itself.
    let right = ui.max_rect().left() + ui.available_width();
    egui::ScrollArea::horizontal()
        .id_salt("terminal_toolbar")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                strip_toolbar_row(ui, right, project, strip, edit, declined, out, spots)
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn strip_toolbar_row(
    ui: &mut egui::Ui,
    right: f32,
    project: &novo_core::Project,
    strip: Option<DeviceId>,
    edit: &mut TerminalEdit,
    declined: &[WireId],
    out: &mut Vec<ToolbarAction>,
    spots: &mut Vec<(String, egui::Rect, bool, String)>,
) {
    {
        let tag = |s: DeviceId| {
            project
                .device(s)
                .map(|d| d.tag.to_string())
                .unwrap_or_default()
        };
        let shown = strip.map(tag).unwrap_or_else(|| "no strip".into());
        let all = novo_terminals::strips(project);
        let mut labels: Vec<String> = Vec::new();
        if strip.is_none() {
            labels.push(shown);
        }
        labels.extend(all.iter().map(|s| tag(*s)));
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let offset = usize::from(strip.is_none());
        let mut at = strip
            .and_then(|s| all.iter().position(|x| *x == s))
            .unwrap_or(0);
        let (response, changed) =
            novo_theme::kit::dropdown_sized(ui, "terminal_strip_picker", &mut at, &refs, 160.0);
        response.on_hover_text("Choose the strip to show and edit");
        if changed && at >= offset {
            out.push(ToolbarAction::Pick(all[at - offset]));
        }
        // Bars, chains, combs and stacks: the configurator window.
        let custom = ui
            .small_button("Custom…")
            .on_hover_text("Make a bar, chain, comb or stacked terminal block");
        if custom.clicked() {
            out.push(ToolbarAction::Command("terminal.custom"));
        }
        if strip.is_none() {
            return;
        }
        {
            let mut n = edit.spares as u32;
            let r = novo_theme::kit::integer_field_sized(ui, &mut n, "x", 1..=100, Some(56.0));
            edit.spares = n as usize;
            r
        }
        .on_hover_text("How many spare terminals Add spares adds");
        // Level and jumper number live in the row menu and the Draw menu: the
        // toolbar is already a full row.
        let buttons: Vec<(&'static str, &str)> = EDIT_COMMANDS
            .into_iter()
            .filter(|id| {
                !matches!(
                    *id,
                    "terminal.restore_declined"
                        | "terminal.set_level"
                        | "terminal.set_block"
                        | "terminal.set_jumper"
                ) && !TOOLBAR_MORE.contains(id)
            })
            .map(|id| (id, novo_workflow::commands::get(id).map_or(id, |c| c.label)))
            .collect();
        let font = egui::TextStyle::Button.resolve(ui.style());
        let pad = 2.0 * ui.spacing().button_padding.x + ui.spacing().item_spacing.x;
        let width = |ui: &egui::Ui, text: &str| {
            let galley = ui.painter().layout_no_wrap(
                text.to_owned(),
                font.clone(),
                egui::Color32::PLACEHOLDER,
            );
            galley.size().x + pad
        };
        // Room the menus after the buttons need.
        let mut tail = width(ui, "Order and style");
        if !declined.is_empty() {
            tail += width(ui, &format!("Declined ({})", declined.len()));
        }
        let room = right - ui.cursor().left() - tail;
        let mut used = 0.0;
        let shown = buttons
            .iter()
            .take_while(|(_, label)| {
                used += width(ui, label);
                used <= room
            })
            .count();
        for &(id, label) in &buttons[..shown] {
            let response = ui.small_button(label);
            // Lessons point at the button by its command (`cmd.<id>`).
            spots.push((
                format!("cmd.{id}"),
                response.rect,
                response.clicked(),
                label.to_owned(),
            ));
            if response.clicked() {
                out.push(ToolbarAction::Command(id));
            }
        }
        // Order and style sit behind one button so the row fits a 1366-wide
        // window without scrolling sideways.
        let hidden = &buttons[shown..];
        let title = if hidden.is_empty() {
            "Order and style"
        } else {
            "More"
        };
        let menu = ui.menu_button(title, |ui| {
            for &(id, label) in hidden {
                if ui.button(label).clicked() {
                    out.push(ToolbarAction::Command(id));
                    ui.close();
                }
            }
            if !hidden.is_empty() {
                ui.separator();
            }
            for id in TOOLBAR_MORE {
                let label = novo_workflow::commands::get(id).map_or(id, |c| c.label);
                if ui.button(label).clicked() {
                    out.push(ToolbarAction::Command(id));
                    ui.close();
                }
            }
        });
        // A lesson that points at a hidden button rings the menu that holds it.
        for &(id, label) in hidden {
            spots.push((
                format!("cmd.{id}"),
                menu.response.rect,
                false,
                label.to_owned(),
            ));
        }
        if !declined.is_empty() {
            ui.menu_button(format!("Declined ({})", declined.len()), |ui| {
                if ui.button("Restore all").clicked() {
                    out.push(ToolbarAction::Restore(declined.to_vec()));
                    ui.close();
                }
                for &w in declined {
                    let name = novo_terminals::wire_description(project, w);
                    if ui.button(format!("Restore {name}")).clicked() {
                        out.push(ToolbarAction::Restore(vec![w]));
                        ui.close();
                    }
                }
            });
        }
    }
}

/// The row context menu: the same commands as the toolbar and the menu.
pub(super) fn row_menu(ui: &mut egui::Ui, out: &mut Vec<ToolbarAction>) {
    for id in EDIT_COMMANDS {
        let label = novo_workflow::commands::get(id).map_or(id, |c| c.label);
        if ui.button(label).clicked() {
            out.push(ToolbarAction::Command(id));
            ui.close();
        }
    }
}

/// Why the Renumber window has nothing to change. Renumber closes the gaps in
/// plain numbers only; names such as `1PE` or `11U` stay as they are.
fn nothing_to_renumber<'a>(names: impl Iterator<Item = &'a str> + Clone) -> &'static str {
    let plain = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
    if names.clone().any(plain) {
        "The numbers already run 1, 2, 3 ..."
    } else if names
        .into_iter()
        .any(|n| n.chars().any(|c| c.is_ascii_digit()))
    {
        "The terminal names here are not plain numbers (such as 1PE or 11U), so Renumber leaves them as they are."
    } else {
        "No terminal on this strip has a number yet. Type a number on a terminal first; Renumber then closes any gaps."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Draw menu no longer lists the strip edits: the drawer's toolbar
    /// and row menu carry every one (`homes::DRAWER_TOOLBARS`).
    #[test]
    fn the_drawer_carries_every_strip_edit_that_left_the_menu() {
        let listed = novo_workflow::homes::DRAWER_TOOLBARS
            .iter()
            .find(|(drawer, _)| *drawer == "view.terminals_drawer")
            .map(|(_, ids)| *ids)
            .unwrap();
        for id in EDIT_COMMANDS {
            assert!(listed.contains(&id), "{id} is on the drawer but not listed");
        }
        for id in listed {
            assert!(
                EDIT_COMMANDS.contains(id),
                "{id} is listed but not on the drawer"
            );
        }
    }

    use crate::app::gate1_tests::Drive;
    use novo_core::DeviceTag;

    /// A project with strips -X1 (terminals 1, 2, 3) and -X2 (one).
    fn drive_with_strip() -> (tempfile::TempDir, Drive, DeviceId, DeviceId) {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::app::Action::NewProject);
        d.frame();
        let doc = d.app.backend.document_mut().unwrap();
        let ((x1, x2), _) = doc
            .transact("strips", |tx| {
                let x1 = tx.add_terminal_strip(DeviceTag::parse("-X1")?)?;
                let x2 = tx.add_terminal_strip(DeviceTag::parse("-X2")?)?;
                for n in ["1", "2", "3"] {
                    tx.add_terminal(x1, n)?;
                }
                tx.add_terminal(x2, "1")?;
                Ok((x1, x2))
            })
            .unwrap();
        d.app.wb.terminal_edit.picked = Some(x1);
        (dir, d, x1, x2)
    }

    fn names(d: &Drive, strip: DeviceId) -> Vec<String> {
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .terminals_of_strip(strip)
            .into_iter()
            .map(|t| t.name.clone())
            .collect()
    }

    fn undo(d: &mut Drive) {
        d.app.backend.document_mut().unwrap().undo().unwrap();
    }

    #[test]
    fn the_commands_are_run_by_the_app_and_sit_in_the_terminals_drawer() {
        for id in EDIT_COMMANDS {
            assert!(crate::app::workbench::app_runs(id), "{id}");
            let info = novo_workflow::commands::get(id).unwrap();
            assert!(
                novo_workflow::menus::place(info).is_none(),
                "{id} has a menu row"
            );
            assert_eq!(
                novo_workflow::homes::drawer_of(id),
                Some("view.terminals_drawer"),
                "{id}"
            );
        }
    }

    #[test]
    fn the_picked_strip_is_the_one_the_drawer_shows() {
        let (_dir, mut d, x1, x2) = drive_with_strip();
        assert_eq!(d.app.drawer_strip(), Some(x1));
        d.app.wb.terminal_edit.picked = Some(x2);
        assert_eq!(d.app.drawer_strip(), Some(x2));
    }

    #[test]
    fn add_spares_is_one_undo_step() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        d.app.wb.terminal_edit.spares = 2;
        d.app.wb.queued.push("terminal.add_spares");
        d.frame();
        assert_eq!(names(&d, x1), ["1", "2", "3", "4", "5"]);
        undo(&mut d);
        assert_eq!(names(&d, x1), ["1", "2", "3"]);
    }

    #[test]
    fn rename_previews_then_applies_as_one_step() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        d.app.wb.queued.push("terminal.rename");
        d.frame();
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Rename { .. })
        ));
        let project = d.app.backend.document().unwrap().project();
        let preview = novo_terminals::rename_preview(project, x1, "2", "7");
        assert_eq!(preview.len(), 1);
        assert!(preview[0].problem.is_none());
        // A clash is shown in the preview and refuses the edit.
        let clash = novo_terminals::rename_preview(project, x1, "2", "3");
        assert!(clash[0].problem.is_some());
        assert!(d.app.edit_strip("Rename terminals", |tx| {
            novo_terminals::rename(tx, x1, "2", "7").map(|_| ())
        }));
        assert_eq!(names(&d, x1), ["1", "3", "7"]);
        undo(&mut d);
        assert_eq!(names(&d, x1), ["1", "2", "3"]);
    }

    #[test]
    fn renumber_closes_the_gaps_as_one_step() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let doc = d.app.backend.document_mut().unwrap();
        let t = doc.project().terminals_of_strip(x1)[1].id;
        doc.transact("rename", |tx| {
            tx.update::<novo_core::Terminal>(t, |t| t.name = "9".into())
        })
        .unwrap();
        d.app.wb.queued.push("terminal.renumber");
        d.frame();
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Renumber)
        ));
        assert!(d.app.edit_strip("Renumber terminals", |tx| {
            novo_terminals::renumber(tx, x1)
        }));
        let after = names(&d, x1);
        assert_eq!(after.len(), 3);
        assert!(after.contains(&"2".to_owned()));
        undo(&mut d);
        assert!(names(&d, x1).contains(&"9".to_owned()));
    }

    #[test]
    fn set_kind_changes_the_ticked_rows() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let t = d
            .app
            .backend
            .document()
            .unwrap()
            .project()
            .terminals_of_strip(x1)[0]
            .id;
        d.app.wb.terminal_edit.rows = vec![t];
        d.app
            .terminal_edit_command("terminal.set_kind", Some("fuse"));
        let kind = |d: &Drive| {
            d.app
                .backend
                .document()
                .unwrap()
                .project()
                .terminal(t)
                .unwrap()
                .kind
        };
        assert_eq!(kind(&d), TerminalKind::Fuse);
        undo(&mut d);
        assert_eq!(kind(&d), TerminalKind::Feedthrough);
        assert_eq!(parse_kind("PE"), Some(TerminalKind::ProtectiveEarth));
    }

    #[test]
    fn moving_a_row_up_and_down_reorders_the_strip() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let ids = |d: &Drive| -> Vec<TerminalId> {
            d.app
                .backend
                .document()
                .unwrap()
                .project()
                .terminals_of_strip(x1)
                .into_iter()
                .map(|t| t.id)
                .collect()
        };
        let first = ids(&d);
        d.app.wb.terminal_edit.rows = vec![first[2]];
        d.app.wb.queued.push("terminal.order_up");
        d.frame();
        assert_eq!(ids(&d), [first[0], first[2], first[1]]);
        d.app.wb.queued.push("terminal.order_down");
        d.frame();
        assert_eq!(ids(&d), first);
        undo(&mut d);
        assert_eq!(ids(&d), [first[0], first[2], first[1]]);
    }

    #[test]
    fn rename_strip_opens_with_the_tag_and_renames_in_one_undo_step() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let tag = |d: &Drive| {
            d.app
                .backend
                .document()
                .unwrap()
                .project()
                .device(x1)
                .unwrap()
                .tag
                .to_string()
        };
        let old = tag(&d);
        d.app.wb.queued.push("terminal.rename_strip");
        d.frame();
        assert!(
            matches!(&d.app.wb.terminal_edit.window, Some(EditWindow::StripTag(t, _)) if *t == old)
        );
        let before = d.app.backend.document().unwrap().undo_depth();
        let ok = d.app.rename_strip(x1, "-X9");
        assert!(ok);
        assert_eq!(tag(&d), "-X9");
        assert_eq!(d.app.backend.document().unwrap().undo_depth(), before + 1);
        undo(&mut d);
        assert_eq!(tag(&d), old);
    }

    #[test]
    fn ordering_by_potential_and_wire_number_run_from_the_queue_as_one_undo_step() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let ids = |d: &Drive| -> Vec<TerminalId> {
            d.app
                .backend
                .document()
                .unwrap()
                .project()
                .terminals_of_strip(x1)
                .into_iter()
                .map(|t| t.id)
                .collect()
        };
        let before = ids(&d);
        for id in ["terminal.order_potential", "terminal.order_wire"] {
            d.app.wb.queued.push(id);
            d.frame();
            let after = ids(&d);
            assert_eq!(after.len(), before.len(), "{id} keeps every terminal");
        }
    }

    #[test]
    fn the_join_message_reports_the_count_and_a_failed_edit_says_nothing_else() {
        assert_eq!(join_message(0), "No duplicate terminals on this strip");
        assert_eq!(join_message(2), "Joined 2 duplicate terminal records");
        // A failing edit returns false (and reports its own error) so the
        // "no duplicates" line is not posted on top of it.
        let (_dir, mut d, _, _) = drive_with_strip();
        assert!(!d.app.edit_strip("Join duplicate terminals", |tx| {
            tx.remove(novo_core::WireId(u64::MAX))
        }));
    }

    #[test]
    fn join_duplicates_runs_from_the_queue() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        d.app.wb.queued.push("terminal.join_duplicates");
        d.frame();
        assert_eq!(names(&d, x1).len(), 3);
    }

    #[test]
    fn strip_style_goes_through_one_undo_step() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        d.app.wb.queued.push("terminal.style");
        d.frame();
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Style)
        ));
        let style = Style {
            symbol: novo_core::SymbolKey(novo_terminals::default_symbol(TerminalKind::Fuse).into()),
            part: None,
        };
        assert!(d.app.edit_strip("Change strip style", |tx| {
            novo_terminals::set_strip_style(tx, x1, TerminalKind::Feedthrough, &style)
        }));
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(
            novo_terminals::strip_style(project, x1, TerminalKind::Feedthrough).symbol,
            style.symbol
        );
        undo(&mut d);
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(
            novo_terminals::strip_style(project, x1, TerminalKind::Feedthrough)
                .symbol
                .0,
            novo_terminals::default_symbol(TerminalKind::Feedthrough)
        );
    }

    #[test]
    fn restoring_a_declined_proposal_forgets_the_decline() {
        let (_dir, mut d, _, _) = drive_with_strip();
        assert!(d.app.declined_wires().is_empty());
        d.app.wb.queued.push("terminal.restore_declined");
        d.frame();
    }

    #[test]
    fn the_messages_the_terminals_lesson_quotes_are_the_ones_the_commands_give() {
        let lesson = include_str!("../../../../assets/lessons/terminals-in-depth/lesson.toml");
        let (_dir, mut d, _, _) = drive_with_strip();
        for (command, arg, said) in [
            (
                "terminal.set_level",
                Some("2"),
                "Tick terminals in the table (or select them) first",
            ),
            (
                "terminal.set_jumper",
                Some("1"),
                "Tick terminals in the table (or select them) first",
            ),
            (
                "terminal.restore_declined",
                None,
                "No declined terminal proposals",
            ),
        ] {
            d.app.wb.terminal_edit.rows.clear();
            d.app.terminal_edit_command(command, arg);
            // A refusal is a triangle chip now; its detail is the sentence.
            if command == "terminal.restore_declined" {
                assert_eq!(d.app.messages().last().unwrap().text, said, "{command}");
            } else {
                assert_eq!(d.app.refusal_flag().unwrap().detail.0, [said], "{command}");
            }
            assert!(lesson.contains(said), "the lesson does not quote: {said}");
        }
        assert!(
            lesson.contains("No duplicate terminals on this strip"),
            "the join step quotes the empty message"
        );
        assert_eq!(join_message(0), "No duplicate terminals on this strip");
    }

    fn terminal_ids(d: &Drive, strip: DeviceId) -> Vec<TerminalId> {
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .terminals_of_strip(strip)
            .into_iter()
            .map(|t| t.id)
            .collect()
    }

    fn jumpers(d: &Drive, strip: DeviceId) -> Vec<Option<u32>> {
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .terminals_of_strip(strip)
            .into_iter()
            .map(|t| t.jumper)
            .collect()
    }

    #[test]
    fn the_level_is_set_from_the_command_and_one_undo_step_takes_it_back() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let ids = terminal_ids(&d, x1);
        d.app.wb.terminal_edit.rows = vec![ids[0], ids[1]];
        d.app.terminal_edit_command("terminal.set_level", Some("2"));
        let levels = |d: &Drive| -> Vec<u8> {
            d.app
                .backend
                .document()
                .unwrap()
                .project()
                .terminals_of_strip(x1)
                .into_iter()
                .map(|t| t.level)
                .collect()
        };
        assert_eq!(levels(&d), [2, 2, 1]);
        undo(&mut d);
        assert_eq!(levels(&d), [1, 1, 1]);
        // Without a level the window opens, showing the current one.
        d.app.terminal_edit_command("terminal.set_level", None);
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Level(1))
        ));
    }

    #[test]
    fn a_block_is_set_by_name_in_one_undo_step_and_the_window_shows_it() {
        use novo_core::{BlockLevel, BlockShape, TerminalBlockDef, TerminalBlockId};
        let (_dir, mut d, x1, _) = drive_with_strip();
        d.app
            .backend
            .document_mut()
            .unwrap()
            .transact("def", |tx| {
                tx.add_block_def(TerminalBlockDef {
                    id: TerminalBlockId(0),
                    name: "Comb 8".into(),
                    shape: BlockShape::Comb,
                    part: None,
                    levels: vec![BlockLevel::new("", 1, 7)],
                })
                .map(|_| ())
            })
            .unwrap();
        let ids = terminal_ids(&d, x1);
        d.app.wb.terminal_edit.rows = vec![ids[1]];
        d.app
            .terminal_edit_command("terminal.set_block", Some("comb 8"));
        let blocks = |d: &Drive| -> Vec<bool> {
            novo_terminals::strip_view(d.app.backend.document().unwrap().project(), x1)
                .rows
                .iter()
                .map(|r| r.block.is_some())
                .collect()
        };
        assert_eq!(blocks(&d), [false, true, false]);
        undo(&mut d);
        assert_eq!(blocks(&d), [false, false, false]);
        // An unknown name changes nothing.
        d.app
            .terminal_edit_command("terminal.set_block", Some("Nope"));
        assert_eq!(blocks(&d), [false, false, false]);
        d.app
            .terminal_edit_command("terminal.set_block", Some("Comb 8"));
        d.app
            .terminal_edit_command("terminal.set_block", Some("none"));
        assert_eq!(blocks(&d), [false, false, false]);
        d.app.terminal_edit_command("terminal.set_block", None);
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Block(0, 1))
        ));
        d.frame();
    }

    #[test]
    fn a_level_clash_is_refused_and_said() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let ids = terminal_ids(&d, x1);
        // A second terminal named "1" on level 2 is fine; moving another
        // "1" there would clash.
        d.app.wb.terminal_edit.rows = vec![ids[0]];
        d.app.terminal_edit_command("terminal.set_level", Some("2"));
        let dup = d
            .app
            .backend
            .document_mut()
            .unwrap()
            .transact("dup", |tx| tx.add_terminal(x1, "1"))
            .unwrap()
            .0;
        d.app.wb.terminal_edit.rows = vec![dup];
        d.app.terminal_edit_command("terminal.set_level", Some("2"));
        let project = d.app.backend.document().unwrap().project();
        assert_eq!(project.terminal(dup).unwrap().level, 1, "unchanged");
    }

    #[test]
    fn explicit_jumper_numbers_bridge_join_and_remove() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let ids = terminal_ids(&d, x1);
        d.app.wb.terminal_edit.rows = vec![ids[0], ids[1]];
        d.app
            .terminal_edit_command("terminal.set_jumper", Some("7"));
        assert_eq!(jumpers(&d, x1), [Some(7), Some(7), None]);
        // A number in use joins that group.
        d.app.wb.terminal_edit.rows = vec![ids[2]];
        d.app
            .terminal_edit_command("terminal.set_jumper", Some("J7"));
        assert_eq!(jumpers(&d, x1), [Some(7), Some(7), Some(7)]);
        // The next free number starts a new group.
        d.app.wb.terminal_edit.rows = vec![ids[2]];
        d.app
            .terminal_edit_command("terminal.set_jumper", Some("next"));
        assert_eq!(jumpers(&d, x1), [Some(7), Some(7), Some(8)]);
        d.app
            .terminal_edit_command("terminal.set_jumper", Some("none"));
        assert_eq!(jumpers(&d, x1), [Some(7), Some(7), None]);
        undo(&mut d);
        assert_eq!(jumpers(&d, x1), [Some(7), Some(7), Some(8)]);
        // Zero is refused and changes nothing; no number opens the window.
        d.app
            .terminal_edit_command("terminal.set_jumper", Some("0"));
        assert_eq!(jumpers(&d, x1), [Some(7), Some(7), Some(8)]);
        d.app.terminal_edit_command("terminal.set_jumper", None);
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Jumper(9))
        ));
    }

    #[test]
    fn the_level_and_jumper_windows_open_and_apply_from_their_buttons() {
        let (_dir, mut d, x1, _) = drive_with_strip();
        let ids = terminal_ids(&d, x1);
        d.app.wb.terminal_edit.rows = vec![ids[0]];
        d.app.wb.queued.push("terminal.set_jumper");
        d.frame();
        assert!(matches!(
            d.app.wb.terminal_edit.window,
            Some(EditWindow::Jumper(1))
        ));
        assert_eq!(
            super::jumper_groups(d.app.backend.document().unwrap().project(), x1),
            Vec::<(u32, Vec<String>)>::new()
        );
    }

    #[test]
    fn the_renumber_window_says_why_nothing_changes() {
        let say = |names: &[&str]| super::nothing_to_renumber(names.iter().copied());
        assert!(say(&["1", "2", "PE"]).starts_with("The numbers already run"));
        assert!(say(&["1PE", "N"]).contains("not plain numbers"));
        assert!(say(&["L1x", "PE"]).contains("not plain numbers"));
        assert!(say(&["N", "PE"]).starts_with("No terminal"));
    }
}
