//! Terminals in the app (novo-terminals, WS-11): the Terminals drawer
//! (Ctrl+3) shows the selection's strip, and terminals where a wire crosses
//! a location boundary are proposed on the drawing (Enter accepts, Tab
//! moves to the next, Delete declines one, `accept all` takes every one).

use super::terminal_edit::{ToolbarAction, row_menu};
use eframe::egui;
use novo_canvas::{Aabb, Mark, MarkKind, MarkTarget, Vec2};
use novo_core::{AnyId, DeviceId, SymbolRole, TerminalId, TerminalKind};
use novo_terminals::{Occurrence, Suggestion};

use super::workbench::Drawer;
use super::{Level, NovoApp};

/// The terminal proposals of the whole project, worked out once per revision:
/// the window asks several times a frame, and at 600 pages one pass took 50 ms.
pub(super) struct Proposals(pub(super) Vec<Suggestion>);

pub(super) fn all_proposals(project: &novo_core::Project) -> std::sync::Arc<Proposals> {
    project.derived(|p| Proposals(novo_terminals::suggest_terminals(p)))
}

impl NovoApp {
    /// Terminal proposals on the shown page, in suggestion order.
    pub(super) fn page_proposals(&self) -> Vec<Suggestion> {
        let (Some(doc), Some(page)) = (self.backend.document(), self.current_page) else {
            return Vec::new();
        };
        let project = doc.project();
        all_proposals(project)
            .0
            .iter()
            .filter(|s| project.wire(s.wire).is_some_and(|w| w.page == page))
            .cloned()
            .collect()
    }

    /// Whether the project has no terminal proposal on any page.
    pub(super) fn all_proposals_empty(&self) -> bool {
        self.backend
            .document()
            .is_none_or(|d| all_proposals(d.project()).0.is_empty())
    }

    /// Enter: accepts the highlighted proposal, but only while it is on
    /// screen; otherwise it is brought into view first, so nothing is
    /// accepted that the user cannot see.
    pub(super) fn accept_proposal(&mut self) {
        let proposals = self.page_proposals();
        let index = self.wb.jump.proposal.min(proposals.len().saturating_sub(1));
        let Some(s) = proposals.get(index) else {
            self.message(Level::Info, "No proposal on this page to accept");
            return;
        };
        // Off screen: the first press shows it, the second takes it (the
        // view may not have settled on it, which left the key doing nothing).
        if !self.in_view(s) && self.wb.jump.proposal_revealed != Some(index) {
            self.bring_into_view(s);
            self.wb.jump.proposal_revealed = Some(index);
            return;
        }
        self.wb.jump.proposal_revealed = None;
        self.accept_terminals("Accept terminal", std::slice::from_ref(s));
        self.wb.jump.proposal = 0;
    }

    /// Delete: declines the highlighted proposal for good (undo brings it
    /// back). Like Enter, only while it is on screen.
    pub(super) fn dismiss_proposal(&mut self) {
        let proposals = self.page_proposals();
        let Some(s) = proposals.get(self.wb.jump.proposal.min(proposals.len().saturating_sub(1)))
        else {
            return;
        };
        if !self.in_view(s) {
            self.bring_into_view(s);
            return;
        }
        let wire = s.wire;
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Decline terminal", |tx| {
            novo_terminals::dismiss_suggestion(tx, wire)
        }) {
            Ok(((), changes)) => {
                self.changed_outside_canvas(&changes);
                self.wb.jump.proposal = 0;
            }
            Err(e) => self.message(Level::Error, format!("Could not decline the terminal: {e}")),
        }
    }

    /// Whether the pointer is on the highlighted terminal proposal.
    pub(super) fn pointer_on_proposal(&self) -> bool {
        let Some(at) = self.wb.pointer.world else {
            return false;
        };
        let proposals = self.page_proposals();
        proposals
            .get(self.wb.jump.proposal.min(proposals.len().saturating_sub(1)))
            .is_some_and(|s| {
                let area = proposal_area(s);
                let (x, y) = (at.x as f32, at.y as f32);
                (area.min.x..=area.max.x).contains(&x) && (area.min.y..=area.max.y).contains(&y)
            })
    }

    /// Tab: the next proposal, brought into view when it is off screen.
    pub(super) fn next_proposal(&mut self) {
        let proposals = self.page_proposals();
        if proposals.is_empty() {
            return;
        }
        self.wb.jump.proposal = (self.wb.jump.proposal + 1) % proposals.len();
        let s = &proposals[self.wb.jump.proposal];
        if !self.in_view(s) {
            self.bring_into_view(s);
        }
    }

    fn in_view(&self, s: &Suggestion) -> bool {
        let Some(view) = self.canvas.schematic_ref() else {
            return true;
        };
        let seen = view.canvas.viewport.visible_world();
        let (x, y) = (s.at.x as f32, s.at.y as f32);
        (seen.min.x..=seen.max.x).contains(&x) && (seen.min.y..=seen.max.y).contains(&y)
    }

    fn bring_into_view(&mut self, s: &Suggestion) {
        if let Some(view) = self.canvas.schematic() {
            let at = Vec2::new(s.at.x as f32, s.at.y as f32);
            let near = novo_canvas::Aabb::new(at - Vec2::splat(5.0), at + Vec2::splat(5.0));
            view.canvas.reveal_area(near);
        }
    }

    pub(super) fn accept_all_proposals(&mut self) {
        // Connections proposed after a drop come first, in one step.
        let wires = self
            .with_editor(|editor, doc| {
                (!editor.proposals().is_empty()).then(|| editor.accept_all_proposals(doc))
            })
            .flatten();
        if let Some(drawn) = wires {
            let text = match drawn {
                0 => "No connection could be drawn".to_owned(),
                1 => "Drew 1 connection (Ctrl+Z undoes it)".to_owned(),
                n => format!("Drew {n} connections (Ctrl+Z undoes them)"),
            };
            self.message(Level::Info, text);
        }
        let all = match self.backend.document() {
            Some(doc) => novo_terminals::suggest_terminals(doc.project()),
            None => return,
        };
        if all.is_empty() {
            if wires.is_none() {
                self.message(Level::Info, "No terminal proposals");
            }
            return;
        }
        let summary = novo_terminals::summarize_suggestions(&all);
        let no_room: Vec<String> = self
            .backend
            .document()
            .map(|doc| {
                let project = doc.project();
                all.iter()
                    .filter(|s| {
                        !novo_terminals::has_room(
                            project,
                            novo_terminals::Drop {
                                wire: s.wire,
                                at: s.at,
                            },
                            novo_core::TerminalKind::Feedthrough,
                        )
                    })
                    .map(|s| novo_terminals::wire_description(project, s.wire))
                    .collect()
            })
            .unwrap_or_default();
        self.accept_terminals("Accept all terminals", &all);
        if no_room.is_empty() {
            self.message(Level::Info, format!("Accepted {summary}"));
        } else {
            self.message(
                Level::Info,
                format!(
                    "Accepted {summary}; no room for a terminal on {}",
                    no_room.join(", ")
                ),
            );
        }
    }

    /// Saves how new terminals are spread over strips (one undo step).
    pub(super) fn set_strip_grouping(&mut self, grouping: novo_terminals::Grouping) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Terminal strip grouping", |tx| {
            novo_terminals::set_grouping(tx, grouping)
        }) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.message(Level::Error, format!("Could not change it: {e}")),
        }
    }

    pub(super) fn accept_terminals(&mut self, label: &str, suggestions: &[Suggestion]) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact(label, |tx| {
            novo_terminals::accept_suggestions(tx, suggestions)
        }) {
            Ok((placed, changes)) => {
                let strip = placed
                    .first()
                    .and_then(|p| doc.project().terminal(p.terminal))
                    .map(|t| t.strip);
                if let (Some(view), Some(strip)) = (self.canvas.schematic(), strip) {
                    view.editor.strip = Some(strip);
                }
                self.changed_outside_canvas(&changes);
            }
            Err(e) => self.message(Level::Error, format!("Could not place the terminal: {e}")),
        }
    }

    pub(super) fn toggle_drawer(&mut self, tab: Drawer) {
        self.wb.drawer = if self.wb.drawer == Some(tab) {
            None
        } else {
            Some(tab)
        };
    }

    /// The strip the Terminals drawer shows: the one picked (the selection
    /// moves the pick), else the one the editor is using, else the first.
    pub(super) fn drawer_strip(&self) -> Option<DeviceId> {
        let project = self.backend.document()?.project();
        self.wb
            .terminal_edit
            .picked
            .filter(|s| project.device(*s).is_some())
            .or_else(|| self.selection_strip())
            .or_else(|| self.canvas.schematic_ref().and_then(|v| v.editor.strip))
            .filter(|s| project.device(*s).is_some())
            .or_else(|| novo_terminals::strips(project).first().copied())
    }
}

/// The strip table's columns, in the order a row writes its cells.
const STRIP_HEADS: [&str; 12] = [
    "Terminal",
    "Kind",
    "Jumper",
    "Bridged to",
    "Internal",
    "Wire in",
    "External",
    "Wire out",
    "Cable",
    "Accepts",
    "State",
    "Block",
];

/// The strip editor's rows as a table: terminal, kind, jumper, the
/// terminals it is bridged to, internal targets and the wire numbers there,
/// external targets and their wire numbers, cable, state. A drawn terminal's name selects it on the drawing (its
/// first drawing, centred); returns that drawing when one was clicked.
/// Rows drawn by a selected symbol show as selected.
#[allow(clippy::too_many_arguments)]
pub(super) fn strip_table(
    ui: &mut egui::Ui,
    project: &novo_core::Project,
    view: &novo_terminals::StripView,
    screen: &novo_terminals::Screen,
    (selected, flags): (&[AnyId], &novo_flags::FlagStore),
    ticked: &mut Vec<novo_core::TerminalId>,
    out: &mut Vec<ToolbarAction>,
    flag_open: &mut Option<(novo_flags::FlagId, egui::Pos2)>,
) -> Option<Occurrence> {
    let mut go = None;
    ui.horizontal(|ui| {
        ui.strong(&view.tag);
        let n = view.rows.len();
        ui.weak(format!("{n} terminal{}", if n == 1 { "" } else { "s" }));
    });
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("strip")
            .striped(true)
            .num_columns(STRIP_HEADS.len() + 1)
            .spacing([24.0, 4.0])
            .show(ui, |ui| {
                ui.small("");
                for head in STRIP_HEADS {
                    ui.small(head);
                }
                ui.end_row();
                for (i, row) in view.rows.iter().enumerate() {
                    let join = |targets: Vec<&novo_terminals::Target>| {
                        targets
                            .iter()
                            .map(|t| t.designation.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    let mut on = !row.terminals.is_empty()
                        && row.terminals.iter().all(|t| ticked.contains(t));
                    ui.horizontal(|ui| {
                        if ui
                            .checkbox(&mut on, "")
                            .on_hover_text("Tick rows to edit them (kind, move up or down)")
                            .changed()
                        {
                            ticked.retain(|t| !row.terminals.contains(t));
                            if on {
                                ticked.extend(row.terminals.iter().copied());
                            }
                        }
                        // The row's problems are flags of the one store.
                        row_flag(ui, flags, row);
                    });
                    match row.occurrences.first() {
                        Some(first) => {
                            let on = row
                                .occurrences
                                .iter()
                                .any(|o| selected.contains(&AnyId::Symbol(o.symbol)));
                            let name = ui
                                .selectable_label(on, &row.name)
                                .on_hover_text("Show on the drawing");
                            if name.clicked() {
                                go = Some(first.clone());
                            }
                            if on
                                && ui.data_mut(|d| {
                                    d.remove_temp::<bool>(egui::Id::new(
                                        "strip_scroll_to_selection",
                                    ))
                                    .unwrap_or(false)
                                })
                            {
                                ui.scroll_to_rect(name.rect, None);
                            }
                            name.context_menu(|ui| row_menu(ui, out));
                        }
                        None => {
                            ui.add(egui::Label::new(&row.name).sense(egui::Sense::click()))
                                .on_hover_text("Spare: not drawn")
                                .context_menu(|ui| row_menu(ui, out));
                        }
                    }
                    ui.label(if row.level > 1 {
                        format!(
                            "{}, level {}",
                            novo_terminals::kind_label(row.kind),
                            row.level
                        )
                    } else {
                        novo_terminals::kind_label(row.kind).to_owned()
                    });
                    ui.label(jumper_cell(row))
                        .on_hover_text("Terminals with the same jumper are connected");
                    ui.label(screen_cell(screen, i, |r| r.bridged_with.join(", ")));
                    ui.label(join(row.internal_targets()));
                    ui.label(screen_cell(screen, i, |r| r.wires_internal.join(", ")));
                    ui.label(join(row.external_targets()));
                    ui.label(screen_cell(screen, i, |r| r.wires_external.join(", ")));
                    ui.label(cable_cell(screen, i));
                    let (accepts, why) = accepts_cell(project, row);
                    ui.horizontal(|ui| {
                        // A wire that breaks what the part accepts: the same
                        // triangle as on the drawing, in front of the figures.
                        if let Some(flag) = row_wire_flag(project, flags, row) {
                            let r = super::flags::wiring::triangle_button(ui, flag);
                            super::flags::wiring::ask_popover(flag_open, flag.id, &r);
                        }
                        ui.label(accepts).on_hover_text(why);
                    });
                    ui.weak(row.state().label());
                    block_cell(ui, row);
                    ui.end_row();
                }
            });
    });
    go
}

/// The block column: what a multi-position terminal is built as, with its
/// pins and levels on hover. An ordinary terminal shows a dash.
fn block_cell(ui: &mut egui::Ui, row: &novo_terminals::Row) {
    match &row.block {
        None => match &row.physical {
            Some(p) => {
                ui.label(novo_terminals::strings::physical_label(
                    p.positions,
                    &p.designation,
                    p.clamps,
                    p.partial,
                ));
            }
            None => {
                ui.weak("-");
            }
        },
        Some(b) => {
            let levels = b
                .levels
                .iter()
                .zip(&b.pin_names)
                .map(|(l, p)| {
                    let pins = std::iter::once(p.feed.as_str())
                        .filter(|f| !f.is_empty())
                        .chain(p.outputs.iter().map(String::as_str))
                        .collect::<Vec<_>>()
                        .join(" ");
                    if l.label.is_empty() {
                        pins
                    } else {
                        format!("{}: {pins}", l.label)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            ui.label(&b.label)
                .on_hover_text(format!("{}\n{} pins\n{levels}", b.name, b.pins));
        }
    }
}

/// The worst wire-end flag (size, ferrule, point full) on the pins of the
/// symbols that draw a strip row; red before yellow.
fn row_wire_flag<'a>(
    project: &novo_core::Project,
    flags: &'a novo_flags::FlagStore,
    row: &novo_terminals::Row,
) -> Option<&'a novo_flags::Flag> {
    let mut found: Option<&novo_flags::Flag> = None;
    for occurrence in &row.occurrences {
        let Some(symbol) = project.symbol(occurrence.symbol) else {
            continue;
        };
        let raw = AnyId::from(symbol.id).raw().to_string();
        for pin in 0..symbol.pins.len() {
            for flag in flags.at(&novo_flags::Anchor::Pin(raw.clone(), pin as u32), false) {
                if found.is_none_or(|f| {
                    f.severity != novo_flags::Severity::Red
                        && flag.severity == novo_flags::Severity::Red
                }) {
                    found = Some(flag);
                }
            }
        }
    }
    found
}

/// The flags of a strip row: the terminal-use checks on its terminals and
/// on the symbols that draw them, as one triangle (the worst colour, the
/// first title, every detail line). Check > Issues lists the same flags.
fn row_flag(ui: &mut egui::Ui, flags: &novo_flags::FlagStore, row: &novo_terminals::Row) {
    use novo_flags::{Anchor, Severity, Source};
    let key = novo_checks::ProblemKind::TerminalUse.key();
    let anchors = row
        .terminals
        .iter()
        .map(|t| Anchor::Terminal(t.raw().to_string()))
        .chain(
            row.occurrences
                .iter()
                .map(|o| Anchor::Symbol(o.symbol.raw().to_string())),
        );
    let mut found: Vec<&novo_flags::Flag> = Vec::new();
    for anchor in anchors {
        for flag in flags.at(&anchor, false) {
            if matches!(&flag.source, Source::Issues(k) if k == key)
                && !found.iter().any(|f| f.id == flag.id)
            {
                found.push(flag);
            }
        }
    }
    let Some(first) = found.first() else {
        return;
    };
    let severity = if found.iter().any(|f| f.severity == Severity::Red) {
        Severity::Red
    } else {
        Severity::Yellow
    };
    let detail: Vec<String> = found
        .iter()
        .flat_map(|f| f.detail.0.iter().cloned())
        .collect();
    let tri = super::flags::inline::triangle(ui, severity, false, &first.title);
    super::flags::inline::detail_popup(&tri, &detail);
}

/// The Accepts cell of a strip row: the conductor range and tightening
/// torque the terminal's part states (`0.5–2.5 mm², 0.4–0.5 N·m`), or a dash
/// when it states none, with the source of the figures as hover text. Checks
/// in Check > Issues judge wires against the same figures.
fn accepts_cell(project: &novo_core::Project, row: &novo_terminals::Row) -> (String, String) {
    let unknown = || {
        (
            "\u{2013}".to_owned(),
            "The part states no wire range for this terminal (nothing is assumed)".to_owned(),
        )
    };
    // The same lookup as the checks and reports: the data of the part at
    // each connection point of the drawn symbol. Both sides show when they
    // differ; a spare terminal falls back to the part's point `1`.
    let mut points: Vec<novo_checks::PointData> = Vec::new();
    match row
        .occurrences
        .first()
        .and_then(|o| project.symbol(o.symbol))
    {
        Some(symbol) => {
            for pin in 0..symbol.pins.len() {
                let Ok(pin) = u16::try_from(pin) else { break };
                points.extend(novo_checks::point_data(
                    project,
                    novo_core::PinRef::new(symbol.id, pin),
                ));
            }
        }
        None => {
            if let Some(part) = row.part.and_then(|p| project.part(p)) {
                let data = novo_parts::connection_data(&part.properties, "1");
                if !data.is_empty() {
                    points.push(novo_checks::PointData {
                        data,
                        source: novo_parts::connection_source(&part.properties)
                            .unwrap_or("unknown")
                            .to_owned(),
                    });
                }
            }
        }
    }
    let mut bits: Vec<String> = Vec::new();
    let mut sources: Vec<&str> = Vec::new();
    for point in &points {
        let mut one = Vec::new();
        if let Some((lo, hi)) = point.data.wire_mm2 {
            one.push(format!("{lo}\u{2013}{hi} mm\u{b2}"));
        }
        if let Some((lo, hi)) = point.data.torque_nm {
            one.push(format!("{lo}\u{2013}{hi} N\u{b7}m"));
        }
        let one = one.join(", ");
        if !one.is_empty() && !bits.contains(&one) {
            bits.push(one);
            sources.push(point.source_text());
        }
    }
    if bits.is_empty() {
        return unknown();
    }
    sources.dedup();
    (
        bits.join(" / "),
        format!("From the part: {}", sources.join(", ")),
    )
}

/// The Jumper cell of a strip row: `J1` for a connected terminal, empty
/// otherwise.
fn jumper_cell(row: &novo_terminals::Row) -> String {
    row.jumper.map_or_else(String::new, |j| format!("J{j}"))
}

/// A cell of strip row `i` read from the connection screen, empty when the
/// screen is shorter than the table.
fn screen_cell(
    screen: &novo_terminals::Screen,
    i: usize,
    cell: impl Fn(&novo_terminals::ScreenRow) -> String,
) -> String {
    screen.rows.get(i).map_or_else(String::new, cell)
}

/// The Cable cell of strip row `i`: the cables and cores of its external
/// wires, as the connection screen prints them (`-W1 BK`).
fn cable_cell(screen: &novo_terminals::Screen, i: usize) -> String {
    screen
        .rows
        .get(i)
        .map_or_else(String::new, |r| r.cables.join(", "))
}

/// The world area a proposed terminal would take, around its spot.
fn proposal_area(s: &Suggestion) -> Aabb {
    let (x, y) = (s.at.x as f32, s.at.y as f32);
    Aabb::new(Vec2::new(x - 2.0, y - 3.0), Vec2::new(x + 2.0, y + 3.0))
}

/// Terminal proposals as canvas marks (DESIGN.md §5): every one dashed at
/// the proposal colour. The one Enter takes is marked twice, so it reads
/// heavier by opacity only, and carries the "↵ accept · Tab next" note,
/// which the canvas shows on the proposal nearest the pointer.
pub(super) fn proposal_marks(proposals: &[Suggestion], current: usize) -> Vec<Mark> {
    let current = current.min(proposals.len().saturating_sub(1));
    let mut marks = Vec::with_capacity(proposals.len() + 1);
    for (i, s) in proposals.iter().enumerate() {
        let mark = Mark {
            kind: MarkKind::Proposal,
            target: MarkTarget::Area(proposal_area(s)),
            text: if i == current {
                format!("{} terminal · ↵ accept · Tab next", s.strip)
            } else {
                String::new()
            },
            key: 0,
        };
        // The texted mark goes first: of two marks on the same area the
        // canvas notes the first, and it skips marks without text.
        let heavier = (i == current).then(|| Mark {
            text: String::new(),
            ..mark.clone()
        });
        marks.push(mark);
        marks.extend(heavier);
    }
    marks
}

impl NovoApp {
    /// The terminals drawn by the selected symbols, each once.
    pub(super) fn selected_terminals(&self) -> Vec<novo_core::TerminalId> {
        let Some(doc) = self.backend.document() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for id in self.selection() {
            let AnyId::Symbol(s) = id else {
                continue;
            };
            if let Some(SymbolRole::Terminal { terminals }) =
                doc.project().symbol(s).map(|s| &s.role)
            {
                for &t in terminals {
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
            }
        }
        out
    }

    /// Whether the selection holds drawn terminals and nothing else.
    pub(super) fn only_terminals_selected(&self) -> bool {
        let Some(doc) = self.backend.document() else {
            return false;
        };
        let selection = self.selection();
        !selection.is_empty()
            && selection.iter().all(|id| match id {
                AnyId::Symbol(s) => doc
                    .project()
                    .symbol(*s)
                    .is_some_and(|s| matches!(s.role, SymbolRole::Terminal { .. })),
                _ => false,
            })
    }

    /// Connect and Disconnect terminals, and moving the selected terminals
    /// to another strip number (Up, Ctrl+Up). Says what happened or why
    /// not; nothing happens without terminals in the selection.
    pub(super) fn terminal_command(&mut self, id: &str) {
        use novo_terminals::MoveTo;
        let terminals = self.selected_terminals();
        // The arrow keys act only when nothing but terminals is selected.
        if terminals.is_empty()
            || (id.starts_with("terminal.strip_") && !self.only_terminals_selected())
        {
            return;
        }
        // With no bridge on any of them there is nothing to take apart: say so, and
        // leave the project as it was.
        if id == "terminal.disconnect"
            && self.backend.document().is_some_and(|d| {
                terminals
                    .iter()
                    .all(|&t| d.project().terminal(t).is_some_and(|t| t.jumper.is_none()))
            })
        {
            self.message(
                Level::Info,
                "Nothing to disconnect: the picked terminals have no bridge",
            );
            return;
        }
        if id == "terminal.reset_pe"
            && self.backend.document().is_some_and(|d| {
                terminals.iter().all(|&t| {
                    d.project()
                        .terminal(t)
                        .is_some_and(|t| t.pe_override == novo_core::PeOverride::Auto)
                })
            })
        {
            self.message(
                Level::Info,
                "Nothing to reset: the picked terminals have no PE override",
            );
            return;
        }
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let (label, result) = match id {
            "terminal.connect" => (
                "Connect terminals",
                doc.transact("Connect terminals", |tx| {
                    novo_terminals::connect_terminals(tx, &terminals).map(|_| None)
                }),
            ),
            "terminal.toggle_pe" => (
                "Toggle PE terminal",
                doc.transact("Toggle PE terminal", |tx| {
                    novo_terminals::toggle_pe(tx, &terminals).map(|_| None)
                }),
            ),
            "terminal.disconnect" => (
                "Disconnect terminals",
                doc.transact("Disconnect terminals", |tx| {
                    novo_terminals::set_jumper(tx, &terminals, None).map(|_| None)
                }),
            ),
            "terminal.reset_pe" => (
                "Reset PE override",
                doc.transact("Reset PE override", |tx| {
                    novo_terminals::reset_pe_override(tx, &terminals)?;
                    // The rule decides again, right away.
                    novo_terminals::mark_earthed(tx).map(|_| None)
                }),
            ),
            _ => {
                let to = match id {
                    "terminal.strip_up" => MoveTo::NextNumber,
                    "terminal.strip_down" => MoveTo::PreviousNumber,
                    _ => MoveTo::LowestFree,
                };
                (
                    "Move terminals to another strip",
                    doc.transact("Move terminals to another strip", |tx| {
                        novo_terminals::move_to_strip(tx, &terminals, to).map(Some)
                    }),
                )
            }
        };
        match result {
            Ok((strip, changes)) => {
                let moved_to = strip;
                if let (Some(strip), Some(view)) = (strip, self.canvas.schematic()) {
                    view.editor.strip = Some(strip);
                }
                self.changed_outside_canvas(&changes);
                if id.starts_with("terminal.strip_")
                    && let Some(strip) = moved_to
                    && let Some(tag) = self
                        .backend
                        .document()
                        .and_then(|d| d.project().device(strip).map(|x| x.tag.to_string()))
                {
                    let n = terminals.len();
                    self.message(
                        Level::Info,
                        format!(
                            "Moved {n} terminal{} to strip {tag}",
                            if n == 1 { "" } else { "s" }
                        ),
                    );
                }
                if id == "terminal.connect" {
                    // Only a bridge that was made counts for a lesson step.
                    self.learn_signal("terminals_bridged");
                }
                if id == "terminal.connect"
                    && let Some(doc) = self.backend.document()
                    && let Some(first) = terminals.first().and_then(|&t| doc.project().terminal(t))
                {
                    let skipped =
                        novo_terminals::skipped_by_bridge(doc.project(), first.strip, &terminals);
                    let mixed = mixed_earth_bridge(doc.project(), &terminals);
                    if !skipped.is_empty() {
                        self.message(
                            Level::Info,
                            format!("Bridged, skipping terminal {}", skipped.join(", ")),
                        );
                    }
                    if let Some(why) = mixed {
                        self.refuse_titled(Level::Warning, "Bridge", why);
                    }
                }
            }
            Err(_)
                if id == "terminal.strip_down"
                    && self.backend.document().is_some_and(|d| {
                        !novo_terminals::has_lower_strip(d.project(), &terminals)
                    }) =>
            {
                self.message(Level::Info, "Already on the lowest strip number");
            }
            Err(e) => {
                // The model's "invalid project data: " lead is for the log:
                // the person reads the reason.
                let said = e.to_string();
                let why = said.strip_prefix("invalid project data: ").unwrap_or(&said);
                self.message(Level::Error, format!("{label}: {why}"));
            }
        }
    }
}

/// A jumper that ties a protective-earth terminal to one that is not: the
/// bridge carries earth onto a live or feed-through terminal. Names the pair.
fn mixed_earth_bridge(project: &novo_core::Project, terminals: &[TerminalId]) -> Option<String> {
    let kinds: Vec<(String, bool)> = terminals
        .iter()
        .filter_map(|&t| project.terminal(t))
        .map(|t| (t.name.clone(), t.kind == TerminalKind::ProtectiveEarth))
        .collect();
    let pe = kinds.iter().find(|k| k.1)?;
    let other = kinds.iter().find(|k| !k.1)?;
    Some(format!(
        "Bridged PE terminal {} with {}, which is not PE",
        pe.0, other.0
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{JoinLink, TerminalKind};

    fn row(jumper: Option<u32>) -> novo_terminals::Row {
        novo_terminals::Row {
            name: "1".into(),
            level: 0,
            terminals: Vec::new(),
            kind: TerminalKind::Feedthrough,
            jumper,
            part: None,
            occurrences: Vec::new(),
            build: novo_terminals::Build {
                clamps: 1,
                links: 0,
                link: JoinLink::Connector,
            },
            block: None,
            physical: None,
        }
    }

    #[test]
    fn bridging_pe_with_a_feed_through_terminal_is_named() {
        let mut doc = novo_core::Document::default();
        let (ids, _) = doc
            .transact("strip", |tx| {
                let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
                let a = tx.add_terminal(strip, "1")?;
                let b = tx.add_terminal(strip, "PE")?;
                tx.update::<novo_core::Terminal>(b, |t| t.kind = TerminalKind::ProtectiveEarth)?;
                Ok(vec![a, b])
            })
            .unwrap();
        let why = mixed_earth_bridge(doc.project(), &ids).expect("a warning");
        assert!(why.contains("PE") && why.contains('1'), "{why}");
        assert!(mixed_earth_bridge(doc.project(), &ids[..1]).is_none());
        assert!(mixed_earth_bridge(doc.project(), &ids[1..]).is_none());
    }

    #[test]
    fn the_cable_cell_lists_cables_by_row_and_survives_a_short_screen() {
        let mut doc = novo_core::Document::default();
        let (strip, _) = doc
            .transact("strip", |tx| {
                tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)
            })
            .unwrap();
        let screen = novo_terminals::Screen {
            strip,
            tag: "-X1".into(),
            rows: vec![novo_terminals::ScreenRow {
                internal: Vec::new(),
                terminal: "1".into(),
                kind: "feed-through".into(),
                external: Vec::new(),
                cables: vec!["-W1 BK".into(), "-W2 BU".into()],
                jumper: None,
                bridged_with: Vec::new(),
                wires_internal: Vec::new(),
                wires_external: Vec::new(),
                pages: Vec::new(),
                build: String::new(),
                block: String::new(),
                spare: false,
            }],
        };
        assert_eq!(cable_cell(&screen, 0), "-W1 BK, -W2 BU");
        assert_eq!(cable_cell(&screen, 1), "");
    }

    #[test]
    fn wire_and_bridge_cells_come_from_the_screen_row() {
        let mut doc = novo_core::Document::default();
        let (strip, _) = doc
            .transact("strip", |tx| {
                tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)
            })
            .unwrap();
        let screen = novo_terminals::Screen {
            strip,
            tag: "-X1".into(),
            rows: vec![novo_terminals::ScreenRow {
                internal: Vec::new(),
                terminal: "1".into(),
                kind: "feed-through".into(),
                external: Vec::new(),
                cables: Vec::new(),
                jumper: Some(1),
                bridged_with: vec!["2".into(), "3".into()],
                wires_internal: vec!["101".into()],
                wires_external: vec!["201".into(), "202".into()],
                pages: Vec::new(),
                build: String::new(),
                block: String::new(),
                spare: false,
            }],
        };
        assert_eq!(
            screen_cell(&screen, 0, |r| r.bridged_with.join(", ")),
            "2, 3"
        );
        assert_eq!(
            screen_cell(&screen, 0, |r| r.wires_internal.join(", ")),
            "101"
        );
        assert_eq!(
            screen_cell(&screen, 0, |r| r.wires_external.join(", ")),
            "201, 202"
        );
        assert_eq!(screen_cell(&screen, 5, |r| r.wires_internal.join(", ")), "");
    }

    #[test]
    fn the_wire_and_cable_columns_sit_beside_their_targets() {
        assert_eq!(STRIP_HEADS.len(), 12);
        assert_eq!(STRIP_HEADS[3..5], ["Bridged to", "Internal"]);
        assert_eq!(
            STRIP_HEADS[5..],
            [
                "Wire in", "External", "Wire out", "Cable", "Accepts", "State", "Block"
            ]
        );
    }

    #[test]
    fn the_jumper_cell_names_the_group_or_stays_empty() {
        assert_eq!(jumper_cell(&row(Some(2))), "J2");
        assert_eq!(jumper_cell(&row(None)), "");
    }

    #[test]
    fn the_accepts_cell_and_the_check_read_the_same_connection_point() {
        use novo_core::{DeviceTag, Document, Endpoint, Pin, Placement, Point, SymbolRole, Value};
        use novo_terminals::{Drop, place_terminals, strip_view};
        let mut doc = Document::default();
        let (strip, wire_out) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let m1 = tx.add_device(DeviceTag::parse("-M1")?, "")?;
                let k1 = tx.add_device(DeviceTag::parse("-K1")?, "")?;
                let motor = tx.place_symbol(
                    page,
                    "iec/motors/motor_1ph",
                    Placement::at(Point::new(40.0, 100.0)),
                    vec![Pin::new("U", 0.0, 0.0)],
                    SymbolRole::Device {
                        device: m1,
                        main: true,
                    },
                )?;
                let contact = tx.place_symbol(
                    page,
                    "iec/contacts/no",
                    Placement::at(Point::new(40.0, 20.0)),
                    vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 10.0)],
                    SymbolRole::Device {
                        device: k1,
                        main: false,
                    },
                )?;
                let wire = tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(motor, 0))?;
                let strip = novo_terminals::strip_in_use(tx, page)?;
                let placed = place_terminals(
                    tx,
                    strip,
                    &[Drop {
                        wire,
                        at: Point::new(40.0, 60.0),
                    }],
                )?;
                // Point 1 takes 0.5-2.5 mm2, point 2 takes 1-4 mm2.
                let part = tx.add_part("Acme", "CLAMP")?;
                tx.update::<novo_core::Part>(part, |p| {
                    for (k, v) in [
                        ("pin.1.wire_min_mm2", 0.5),
                        ("pin.1.wire_max_mm2", 2.5),
                        ("pin.2.wire_min_mm2", 1.0),
                        ("pin.2.wire_max_mm2", 4.0),
                    ] {
                        p.properties.insert(k.into(), Value::Float(v));
                    }
                    p.properties
                        .insert("pin_data_source".into(), Value::Text("maker".into()));
                })?;
                tx.update::<novo_core::Terminal>(placed[0].terminal, |t| t.part = Some(part))?;
                // A 6 mm2 wire on point 2, the side the second range is for.
                tx.update::<novo_core::Wire>(placed[0].external_wire, |w| {
                    w.cross_section_mm2 = Some(6.0)
                })?;
                Ok((strip, placed[0].external_wire))
            })
            .unwrap()
            .0;
        let project = doc.project();
        let view = strip_view(project, strip);
        let (text, why) = accepts_cell(project, &view.rows[0]);
        assert!(
            text.contains("0.5\u{2013}2.5") && text.contains("1\u{2013}4"),
            "{text}"
        );
        assert!(why.contains("maker data"));
        let problem = novo_checks::check(project)
            .into_iter()
            .find(|p| p.kind == novo_checks::ProblemKind::WireRange)
            .expect("the 6 mm2 wire is too large");
        assert!(problem.at.contains(&AnyId::from(wire_out)));
        // The finding names a range that the cell shows.
        assert!(
            problem.message.contains("1\u{2013}4 mm")
                || problem.message.contains("0.5\u{2013}2.5 mm"),
            "{}",
            problem.message
        );
        assert!(text.contains(if problem.message.contains("1\u{2013}4 mm") {
            "1\u{2013}4"
        } else {
            "0.5\u{2013}2.5"
        }));
    }
}
