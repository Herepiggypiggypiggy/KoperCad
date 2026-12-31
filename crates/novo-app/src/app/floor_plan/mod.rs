//! The Floor plan panel (Draw > Floor plan): make a floor plan page, place
//! sockets, lights and switches on it, and say which circuit of the board
//! drawing feeds each of them. The model side is `novo_checks::plan`.

use eframe::egui;
use novo_checks::plan::{self, cable, lines, review, rooms, route, switching, wet};
use novo_core::{AnyId, Command, DeviceId, PageId, Point, SymbolId, Value};
use novo_editor::LineKind;
use novo_interop::underlay as bg;

use super::{Level, NovoApp};

mod board;
mod example;
pub(in crate::app) mod links;
mod list;
#[cfg(test)]
mod tests;

const NAME: &str = "floor_plan";
const WIDTH: f32 = 300.0;

/// The points offered as buttons; the rest are found with Place symbol.
const QUICK: [(&str, &str); 8] = [
    ("Socket", "iec/installation/socket_earthed"),
    ("Double socket", "iec/installation/socket_double_earthed"),
    ("Ceiling light", "iec/installation/light_ceiling"),
    ("Wall light", "iec/installation/light_wall"),
    ("Switch", "iec/installation/switch_single"),
    ("Two-way switch", "iec/installation/switch_two_way"),
    ("Junction box", "iec/installation/junction_box"),
    ("Smoke detector", "iec/installation/smoke_detector"),
];

/// What the two clicks of Set scale depend on: the page's scale and where its
/// background drawing lies. A distance is only asked while these still hold.
pub(super) type DrawingState = (
    Option<f64>,
    super::background_panel::Placement,
    Option<String>,
);

fn drawing_state(page: &novo_core::Page) -> DrawingState {
    (
        plan::scale_of(page),
        super::background_panel::Placement::of(&page.properties),
        bg::stored_text(&page.properties).map(str::to_owned),
    )
}

/// What a click in the panel asks for; run after the panel is drawn.
enum Ask {
    NewPage,
    Scale(f64),
    Import,
    Place(&'static str),
    Choose(Option<DeviceId>),
    Assign(Vec<SymbolId>, Option<DeviceId>),
    Select(Vec<SymbolId>),
    DrawRoute,
    SuggestRoute,
    RemoveRoutes,
    Drop(f64),
    UseLengths,
    SaveList,
    Example,
    AddBreaker,
    Rename(DeviceId, String),
    Rating(DeviceId, Option<f64>),
    Section(DeviceId, Option<f64>),
    Edit(&'static str, Vec<Command>),
    DrawWall,
    MoveCorner,
    RemoveWall,
    DrawRoom,
    RenameRoom(usize, String),
    RemoveRoom(usize),
    SaveRooms,
    SaveMaterials,
    DrawWet(LineKind),
    RemoveWet,
    Measure,
    SetRealDistance(f64),
}

impl NovoApp {
    pub(super) fn floor_plan_panel(&mut self, ctx: &egui::Context, canvas: egui::Rect) {
        if super::panel::take_closed(ctx, NAME) {
            self.wb.floor_plan = false;
        }
        if !self.wb.floor_plan {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let scale = self
            .current_page
            .and_then(|p| project.page(p))
            .and_then(plan::scale_of);
        let circuits = plan::circuits(project);
        let selected: Vec<SymbolId> = self
            .selection()
            .into_iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => project
                    .symbol(s)
                    .filter(|s| plan::is_point(s))
                    .map(|s| s.id),
                _ => None,
            })
            .collect();
        let loose: Vec<SymbolId> = plan::points(project, self.current_page)
            .filter(|s| plan::circuit_of(project, s).is_none())
            .map(|s| s.id)
            .collect();

        let outlines = self
            .current_page
            .and_then(|p| project.page(p))
            .map_or_else(Vec::new, rooms::rooms);
        let summaries: Vec<rooms::Summary> = rooms::summaries(project)
            .into_iter()
            .filter(|s| Some(s.page) == self.current_page)
            .collect();
        let drawing = self
            .current_page
            .and_then(|p| project.page(p))
            .is_some_and(|p| bg::stored_text(&p.properties).is_some());
        let measured = self
            .wb
            .floor_plan_measure
            .as_ref()
            .filter(|(page, _, then)| {
                Some(*page) == self.current_page
                    && project.page(*page).map(drawing_state).as_ref() == Some(then)
            })
            .is_some();
        let wet_count = self
            .current_page
            .and_then(|p| project.page(p))
            .into_iter()
            .flat_map(wet::wet)
            .count();
        let walls = self
            .current_page
            .and_then(|p| project.page(p))
            .map_or(0, |p| lines::walls(p).len());
        // Only circuits with a drawn route have lengths to show.
        let mut runs = route::runs(project);
        runs.retain(|_, r| r.drawn_m > 0.0);
        let drop = self
            .current_page
            .and_then(|p| project.page(p))
            .map_or(route::DEFAULT_DROP_M, route::drop_of);
        // Breakers whose stored length is not what the plan says now.
        let stale = runs
            .values()
            .filter(|r| checks_length(project, r).is_some())
            .count();
        let mut chosen = self.wb.floor_plan_circuit;
        if !circuits.iter().any(|c| Some(c.device) == chosen) {
            chosen = circuits.first().map(|c| c.device);
        }
        // Room for more circuits on a tall window; the buttons under the
        // table stay in sight on a short one.
        let list_height = if canvas.height() > 800.0 { 240.0 } else { 72.0 };
        let mut ask = None;
        super::panel::Panel::new(NAME, "Floor plan", canvas, super::panel::Side::Right, WIDTH)
            .closable()
            .dockable()
            .scrolls()
            .show(ctx, |ui| {
                super::window_help::add(
                    ui,
                    "Sockets, lights and switches on a floor plan page, and the circuit of the board that feeds each of them.",
                );
                let Some(scale) = scale else {
                    super::dialog_ui::help(
                        ui,
                        "A floor plan is a page of its own, drawn to scale. Its sockets, lights and switches belong to circuits of your board drawing.",
                    );
                    if ui.button("New floor plan page").clicked() {
                        ask = Some(Ask::NewPage);
                    }
                    let example = ui.button("Add example floor plan");
                    if example
                        .on_hover_text(
                            "A board page and a small ground floor with three circuits; Undo removes it",
                        )
                        .clicked()
                    {
                        ask = Some(Ask::Example);
                    }
                    return;
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label("Scale 1:");
                    let mut value = scale;
                    let r = ui.add(
                        novo_theme::kit::NumberField::new(&mut value)
                            .range(1.0..=1000.0)
                            .decimals(0)
                            .width(64.0),
                    );
                    if novo_theme::kit::number_committed(ui, &r) && value != scale {
                        ask = Some(Ask::Scale(value));
                    }
                    let import = ui.button("Import DXF");
                    if import.on_hover_text("The floor plan drawing to draw on").clicked() {
                        ask = Some(Ask::Import);
                    }
                    if drawing {
                        let measure = ui.button("Set scale");
                        if measure
                            .on_hover_text("Click both ends of a length you know, then type it")
                            .clicked()
                        {
                            ask = Some(Ask::Measure);
                        }
                    }
                });
                if measured {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Real distance between the two clicks, m");
                        let id = ui.make_persistent_id("plan_real_distance");
                        let mut value = ui.data_mut(|d| d.get_temp::<f64>(id)).unwrap_or(0.0);
                        let r = ui.add(
                            novo_theme::kit::NumberField::new(&mut value)
                                .range(0.0..=10_000.0)
                                .decimals(2)
                                .width(64.0),
                        );
                        if novo_theme::kit::number_committed(ui, &r) && value > 0.0 {
                            ui.data_mut(|d| d.remove::<f64>(id));
                            ask = Some(Ask::SetRealDistance(value));
                        } else {
                            ui.data_mut(|d| d.insert_temp(id, value));
                        }
                    });
                }

                super::dialog_ui::section(ui, "Place", false);
                ui.horizontal_wrapped(|ui| {
                    for (label, symbol) in QUICK {
                        let button = ui.button(label);
                        let button =
                            button.on_hover_text("More points: Place symbol, Installation");
                        if button.clicked() {
                            ask = Some(Ask::Place(symbol));
                        }
                    }
                    let room = ui.button("Draw room");
                    if room
                        .on_hover_text("Click its corners, then Enter; gives the floor area")
                        .clicked()
                    {
                        ask = Some(Ask::DrawRoom);
                    }
                    let wall = ui.button("Draw wall");
                    if wall
                        .on_hover_text("Click its corners, then Enter; for a plan with no drawing")
                        .clicked()
                    {
                        ask = Some(Ask::DrawWall);
                    }
                });
                // One table to choose the circuit and to read the counts,
                // with its buttons under it, so that all of it stays in
                // sight on a small window.
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    novo_theme::widgets::section_label(ui, "Circuits");
                    let add = ui.small_button("Add a circuit");
                    if add.on_hover_text("A new breaker on the Board page").clicked() {
                        ask = Some(Ask::AddBreaker);
                    }
                });
                ui.add_space(4.0);
                // Above the table: it must stay in sight when the Inspector
                // takes the lower half of a small window.
                if !circuits.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        let any = !selected.is_empty();
                        let put = ui.add_enabled(any, egui::Button::new("Put on circuit"));
                        if put.clicked() {
                            ask = Some(Ask::Assign(selected.clone(), chosen));
                        }
                        let take = ui.add_enabled(any, egui::Button::new("Take off"));
                        if take.clicked() {
                            ask = Some(Ask::Assign(selected.clone(), None));
                        }
                        ui.label(format!("{} selected", selected.len()));
                        if switching::can_link(project, &selected) {
                            let link = ui.button("Switch these lights");
                            if link
                                .on_hover_text("Gives the selected switches and lights the same letter")
                                .clicked()
                            {
                                ask = Some(Ask::Edit(
                                    "Link switches and lights",
                                    switching::link(project, &selected),
                                ));
                            }
                        }
                    });
                }

                if !loose.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(count(loose.len(), "point without a circuit"));
                        if ui.button("Select them").clicked() {
                            ask = Some(Ask::Select(loose.clone()));
                        }
                    });
                }
                if circuits.is_empty() {
                    super::dialog_ui::hint(
                        ui,
                        "Each point is fed by a breaker on the board drawing. There is none yet.",
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("floor_plan_circuits_scroll")
                        .max_height(list_height)
                        .show(ui, |ui| {
                            egui::Grid::new("floor_plan_circuits")
                                .num_columns(4)
                                .striped(true)
                                .show(ui, |ui| {
                                    for head in ["Circuit", "Sockets", "Lights", "Switches"] {
                                        ui.strong(head);
                                    }
                                    ui.end_row();
                                    for c in &circuits {
                                        ui.horizontal(|ui| {
                                            let on = chosen == Some(c.device);
                                            let name = circuit_name(&c.tag, &c.name);
                                            if ui.radio(on, "").on_hover_text(&name).clicked() {
                                                ask = Some(Ask::Choose(Some(c.device)));
                                            }
                                            if ui
                                                .link(c.tag.trim_start_matches('-'))
                                                .on_hover_text(format!(
                                                    "{name}: select its points here"
                                                ))
                                                .clicked()
                                            {
                                                ask = Some(Ask::Select(c.points.clone()));
                                            }
                                        });
                                        ui.label(c.sockets.to_string());
                                        ui.label(c.lights.to_string());
                                        ui.label(c.switches.to_string());
                                        ui.end_row();
                                    }
                                });
                        });
                    if let Some(c) = circuits.iter().find(|c| chosen == Some(c.device))
                        && let Some(name) = name_field(ui, c.device, &c.name)
                    {
                        ask = Some(Ask::Rename(c.device, name));
                    }
                    if let Some(device) = chosen {
                        let now = cable::of(project, device, None);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Breaker");
                            if let Some(a) =
                                pick(ui, "plan_breaker", now.rated_a, &cable::RATINGS_A, "A")
                            {
                                ask = Some(Ask::Rating(device, a));
                            }
                            ui.label("Cable");
                            if let Some(mm2) =
                                pick(ui, "plan_cable", now.section_mm2, &cable::SECTIONS_MM2, "mm²")
                            {
                                ask = Some(Ask::Section(device, mm2));
                            }
                        });
                    }
                }
                if !circuits.is_empty() {
                    super::dialog_ui::section(ui, "Cable of that circuit", false);
                    ui.horizontal_wrapped(|ui| {
                        let draw = ui.button("Draw route");
                        if draw
                            .on_hover_text("Click its corners from the board, then Enter (key C)")
                            .clicked()
                        {
                            ask = Some(Ask::DrawRoute);
                        }
                        let suggest = ui.button("Suggest route");
                        if suggest
                            .on_hover_text(
                                "From the distribution board through its points, nearest first",
                            )
                            .clicked()
                        {
                            ask = Some(Ask::SuggestRoute);
                        }
                        if ui.button("Remove routes").clicked() {
                            ask = Some(Ask::RemoveRoutes);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Extra per point, m");
                        let mut value = drop;
                        let r = ui.add(
                            novo_theme::kit::NumberField::new(&mut value)
                                .range(0.0..=20.0)
                                .decimals(1)
                                .width(56.0),
                        );
                        if novo_theme::kit::number_committed(ui, &r) && value != drop {
                            ask = Some(Ask::Drop(value));
                        }
                    });
                }

                if !runs.is_empty() {
                    super::dialog_ui::section(ui, "Cable lengths (estimate)", false);
                    egui::Grid::new("floor_plan_lengths")
                        .num_columns(4)
                        .striped(true)
                        .show(ui, |ui| {
                            for head in ["Circuit", "To order", "To farthest", "Drop"] {
                                ui.strong(head);
                            }
                            ui.end_row();
                            for c in &circuits {
                                let Some(run) = runs.get(&c.device) else {
                                    continue;
                                };
                                ui.label(c.tag.trim_start_matches('-'));
                                ui.label(metres(Some(run.total_m)));
                                ui.label(metres(run.farthest_m));
                                drop_cell(ui, cable::of(project, c.device, Some(run)));
                                ui.end_row();
                            }
                        });
                    let sizes = cable::to_order(project, &runs);
                    if !sizes.is_empty() {
                        let list: Vec<String> = sizes
                            .iter()
                            .map(|(mm2, m)| format!("{mm2} mm²: {m:.1} m"))
                            .collect();
                        ui.label(format!("To order: {}", list.join(", ")));
                    }
                    let unreached: usize = runs.values().map(|r| r.unreached).sum();
                    if unreached > 0 {
                        ui.label(format!(
                            "{} not connected to the board by a route",
                            count(unreached, "point")
                        ));
                    }
                    let use_them = ui.add_enabled(
                        stale > 0,
                        egui::Button::new("Use lengths in the checks"),
                    );
                    if use_them
                        .on_hover_text(
                            "Stores the length to the farthest point on each breaker, for the protection checks",
                        )
                        .clicked()
                    {
                        ask = Some(Ask::UseLengths);
                    }
                }


                let notes = review::notes(project);
                if !notes.is_empty() {
                    super::dialog_ui::section(ui, "To look at", false);
                    for note in &notes {
                        let link = ui.add(egui::Label::new(&note.text).wrap().sense(egui::Sense::click()));
                        if link.on_hover_text("Select these points").clicked() {
                            ask = Some(Ask::Select(note.points.clone()));
                        }
                    }
                }

                if !selected.is_empty() {
                    super::dialog_ui::section(ui, "Selected points", false);
                    selected_points(ui, project, &selected, &mut ask);
                }
                if !outlines.is_empty() {
                    super::dialog_ui::section(ui, "Rooms", false);
                    ui.label(format!(
                        "Areas follow the drawing scale, 1:{scale:.0}."
                    ));
                    for (i, (room, s)) in outlines.iter().zip(&summaries).enumerate() {
                        ui.horizontal(|ui| {
                            if let Some(name) = room_name(ui, i, &room.name) {
                                ask = Some(Ask::RenameRoom(i, name));
                            }
                            if ui.small_button("Remove").clicked() {
                                ask = Some(Ask::RemoveRoom(i));
                            }
                        });
                        ui.label(format!(
                            "{:.1} m², {}, {}, {}",
                            s.area_m2,
                            count(s.sockets, "socket"),
                            count(s.lights, "light"),
                            count(s.switches, "switch"),
                        ));
                    }
                    if ui.button("Save room list (CSV)").clicked() {
                        ask = Some(Ask::SaveRooms);
                    }
                }
                super::dialog_ui::section(ui, "Bathroom", false);
                ui.horizontal_wrapped(|ui| {
                    let tray = ui.button("Bath or tray");
                    if tray
                        .on_hover_text("Click two opposite corners; draws zones 1 and 2")
                        .clicked()
                    {
                        ask = Some(Ask::DrawWet(LineKind::Tray));
                    }
                    let open = ui.button("Open shower");
                    if open
                        .on_hover_text("No tray: click the water outlet; draws zone 1")
                        .clicked()
                    {
                        ask = Some(Ask::DrawWet(LineKind::OpenShower));
                    }
                    if wet_count > 0 && ui.button("Remove last bath or shower").clicked() {
                        ask = Some(Ask::RemoveWet);
                    }
                });
                if wet_count > 0 {
                    ui.weak(
                        "Zones are judged up to 2.25 m. Under a shower head fixed higher \
                         they reach up to the head. Walls cut a zone only between rooms you \
                         have drawn.",
                    );
                }
                super::dialog_ui::section(ui, "Walls and corners", false);
                ui.horizontal_wrapped(|ui| {
                    let remove = ui.add_enabled(walls > 0, egui::Button::new("Remove last wall"));
                    if remove.clicked() {
                        ask = Some(Ask::RemoveWall);
                    }
                    let move_corner = ui.button("Move a corner");
                    if move_corner
                        .on_hover_text("Of a wall or cable route: click it, then where it goes")
                        .clicked()
                    {
                        ask = Some(Ask::MoveCorner);
                    }
                });
                let materials = ui.button("Save materials list (CSV)");
                if materials
                    .on_hover_text("Points and boxes per room, cable per size")
                    .clicked()
                {
                    ask = Some(Ask::SaveMaterials);
                }
                if !circuits.is_empty() {
                    let save = ui.button("Save circuit list (CSV)");
                    if save
                        .on_hover_text("Every circuit with its points and cable")
                        .clicked()
                    {
                        ask = Some(Ask::SaveList);
                    }
                }
            });

        if let Some(Ask::Choose(c)) = ask {
            chosen = c;
            ask = None;
        }
        self.wb.floor_plan_circuit = chosen;
        match ask {
            None | Some(Ask::Choose(_)) => {}
            Some(Ask::NewPage) => self.new_floor_plan_page(),
            Some(Ask::Scale(scale)) => self.set_floor_plan_scale(scale),
            Some(Ask::Import) => {
                self.learn_command("file.import_dxf_background");
                self.import_dxf_background();
            }
            Some(Ask::Place(symbol)) => self.begin_place(symbol, None),
            Some(Ask::Assign(points, circuit)) => self.assign_points(&points, circuit),
            Some(Ask::Select(points)) => self.select_points(&points),
            Some(Ask::DrawRoute) => self.begin_plan_line(LineKind::Cable),
            Some(Ask::DrawWall) => self.begin_plan_line(LineKind::Wall),
            Some(Ask::MoveCorner) => self.begin_plan_line(LineKind::MoveCorner),
            Some(Ask::DrawRoom) => self.begin_plan_line(LineKind::Room),
            Some(Ask::RenameRoom(i, name)) => self.edit_rooms("Name room", |rooms| {
                if let Some(room) = rooms.get_mut(i) {
                    room.name = name;
                }
            }),
            Some(Ask::RemoveRoom(i)) => self.edit_rooms("Remove room", |rooms| {
                if i < rooms.len() {
                    rooms.remove(i);
                }
            }),
            Some(Ask::RemoveWall) => self.remove_last_wall(),
            Some(Ask::Edit(label, commands)) => self.plan_edit(label, commands),
            Some(Ask::SuggestRoute) => self.suggest_route(),
            Some(Ask::RemoveRoutes) => self.remove_routes(),
            Some(Ask::Drop(metres)) => self.set_floor_plan_drop(metres),
            Some(Ask::UseLengths) => self.use_plan_lengths(),
            Some(Ask::SaveList) => self.save_circuit_list(),
            Some(Ask::SaveRooms) => self.save_room_list(),
            Some(Ask::SaveMaterials) => {
                if let Some(path) = ask_csv_path("Save the materials list", "materials.csv") {
                    self.write_list(&path, list::materials_list);
                }
            }
            Some(Ask::DrawWet(kind)) => self.begin_plan_line(kind),
            Some(Ask::Measure) => self.begin_plan_line(LineKind::Calibrate),
            Some(Ask::SetRealDistance(metres)) => self.set_drawing_distance(metres),
            Some(Ask::RemoveWet) => self.edit_wet("Remove bath or shower", |all| {
                all.pop();
            }),
            Some(Ask::Example) => self.add_example_floor_plan(),
            Some(Ask::AddBreaker) => self.add_circuit_breaker(),
            Some(Ask::Rating(circuit, amps)) => self.plan_edit(
                "Set breaker rating",
                vec![Command::SetProperty {
                    target: circuit.into(),
                    key: cable::KEY_RATED.into(),
                    value: amps.map(Value::Float),
                }],
            ),
            Some(Ask::Section(circuit, mm2)) => self.set_circuit_section(circuit, mm2),
            Some(Ask::Rename(circuit, name)) => self.plan_edit(
                "Name circuit",
                vec![Command::SetProperty {
                    target: circuit.into(),
                    key: "description".into(),
                    value: Some(Value::Text(name)),
                }],
            ),
        }
    }

    /// Tells the canvas whether a cable line is a route here, and stores a
    /// finished one.
    pub(super) fn floor_plan_routes(&mut self) {
        let plan = self.current_plan().is_some();
        self.keep_measure_on_one_drawing();
        let drawn = self.canvas.schematic().and_then(|view| {
            view.editor.route_lines = plan;
            view.editor.take_route_request()
        });
        if let Some((kind, corners)) = drawn {
            match kind {
                LineKind::Cable => self.add_route(&corners),
                LineKind::Wall => self.add_wall(&corners),
                LineKind::Room => self.add_room(&corners),
                LineKind::MoveCorner => self.move_plan_corner(&corners),
                LineKind::Tray => self.add_tray(&corners),
                LineKind::Calibrate => {
                    if let (Some(page), [a, b]) = (self.current_page, corners.as_slice()) {
                        let then = self
                            .backend
                            .document()
                            .and_then(|d| d.project().page(page))
                            .map(drawing_state);
                        self.wb.floor_plan_measure = then.map(|then| (page, [*a, *b], then));
                        self.wb.floor_plan = true;
                    }
                }
                LineKind::OpenShower => self.add_open_shower(&corners),
            }
        }
    }

    fn begin_plan_line(&mut self, kind: LineKind) {
        if let Some(view) = self.canvas.schematic() {
            view.editor.route_lines = true;
            view.editor.begin_plan_line(kind);
        }
    }

    /// A drawing that changes between the two clicks of Set scale (page scale,
    /// undo) starts the measuring again: the first click no longer fits it.
    fn keep_measure_on_one_drawing(&mut self) {
        let half = self
            .canvas
            .schematic()
            .is_some_and(|view| view.editor.half_measured());
        let now = self
            .current_page
            .filter(|_| half)
            .zip(self.backend.document())
            .and_then(|(p, d)| d.project().page(p))
            .map(|p| (p.id, drawing_state(p)));
        if now.is_some() && self.wb.floor_plan_first.is_some() && self.wb.floor_plan_first != now {
            self.begin_plan_line(LineKind::Calibrate);
            self.wb.floor_plan_first = None;
        } else {
            self.wb.floor_plan_first = now;
        }
    }

    /// Scales the background drawing so that the two measured clicks are
    /// `metres` apart at the page's scale; the first click stays where it is.
    pub(super) fn set_drawing_distance(&mut self, metres: f64) {
        let Some((page, [a, b], then)) = self.wb.floor_plan_measure.take() else {
            return;
        };
        let Some((current, scale, Some(_))) = self.current_plan() else {
            return;
        };
        let apart = (a.x - b.x).hypot(a.y - b.y);
        let now = self
            .backend
            .document()
            .and_then(|d| d.project().page(page))
            .map(drawing_state);
        if current != page || now != Some(then) || apart <= 0.0 || metres <= 0.0 {
            return;
        }
        let factor = metres * 1000.0 / scale / apart;
        let Some(shown) = self
            .backend
            .document()
            .and_then(|d| d.project().page(page))
            .map(|p| super::background_panel::Placement::of(&p.properties))
        else {
            return;
        };
        let to = super::background_panel::Placement {
            dx: a.x - factor * (a.x - shown.dx),
            dy: a.y - factor * (a.y - shown.dy),
            percent: shown.percent * factor,
        };
        let commands = shown
            .edits(to)
            .into_iter()
            .map(|(key, value)| Command::SetProperty {
                target: page.into(),
                key: key.into(),
                value: Some(Value::Float(value)),
            })
            .collect();
        self.plan_edit("Set drawing scale", commands);
    }

    pub(super) fn add_tray(&mut self, corners: &[Point]) {
        let [a, b] = corners else {
            return;
        };
        if (a.x - b.x).abs() < 0.5 || (a.y - b.y).abs() < 0.5 {
            self.message(Level::Info, "A bath needs two opposite corners");
            return;
        }
        let tray = wet::Wet::Tray {
            a: (a.x, a.y),
            b: (b.x, b.y),
        };
        self.edit_wet("Place bath or tray", |all| all.push(tray));
    }

    pub(super) fn add_open_shower(&mut self, clicks: &[Point]) {
        let [at] = clicks else {
            return;
        };
        let shower = wet::Wet::Open { at: (at.x, at.y) };
        self.edit_wet("Place open shower", |all| all.push(shower));
    }

    fn edit_wet(&mut self, label: &str, edit: impl FnOnce(&mut Vec<wet::Wet>)) {
        let Some((page, _, _)) = self.current_plan() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let Some(shown) = project.page(page) else {
            return;
        };
        let mut all = wet::wet(shown);
        edit(&mut all);
        self.plan_edit(label, vec![wet::set_wet(page, &all)]);
    }

    pub(super) fn add_room(&mut self, corners: &[Point]) {
        if corners.len() < 3 {
            self.message(Level::Info, "A room needs three corners or more");
            return;
        }
        let points = corners.iter().map(|p| (p.x, p.y)).collect();
        self.edit_rooms("Draw room", |rooms| {
            let name = rooms::free_name(rooms);
            rooms.push(rooms::Room { name, points });
        });
    }

    pub(super) fn edit_rooms(&mut self, label: &str, edit: impl FnOnce(&mut Vec<rooms::Room>)) {
        let Some((page, _, _)) = self.current_plan() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let Some(shown) = project.page(page) else {
            return;
        };
        let mut all = rooms::rooms(shown);
        edit(&mut all);
        self.plan_edit(label, vec![rooms::set_rooms(page, &all)]);
    }

    pub(super) fn add_wall(&mut self, corners: &[Point]) {
        let Some((page, mut walls)) = self.walls_to_edit() else {
            return;
        };
        walls.push(corners.iter().map(|p| (p.x, p.y)).collect());
        self.plan_edit("Draw wall", vec![lines::set_walls(page, &walls)]);
    }

    fn remove_last_wall(&mut self) {
        let Some((page, mut walls)) = self.walls_to_edit() else {
            return;
        };
        if walls.pop().is_some() {
            self.plan_edit("Remove wall", vec![lines::set_walls(page, &walls)]);
        }
    }

    fn walls_to_edit(&self) -> Option<(PageId, Vec<lines::Wall>)> {
        let (page, _, _) = self.current_plan()?;
        let project = self.backend.document()?.project();
        Some((page, lines::walls(project.page(page)?)))
    }

    /// Moves the corner at the first click to the second.
    pub(super) fn move_plan_corner(&mut self, clicks: &[Point]) {
        let [from, to] = clicks else {
            return;
        };
        let Some((page, _, _)) = self.current_plan() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let Some(page) = project.page(page) else {
            return;
        };
        let commands = lines::move_corner(page, (from.x, from.y), (to.x, to.y));
        if commands.is_empty() {
            self.message(Level::Info, "No corner of a wall or route there");
            return;
        }
        self.plan_edit("Move corner", commands);
    }

    /// Puts a drawn route on the chosen circuit.
    pub(super) fn add_route(&mut self, corners: &[Point]) {
        let Some((page, circuit, mut routes)) = self.routes_to_edit() else {
            return;
        };
        routes.push(route::Route {
            circuit: circuit.raw(),
            points: corners.iter().map(|p| (p.x, p.y)).collect(),
        });
        self.plan_edit("Draw cable route", vec![route::set_routes(page, &routes)]);
    }

    /// Replaces the chosen circuit's routes on this page by a proposal.
    pub(super) fn suggest_route(&mut self) {
        let Some((page, circuit, mut routes)) = self.routes_to_edit() else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let Some((_, board)) = route::board_on(project, page) else {
            self.message(
                Level::Warning,
                "Place a distribution board on this page first (Place symbol, Installation)",
            );
            return;
        };
        let points: Vec<Point> = plan::points(project, Some(page))
            .filter(|s| plan::circuit_of(project, s) == Some(circuit))
            .map(|s| s.placement.origin)
            .collect();
        if points.is_empty() {
            self.message(Level::Warning, "That circuit has no points on this page");
            return;
        }
        routes.retain(|r| r.circuit() != circuit);
        routes.push(route::Route {
            circuit: circuit.raw(),
            points: route::suggest(board, &points),
        });
        self.plan_edit(
            "Suggest cable route",
            vec![route::set_routes(page, &routes)],
        );
    }

    fn remove_routes(&mut self) {
        let Some((page, circuit, mut routes)) = self.routes_to_edit() else {
            return;
        };
        let before = routes.len();
        routes.retain(|r| r.circuit() != circuit);
        if routes.len() == before {
            self.message(Level::Info, "That circuit has no route on this page");
            return;
        }
        self.plan_edit(
            "Remove cable routes",
            vec![route::set_routes(page, &routes)],
        );
    }

    /// The shown plan page, the chosen circuit and the page's routes; says
    /// why when there is nothing to put a route on.
    fn routes_to_edit(&mut self) -> Option<(PageId, DeviceId, Vec<route::Route>)> {
        let (page, _, _) = self.current_plan()?;
        let project = self.backend.document()?.project();
        let chosen = self
            .wb
            .floor_plan_circuit
            .filter(|&d| project.device(d).is_some());
        let routes = route::routes(project.page(page)?);
        match chosen {
            Some(circuit) => Some((page, circuit, routes)),
            None => {
                self.message(
                    Level::Warning,
                    "Choose a circuit in the Floor plan panel first (Draw > Floor plan)",
                );
                None
            }
        }
    }

    pub(super) fn set_floor_plan_drop(&mut self, metres: f64) {
        let Some((page, _, _)) = self.current_plan() else {
            return;
        };
        self.plan_edit(
            "Change cable allowance",
            vec![Command::SetProperty {
                target: page.into(),
                key: route::KEY_DROP.into(),
                value: Some(Value::Float(metres)),
            }],
        );
    }

    /// Writes each circuit's length to its farthest point on its breaker.
    pub(super) fn use_plan_lengths(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let commands: Vec<Command> = route::runs(project)
            .values()
            .filter_map(|run| {
                Some(Command::SetProperty {
                    target: run.circuit.into(),
                    key: route::KEY_CIRCUIT_LENGTH.into(),
                    value: Some(Value::Float(checks_length(project, run)?)),
                })
            })
            .collect();
        self.plan_edit("Use floor plan cable lengths", commands);
    }

    /// Adds the example board and floor plan and opens the plan.
    pub(super) fn add_example_floor_plan(&mut self) {
        let after = self.current_page;
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Add example floor plan", |tx| example::build(tx, after)) {
            Ok((page, changes)) => {
                self.changed_outside_canvas(&changes);
                self.show_page(page);
            }
            Err(e) => self.message(Level::Error, format!("Could not add the example: {e}")),
        }
    }

    /// Adds a breaker to the board drawing, on the page titled "Board"
    /// (made when there is none), and makes it the chosen circuit. The plan
    /// page stays in view.
    pub(super) fn add_circuit_breaker(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Add a circuit", board::add_breaker) {
            Ok((breaker, changes)) => {
                self.changed_outside_canvas(&changes);
                self.wb.floor_plan_circuit = Some(breaker);
                let tag = self
                    .backend
                    .document()
                    .and_then(|d| d.project().device(breaker))
                    .map(|d| d.tag.to_string());
                if let Some(tag) = tag {
                    let tag = tag.trim_start_matches('-');
                    self.message(
                        Level::Info,
                        format!("Added breaker {tag} on the Board page"),
                    );
                }
            }
            Err(e) => self.message(Level::Error, format!("Could not add a circuit: {e}")),
        }
    }

    /// Sets the cable of a circuit, on the breaker and its wires.
    pub(super) fn set_circuit_section(&mut self, circuit: DeviceId, mm2: Option<f64>) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        match doc.transact("Set cable size", |tx| cable::set_section(tx, circuit, mm2)) {
            Ok(((), changes)) => self.changed_outside_canvas(&changes),
            Err(e) => self.message(Level::Error, format!("Could not set the cable: {e}")),
        }
    }

    /// Asks where to save the circuit list and writes it.
    fn save_circuit_list(&mut self) {
        if let Some(path) = ask_csv_path("Save the circuit list", "circuit-list.csv") {
            self.save_circuit_list_to(&path);
        }
    }

    pub(super) fn save_circuit_list_to(&mut self, path: &std::path::Path) {
        self.write_list(path, list::circuit_list);
    }

    fn save_room_list(&mut self) {
        if let Some(path) = ask_csv_path("Save the room list", "room-list.csv") {
            self.write_list(&path, list::room_list);
        }
    }

    fn write_list(&mut self, path: &std::path::Path, list: fn(&novo_core::Project) -> String) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        // The byte order mark makes Excel read the accents as UTF-8.
        let text = format!("\u{feff}{}", list(project));
        match std::fs::write(path, text) {
            Ok(()) => self.message(Level::Info, format!("Saved {}", path.display())),
            Err(e) => self.message(
                Level::Error,
                format!("Could not save {}: {e}", path.display()),
            ),
        }
    }

    /// Adds a floor plan page after the shown one and opens it.
    pub(super) fn new_floor_plan_page(&mut self) {
        let after = self.current_page;
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let added = doc.transact("New floor plan page", |tx| {
            let (page, _) = novo_editor::pages::add_page(tx, after)?;
            tx.update::<novo_core::Page>(page, |p| p.title = "Floor plan".into())?;
            tx.set_property(
                page,
                plan::KEY_SCALE,
                Some(Value::Float(plan::DEFAULT_SCALE)),
            )?;
            Ok(page)
        });
        match added {
            Ok((page, changes)) => {
                self.changed_outside_canvas(&changes);
                self.show_page(page);
            }
            Err(e) => self.message(Level::Error, format!("Could not add the page: {e}")),
        }
    }

    /// Changes the scale of the shown plan page; its background drawing is
    /// scaled along, so the walls stay where the points are on them.
    pub(super) fn set_floor_plan_scale(&mut self, scale: f64) {
        let Some((page, old, background)) = self.current_plan() else {
            return;
        };
        let mut commands = vec![plan::set_scale(page, scale)];
        if let Some(shown) = background {
            commands.push(Command::SetProperty {
                target: page.into(),
                key: bg::KEY_SCALE.into(),
                value: Some(Value::Float(shown * old / scale)),
            });
        }
        self.plan_edit("Change floor plan scale", commands);
    }

    /// The shown plan page: id, scale, and its background's scale if it has
    /// a drawing.
    fn current_plan(&self) -> Option<(PageId, f64, Option<f64>)> {
        let id = self.current_page?;
        let page = self.backend.document()?.project().page(id)?;
        let scale = plan::scale_of(page)?;
        let background = bg::stored_text(&page.properties)
            .map(|_| super::background_panel::Placement::of(&page.properties).percent / 100.0);
        Some((id, scale, background))
    }

    pub(super) fn assign_points(&mut self, points: &[SymbolId], circuit: Option<DeviceId>) {
        let label = if circuit.is_some() {
            "Put points on circuit"
        } else {
            "Take points off circuit"
        };
        self.plan_edit(label, plan::assign(points, circuit));
    }

    fn plan_edit(&mut self, label: &str, commands: Vec<Command>) {
        if commands.is_empty() {
            return;
        }
        if let Some(Err(e)) = self.execute(Command::Batch {
            label: label.into(),
            commands,
        }) {
            self.message(Level::Error, format!("{label} failed: {e}"));
        }
    }

    /// Selects those of `points` that are on the shown page.
    fn select_points(&mut self, points: &[SymbolId]) {
        let Some(page) = self.current_page else {
            return;
        };
        let Some(doc) = self.backend.document() else {
            return;
        };
        let ids: Vec<AnyId> = points
            .iter()
            .filter(|&&s| doc.project().symbol(s).is_some_and(|s| s.page == page))
            .map(|&s| AnyId::Symbol(s))
            .collect();
        if ids.is_empty() {
            self.message(Level::Info, "Those points are on another floor plan page");
        }
        if let Some(view) = self.canvas.schematic() {
            view.select_ids(&ids);
        }
    }
}

/// The name of the chosen circuit; the new name when one is committed.
fn name_field(ui: &mut egui::Ui, circuit: DeviceId, name: &str) -> Option<String> {
    let id = ui.id().with(("floor_plan_name", circuit.raw()));
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| name.to_owned());
    let r = ui.add(
        egui::TextEdit::singleline(&mut text)
            .hint_text("Name, e.g. Kitchen sockets")
            .desired_width(f32::INFINITY),
    );
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if !super::inspector::lost_focus_once(ui, &r) {
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    (!escaped && text.trim() != name).then(|| text.trim().to_owned())
}

/// A list of standard values with "-" for not chosen; the pick, when one is
/// made.
fn pick(
    ui: &mut egui::Ui,
    id: &str,
    now: Option<f64>,
    values: &[f64],
    unit: &str,
) -> Option<Option<f64>> {
    let text = |v: Option<f64>| v.map_or_else(|| "-".to_owned(), |v| format!("{v} {unit}"));
    let mut picked = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(text(now))
        .width(64.0)
        .show_ui(ui, |ui| {
            for value in std::iter::once(None).chain(values.iter().copied().map(Some)) {
                if ui.selectable_label(value == now, text(value)).clicked() && value != now {
                    picked = Some(value);
                }
            }
        });
    picked
}

/// The voltage drop in the lengths table, flagged in words when over.
fn drop_cell(ui: &mut egui::Ui, cable: cable::Cable) {
    let Some(percent) = cable.drop_percent else {
        ui.label("-")
            .on_hover_text("Choose the breaker and the cable of the circuit");
        return;
    };
    let over = if cable.drop_too_high() { " high" } else { "" };
    ui.label(format!("{percent:.1} %{over}"))
        .on_hover_text(format!(
            "An estimate with the full breaker current to the farthest point. NEN 1010 525 allows {} % for the whole installation.",
            cable.limit_percent
        ));
}

/// The length the checks should be told for a circuit, to 0.1 m, when its
/// breaker does not already state it.
fn checks_length(project: &novo_core::Project, run: &route::Run) -> Option<f64> {
    let metres = (run.farthest_m? * 10.0).round() / 10.0;
    let stored = project
        .device(run.circuit)?
        .properties
        .get(route::KEY_CIRCUIT_LENGTH);
    (stored != Some(&Value::Float(metres))).then_some(metres)
}

fn metres(value: Option<f64>) -> String {
    value.map_or_else(|| "none".to_owned(), |m| format!("{m:.1} m"))
}

/// `F3 Kitchen`, or just the tag of a breaker without a description.
fn circuit_name(tag: &str, name: &str) -> String {
    format!("{} {name}", tag.trim_start_matches('-'))
        .trim_end()
        .to_owned()
}

/// `1 point without a circuit`, `3 points without a circuit`.
/// The name of a room, committed like a circuit's.
fn room_name(ui: &mut egui::Ui, index: usize, name: &str) -> Option<String> {
    let id = ui.make_persistent_id(("plan_room_name", index, name));
    let mut text = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| name.to_owned());
    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(200.0));
    if r.lost_focus() && text.trim() != name && !text.trim().is_empty() {
        ui.data_mut(|d| d.remove::<String>(id));
        return Some(text.trim().to_owned());
    }
    ui.data_mut(|d| d.insert_temp(id, text));
    None
}

fn ask_csv_path(title: &str, name: &str) -> Option<std::path::PathBuf> {
    crate::dialogs::FileDialog::new()
        .set_title(title)
        .set_file_name(name)
        .add_filter("CSV", &["csv"])
        .save_file()
}

/// What the selected points can be told: which of them switch each other,
/// and how high they are mounted.
fn selected_points(
    ui: &mut egui::Ui,
    project: &novo_core::Project,
    selected: &[SymbolId],
    ask: &mut Option<Ask>,
) {
    let unlink = switching::unlink(project, selected);
    if !unlink.is_empty() && ui.button("Remove letter").clicked() {
        *ask = Some(Ask::Edit("Remove switch letter", unlink));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Height above floor, mm");
        let mut heights = selected
            .iter()
            .map(|&s| project.symbol(s).and_then(switching::height_of));
        let first = heights.next().flatten();
        let same = heights.all(|h| h == first);
        let shown = first.filter(|_| same).unwrap_or(0.0);
        let mut value = shown;
        let r = ui.add(
            novo_theme::kit::NumberField::new(&mut value)
                .range(0.0..=5000.0)
                .decimals(0)
                .width(64.0),
        );
        if !same {
            ui.weak("differs");
        } else if first.is_none() {
            ui.weak("not set");
        }
        if novo_theme::kit::number_committed(ui, &r) && value != shown {
            let mm = (value > 0.0).then_some(value);
            *ask = Some(Ask::Edit(
                "Set mounting height",
                switching::set_height(selected, mm),
            ));
        }
    });
}

fn count(n: usize, what: &str) -> String {
    let (noun, rest) = what.split_once(' ').unwrap_or((what, ""));
    let plural = match n {
        1 => "",
        _ if noun.ends_with("ch") => "es",
        _ => "s",
    };
    format!("{n} {noun}{plural} {rest}").trim_end().to_owned()
}
