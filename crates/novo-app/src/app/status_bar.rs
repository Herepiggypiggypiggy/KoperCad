//! The status bar (docs/design/workspaces.md §7): 22 px at the bottom with
//! five slots. The last message, what is selected, the modes that are on
//! (each a button that turns it off), the cursor, and whether the project is
//! saved. It replaces the floating HUD and the info toasts; warnings and
//! errors still use toasts, since they must be dismissed.

use std::time::Duration;

use eframe::egui;
use novo_core::AnyId;

use super::workspace::Workspace;
use super::{LESSON_INFO, Level, NovoApp, TOAST_INFO};
use crate::settings::XrefView;

/// Height of the bar.
pub(super) const STATUS_BAR: f32 = 22.0;

/// The chip text for the machine's choice, cut to a length the bar can keep.
fn machine_chip_label(summary: &str) -> String {
    const MOST: usize = 36;
    let text = format!("Options: {summary}");
    if text.chars().count() <= MOST {
        return text;
    }
    let cut: String = text.chars().take(MOST - 1).collect();
    format!("{}…", cut.trim_end())
}

/// The first clause of a hint or message: what the bar shows. The rest (the
/// keys, the long explanation) sits behind a "?" next to it.
fn split_lead(text: &str) -> (&str, Option<&str>) {
    let cut = [" \u{b7} ", " (", ". "]
        .iter()
        .filter_map(|m| text.find(m))
        .min();
    let mut lead = cut.map_or(text, |i| &text[..i]);
    // A single word before the colon is a tag ("=A1+CAB-F1"): cutting there would leave
    // the bar with the device and none of what is wrong with it.
    if lead.split_whitespace().count() > 8
        && let Some((i, _)) = lead
            .match_indices(": ")
            .find(|(i, _)| lead[..*i].split_whitespace().count() > 1)
    {
        lead = &lead[..i];
    }
    if lead.len() >= text.len() {
        (text, None)
    } else {
        (lead, Some(&text[lead.len()..]))
    }
}

/// A mode that is on, with the command that turns it off.
pub(super) struct ModeChip {
    /// Drawn in the error colour: something is injected or wrong.
    pub(super) alert: bool,
    pub(super) label: String,
    pub(super) command: &'static str,
    hover: String,
}

impl NovoApp {
    /// Whether the bar is on screen this frame: not in Focus mode, and not
    /// switched off in the settings.
    pub(super) fn status_bar_shown(&self) -> bool {
        !self.focus_mode && !self.settings.hide_status_bar
    }

    /// The bar, as the lowest panel of the window.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        if !self.status_bar_shown() {
            return;
        }
        let message = self.status_message(ui.ctx());
        let refused = self.refusal_words();
        let tool = if self.workspace() == Workspace::Schematic && self.is_open() {
            self.tool_hint()
        } else {
            super::dock::ToolHint::default()
        };
        let selection = self.selection_summary();
        let selected = self.selected_symbol();
        let from_jump = message.as_ref().is_some_and(|(text, _)| {
            self.wb
                .issue_ui
                .jumped
                .as_ref()
                .is_some_and(|(said, symbol)| said == text && Some(*symbol) == selected)
        });
        let values = self.status_values();
        let zoom = self.status_zoom();
        let grid = self.status_grid();
        let mut zoom_to = None;
        let mut grid_to = None;
        let chips = self.mode_chips();
        // The simulation status: a slot of the bar in the two cabinet views.
        let sim = matches!(self.workspace(), Workspace::Cabinet | Workspace::View3d)
            .then(|| self.cabinet.heat.sim_status());
        let heat_visible = self.cabinet.heat.on;
        let mut sim_ask = None;
        let saved = self.saved_state();
        let path = self.project_path.clone();
        let recent = self.recent_messages();
        let unsaved = matches!(saved, "Not saved yet" | "Not saved");
        let mut run = None;
        // Where the hint and the proposal count are, for the lessons.
        let mut spots: Vec<(&'static str, egui::Rect, &'static str)> = Vec::new();
        egui::Panel::bottom("status_bar")
            .exact_size(STATUS_BAR)
            .show(ui, |ui| {
                ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
                ui.visuals_mut().override_text_color =
                    Some(crate::theme::ui_palette().text_secondary);
                ui.horizontal_centered(|ui| {
                    // The message gives way to the slots on its right: it is
                    // cut to half the bar, with the whole text on hover.
                    // The slots on the right keep what their text needs; at a
                    // large interface size they are wider than half the bar.
                    let measure = |text: &str, font: egui::FontId| {
                        ui.painter()
                            .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
                            .size()
                            .x
                    };
                    let small = egui::TextStyle::Small.resolve(ui.style());
                    let mono = egui::FontId::monospace(small.size);
                    let mut right = measure(saved, small.clone()) + 24.0;
                    if let Some(values) = &values {
                        right += measure(values, mono.clone()) + 24.0;
                    }
                    if let Some(zoom) = zoom {
                        right += measure(&zoom_label(zoom), mono.clone()) + 24.0;
                    }
                    if let Some(grid) = &grid {
                        right += measure(grid, mono) + 24.0;
                    }
                    for chip in &chips {
                        right += measure(&chip.label, small.clone()) + 24.0;
                    }
                    if let Some(status) = &sim {
                        right += measure(
                            &super::sim::chip::slot_label(status, heat_visible),
                            small.clone(),
                        ) + 24.0;
                    }
                    let room = (ui.available_width() - right)
                        .min(ui.available_width() * 0.5)
                        .max(48.0);
                    // A message longer than its slot is cut at its first clause,
                    // with the rest behind a "?".
                    let message_fits = message
                        .as_ref()
                        .is_none_or(|(t, _)| measure(t, small.clone()) <= room);
                    ui.scope(|ui| {
                        ui.set_max_width(room);
                        // A refusal, a step in progress and the rest of a
                        // device outrank a message; only the empty-page tip
                        // gives way to one.
                        // Just after a jump to a problem, its text stays up: the
                        // selection's cross references would replace it.
                        let hint = (tool.refused || (!tool.tip && !from_jump) || message.is_none())
                            .then_some(&tool.text)
                            .filter(|t| !t.is_empty());
                        // Words only: the triangle is the flag, so this adds no second one.
                        let hint = refused.as_ref().or(hint);
                        let is_refusal = tool.refused || refused.is_some();
                        match (hint, &message) {
                            (Some(text), _) if is_refusal => {
                                let text = format!("{} {text}", novo_theme::icons::status::WARNING);
                                let label = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&text)
                                            .color(novo_theme::Palette::of(ui).error),
                                    )
                                    .truncate(),
                                );
                                spots.push(("dock.hint", label.rect, "hint"));
                                label.on_hover_text(text);
                            }
                            (Some(text), _) => {
                                let (lead, rest) = split_lead(text);
                                let label = ui.add(egui::Label::new(lead).truncate());
                                spots.push(("dock.hint", label.rect, "hint"));
                                if rest.is_some() {
                                    super::window_help::mark(ui, text);
                                }
                            }
                            (None, Some((text, _))) => {
                                // A message that fits stays whole; a long one is cut at
                                // its first clause, the rest behind a "?".
                                let (lead, rest) = if message_fits {
                                    (text.as_str(), None)
                                } else {
                                    split_lead(text)
                                };
                                let label = ui.add(egui::Label::new(lead).truncate());
                                if rest.is_some() {
                                    super::window_help::mark(ui, text);
                                } else {
                                    label.on_hover_text(text);
                                }
                            }
                            (None, None) => {
                                let hint =
                                    ui.add(egui::Label::new(self.workspace_hint()).truncate());
                                if !recent.is_empty() {
                                    hint.on_hover_text(format!("Recent:\n{}", recent.join("\n")));
                                }
                            }
                        }
                    });
                    if tool.proposals > 0 {
                        ui.separator();
                        let label = ui.label(format!("{} proposed", tool.proposals));
                        spots.push(("dock.proposals", label.rect, "proposals"));
                        label.on_hover_text("↵ accept · Tab next · Delete decline");
                    }
                    if let Some(selection) = &selection {
                        ui.separator();
                        ui.label(selection);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !saved.is_empty() {
                            let label = ui.add(egui::Label::new(saved).sense(if unsaved {
                                egui::Sense::click()
                            } else {
                                egui::Sense::hover()
                            }));
                            let mut tip = path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default();
                            if unsaved {
                                if !tip.is_empty() {
                                    tip.push('\n');
                                }
                                tip.push_str("Click to save");
                                if label.clicked() {
                                    run = Some("file.save");
                                }
                            }
                            let label = if unsaved {
                                label.on_hover_cursor(egui::CursorIcon::PointingHand)
                            } else {
                                label
                            };
                            if !tip.is_empty() {
                                label.on_hover_text(tip);
                            }
                        }
                        if let Some(zoom) = zoom {
                            ui.separator();
                            match zoom_menu(ui, zoom) {
                                Some(ZoomPick::Command(id)) => run = Some(id),
                                Some(ZoomPick::Percent(percent)) => zoom_to = Some(percent),
                                None => {}
                            }
                        }
                        if let Some(grid) = &grid {
                            ui.separator();
                            grid_to = grid_menu(ui, grid);
                        }
                        if let Some(values) = &values {
                            ui.separator();
                            ui.label(egui::RichText::new(values).monospace());
                        }
                        for chip in &chips {
                            let button = egui::Button::new(egui::RichText::new(&chip.label).color(
                                if chip.alert {
                                    crate::theme::ui_palette().error
                                } else {
                                    crate::theme::ui_palette().text_primary
                                },
                            ))
                            .fill(crate::theme::ui_palette().control)
                            .small();
                            let response = ui.add(button).on_hover_text(&chip.hover);
                            if chip.command == "revision.unlock_page" {
                                spots.push(("status.page_locked", response.rect, "Page locked"));
                            }
                            if response.clicked() {
                                run = Some(chip.command);
                            }
                        }
                        if let Some(status) = &sim {
                            sim_ask = super::sim::chip::bar_slot(ui, status, heat_visible);
                        }
                    });
                });
            });
        for (id, rect, label) in spots {
            self.anchor(id, rect, label);
        }
        if let Some(ask) = sim_ask {
            let was_on = self.cabinet.heat.on;
            super::sim::chip::apply(&mut self.cabinet.heat, ask);
            // "Run heat" and "Show heat" turn Heat on as the command does.
            if self.cabinet.heat.on && !was_on {
                self.learn_command("heat.toggle");
            }
        }
        // A refusal is a triangle at the top left of the canvas, not a card.
        self.sync_tool_refusal(tool.refused, &tool.text);
        if let Some(command) = run {
            self.wb.queued.push(command);
        }
        if let Some(percent) = zoom_to
            && let Some(view) = self.canvas.schematic()
        {
            let (center, _) = view.canvas.view();
            view.canvas
                .set_view(center, percent / 100.0 * POINTS_PER_MM_TRUE_SIZE);
        }
        if let Some(argument) = grid_to {
            self.grid_command(Some(argument));
        }
    }

    /// The schematic grid as the status bar words it.
    fn status_grid(&self) -> Option<String> {
        if self.workspace() != Workspace::Schematic || self.backend.document().is_none() {
            return None;
        }
        self.canvas.schematic_ref().map(|view| {
            if view.canvas.grid.visible {
                format!("Grid {} mm", view.canvas.grid.spacing)
            } else {
                "Grid off".to_owned()
            }
        })
    }

    /// The schematic zoom in percent of true size.
    fn status_zoom(&self) -> Option<f32> {
        if self.workspace() != Workspace::Schematic || self.backend.document().is_none() {
            return None;
        }
        self.canvas
            .schematic_ref()
            .map(|view| view.canvas.viewport.zoom / POINTS_PER_MM_TRUE_SIZE * 100.0)
    }

    /// The newest info message while it is fresh, with the time it has
    /// left. A repaint is asked for when it expires.
    pub(super) fn status_message(&self, ctx: &egui::Context) -> Option<(String, Duration)> {
        let now = std::time::Instant::now();
        let message = self
            .messages
            .iter()
            .rev()
            // A message with an action has its own toast; it must not push
            // the plain result ("Placed K1 ...") out of the bar.
            // The line Live puts up when it switches on is about Live: once Live is left it
            // must not stay on the bar for the rest of its time.
            .find(|m| {
                m.level == Level::Info
                    && !m.dismissed
                    && m.action.is_none()
                    && (self.wb.live.on || !m.text.starts_with("Live potentials:"))
            })?;
        let life = if self.learn.run.is_some() {
            LESSON_INFO
        } else {
            TOAST_INFO
        };
        let left = life.checked_sub(now - message.at)?;
        ctx.request_repaint_after(left);
        Some((message.text.clone(), left))
    }

    /// The last three info messages, oldest first, for the hover on the
    /// idle hint: a message that faded is still one hover away.
    fn recent_messages(&self) -> Vec<String> {
        let mut texts: Vec<String> = self
            .messages
            .iter()
            .rev()
            .filter(|m| m.level == Level::Info)
            .take(3)
            .map(|m| m.text.clone())
            .collect();
        texts.reverse();
        texts
    }

    /// What to say when nothing else is happening: nothing. The keys are in the
    /// shortcut sheet and the command search (Ctrl+K), not on the bar.
    fn workspace_hint(&self) -> &'static str {
        ""
    }

    /// "-K1" for one device, "3 selected" for several, `None` for none.
    fn selection_summary(&self) -> Option<String> {
        if self.workspace() == Workspace::Reports {
            return self.reports_picked();
        }
        if self.workspace() != Workspace::Schematic {
            return None;
        }
        let mut selection = self.selection();
        // A click on a run or corner of a wire picks that part for dragging and leaves the
        // canvas selection empty; the wire still counts as the selection here.
        if selection.is_empty()
            && let Some(wire) = self
                .canvas
                .schematic_ref()
                .and_then(|view| view.picked_wire_part())
        {
            selection.push(AnyId::Wire(wire));
        }
        match selection.as_slice() {
            [] => None,
            [only] => {
                let project = self.backend.document()?.project();
                let device = novo_editor::edit::device_of(project, *only)
                    .and_then(|id| project.device(id))
                    .map(|d| d.tag.to_string());
                Some(device.unwrap_or_else(|| match only {
                    AnyId::Wire(_) => "1 wire".to_owned(),
                    _ => "1 selected".to_owned(),
                }))
            }
            many => Some(format!("{} selected", many.len())),
        }
    }

    /// The cursor, in the workspaces that have one.
    fn status_values(&self) -> Option<String> {
        match self.workspace() {
            Workspace::Schematic if self.backend.document().is_none() => None,
            Workspace::Schematic => self
                .canvas
                .schematic_ref()
                .and_then(|view| view.editor.cursor())
                .map(|p| format!("X {:.1} mm  Y {:.1} mm", p.x, p.y)),
            Workspace::Cabinet => self.canvas.status_text(),
            _ => None,
        }
    }

    /// The modes that are on, each with the command that switches it off.
    pub(super) fn mode_chips(&self) -> Vec<ModeChip> {
        let mut chips = Vec::new();
        // A circuit on the pointer: the chip opens the form for it.
        if let Some((name, moved)) = self.macro_ghost_name() {
            chips.push(ModeChip {
                alert: false,
                label: if moved {
                    format!("{name} \u{b7} moved to fit \u{b7} Options")
                } else {
                    format!("{name} \u{b7} Options")
                },
                command: "macro.place",
                hover: "Click places it, Esc cancels. Click here or press O for the form: parameters, parts, wire numbers"
                    .into(),
            });
        }
        // The machine's choice is shown wherever the documents come from.
        if let Some(info) = self.machine_info() {
            chips.push(ModeChip {
                alert: false,
                label: machine_chip_label(&info.summary),
                command: "project.options",
                hover: format!(
                    "Machine options: {}\n{}\nClick to change them",
                    info.summary,
                    info.left_out()
                ),
            });
        }
        if self.workspace() != Workspace::Schematic {
            return chips;
        }
        if !self.wb.marks {
            chips.push(ModeChip {
                alert: false,
                label: "Marks hidden".into(),
                command: "view.toggle_marks",
                hover: "Show the marks again".into(),
            });
        }
        match self.settings.xref_view() {
            XrefView::Full => {}
            view => chips.push(ModeChip {
                alert: false,
                label: match view {
                    XrefView::Overlap => "References fade on overlap",
                    XrefView::Faded => "References faded",
                    _ => "References hidden",
                }
                .into(),
                command: "view.toggle_references",
                hover: "Click to step references: full, fade on overlap, faded, hidden. They always print in full"
                    .into(),
            }),
        }
        if self.page_hides_references() {
            chips.push(ModeChip {
                alert: false,
                label: "Page references hidden".into(),
                command: "view.hide_references_page",
                hover: "Show this page's cross references again. They always print".into(),
            });
        }
        if let Some(tag) = self.selected_device_hiding_references() {
            chips.push(ModeChip {
                alert: false,
                label: format!("{tag} references hidden"),
                command: "view.hide_references_device",
                hover: format!("Show the cross references of {tag} again. They always print"),
            });
        }
        // A defect injected into the plant: the strip over the sheet moved here.
        // Not while a fault lesson keeps its fault hidden: the chip would give it away.
        // Also with the live view off: Shift+L leaves your own defects in, and nothing else
        // on screen then says so.
        // A protective device that tripped on a fault is not a second injected defect.
        let tripped: Vec<_> = self
            .wb
            .live
            .protect
            .bench
            .tripped_tags()
            .iter()
            .map(|tag| super::protect_live::trip_defect(tag))
            .collect();
        if !self.wb.live.defects.any_masked()
            && let Some((count, first)) = self.wb.live.defects.summary_without(&tripped)
        {
            // A lesson's hidden fault is not "injected" by the learner: the chip must not give
            // away that someone planted it.
            let mut label = if self.wb.live.defects.any_masked() {
                format!("{} DEFECTS CARD", novo_theme::icons::status::WARNING)
            } else {
                format!(
                    "{} DEFECT INJECTED ({count})",
                    novo_theme::icons::status::WARNING
                )
            };
            if count > 1 && !self.wb.live.defects.any_masked() {
                label.push_str(&format!(": {first}"));
            }
            let mut hover = if self.wb.live.defects.any_masked() {
                "Open the Defects card".to_string()
            } else {
                format!("The plant is faulted: {first}\nOpen the Defects card")
            };
            if self.wb.live.plc.is_running() {
                hover.push_str("\nNot applied while a PLC program runs");
            }
            chips.push(ModeChip {
                alert: true,
                label,
                command: "sim.defects",
                hover,
            });
        }
        if let Some(label) = self.walkthrough_progress() {
            chips.push(ModeChip {
                alert: false,
                label,
                command: "sim.live",
                hover: "The Fast keys walk-through. Click to leave Live and see the list".into(),
            });
        }
        if self.wb.live.on {
            chips.push(ModeChip {
                alert: false,
                label: "Live".into(),
                command: "sim.live",
                hover: "Switch live potentials off".into(),
            });
        }
        if let Some(locked) = self
            .current_page
            .and_then(|p| self.backend.document()?.project().page(p)?.locked.clone())
        {
            chips.push(ModeChip {
                alert: false,
                label: format!("{} Page locked ({locked})", novo_theme::icons::LOCK_SIMPLE),
                command: "revision.unlock_page",
                hover: "This page is locked with the issued revision. Click to unlock it".into(),
            });
        }
        let open_notes = self.wb.notes.open_count();
        if open_notes > 0 {
            chips.push(ModeChip {
                alert: false,
                label: format!(
                    "{} {open_notes} open note{}",
                    novo_theme::icons::CHAT_TEXT,
                    if open_notes == 1 { "" } else { "s" }
                ),
                command: "notes.panel",
                hover: "Review notes: open the list".into(),
            });
        }
        if let Some(what) = super::select_like::picks_only(self.wb.engineering.pick_only) {
            chips.push(ModeChip {
                alert: false,
                label: format!("Picks {what} only"),
                command: "edit.pick_only",
                hover: "A click and a box on the drawing leave the rest alone. Click to pick everything".into(),
            });
        }
        if self.wb.changes_ui.mode.is_some() {
            chips.push(ModeChip {
                alert: false,
                label: "Changes".into(),
                command: "view.changes",
                hover: "Leave Changes mode".into(),
            });
        }
        chips
    }
}

/// 100 % is true size on a 96 dpi screen.
const POINTS_PER_MM_TRUE_SIZE: f32 = 96.0 / 25.4;

/// The zoom steps the status bar offers, in percent of true size.
const ZOOM_STEPS: [f32; 5] = [50.0, 100.0, 150.0, 200.0, 400.0];

enum ZoomPick {
    Command(&'static str),
    Percent(f32),
}

fn zoom_label(percent: f32) -> String {
    format!("Zoom {percent:.0}%")
}

/// The grid spacings the status bar offers, in mm.
const GRID_STEPS: [&str; 4] = ["1", "2", "4", "8"];

/// "Grid 4 mm" as a menu: another spacing, or off. Returns the argument of
/// the `grid` command.
fn grid_menu(ui: &mut egui::Ui, label: &str) -> Option<&'static str> {
    let mut picked = None;
    let title = egui::RichText::new(label).monospace();
    let button = egui::Button::new(title).frame(false).small();
    let (response, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
        for step in GRID_STEPS {
            if ui.button(format!("{step} mm")).clicked() {
                picked = Some(step);
            }
        }
        ui.separator();
        if ui.button("Grid and snap off").clicked() {
            picked = Some("off");
        }
    });
    response.on_hover_text("Change the grid");
    picked
}

/// "Zoom 53%" as a menu: fit the drawing or the sheet, or a fixed size.
fn zoom_menu(ui: &mut egui::Ui, percent: f32) -> Option<ZoomPick> {
    let mut picked = None;
    let title = egui::RichText::new(zoom_label(percent)).monospace();
    let button = egui::Button::new(title).frame(false).small();
    let (response, _) = egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
        if ui.button("Zoom to fit").clicked() {
            picked = Some(ZoomPick::Command("view.fit"));
        }
        if ui.button("Fit whole sheet").clicked() {
            picked = Some(ZoomPick::Command("view.fit_sheet"));
        }
        ui.separator();
        for step in ZOOM_STEPS {
            if ui.button(format!("{step:.0}%")).clicked() {
                picked = Some(ZoomPick::Percent(step));
            }
        }
    });
    response.on_hover_text("Change the zoom");
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn a_long_live_message_is_cut_at_its_first_clause() {
        let text = "Live potentials: the plant is at rest, break contacts closed. \
                    Click a pole badge to switch the device, hold a pushbutton";
        let (lead, rest) = split_lead(text);
        assert_eq!(lead, "Live potentials");
        assert!(rest.is_some());
    }

    #[test]
    fn a_problem_message_is_not_cut_back_to_the_device_tag() {
        let text = "=A1+CAB-F1: breaking capacity not known: the stored 6 kA is a planning \
                    estimate and is not counted (planning value)";
        let (lead, rest) = split_lead(text);
        assert_eq!(lead, "=A1+CAB-F1: breaking capacity not known");
        assert!(rest.is_some());
        let (lead, _) = split_lead(
            "=A1+CAB-K1: the coil voltage does not match the control supply of this circuit (x)",
        );
        assert!(lead.contains("coil voltage"));
    }

    #[test]
    fn the_bar_hides_in_focus_mode_and_by_setting() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        assert!(d.app.status_bar_shown());
        d.app.focus_mode = true;
        assert!(!d.app.status_bar_shown());
        d.app.focus_mode = false;
        d.app.settings.hide_status_bar = true;
        assert!(!d.app.status_bar_shown());
    }

    #[test]
    fn the_live_line_leaves_the_bar_when_live_is_left() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.run_command(&ctx, "sim.live", None);
        d.frame();
        assert!(d.app.wb.live.on);
        let live_line = |d: &Drive| {
            d.app
                .status_message(&d.ctx)
                .is_some_and(|(t, _)| t.starts_with("Live potentials:"))
        };
        assert!(live_line(&d), "the line shows while Live is on");
        d.app.run_command(&ctx, "sim.live", None);
        d.frame();
        assert!(!d.app.wb.live.on);
        assert!(!live_line(&d), "and goes when Live is left");
    }

    #[test]
    fn info_messages_land_in_the_bar_and_errors_stay_toasts() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.message(Level::Info, "Saved it");
        assert_eq!(
            d.app.status_message(&ctx).map(|(t, _)| t).as_deref(),
            Some("Saved it")
        );
        d.app.message(Level::Error, "Broke");
        // An error does not replace the info line; it is a toast.
        assert_eq!(
            d.app.status_message(&ctx).map(|(t, _)| t).as_deref(),
            Some("Saved it")
        );
    }

    #[test]
    fn an_action_card_does_not_hide_the_result_line() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.message(Level::Info, "Placed K1 · 3 symbols");
        d.app.raise_action(
            "2 devices without a part".into(),
            crate::app::MessageAction::ChooseParts,
        );
        assert_eq!(
            d.app.status_message(&ctx).map(|(t, _)| t).as_deref(),
            Some("Placed K1 · 3 symbols")
        );
    }

    #[test]
    fn modes_show_as_chips_that_name_their_command() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        assert!(d.app.mode_chips().is_empty());
        d.app.wb.marks = false;
        let chips = d.app.mode_chips();
        assert_eq!(chips.len(), 1);
        assert_eq!(chips[0].command, "view.toggle_marks");
        // Every chip's command is a registered command.
        assert!(novo_workflow::commands::is_known(chips[0].command));
    }

    #[test]
    fn a_locked_page_shows_a_chip_that_unlocks_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        let page = d.app.current_page.expect("a page is shown");
        d.app
            .backend
            .document_mut()
            .unwrap()
            .execute(novo_core::Command::LockPage {
                page,
                revision: "A".into(),
            })
            .unwrap();
        let chips = d.app.mode_chips();
        assert_eq!(chips.len(), 1);
        assert!(chips[0].label.contains("Page locked (A)"));
        assert_eq!(chips[0].command, "revision.unlock_page");
        d.app.run_command(&ctx, chips[0].command, None);
        assert!(d.app.mode_chips().is_empty());
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::super::gate1_tests::Drive;
    use crate::actions::Action;
    use eframe::egui;

    /// A refusal of the tool in hand is a triangle at the top left of the
    /// canvas (no card, no toast); the reason is in its popover, and it goes
    /// with the notice.
    #[test]
    fn a_refusal_is_a_triangle_in_the_canvas_corner() {
        for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
            let dir = tempfile::tempdir().unwrap();
            let mut d = Drive::new(&dir.path().join("untitled"));
            let ctx = d.ctx.clone();
            d.app.run(&ctx, Action::NewProject);
            d.frame_sized(size, Vec::new());
            let corner = || ctx.memory(|m| m.area_rect(egui::Id::new("flag_corner").with(0usize)));
            d.frame_sized(size, Vec::new());
            assert!(corner().is_none(), "no refusal, no triangle");
            let long = "x".repeat(90);
            let view = d.app.canvas.schematic().unwrap();
            assert!(!view.editor.begin_place(&long, None));
            for _ in 0..3 {
                d.frame_sized(size, Vec::new());
            }
            let rect = corner().expect("a refusal gets a triangle");
            let canvas = d.app.wb.pointer.canvas_area.unwrap().1;
            assert!(canvas.contains_rect(rect), "{rect:?} inside {canvas:?}");
            let flags = d.app.wb.flags.store.list(false);
            assert!(
                flags.iter().any(|f| f.source == novo_flags::Source::Edit
                    && f.detail.0.join(" ").contains(&long)),
                "the whole text is in the popover"
            );
            assert!(
                d.app.messages().iter().all(|m| m.dismissed),
                "no toast for a refusal"
            );
        }
    }
}

#[cfg(test)]
mod toast_rail_tests {
    use super::super::gate1_tests::Drive;
    use crate::actions::Action;
    use eframe::egui;

    /// Toasts stay on the canvas, clear of the tool rail, at the sizes the
    /// toast column and the rail would otherwise meet.
    #[test]
    fn a_toast_stands_on_the_canvas_not_on_the_rail() {
        for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
            let dir = tempfile::tempdir().unwrap();
            let mut d = Drive::new(&dir.path().join("untitled"));
            let ctx = d.ctx.clone();
            d.app.run(&ctx, Action::NewProject);
            d.frame_sized(size, Vec::new());
            d.app.message(
                crate::app::Level::Error,
                "Could not save the project: the disk is full and the file is on a share",
            );
            for _ in 0..3 {
                d.frame_sized(size, Vec::new());
            }
            let toasts = ctx
                .memory(|m| m.area_rect(egui::Id::new("toasts")))
                .expect("the toast is shown");
            let rail = d.app.wb.rail_rect.expect("the rail is shown");
            assert!(
                !toasts.intersects(rail),
                "{size:?}: toast {toasts:?} over rail {rail:?}"
            );
        }
    }
}
