//! The Schematic rail (docs/design/visual-redesign.md section 3.2): the
//! entries as data, what each one reads from the app, and what a click does.
//! It replaces the floating tool dock. Undo and redo sit at the foot until
//! the top bar (lane V2a) takes them.
//!
//! Where the user finds it: the left edge of the Schematic workspace.

use eframe::egui;
use novo_editor::Tool;
use novo_editor::tool::{ConnectMode, WiringMode};
use novo_theme::icons;
use novo_theme::presentation::{self, Glyph};
use novo_workflow::commands;
use novo_workflow::palette::Mode;

use crate::app::NovoApp;
use crate::app::rail::{Badge, Entry, FlyEntry, Rail};
use crate::app::workbench::Drawer;
use crate::settings::XrefView;

/// The rail's rows, in order, by zone. Command ids, or ids starting with
/// `rail.` for the few rows that are not a command. A new feature adds one
/// row here; the tests keep every row real and every zone to six.
pub(in crate::app) const TOOLS: &[&str] = &[
    "rail.select",
    "tool.place",
    "tool.connect",
    "tool.cable",
    "draw.text",
];
pub(in crate::app) const ASSISTS: &[&str] = &[
    "wires.autopilot",
    "proposal.accept_all",
    "draw.tidy",
    "xref.link",
    "macro.place",
];
/// What the drawing shows and simulates.
pub(in crate::app) const ANALYSIS: &[&str] = &["sim.live", "sim.faults", "rail.show"];
pub(in crate::app) const PANELS: &[&str] = &[
    "rail.pages",
    "check.problems",
    "check.next_problem",
    "view.terminals_drawer",
    "view.cables_drawer",
    "view.devices_drawer",
];
/// The foot cluster until V2a moves it to the top bar.
/// Empty: undo and redo live in the top bar only (readiness plan T3, one home).
pub(in crate::app) const HISTORY: &[&str] = &[];

/// The flyout rows of Connect.
pub(in crate::app) const CONNECT_FLYOUT: &[&str] = &[
    "rail.wire_corners",
    "rail.wire_lines",
    "rail.auto_draw",
    "rail.auto_ask",
    "rail.auto_never",
];

/// The flyout rows of Live view.
pub(in crate::app) const LIVE_FLYOUT: &[&str] = &["sim.why", "sim.defects", "sim.recorder"];
/// The flyout rows of Show.
pub(in crate::app) const SHOW_FLYOUT: &[&str] = &[
    "rail.show_part_numbers",
    "rail.show_references",
    "view.changes",
];

/// The lesson anchor each row keeps from the dock it replaces.
pub(in crate::app) fn anchor_of(id: &str) -> Option<&'static str> {
    Some(match id {
        "rail.select" => "dock.select",
        "tool.place" => "dock.place",
        "tool.connect" => "dock.connect",
        "tool.cable" => "dock.cable",
        "sim.live" => "dock.live",
        "edit.undo" => "dock.undo",
        "edit.redo" => "dock.redo",
        "rail.wire_corners" => "dock.corners",
        "rail.wire_lines" => "dock.lines",
        _ => return None,
    })
}

/// A row with its own wording here instead of the presentation table's: the
/// rows that are not a command, and a few commands whose table label is the
/// menu's.
fn local(id: &str) -> Option<(Glyph, &'static str, &'static str)> {
    Some(match id {
        "rail.select" => (
            Glyph::Phosphor(icons::tool::SELECT),
            "Select",
            "Select, move and edit; drag a box to mark several",
        ),
        "sim.live" => (
            Glyph::Drawn(&novo_theme::drawn::LIVE),
            "Live view",
            "Close and open contacts and see what every wire carries",
        ),
        "sim.faults" => (
            Glyph::Drawn(&novo_theme::drawn::FAULT),
            "Fault scenarios",
            "Inject faults and see what trips",
        ),
        "tool.cable" => (
            Glyph::Drawn(&novo_theme::drawn::CABLE),
            "Draw cable",
            "Draw a line across the wires; each wire it crosses becomes a core of one cable",
        ),
        "view.cables_drawer" => (
            Glyph::Drawn(&novo_theme::drawn::CABLE_LIST),
            "Cable list",
            "Show every cable and its cores in the drawer under the drawing",
        ),
        "rail.show" => (
            Glyph::Phosphor(novo_theme::icons::EYE),
            "Show",
            "Choose what is written on the drawing",
        ),
        "rail.show_part_numbers" => (
            Glyph::Phosphor(novo_theme::icons::TAG),
            "Part numbers",
            "Write the part beside each device (also in Preferences)",
        ),
        "rail.show_references" => (
            Glyph::Drawn(&novo_theme::drawn::XREF),
            "Cross references",
            "Contact images and coil locations on screen (they always print)",
        ),
        "view.changes" => (
            Glyph::Phosphor(novo_theme::icons::GIT_DIFF),
            "Changes since revision",
            "Mark what differs from the last issued revision",
        ),
        "check.next_problem" => (
            Glyph::Phosphor(novo_theme::icons::SKIP_FORWARD),
            // Not "Next ...": a lesson's Next button must stay the only one.
            "Jump to problem",
            "Go to the next problem on the drawing",
        ),
        "rail.pages" => (
            Glyph::Phosphor(novo_theme::icons::FILES),
            "Pages",
            "The page list of the project",
        ),
        "rail.wire_corners" => (
            Glyph::Phosphor(icons::tool::WIRE_CORNERS),
            "Corners",
            "Wire with corners (right angles); the key switches the shape",
        ),
        "rail.wire_lines" => (
            Glyph::Phosphor(icons::tool::WIRE_LINES),
            "Lines",
            "Wire with lines (any angle); the key switches the shape",
        ),
        "rail.auto_draw" => (
            Glyph::Phosphor(novo_theme::icons::MAGIC_WAND),
            "Draw them",
            "Pins that touch are connected with the drop, as one undo step",
        ),
        "rail.auto_ask" => (
            Glyph::Phosphor(novo_theme::icons::QUESTION),
            "Ask first",
            "Each connection is proposed for you to accept or decline",
        ),
        "rail.auto_never" => (
            Glyph::Phosphor(novo_theme::icons::PROHIBIT),
            "Off",
            "Draw and propose nothing",
        ),
        _ => return None,
    })
}

/// The picture, short name and sentence of any rail row.
pub(in crate::app) fn look(id: &str) -> Option<(Glyph, String, String)> {
    if let Some((glyph, label, sentence)) = local(id)
        .or_else(|| crate::app::rail::three_d::local(id))
        .or_else(|| crate::app::rail::cabinet::local(id))
        .or_else(|| crate::app::rail::reports::local(id))
    {
        return Some((glyph, label.to_owned(), sentence.to_owned()));
    }
    let label = presentation::short_label(id)?;
    let sentence = commands::get(id).map_or(String::new(), |c| c.label.to_owned());
    Some((presentation::glyph(id), label.to_owned(), sentence))
}

impl NovoApp {
    /// Opens the page list, or closes the flyout that shows it.
    pub(in crate::app) fn show_pages(&mut self, toggle: bool) {
        let showing = self.outline_mode == crate::app::OutlineMode::Pages;
        self.wb.issue_ui.outline_asked = true;
        self.outline_mode = crate::app::OutlineMode::Pages;
        if !self.outline_pinned() {
            self.outline_open = !(toggle && showing && self.outline_open);
        }
    }

    /// Whether the panel behind a panels-zone row is open.
    pub(in crate::app) fn rail_panel_open(&self, id: &str) -> bool {
        let outline =
            |mode| self.outline_mode == mode && (self.outline_pinned() || self.outline_open);
        match id {
            "rail.pages" => outline(crate::app::OutlineMode::Pages),
            "check.problems" => outline(crate::app::OutlineMode::Issues),
            "view.terminals_drawer" => self.wb.drawer == Some(Drawer::Terminals),
            "view.cables_drawer" => self.wb.drawer == Some(Drawer::Cables),
            "view.devices_drawer" => self.wb.drawer == Some(Drawer::Devices),
            _ => false,
        }
    }

    /// One row: its picture, name, key and tooltip, from the presentation
    /// table and the command it names.
    pub(in crate::app) fn rail_entry(&self, id: &'static str) -> Option<Entry> {
        let (glyph, label, sentence) = look(id)?;
        let key_id = if id == "rail.select" {
            "edit.escape"
        } else {
            id
        };
        let key = self.wb.keymap.shortcut_text(key_id);
        let reason = commands::get(id).and_then(|info| self.command_unavailable(info));
        let mut tip = match &key {
            Some(key) => format!("{label} · {key}"),
            None => label.clone(),
        };
        if !sentence.is_empty() && sentence != label {
            tip.push('\n');
            tip.push_str(&sentence);
        }
        if let Some(reason) = reason {
            tip.push_str(&format!("\n{reason}"));
        }
        Some(Entry {
            id,
            anchor: anchor_of(id).or_else(|| crate::app::learn::labels::moved_anchor(id)),
            glyph,
            label,
            tip,
            key,
            active: false,
            enabled: reason.is_none(),
            badge: None,
            flyout: Vec::new(),
            note: None,
        })
    }

    fn connect_flyout(&self) -> Vec<FlyEntry> {
        let wiring = self.settings.wiring_mode();
        let connect = self.settings.connect_mode();
        CONNECT_FLYOUT
            .iter()
            .filter_map(|&id| {
                let (glyph, label, sentence) = look(id)?;
                let current = match id {
                    "rail.wire_corners" => wiring == WiringMode::Corners,
                    "rail.wire_lines" => wiring == WiringMode::Lines,
                    "rail.auto_draw" => connect == ConnectMode::Draw,
                    "rail.auto_ask" => connect == ConnectMode::Ask,
                    _ => connect == ConnectMode::Never,
                };
                let caption = match id {
                    "rail.wire_corners" => Some("Wire shape"),
                    "rail.auto_draw" => Some("Auto-connect pins that touch"),
                    _ => None,
                };
                Some(FlyEntry {
                    id,
                    anchor: anchor_of(id),
                    glyph,
                    label,
                    tip: sentence,
                    // The key that switches the wire shape, from the keymap.
                    key: matches!(id, "rail.wire_corners" | "rail.wire_lines")
                        .then(|| self.wb.keymap.shortcut_text("wire.mode"))
                        .flatten(),
                    current,
                    enabled: true,
                    caption,
                })
            })
            .collect()
    }

    fn command_flyout(&self, ids: &[&'static str]) -> Vec<FlyEntry> {
        ids.iter()
            .filter_map(|&id| {
                let (glyph, label, mut tip) = look(id)?;
                let reason = commands::get(id).and_then(|c| self.command_unavailable(c));
                if let Some(reason) = reason {
                    tip.push_str(&format!("\n{reason}"));
                }
                let current = match id {
                    "sim.defects" => self.wb.live.defects.open,
                    "sim.recorder" => self.wb.live.recorder.open,
                    "rail.show_part_numbers" => self.part_numbers_default(),
                    "rail.show_references" => self.settings.xref_view() != XrefView::Hidden,
                    "view.changes" => self.wb.changes_ui.mode.is_some(),
                    _ => false,
                };
                Some(FlyEntry {
                    id,
                    anchor: None,
                    glyph,
                    label,
                    tip,
                    key: self.wb.keymap.shortcut_text(id),
                    current,
                    enabled: reason.is_none(),
                    caption: None,
                })
            })
            .collect()
    }

    /// Cross references off and back, to the way they showed before.
    fn toggle_references_shown(&mut self) {
        let now = self.settings.xref_view();
        let next = if now == XrefView::Hidden {
            self.wb.references_before_hidden.take().unwrap_or_default()
        } else {
            self.wb.references_before_hidden = Some(now);
            XrefView::Hidden
        };
        self.settings.xref_view = next.id().into();
    }

    /// The Schematic rail as it stands now.
    pub(in crate::app) fn schematic_rail(&mut self, proposals: usize) -> Rail {
        let tool = self
            .canvas
            .schematic_ref()
            .map(|view| view.editor.tool().clone());
        let issues = {
            let s = novo_checks::Summary::of(self.shown_problems());
            s.errors + s.warnings
        };
        let problems = !self.shown_problems().is_empty();
        let mut rail = Rail::default();
        let zones: [(&[&'static str], &mut Vec<Entry>); 5] = [
            (TOOLS, &mut rail.tools),
            (ASSISTS, &mut rail.assists),
            (ANALYSIS, &mut rail.analysis),
            (PANELS, &mut rail.panels),
            (HISTORY, &mut rail.history),
        ];
        for (ids, out) in zones {
            for &id in ids {
                let Some(mut entry) = self.rail_entry(id) else {
                    continue;
                };
                entry.active = match (id, tool.as_ref()) {
                    ("rail.select", Some(t)) => {
                        matches!(t, Tool::Select | Tool::Move(_) | Tool::Paste(_))
                    }
                    ("tool.place", Some(t)) => matches!(t, Tool::Place(_)),
                    ("tool.connect", Some(t)) => matches!(t, Tool::Wire(_)),
                    ("tool.cable", Some(t)) => matches!(t, Tool::Cable(_)),
                    ("draw.text", Some(t)) => matches!(t, Tool::Text),
                    // Read from the view itself, so the key, the menu and a
                    // lesson show on the button too.
                    ("sim.live", _) => self.wb.live.on,
                    ("sim.faults", _) => self.wb.sim_windows.faults.is_some(),
                    _ => self.rail_panel_open(id),
                };
                match id {
                    "tool.connect" => entry.flyout = self.connect_flyout(),
                    "sim.live" => entry.flyout = self.command_flyout(LIVE_FLYOUT),
                    "rail.show" => entry.flyout = self.command_flyout(SHOW_FLYOUT),
                    "check.next_problem" => entry.enabled = entry.enabled && problems,
                    "proposal.accept_all" => {
                        entry.enabled = entry.enabled && proposals > 0;
                        entry.badge = Some(Badge {
                            count: proposals,
                            warn: false,
                        });
                        entry.tip.push_str(&match proposals {
                            0 => "\nNo proposals wait".to_owned(),
                            1 => "\n1 proposal waits".to_owned(),
                            n => format!("\n{n} proposals wait"),
                        });
                    }
                    "check.problems" => {
                        entry.badge = Some(Badge {
                            count: issues,
                            warn: true,
                        });
                        entry.tip.push_str(&match issues {
                            0 => "\nNo errors or warnings".to_owned(),
                            1 => "\n1 error or warning".to_owned(),
                            n => format!("\n{n} errors and warnings"),
                        });
                    }
                    _ => {}
                }
                out.push(entry);
            }
        }
        rail
    }

    /// The row `id` as the rail or bar draws it this frame.
    #[cfg(test)]
    pub(in crate::app) fn rail_entry_shown(&mut self, id: &str) -> Entry {
        let rail = self.schematic_rail(0);
        rail.tools
            .into_iter()
            .chain(rail.assists)
            .chain(rail.analysis)
            .chain(rail.panels)
            .find(|e| e.id == id)
            .unwrap_or_else(|| panic!("{id} is not on the rail"))
    }

    /// Draws the rail as the leftmost panel and acts on what was clicked.
    pub(in crate::app) fn schematic_rail_show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let crate::app::dock::ToolHint { proposals, .. } = self.tool_hint();
        let mut rail = self.schematic_rail(proposals);
        let shown = if self.settings.tools_left {
            // The way back to the bottom bar, in the foot of the rail.
            rail.history.push(Entry {
                id: crate::app::rail::bar::TO_BOTTOM_ID,
                anchor: None,
                glyph: Glyph::Phosphor(icons::panel::TOOLS_BOTTOM),
                label: "Tools bottom".to_owned(),
                tip: "Move the tools to the bottom edge".to_owned(),
                key: None,
                active: false,
                enabled: true,
                badge: None,
                flyout: Vec::new(),
                note: None,
            });
            self.rail_draw(ui, &rail)
        } else {
            use crate::app::rail::bar::{Words, words_that_fit};
            let words = match self.settings.dock_labels() {
                crate::settings::DockLabels::Always => Words::Full,
                crate::settings::DockLabels::Never => Words::None,
                crate::settings::DockLabels::Auto => words_that_fit(ui, &rail),
            };
            let shown = crate::app::rail::bar::show(ui, &rail, words);
            self.note_command_spots(&shown.spots);
            // Dialogs have no rail to open beside; the bar is below them.
            self.wb.rail_rect = None;
            self.wb.rail_parts = None;
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("panel_rail_right"), 0.0_f32));
            shown
        };
        let mut spots = shown.spots;
        // A lesson that points at Corners or Lines while the flyout is shut
        // points at Connect, which opens it.
        for wanted in ["dock.corners", "dock.lines"] {
            if !spots.iter().any(|(id, _, _)| *id == wanted)
                && let Some(&(_, rect, _)) = spots.iter().find(|(id, _, _)| *id == "dock.connect")
            {
                spots.push((wanted, rect, false));
            }
        }
        for (id, rect, clicked) in spots {
            if id.starts_with("cmd.") {
                continue;
            }
            let label = match id {
                "dock.select" => "Select",
                "dock.place" => "Place",
                "dock.connect" => "Connect",
                "dock.cable" => "Draw cable",
                "dock.live" => "Live view",
                "dock.undo" => "Undo",
                "dock.redo" => "Redo",
                "dock.corners" => "Corners",
                _ => "Lines",
            };
            self.anchor(id, rect, label);
            if clicked {
                self.learn_event(novo_learn::Event::Clicked(id.to_owned()));
            }
        }
        if let Some(id) = shown.clicked {
            self.rail_click(&ctx, id);
        }
    }

    /// Draws `rail` as the leftmost panel, keeps the expanded choice in the
    /// settings and records where it stands. Every workspace's rail goes
    /// through here.
    pub(in crate::app) fn rail_draw(
        &mut self,
        ui: &mut egui::Ui,
        rail: &Rail,
    ) -> crate::app::rail::Shown {
        let mut expanded = self.settings.rail_expanded
            || self.settings.dock_labels() == crate::settings::DockLabels::Always;
        let was = expanded;
        let shown = crate::app::rail::show(ui, rail, &mut expanded);
        if expanded != was {
            self.settings.rail_expanded = expanded;
        }
        self.wb.rail_rect = Some(shown.rect);
        self.wb.rail_parts = Some((shown.zones, shown.foot, shown.scrolls));
        self.note_command_spots(&shown.spots);
        shown
    }

    /// A row whose menu row moved to the rail or the bar keeps the anchor
    /// `cmd.<id>`, so a lesson can point at it.
    fn note_command_spots(&mut self, spots: &[(&'static str, egui::Rect, bool)]) {
        for &(id, rect, clicked) in spots {
            if id.starts_with("cmd.") || id == "view3d.heat" {
                let label = crate::app::learn::labels::any_anchor_label(id).unwrap_or_default();
                self.anchor(id, rect, &label);
                if clicked {
                    self.learn_event(novo_learn::Event::Clicked(id.to_owned()));
                }
            }
        }
    }

    /// What a click on a row does. The editor tools start as the dock's
    /// buttons did; the rest run their command.
    pub(in crate::app) fn rail_click(&mut self, ctx: &egui::Context, id: &'static str) {
        match id {
            "rail.select" => {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.leave_tool();
                }
            }
            "tool.place" if self.wb.pointer.wheel.is_some() => {}
            "tool.place" => self.wb.field.open(Mode::Place, None),
            "tool.connect" => {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.begin_wire();
                }
            }
            "draw.text" => {
                if let Some(view) = self.canvas.schematic() {
                    view.editor.begin_text();
                }
            }
            "rail.wire_corners" => self.set_wiring_mode(WiringMode::Corners, true),
            "rail.wire_lines" => self.set_wiring_mode(WiringMode::Lines, true),
            "rail.auto_draw" => self.settings.set_connect_mode(ConnectMode::Draw),
            "rail.auto_ask" => self.settings.set_connect_mode(ConnectMode::Ask),
            "rail.auto_never" => self.settings.set_connect_mode(ConnectMode::Never),
            crate::app::rail::bar::MOVE_ID => self.settings.tools_left = true,
            crate::app::rail::bar::TO_BOTTOM_ID => self.settings.tools_left = false,
            "rail.show" => crate::app::rail::toggle_flyout(ctx, id),
            "rail.show_part_numbers" => {
                self.settings.part_numbers_off = !self.settings.part_numbers_off;
            }
            "rail.show_references" => self.toggle_references_shown(),
            "rail.pages" => self.show_pages(true),
            "check.problems" => {
                // Opening Problems from the bar is the same command as from the menu, so a lesson
                // step that waits for it ticks.
                self.learn_command(id);
                self.show_issues(true);
            }
            other => self.wb.queued.push(other),
        }
        ctx.request_repaint();
    }
}
