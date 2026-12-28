//! The drawer under the canvas (docs/DESIGN.md §3): Terminals (Ctrl+3),
//! Cables (Ctrl+4) and Devices (Ctrl+5), tables of the same model with the
//! drawing still in view. Selecting on the drawing selects rows, and a
//! click on a row selects and centres its drawing.

use eframe::egui;
use novo_core::{AnyId, CableId, Project, natural_cmp};
use novo_terminals::Grouping;
use novo_xref::Place;

use super::cable::controls::{CableAction, CableEdit, cable_controls};
use super::cable::cores::{candidate_wires, core_cells, header_controls, proposals_section};
use super::learn::ui::chip_button;
use super::part_picker::{Candidate, cable_candidates};
use super::terminal_edit::{ToolbarAction, strip_toolbar};
use super::terminals::strip_table;
use super::workbench::{DRAWER_SHARE, Drawer};
use super::{Level, NovoApp};

/// What a click in the drawer asks for.
pub(super) enum DrawerAction {
    Go(Place),
    ShowCable(CableId),
    /// Where a row of a list a lesson can pick from is drawn (list anchor, row text).
    NoteRow(&'static str, String, egui::Rect),
    /// Where a list a lesson can pick from is drawn (anchor, label).
    NoteList(&'static str, egui::Rect, &'static str),
    /// A change from the cable controls, for this cable.
    Cable(CableId, CableAction),
    AcceptCables,
    AcceptTerminals,
    /// The strip grouping of new terminals, saved with the project.
    SetGrouping(novo_terminals::Grouping),
    /// Set the location of the selected devices (the Devices tab).
    SetLocation(String),
    Terminal(ToolbarAction),
    /// Accept one proposed cable (its first wire's raw id), maybe on
    /// another type.
    AcceptOne(u64, Option<novo_cables::CableType>),
    DeclineOne(u64),
    RestoreDeclined,
    Tab(Drawer),
    Pass(super::parts::pass::PassAction),
    Lesson(String),
    Close,
}

/// The cable list, built once per revision: it reads every cable's screen,
/// which took a quarter of a second a frame on a large project.
pub(super) struct CableList(pub(super) Vec<novo_cables::OverviewRow>);

pub(super) fn cable_list(project: &Project) -> std::sync::Arc<CableList> {
    project.derived(|p| CableList(novo_cables::overview(p)))
}

/// One row of the Devices tab.
struct DeviceRow {
    id: u64,
    tag: String,
    description: String,
    part: String,
    location: String,
    /// Its first drawing, in page order; `None` when it is not drawn.
    place: Option<Place>,
    selected: bool,
}

/// Below this window height the drawer's height is not one the person chose.
const SIZED_WINDOW: f32 = 500.0;

impl NovoApp {
    /// The drawer, docked under the canvas while a tab is open.
    pub(super) fn drawer(&mut self, ui: &mut egui::Ui) {
        let Some(tab) = self.wb.drawer else {
            return;
        };
        if !self.is_open() {
            return;
        }
        // The rows read their triangles from the one flag store.
        self.sync_flags();
        let window = ui.ctx().content_rect().height();
        let height = (window * DRAWER_SHARE).max(120.0);
        let tallest = (window * 0.6).max(120.0);
        // A window that was tiny for a while (minimized) squeezes the drawer
        // and egui keeps that: when the window changes, give it its height back.
        let shortest = match self.wb.drawer_sizing {
            Some((at, chosen)) if at != window => chosen.min(tallest).max(120.0),
            _ => 120.0,
        };
        let selected = self.selection();
        self.sync_strip_follow();
        let strip = self.drawer_strip();
        let declined_terminals = self.declined_wires();
        if tab == Drawer::Cables
            && self.wb.cable_edit.picker.open
            && let Some(problem) = self.wb.parts_ui.catalog.ensure()
        {
            self.job_flag("drawers.catalogue", true, "Parts catalogue", problem, None);
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let cable_proposals = if tab == Drawer::Cables {
            novo_cables::propose_cables(project)
        } else {
            Vec::new()
        };
        let declined = if tab == Drawer::Cables {
            novo_cables::declined_wires(project).len()
        } else {
            0
        };
        let proposed = match tab {
            Drawer::Terminals => super::terminals::all_proposals(project).0.len(),
            Drawer::Cables => cable_proposals.len(),
            Drawer::Devices => 0,
        };
        let pass = if tab == Drawer::Devices {
            self.parts_pass_rows()
        } else {
            None
        };
        let grouping = novo_terminals::grouping(project);
        let chip = match tab {
            Drawer::Terminals => self.learn.chip("terminals"),
            Drawer::Cables => self.learn.chip("cables"),
            Drawer::Devices => None,
        };
        let mut actions = Vec::new();
        let mut flag_open: Option<(novo_flags::FlagId, egui::Pos2)> = None;
        // Controls for lessons to point at, registered after the panel.
        let mut spots: Vec<(String, egui::Rect, bool, String)> = Vec::new();
        let panel = egui::Panel::bottom("drawer")
            // The user can drag it taller (a long strip at 1366x768 showed three
            // rows); it starts at its share of the window.
            .default_size(height)
            .size_range(shortest..=tallest)
            .resizable(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (t, label) in [
                        (Drawer::Terminals, "Terminals"),
                        (Drawer::Cables, "Cables"),
                        (Drawer::Devices, "Devices"),
                    ] {
                        let name = label.to_lowercase();
                        let response = super::tips::rich(
                            &self.wb.keymap,
                            label,
                            &format!("view.{name}_drawer"),
                        )
                        .show(ui.selectable_label(tab == t, label));
                        spots.push((
                            format!("drawer.{name}.tab"),
                            response.rect,
                            response.clicked(),
                            label.to_owned(),
                        ));
                        if response.clicked() && tab != t {
                            actions.push(DrawerAction::Tab(t));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Close").clicked() {
                            actions.push(DrawerAction::Close);
                        }
                        if let Some(id) = chip_button(ui, chip.as_ref()) {
                            actions.push(DrawerAction::Lesson(id));
                        }
                        if proposed > 0 {
                            if tab == Drawer::Cables {
                                let response =
                                    ui.small_button(format!("Accept {proposed} proposed"));
                                spots.push((
                                    "drawer.cables.accept".into(),
                                    response.rect,
                                    response.clicked(),
                                    "Accept proposed".into(),
                                ));
                                if response.clicked() {
                                    actions.push(DrawerAction::AcceptCables);
                                }
                            }
                            if tab == Drawer::Terminals {
                                let response =
                                    ui.small_button(format!("Accept {proposed} proposed"));
                                let mut chosen = grouping;
                                let groupings =
                                    [Grouping::ByClass, Grouping::Single].map(|g| (g, g.label()));
                                let (picker, _) = {
                                    let names: Vec<&str> = groupings.iter().map(|g| g.1).collect();
                                    let mut at =
                                        groupings.iter().position(|g| g.0 == chosen).unwrap_or(0);
                                    let out = novo_theme::kit::dropdown_sized(
                                        ui,
                                        "strip_grouping",
                                        &mut at,
                                        &names,
                                        160.0,
                                    );
                                    chosen = groupings[at].0;
                                    out
                                };
                                picker.on_hover_text(
                                    "Which strip new terminals go on: one per kind of \
                                         wire (power -X1, control -X2, signals -X3, PE -X4; \
                                         no potential yet counts as power) or one per \
                                         location",
                                );
                                if chosen != grouping {
                                    actions.push(DrawerAction::SetGrouping(chosen));
                                }
                                spots.push((
                                    "drawer.terminals.accept".into(),
                                    response.rect,
                                    response.clicked(),
                                    "Accept proposed".into(),
                                ));
                                if response.clicked() {
                                    actions.push(DrawerAction::AcceptTerminals);
                                }
                            }
                        }
                    });
                });
                ui.separator();
                match tab {
                    Drawer::Terminals => {
                        let mut toolbar = Vec::new();
                        strip_toolbar(
                            ui,
                            project,
                            strip,
                            &mut self.wb.terminal_edit,
                            &declined_terminals,
                            &mut toolbar,
                            &mut spots,
                        );
                        match strip {
                            Some(strip) => {
                                let view = novo_terminals::strip_view(project, strip);
                                let screen = novo_terminals::screen(project, strip);
                                let mut ticked = std::mem::take(&mut self.wb.terminal_edit.rows);
                                if let Some(o) = strip_table(
                                    ui,
                                    project,
                                    &view,
                                    &screen,
                                    (&selected, &self.wb.flags.store),
                                    &mut ticked,
                                    &mut toolbar,
                                    &mut flag_open,
                                ) {
                                    actions.push(DrawerAction::Go(Place {
                                        page: o.page,
                                        symbol: Some(o.symbol),
                                    }));
                                }
                                // Left and Right nudge the ticked terminals one
                                // place, while the pointer is over the table and
                                // no text field has the keyboard.
                                if !ticked.is_empty()
                                    && ui.ui_contains_pointer()
                                    && !ui.ctx().egui_wants_keyboard_input()
                                {
                                    let (left, right) = ui.input_mut(|i| {
                                        (
                                            i.consume_key(
                                                egui::Modifiers::NONE,
                                                egui::Key::ArrowLeft,
                                            ),
                                            i.consume_key(
                                                egui::Modifiers::NONE,
                                                egui::Key::ArrowRight,
                                            ),
                                        )
                                    });
                                    if left {
                                        toolbar.push(ToolbarAction::Command("terminal.order_up"));
                                    } else if right {
                                        toolbar.push(ToolbarAction::Command("terminal.order_down"));
                                    }
                                }
                                self.wb.terminal_edit.rows = ticked;
                            }
                            None => {
                                ui.horizontal(|ui| {
                                    ui.weak("No terminal strip");
                                    super::window_help::mark(
                                        ui,
                                        "Place a terminal (I, terminal) or accept a proposal.",
                                    );
                                });
                            }
                        }
                        actions.extend(toolbar.into_iter().map(DrawerAction::Terminal));
                    }
                    Drawer::Cables => {
                        let candidates = match self.wb.parts_ui.catalog.get() {
                            Some(catalog) if self.wb.cable_edit.picker.open => self
                                .wb
                                .cable_edit
                                .picker
                                .rows("cables", |query| cable_candidates(catalog, query)),
                            _ => Vec::new(),
                        };
                        cables_tab(
                            ui,
                            project,
                            self.wb.drawer_cable,
                            (&cable_proposals, declined),
                            (&mut self.wb.cable_edit, &candidates),
                            &self.wb.flags.store,
                            &mut actions,
                        );
                    }
                    Drawer::Devices if pass.is_some() => {
                        if let Some((rows, cursor)) = &pass {
                            super::parts::pass::pass_tab(ui, rows, *cursor, &mut actions);
                        }
                    }
                    Drawer::Devices => {
                        let rows = device_rows(project, &selected);
                        // A ticked device that was deleted is not kept.
                        self.wb
                            .devices_checked
                            .retain(|id| rows.iter().any(|r| r.id == *id));
                        devices_tab(
                            ui,
                            &rows,
                            &mut self.wb.location_edit,
                            &mut self.wb.devices_checked,
                            &mut actions,
                        );
                    }
                }
                // The panel keeps the size its content took: fill it, or a short tab
                // shrinks the drawer to its minimum and a drag of its edge snaps back.
                ui.set_min_height(ui.available_height());
            });
        let shown = panel.response.rect.height();
        match &mut self.wb.drawer_sizing {
            // The window just changed: keep the height chosen before.
            Some((at, _)) if *at != window => *at = window,
            sizing if window >= SIZED_WINDOW => *sizing = Some((window, shown)),
            _ => {}
        }
        spots.push((
            format!("drawer.{}", drawer_name(tab)),
            panel.response.rect,
            false,
            "drawer".into(),
        ));
        for (id, rect, clicked, label) in spots {
            self.anchor(&id, rect, &label);
            if clicked {
                self.learn_event(novo_learn::Event::Clicked(id));
            }
        }
        if flag_open.is_some() {
            self.wb.flags.open = flag_open;
        }
        for action in actions {
            match action {
                DrawerAction::Go(place) => self.jump(place, true),
                DrawerAction::ShowCable(cable) => {
                    self.wb.drawer_cable = Some(cable);
                    self.learn_signal("cable_picked");
                }
                DrawerAction::NoteRow(list, text, rect) => self.learn_row(list, &text, rect),
                DrawerAction::NoteList(id, rect, label) => self.anchor(id, rect, label),
                DrawerAction::Cable(cable, action) => self.cable_action(cable, action),
                DrawerAction::AcceptCables => self.accept_cable_proposals(),
                DrawerAction::AcceptTerminals => self.accept_all_proposals(),
                DrawerAction::SetGrouping(g) => self.set_strip_grouping(g),
                DrawerAction::SetLocation(text) => self.set_selection_location(&text),
                DrawerAction::Terminal(ToolbarAction::Command(id)) => self.wb.queued.push(id),
                DrawerAction::Terminal(ToolbarAction::Pick(strip)) => {
                    self.wb.terminal_edit.picked = Some(strip);
                    self.wb.terminal_edit.rows.clear();
                }
                DrawerAction::Terminal(ToolbarAction::Restore(wires)) => {
                    self.learn_command("terminal.restore_declined");
                    self.restore_declined(&wires);
                }
                DrawerAction::AcceptOne(key, cable_type) => self.accept_one_cable(key, cable_type),
                DrawerAction::DeclineOne(key) => self.decline_one_cable(key),
                DrawerAction::RestoreDeclined => self.restore_declined_cables(),
                DrawerAction::Tab(t) => self.wb.drawer = Some(t),
                DrawerAction::Pass(a) => self.pass_action(a),
                DrawerAction::Lesson(id) => self.learn_run_command_lesson(&id),
                DrawerAction::Close => self.wb.drawer = None,
            }
        }
    }

    /// A cable drawn with C: the wires the line touched go on one cable, in
    /// one undo step, on the smallest usual type they fit.
    pub(super) fn make_cable(&mut self, wires: &[novo_core::WireId]) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let Some(proposal) = novo_cables::proposal_for_wires(doc.project(), wires) else {
            self.job_flag(
                "drawers.cable",
                false,
                "No cable made",
                "None of those wires lands on a device.",
                None,
            );
            return;
        };
        let (tag, name) = (proposal.tag.clone(), proposal.cable_type.name());
        match doc.transact("Draw cable", |tx| {
            novo_cables::accept_proposals(tx, &[proposal], None)
        }) {
            Ok((created, changes)) => {
                self.wb.drawer_cable = created.first().copied();
                self.changed_outside_canvas(&changes);
                self.message(
                    Level::Info,
                    format!("Cable {tag}: {name} on {} wires", wires.len()),
                );
            }
            Err(e) => self.job_flag(
                "drawers.cable",
                true,
                "Cable not added",
                format!("Could not add the cable: {e}"),
                None,
            ),
        }
    }

    /// Accepts every proposed cable in one undo step.
    fn accept_cable_proposals(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let proposals = novo_cables::propose_cables(doc.project());
        if proposals.is_empty() {
            return;
        }
        let summary = novo_cables::summarize_proposals(&proposals);
        match doc.transact("Accept cables", |tx| {
            novo_cables::accept_proposals(tx, &proposals, None)
        }) {
            Ok((created, changes)) => {
                self.wb.drawer_cable = created.first().copied();
                self.changed_outside_canvas(&changes);
                self.message(Level::Info, format!("Accepted {summary}"));
            }
            Err(e) => self.job_flag(
                "drawers.cables",
                true,
                "Cables not added",
                format!("Could not add the cables: {e}"),
                None,
            ),
        }
    }
}

/// Every cable with its type, ends and cores in use, then the cores of the
/// one picked (the first when none is).
fn cables_tab(
    ui: &mut egui::Ui,
    project: &Project,
    picked: Option<CableId>,
    (proposals, declined): (&[novo_cables::CableProposal], usize),
    (edit, candidates): (&mut CableEdit, &[Candidate]),
    flags: &novo_flags::FlagStore,
    actions: &mut Vec<DrawerAction>,
) {
    let list = cable_list(project);
    let overview = &list.0;
    let proposed = proposals.len();
    if overview.is_empty() {
        // Scrolls like the table below: a long list of proposals must not grow
        // the drawer past the window.
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                proposals_section(ui, project, proposals, declined, &mut edit.ui, actions);
                ui.horizontal(|ui| {
                    ui.weak("No cables");
                    super::window_help::mark(
                        ui,
                        if proposed > 0 {
                            "Accept the proposed ones, or draw wires between locations."
                        } else {
                            "Wires between two locations (+CAB to +FIELD) are proposed as cables."
                        },
                    );
                });
            });
        return;
    }
    let shown = picked
        .filter(|c| overview.iter().any(|r| r.cable == *c))
        .unwrap_or(overview[0].cable);
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
<<<<<<< HEAD
        ui.columns(2, |cols| {
            proposals_section(
                &mut cols[0],
                project,
                proposals,
                declined,
                &mut edit.ui,
                actions,
            );
            let list = egui::Grid::new("cables")
                .striped(true)
                .num_columns(5)
                .spacing([20.0, 4.0])
                .show(&mut cols[0], |ui| {
                    for head in ["Cable", "Type", "From", "To", "Cores"] {
                        ui.small(head);
                    }
                    ui.end_row();
                    for row in overview {
                        let label = ui.selectable_label(row.cable == shown, &row.tag);
                        actions.push(DrawerAction::NoteRow(
                            "cable.list",
                            row.tag.clone(),
                            label.rect,
                        ));
                        if label.clicked() {
                            actions.push(DrawerAction::ShowCable(row.cable));
                        }
                        ui.label(&row.type_name);
                        ui.label(or_unnamed(&row.from));
                        ui.label(or_unnamed(&row.to));
                        ui.label(format!("{} of {}", row.used, row.cores));
                        ui.end_row();
                    }
                });
            actions.push(DrawerAction::NoteList(
                "cable.list",
                list.response.rect,
                "Cable list",
            ));
            if let Some(screen) = novo_cables::cable_screen(project, shown) {
                let ui = &mut cols[1];
                ui.horizontal(|ui| {
                    ui.strong(&screen.tag);
                    ui.weak(&screen.type_name);
                });
                let mut changes = Vec::new();
                header_controls(ui, project, shown, edit, &mut changes);
                cable_controls(ui, project, shown, edit, candidates, flags, &mut changes);
                let wires = candidate_wires(project, shown);
                let record = project.cable(shown);
                egui::Grid::new("cable_cores")
=======
        // Side by side at their real widths: two equal columns let a long type
        // name draw the list over the picked cable (PW-C-037).
        let half = ui.available_width() / 2.0;
        ui.horizontal_top(|ui| {
            let list_side = ui.vertical(|ui| {
                ui.set_max_width(half);
                proposals_section(ui, project, proposals, declined, &mut edit.ui, actions);
                let list = egui::Grid::new("cables")
>>>>>>> origin/main
                    .striped(true)
                    .num_columns(5)
                    .spacing([20.0, 4.0])
                    .show(ui, |ui| {
                        for head in ["Cable", "Type", "From", "To", "Cores"] {
                            ui.small(head);
                        }
                        ui.end_row();
                        for row in &overview {
                            let label = ui.selectable_label(row.cable == shown, &row.tag);
                            actions.push(DrawerAction::NoteRow(
                                "cable.list",
                                row.tag.clone(),
                                label.rect,
                            ));
                            if label.clicked() {
                                actions.push(DrawerAction::ShowCable(row.cable));
                            }
                            ui.label(&row.type_name);
                            ui.label(or_unnamed(&row.from));
                            ui.label(or_unnamed(&row.to));
                            ui.label(format!("{} of {}", row.used, row.cores));
                            ui.end_row();
                        }
                    });
                actions.push(DrawerAction::NoteList(
                    "cable.list",
                    list.response.rect,
                    "Cable list",
                ));
            });
            let used = list_side.response.rect.width();
            ui.add_space((half - used).max(24.0));
            if let Some(screen) = novo_cables::cable_screen(project, shown) {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong(&screen.tag);
                        ui.weak(&screen.type_name);
                    });
                    let mut changes = Vec::new();
                    header_controls(ui, project, shown, edit, &mut changes);
                    cable_controls(ui, project, shown, edit, candidates, flags, &mut changes);
                    let wires = candidate_wires(project, shown);
                    let record = project.cable(shown);
                    egui::Grid::new("cable_cores")
                        .striped(true)
                        .num_columns(7)
                        .spacing([14.0, 4.0])
                        .show(ui, |ui| {
                            let from = side_head(&screen.from, "From");
                            let to = side_head(&screen.to, "To");
                            for head in ["Core", from, to, "Potential", "Wire", "Swap", "Spare"] {
                                ui.small(head);
                            }
                            ui.end_row();
                            for core in &screen.rows {
                                let end = |i: usize| {
                                    core.ends[i]
                                        .as_ref()
                                        .map(|e| e.target.clone())
                                        .unwrap_or_default()
                                };
                                ui.label(&core.core);
                                if core.spare {
                                    ui.weak("spare");
                                    ui.weak("");
                                } else {
                                    ui.label(end(0));
                                    ui.label(end(1));
                                }
                                ui.weak(core.potential.clone().unwrap_or_default());
                                if let Some(record) = record {
                                    let current = core.wire_number.clone().unwrap_or_else(|| {
                                        core.wire
                                            .map(|w| format!("#{}", w.raw()))
                                            .unwrap_or_default()
                                    });
                                    core_cells(
                                        ui,
                                        record,
                                        core.index,
                                        &wires,
                                        &current,
                                        &mut changes,
                                    );
                                }
                                ui.end_row();
                            }
                        });
                    actions.extend(changes.into_iter().map(|a| DrawerAction::Cable(shown, a)));
                });
            }
        });
    });
}

/// A cable end's location, or a dash when its devices name none.
fn or_unnamed(location: &str) -> &str {
    if location.is_empty() { "–" } else { location }
}

/// A core column's heading: the end's location, else `fallback`.
fn side_head<'a>(location: &'a str, fallback: &'a str) -> &'a str {
    if location.is_empty() {
        fallback
    } else {
        location
    }
}

/// Every device in natural tag order, with what the Devices tab shows.
fn device_rows(project: &Project, selected: &[AnyId]) -> Vec<DeviceRow> {
    let page_order: Vec<_> = project.pages_in_order().iter().map(|p| p.id).collect();
    let mut rows: Vec<DeviceRow> = project
        .devices()
        .map(|d| {
            let mut symbols = project.symbols_of_device(d.id);
            symbols.sort_by_key(|s| page_order.iter().position(|&p| p == s.page));
            let part = d
                .parts
                .first()
                .and_then(|&p| project.part(p))
                .map(|p| format!("{} {}", p.manufacturer, p.order_number))
                .unwrap_or_default();
            let location = d
                .tag
                .location
                .iter()
                .map(|l| format!("+{l}"))
                .collect::<String>();
            DeviceRow {
                id: d.id.raw(),
                tag: d.tag.to_string(),
                description: d.description.clone(),
                part,
                location,
                place: symbols.first().map(|s| Place {
                    page: s.page,
                    symbol: Some(s.id),
                }),
                selected: selected.contains(&AnyId::Device(d.id))
                    || symbols
                        .iter()
                        .any(|s| selected.contains(&AnyId::Symbol(s.id))),
            }
        })
        .collect();
    rows.sort_by(|a, b| natural_cmp(&a.tag, &b.tag));
    rows
}

/// "Tick all" and "Tick none" at the end of the Devices bar, so the fields
/// before them keep their place.
fn tick_buttons(
    ui: &mut egui::Ui,
    rows: &[DeviceRow],
    checked: &mut std::collections::BTreeSet<u64>,
) {
    ui.separator();
    if ui
        .small_button("Tick all")
        .on_hover_text("Tick every device, to set a location on all of them at once")
        .clicked()
    {
        checked.extend(rows.iter().map(|r| r.id));
    }
    if ui.small_button("Tick none").clicked() {
        checked.clear();
    }
}

fn devices_tab(
    ui: &mut egui::Ui,
    rows: &[DeviceRow],
    location: &mut String,
    checked: &mut std::collections::BTreeSet<u64>,
    actions: &mut Vec<DrawerAction>,
) {
    if rows.is_empty() {
        ui.weak("No devices yet. Place a symbol with I.");
        return;
    }
    // Ticked rows and the drawing selection, each device once.
    let selected = rows
        .iter()
        .filter(|r| r.selected || checked.contains(&r.id))
        .count();
    ui.horizontal(|ui| {
        ui.weak(format!("{} devices", rows.len()));
        ui.separator();
        if selected == 0 {
            super::window_help::mark(
                ui,
                "Tick devices (or click, or drag a box on the drawing) to set their location",
            );
            tick_buttons(ui, rows, checked);
            return;
        }
        ui.label(format!("Set location of {selected} selected:"));
        let field = ui.add(
            egui::TextEdit::singleline(location)
                .hint_text("+FIELD")
                .desired_width(140.0)
                .id(egui::Id::new("devices_location")),
        );
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (ui.button("Set location").clicked() || enter) && !location.trim().is_empty() {
            actions.push(DrawerAction::SetLocation(std::mem::take(location)));
        }
        if ui
            .small_button("Clear")
            .on_hover_text("Take the selected devices out of any location")
            .clicked()
        {
            actions.push(DrawerAction::SetLocation(String::new()));
        }
        tick_buttons(ui, rows, checked);
    });
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("devices")
            .striped(true)
            .num_columns(5)
            .spacing([24.0, 4.0])
            .show(ui, |ui| {
                for head in ["Device", "Description", "Part", "Location", "Tick"] {
                    ui.small(head);
                }
                ui.end_row();
                for row in rows {
                    match row.place {
                        Some(place) => {
                            if ui
                                .selectable_label(row.selected, &row.tag)
                                .on_hover_text("Show on the drawing")
                                .clicked()
                            {
                                actions.push(DrawerAction::Go(place));
                            }
                        }
                        None => {
                            ui.label(&row.tag).on_hover_text("Not drawn yet");
                        }
                    }
                    ui.label(&row.description);
                    ui.label(&row.part);
                    ui.label(&row.location);
                    let mut on = checked.contains(&row.id);
                    if ui.checkbox(&mut on, "").changed() {
                        if on {
                            checked.insert(row.id);
                        } else {
                            checked.remove(&row.id);
                        }
                    }
                    ui.end_row();
                }
            });
    });
}

/// The name a drawer goes by in lesson anchors (`drawer.terminals`).
fn drawer_name(tab: Drawer) -> &'static str {
    match tab {
        Drawer::Terminals => "terminals",
        Drawer::Cables => "cables",
        Drawer::Devices => "devices",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::DeviceTag;

    #[test]
    fn devices_are_listed_in_natural_tag_order() {
        let mut project = Project::new("Plant");
        project
            .transact("Add", |tx| {
                for tag in ["-K10", "-K2", "+CAB-K1"] {
                    tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                }
                Ok(())
            })
            .unwrap();
        let rows = device_rows(&project, &[]);
        let tags: Vec<_> = rows.iter().map(|r| r.tag.as_str()).collect();
        assert_eq!(tags.len(), 3);
        let k2 = tags.iter().position(|t| *t == "-K2").unwrap();
        let k10 = tags.iter().position(|t| *t == "-K10").unwrap();
        assert!(k2 < k10, "{tags:?}");
        let cab = rows.iter().find(|r| r.tag == "+CAB-K1").unwrap();
        assert_eq!(cab.location, "+CAB");
        assert!(rows.iter().all(|r| r.place.is_none()), "nothing drawn");
    }
}

#[cfg(test)]
mod cable_list_tests {
    use super::cable_list;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_cable_list_is_built_once_and_again_after_an_edit() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.open_example();
        d.frame();
        let doc = d.app.backend.document_mut().unwrap();
        let first = cable_list(doc.project());
        assert!(std::sync::Arc::ptr_eq(&first, &cable_list(doc.project())));
        assert_eq!(first.0, novo_cables::overview(doc.project()));
        doc.transact("Note", |tx| {
            tx.add_structure(novo_core::DeviceTag::parse("+NEW")?, "New", true)?;
            Ok(())
        })
        .unwrap();
        assert!(!std::sync::Arc::ptr_eq(&first, &cable_list(doc.project())));
    }
}

#[cfg(test)]
mod tab_tip_tests {
    #[test]
    fn every_drawer_tab_names_a_command_with_a_key() {
        let keymap = novo_workflow::keymap::Keymap::workflow();
        for tab in [
            crate::app::workbench::Drawer::Terminals,
            crate::app::workbench::Drawer::Cables,
            crate::app::workbench::Drawer::Devices,
        ] {
            let id = format!("view.{}_drawer", super::drawer_name(tab));
            assert!(novo_workflow::commands::is_known(&id), "{id}");
            assert!(keymap.shortcut_text(&id).is_some(), "{id}");
        }
    }
}

#[cfg(test)]
mod height_tests {
    use crate::app::gate1_tests::Drive;
    use crate::app::workbench::Drawer;
    use eframe::egui;

    fn drawer_height(d: &Drive) -> f32 {
        d.app.learn_anchor_rect("drawer.cables").height()
    }

    /// PC2-87: a window that was tiny for a while (minimized) left the drawer
    /// at its smallest height once the window was large again.
    #[test]
    fn an_open_drawer_does_not_move_the_remembered_view() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "file.example_emc", None);
        let path = dir.path().join("emc.kopercad");
        d.app.project_path = Some(path.clone());
        for _ in 0..4 {
            d.frame();
        }
        let before = d.app.settings.saved_view(&path).map(|v| v.view);
        assert!(before.is_some());
        d.app.wb.drawer = Some(Drawer::Cables);
        for _ in 0..4 {
            d.frame();
        }
        assert_eq!(d.app.settings.saved_view(&path).map(|v| v.view), before);
    }

    #[test]
    fn a_small_window_does_not_leave_the_drawer_short() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "file.example_emc", None);
        d.app.wb.drawer = Some(Drawer::Cables);
        let large = egui::vec2(1920.0, 1080.0);
        for _ in 0..4 {
            d.frame_sized(large, Vec::new());
        }
        let before = drawer_height(&d);
        eprintln!("before {before}");
        for _ in 0..4 {
            d.frame_sized(egui::vec2(160.0, 100.0), Vec::new());
        }
        for _ in 0..4 {
            d.frame_sized(large, Vec::new());
        }
        let after = drawer_height(&d);
        eprintln!("after {after}");
        assert!(after >= before - 1.0, "{before} -> {after}");
    }
}
