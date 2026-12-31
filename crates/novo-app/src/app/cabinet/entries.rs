//! Cable entries in the Cabinet (`docs/design/cable-entries.md`, slice E4): the Entries tab of
//! the right panel, the glands drawn on the plate, and the asks they raise. The model, the
//! gland table and the assignment come from `novo_layout::entries` and `entry_project`; this
//! file only turns them into rows and circles.
//!
//! Where the user finds it: Cabinet, the Cable entries row of the rail (or Ctrl K, "cable
//! entries"), then the Entries tab; click the plate edge to add a gland, drag it to move it.

use eframe::egui;
use novo_canvas::{Viewport, vec2};
use novo_core::{Project, Structure, StructureId};
use novo_layout::entries::{
    self, Assignment, CableNeed, Entry, GLANDS, Side, Size, Source, gland, gland_for,
};
use novo_layout::entry_project as ep;
use novo_layout::entry_space;

use super::{Ask, CabinetState};

/// The glands' state between frames.
#[derive(Default)]
pub(in crate::app) struct EntriesState {
    /// The entry picked in the list or on the plate.
    pub(in crate::app) selected: Option<String>,
    /// The entry under the pointer on the plate.
    pub(in crate::app) hover: Option<String>,
    /// An entry being dragged on the plate, with where it would land.
    pub(in crate::app) drag: Option<EntryDrag>,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct EntryDrag {
    pub(in crate::app) name: String,
    pub(in crate::app) at: (f64, f64),
}

/// Everything the tab and the plate drawing need, read from the project.
pub(in crate::app) struct EntriesView {
    pub(in crate::app) entries: Vec<Entry>,
    /// Properties of the structure that could not be read, as sentences.
    pub(in crate::app) unreadable: Vec<String>,
    pub(in crate::app) needs: Vec<CableNeed>,
    pub(in crate::app) assignment: Assignment,
    pub(in crate::app) plate: (f64, f64),
    /// One line per gland plate: how much of it the lock nuts take.
    pub(in crate::app) plate_lines: Vec<String>,
    /// Lock nuts over a plate edge and cables without room to bend.
    pub(in crate::app) room_problems: Vec<String>,
}

/// Room between the plate edge and a ring outside it, mm.
const EDGE_GAP_MM: f64 = 6.0;
/// Room between two rows of rings, mm: a lock nut is wider than its hole.
const ROW_GAP_MM: f64 = 14.0;

/// The cables that leave the enclosure as assignment sees them (the same facts routing uses).
pub(in crate::app) fn needs(project: &Project, structure: StructureId) -> Vec<CableNeed> {
    ep::leaving(project, structure)
        .into_iter()
        .filter_map(|(id, (x, y))| {
            novo_routing::entry::cable_need(project, id, novo_routing::Point::new(x, y))
        })
        .collect()
}

impl EntriesView {
    pub(in crate::app) fn of(project: &Project, structure: StructureId) -> Option<Self> {
        let plate = project.get::<Structure>(structure)?.plate?;
        let (entries, unreadable) = ep::read(project, structure);
        let needs = needs(project, structure);
        let assignment = entries::assign(&entries, &needs);
        let factor = match project
            .get::<Structure>(structure)?
            .properties
            .get(entry_space::BEND_FACTOR_KEY)
        {
            Some(novo_core::Value::Float(v)) if v.is_finite() && *v > 0.0 => *v,
            Some(novo_core::Value::Int(v)) if *v > 0 => *v as f64,
            _ => entry_space::BEND_FACTOR,
        };
        let (plate_lines, room_problems) = novo_layout::model::load(project, structure)
            .map_or_else(Default::default, |l| {
                entry_space::notes(&l, &needs, &assignment, factor)
            });
        Some(Self {
            plate_lines,
            room_problems,
            entries,
            unreadable,
            needs,
            assignment,
            plate: (plate.width, plate.height),
        })
    }

    /// Only the entries, for drawing while the tab is closed (no cables are looked up).
    pub(in crate::app) fn light(project: &Project, structure: StructureId) -> Option<Self> {
        let plate = project.get::<Structure>(structure)?.plate?;
        let (entries, unreadable) = ep::read(project, structure);
        (!entries.is_empty()).then(|| Self {
            plate_lines: Vec::new(),
            room_problems: Vec::new(),
            entries,
            unreadable,
            needs: Vec::new(),
            assignment: Assignment::default(),
            plate: (plate.width, plate.height),
        })
    }

    /// Where the ring of `e`, standing at `at` on the plate's edge, is drawn
    /// and picked. A gland is in a wall of the enclosure, not on the plate, so
    /// its ring stands just outside the edge; glands staggered in depth stand
    /// in rows further out. Roof and floor entries stay at their place.
    pub(in crate::app) fn ring_at(&self, e: &Entry, at: (f64, f64)) -> (f64, f64) {
        let side = match e.side {
            Side::Roof | Side::Floor => return at,
            // A drag may have taken the entry to another wall.
            _ if at != (e.x, e.y) => edge_point(self.plate, at.0, at.1).0,
            side => side,
        };
        let wall = || self.entries.iter().filter(|o| o.side == side);
        let mut rows: Vec<f64> = wall().filter_map(|o| o.depth_mm).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup();
        let row = e
            .depth_mm
            .and_then(|d| rows.iter().position(|r| *r >= d))
            .unwrap_or(0);
        let pitch = wall().map(|o| o.size.hole_mm()).fold(0.0, f64::max) + ROW_GAP_MM;
        let out = e.size.hole_mm() / 2.0 + EDGE_GAP_MM + row as f64 * pitch;
        match side {
            Side::Top => (at.0, at.1 - out),
            Side::Left => (at.0 - out, at.1),
            Side::Right => (at.0 + out, at.1),
            _ => (at.0, at.1 + out),
        }
    }

    /// The plate coordinates the rings reach, as (min, max) corners.
    pub(in crate::app) fn ring_bounds(&self) -> Option<((f64, f64), (f64, f64))> {
        self.entries
            .iter()
            .map(|e| {
                let (x, y) = self.ring_at(e, (e.x, e.y));
                let r = e.size.hole_mm() / 2.0 + EDGE_GAP_MM;
                ((x - r, y - r), (x + r, y + r))
            })
            .reduce(|(a, b), (c, d)| ((a.0.min(c.0), a.1.min(c.1)), (b.0.max(d.0), b.1.max(d.1))))
    }

    fn cables_of(&self, name: &str) -> Vec<&entries::Assigned> {
        self.assignment
            .assigned
            .iter()
            .filter(|a| a.entry == name)
            .collect()
    }
}

/// The point of the plate edge nearest to `(x, y)` and the wall it is on.
pub(in crate::app) fn edge_point(plate: (f64, f64), x: f64, y: f64) -> (Side, f64, f64) {
    let (w, h) = plate;
    let (x, y) = (x.clamp(0.0, w), y.clamp(0.0, h));
    let d = [
        (y, Side::Top),
        (h - y, Side::Bottom),
        (x, Side::Left),
        (w - x, Side::Right),
    ];
    let side = d
        .iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Side::Bottom, |d| d.1);
    match side {
        Side::Top => (side, x, 0.0),
        Side::Left => (side, 0.0, y),
        Side::Right => (side, w, y),
        _ => (Side::Bottom, x, h),
    }
}

/// Whether `(x, y)` is within `band` mm of the plate's outline, inside or out.
pub(in crate::app) fn near_edge(plate: (f64, f64), x: f64, y: f64, band: f64) -> bool {
    let (w, h) = plate;
    let inside_x = (-band..=w + band).contains(&x);
    let inside_y = (-band..=h + band).contains(&y);
    inside_x && inside_y && (x < band || y < band || w - x < band || h - y < band || x > w || y > h)
}

impl EntriesState {
    /// The entry as the finished drag leaves it: its wall and place from where it landed.
    pub(in crate::app) fn drag_result(
        &self,
        drag: &EntryDrag,
        data: &EntriesView,
    ) -> Option<Entry> {
        let now = self.drag.as_ref().unwrap_or(drag);
        let mut e = data.entries.iter().find(|e| e.name == drag.name)?.clone();
        let (side, x, y) = edge_point(data.plate, now.at.0, now.at.1);
        if (side, x, y) == (e.side, e.x, e.y) {
            return None;
        }
        e.side = side;
        e.x = x;
        e.y = y;
        Some(e)
    }
}

/// A new entry at a plate edge point: the smallest gland that takes the cable with the most
/// need of one that has no entry yet, else M25.
pub(in crate::app) fn new_entry(view: &EntriesView, x: f64, y: f64) -> Entry {
    let (side, x, y) = edge_point(view.plate, x, y);
    let od = view
        .needs
        .iter()
        .find(|n| view.assignment.entry_of(&n.tag).is_none())
        .and_then(|n| n.od_mm);
    let size = od
        .and_then(gland_for)
        .or_else(|| gland("M25"))
        .map_or(Size::Hole { dia_mm: 25.0 }, Size::Gland);
    Entry {
        name: ep::next_name(&view.entries),
        side,
        x: x.round(),
        y: y.round(),
        size,
        plate: None,
        depth_mm: None,
        part: None,
        shield: false,
        cables: Vec::new(),
    }
}

/// The entry whose marker is within `slack` mm of the plate point `(x, y)`.
pub(in crate::app) fn pick(view: &EntriesView, x: f64, y: f64, slack: f64) -> Option<String> {
    view.entries
        .iter()
        .map(|e| {
            let (ex, ey) = view.ring_at(e, (e.x, e.y));
            (e, ((ex - x).powi(2) + (ey - y).powi(2)).sqrt())
        })
        .filter(|(e, d)| *d <= e.size.hole_mm() / 2.0 + slack)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(e, _)| e.name.clone())
}

fn wall_label(s: Side) -> &'static str {
    match s {
        Side::Bottom => "Bottom",
        Side::Top => "Top",
        Side::Left => "Left",
        Side::Right => "Right",
        Side::Roof => "Roof",
        Side::Floor => "Floor",
    }
}

/// Draws every entry as a ring at its place on the plate, an EMC gland in the copper accent, the
/// dragged one where it would land. Returns the hover line for the entry under the pointer.
pub(in crate::app) fn draw(
    painter: &egui::Painter,
    rect: egui::Rect,
    view: &Viewport,
    data: &EntriesView,
    state: &EntriesState,
    palette: &novo_theme::Palette,
    pointer: Option<egui::Pos2>,
) -> Option<String> {
    let to_screen = |x: f64, y: f64| {
        let s = view.world_to_screen(vec2(x as f32, y as f32));
        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
    };
    let mut tip = None;
    for e in &data.entries {
        let at = state
            .drag
            .as_ref()
            .filter(|d| d.name == e.name)
            .map_or((e.x, e.y), |d| d.at);
        let (x, y) = data.ring_at(e, at);
        let c = to_screen(x, y);
        let r = (to_screen(x + e.size.hole_mm() / 2.0, y).x - c.x)
            .abs()
            .max(5.0);
        let on = state.selected.as_deref() == Some(e.name.as_str());
        let colour = if e.shield {
            palette.accent
        } else {
            palette.info
        };
        let who = data.cables_of(&e.name);
        painter.circle_filled(c, r, colour.gamma_multiply(if on { 0.35 } else { 0.18 }));
        painter.circle_stroke(c, r, egui::Stroke::new(if on { 2.5 } else { 1.5 }, colour));
        painter.circle_stroke(
            c,
            r * 0.45,
            egui::Stroke::new(1.0, colour.gamma_multiply(0.7)),
        );
        let label = if who.is_empty() {
            e.name.clone()
        } else {
            format!("{} ({})", e.name, who.len())
        };
        // Where the gland sits along the wall.
        painter.line_segment(
            [to_screen(at.0, at.1), c],
            egui::Stroke::new(1.0, colour.gamma_multiply(0.5)),
        );
        let below = y > data.plate.1 / 2.0 && e.side != Side::Top;
        painter.text(
            egui::pos2(c.x, if below { c.y + r + 2.0 } else { c.y - r - 2.0 }),
            if below {
                egui::Align2::CENTER_TOP
            } else {
                egui::Align2::CENTER_BOTTOM
            },
            label,
            egui::FontId::proportional(10.0),
            palette.text_tertiary,
        );
        if pointer.is_some_and(|p| p.distance(c) <= r + 3.0) {
            tip = Some(entry_hover(e, &who));
        }
    }
    tip
}

fn entry_hover(e: &Entry, who: &[&entries::Assigned]) -> String {
    let cables = if who.is_empty() {
        "no cable".to_owned()
    } else {
        who.iter()
            .map(|a| {
                if a.source == Source::Proposed {
                    format!("{} (proposed)", a.cable)
                } else {
                    a.cable.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "Entry {}: {} on the {}, {}{}. {}. Drag to move.",
        e.name,
        ep::size_label(e.size),
        wall_label(e.side).to_lowercase(),
        format_args!("hole {:.1} mm", e.size.hole_mm()),
        if e.shield { ", EMC gland" } else { "" },
        cables
    )
}

const HELP: &str = "Cable entries: the glands and holes where cables leave the enclosure. Click the plate edge to add one, drag a ring to move it, pick a gland size from the table (typical values; a part with its own range overrides them). A cable takes the entry you give it; until you do, the proposal is used and marked. Diameters from the cores are estimates; a cable part with an outer diameter makes them exact.";

/// The tab's body: the list of entries, the cables with their entry, and the three buttons.
pub(in crate::app) fn tab_body(
    ui: &mut egui::Ui,
    data: &EntriesView,
    state: &mut EntriesState,
    structure: StructureId,
) -> Option<Ask> {
    let mut ask = None;
    ui.horizontal(|ui| {
        crate::app::window_help::mark(ui, HELP);
        if ui
            .button("Add")
            .on_hover_text("A new gland at the bottom middle of the plate")
            .clicked()
        {
            let at = new_entry(data, data.plate.0 / 2.0, data.plate.1);
            state.selected = Some(at.name.clone());
            ask = Some(Ask::EntrySet(structure, at));
        }
        if ui
            .button("Propose entries")
            .on_hover_text("One gland per cable that has none, along the bottom edge")
            .clicked()
        {
            ask = Some(Ask::EntryPropose(structure));
        }
        if ui
            .button("Assign cables")
            .on_hover_text("Write the proposed entry of every cable into the entries")
            .clicked()
        {
            ask = Some(Ask::EntryAssign(structure));
        }
    });
    for p in &data.unreadable {
        ui.colored_label(crate::theme::ui_palette().warning, p);
    }
    ui.add_space(4.0);
    if data.entries.is_empty() {
        ui.weak("No entries");
    }
    for e in &data.entries {
        if let Some(a) = entry_row(ui, data, state, structure, e) {
            ask = Some(a);
        }
    }
    for line in &data.plate_lines {
        ui.weak(line);
    }
    for p in &data.room_problems {
        ui.colored_label(crate::theme::ui_palette().warning, p);
    }
    ui.add_space(8.0);
    ui.separator();
    ui.strong("Cables");
    if data.needs.is_empty() {
        ui.weak("No cable leaves this enclosure");
    }
    for n in &data.needs {
        if let Some(a) = cable_row(ui, data, structure, n) {
            ask = Some(a);
        }
    }
    ask
}

fn entry_row(
    ui: &mut egui::Ui,
    data: &EntriesView,
    state: &mut EntriesState,
    structure: StructureId,
    e: &Entry,
) -> Option<Ask> {
    let mut ask = None;
    let mut edited = e.clone();
    let on = state.selected.as_deref() == Some(e.name.as_str());
    egui::Frame::group(ui.style())
        .fill(if on {
            ui.visuals().selection.bg_fill.gamma_multiply(0.25)
        } else {
            egui::Color32::TRANSPARENT
        })
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(on, egui::RichText::new(&e.name).strong())
                    .clicked()
                {
                    state.selected = Some(e.name.clone());
                }
                let walls: Vec<(Side, &str)> =
                    Side::ALL.iter().map(|w| (*w, wall_label(*w))).collect();
                novo_theme::kit::dropdown_of_sized(
                    ui,
                    ("entry_wall", &e.name),
                    &mut edited.side,
                    &walls,
                    90.0,
                );
                let mut sizes: Vec<(String, String)> = GLANDS
                    .iter()
                    .map(|g| {
                        (
                            g.name.to_owned(),
                            format!("{}  {}-{} mm", g.name, g.min_od_mm, g.max_od_mm),
                        )
                    })
                    .collect();
                let mut size_now = ep::size_label(e.size);
                if matches!(e.size, Size::Hole { .. }) {
                    sizes.insert(0, (size_now.clone(), size_now.clone()));
                }
                if novo_theme::kit::dropdown_of_sized(
                    ui,
                    ("entry_size", &e.name),
                    &mut size_now,
                    &sizes,
                    120.0,
                ) && let Some(g) = gland(&size_now)
                {
                    edited.size = Size::Gland(g);
                }
                ui.checkbox(&mut edited.shield, "EMC")
                    .on_hover_text("An EMC gland: 360 degree contact with the cable shield");
                if novo_theme::widgets::icon_button(ui, novo_theme::icons::X, "Remove this entry")
                    .clicked()
                {
                    ask = Some(Ask::EntryRemove(structure, e.name.clone()));
                }
            });
            ui.horizontal(|ui| {
                for (axis, value, max) in [("x", e.x, data.plate.0), ("y", e.y, data.plate.1)] {
                    let id = egui::Id::new(("entry_pos", &e.name, axis));
                    let mut v = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(value);
                    ui.label(axis);
                    let r = ui.add(
                        novo_theme::kit::NumberField::new(&mut v)
                            .unit("mm")
                            .range(0.0..=max)
                            .decimals(0)
                            .width(80.0),
                    );
                    if r.changed() {
                        ui.data_mut(|d| d.insert_temp(id, v));
                    }
                    if novo_theme::kit::number_committed(ui, &r)
                        && ui.data(|d| d.get_temp::<f64>(id)).is_some()
                    {
                        ui.data_mut(|d| d.remove_temp::<f64>(id));
                        if axis == "x" {
                            edited.x = v;
                        } else {
                            edited.y = v;
                        }
                    }
                }
                if !matches!(e.side, Side::Bottom | Side::Top) {
                    let id = egui::Id::new(("entry_depth", &e.name));
                    let mut v = ui
                        .data(|d| d.get_temp::<f64>(id))
                        .unwrap_or(e.depth_mm.unwrap_or(data.plate.1 / 2.0));
                    ui.label("depth");
                    let r = ui.add(
                        novo_theme::kit::NumberField::new(&mut v)
                            .unit("mm")
                            .range(0.0..=5000.0)
                            .decimals(0)
                            .width(80.0),
                    );
                    if r.changed() {
                        ui.data_mut(|d| d.insert_temp(id, v));
                    }
                    if novo_theme::kit::number_committed(ui, &r)
                        && ui.data(|d| d.get_temp::<f64>(id)).is_some()
                    {
                        ui.data_mut(|d| d.remove_temp::<f64>(id));
                        edited.depth_mm = Some(v);
                    }
                }
            });
            let who = data.cables_of(&e.name);
            if who.is_empty() {
                ui.weak("no cable");
            } else {
                ui.weak(
                    who.iter()
                        .map(|a| {
                            if a.source == Source::Proposed {
                                format!("{}*", a.cable)
                            } else {
                                a.cable.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("  "),
                );
            }
        });
    if ask.is_none() && edited != *e {
        ask = Some(Ask::EntrySet(structure, edited));
    }
    ask
}

fn cable_row(
    ui: &mut egui::Ui,
    data: &EntriesView,
    structure: StructureId,
    n: &CableNeed,
) -> Option<Ask> {
    let mut ask = None;
    let current = data.assignment.entry_of(&n.tag);
    let pal = crate::theme::ui_palette();
    ui.horizontal_wrapped(|ui| {
        ui.label(&n.tag);
        match n.od_mm {
            Some(od) => {
                let text = format!("{}{od:.1} mm", if n.od_estimated { "\u{2248} " } else { "" });
                let r = ui.weak(text);
                if n.od_estimated {
                    r.on_hover_text("Estimated from the cores; a cable part with an outer diameter makes it exact");
                }
            }
            None => {
                ui.colored_label(pal.warning, "no diameter");
            }
        }
        if n.shielded {
            ui.weak("shield");
        }
        let text = match current {
            Some(a) if a.source == Source::Proposed => format!("{} (proposed)", a.entry),
            Some(a) => a.entry.clone(),
            None => "none".to_owned(),
        };
        let mut choices: Vec<(Option<String>, String)> = vec![(
            None,
            match current {
                Some(a) if a.source == Source::Proposed => text.clone(),
                _ => "Back to proposal".to_owned(),
            },
        )];
        choices.extend(
            data.entries
                .iter()
                .map(|e| (Some(e.name.clone()), e.name.clone())),
        );
        let mut chosen = current
            .filter(|a| a.source == Source::Explicit)
            .map(|a| a.entry.clone());
        if novo_theme::kit::dropdown_of_sized(
            ui,
            ("entry_of_cable", &n.tag),
            &mut chosen,
            &choices,
            130.0,
        ) {
            ask = Some(Ask::EntryMoveCable(structure, n.tag.clone(), chosen));
        }
    });
    for p in data.assignment.problems.iter().filter(|p| p.cable == n.tag) {
        ui.colored_label(pal.warning, &p.text);
    }
    ask
}

/// What a click means to the cable entries: a ring is picked, and by the plate
/// edge a new entry goes in. Anywhere else the click is the plate's own.
enum EntryClick {
    Ring(String),
    Edge,
}

fn entry_click(data: &EntriesView, x: f64, y: f64, slack: f64, zoom: f64) -> Option<EntryClick> {
    if let Some(name) = pick(data, x, y, slack) {
        Some(EntryClick::Ring(name))
    } else {
        near_edge(data.plate, x, y, 22.0 / zoom).then_some(EntryClick::Edge)
    }
}

/// The plate point, zoom and ring slack of a primary click on the canvas.
fn clicked_at(cabinet: &CabinetState, response: &egui::Response) -> Option<(f64, f64, f64, f64)> {
    if !response.clicked_by(egui::PointerButton::Primary) {
        return None;
    }
    let p = response.interact_pointer_pos()?;
    let view = cabinet.view.viewport;
    let w = view.screen_to_world(vec2(p.x - response.rect.min.x, p.y - response.rect.min.y));
    let zoom = f64::from(view.zoom.max(0.01));
    let slack = 6.0 / zoom * f64::from(cabinet.view.touch_scale());
    Some((f64::from(w.x), f64::from(w.y), slack, zoom))
}

/// Whether this frame's click is the open Entries tab's, so it picks nothing else.
pub(in crate::app) fn takes_click(
    cabinet: &CabinetState,
    response: &egui::Response,
    project: &Project,
    structure: StructureId,
) -> bool {
    cabinet.entries_open
        && clicked_at(cabinet, response).is_some_and(|(x, y, slack, zoom)| {
            EntriesView::of(project, structure)
                .is_some_and(|data| entry_click(&data, x, y, slack, zoom).is_some())
        })
}

/// The glands on the plate: drawn always when the enclosure has entries; with the Entries tab
/// open a click on the plate edge adds one, a click on a ring picks it and a drag moves it
/// (one undo step when the button is let go).
pub(in crate::app) fn plate(
    cabinet: &mut CabinetState,
    ui: &egui::Ui,
    response: &egui::Response,
    project: &Project,
    structure: StructureId,
) -> Option<Ask> {
    let open = cabinet.entries_open;
    let data = if open {
        EntriesView::of(project, structure)
    } else {
        EntriesView::light(project, structure)
    }?;
    let rect = response.rect;
    let view = cabinet.view.viewport;
    let pointer = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|_| response.hovered());
    let tip = draw(
        &ui.painter_at(rect),
        rect,
        &view,
        &data,
        &cabinet.entries,
        novo_theme::Palette::of(ui),
        pointer,
    );
    if let Some(tip) = tip {
        response.clone().on_hover_text(tip);
    }
    if !open {
        return None;
    }
    let zoom = f64::from(view.zoom.max(0.01));
    let world = |p: egui::Pos2| {
        let w = view.screen_to_world(vec2(p.x - rect.min.x, p.y - rect.min.y));
        (f64::from(w.x), f64::from(w.y))
    };
    let slack = 6.0 / zoom * f64::from(cabinet.view.touch_scale());
    let mut ask = None;
    cabinet.entries.hover = pointer.and_then(|p| {
        let (x, y) = world(p);
        pick(&data, x, y, slack)
    });
    if cabinet.entries.hover.is_some() {
        ui.ctx().set_cursor_icon(if cabinet.entries.drag.is_some() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::Grab
        });
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
    {
        let (x, y) = world(press);
        if let Some(name) = pick(&data, x, y, slack) {
            cabinet.entries.selected = Some(name.clone());
            cabinet.entries.drag = Some(EntryDrag { name, at: (x, y) });
        }
    }
    if let Some(drag) = cabinet.entries.drag.clone() {
        if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
            let (x, y) = world(p);
            let (_, ex, ey) = edge_point(data.plate, x, y);
            cabinet.entries.drag = Some(EntryDrag {
                name: drag.name.clone(),
                at: (ex.round(), ey.round()),
            });
        }
        if response.drag_stopped() {
            let landed = cabinet.entries.drag_result(&drag, &data);
            cabinet.entries.drag = None;
            if let Some(now) = landed {
                ask = Some(Ask::EntrySet(structure, now));
            }
        }
    } else if let Some((x, y, slack, zoom)) = clicked_at(cabinet, response) {
        match entry_click(&data, x, y, slack, zoom) {
            Some(EntryClick::Ring(name)) => cabinet.entries.selected = Some(name),
            Some(EntryClick::Edge) => {
                let e = new_entry(&data, x, y);
                cabinet.entries.selected = Some(e.name.clone());
                ask = Some(Ask::EntrySet(structure, e));
            }
            None => {}
        }
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> EntriesView {
        EntriesView {
            plate_lines: Vec::new(),
            room_problems: Vec::new(),
            entries: vec![Entry::parse("e1", "bottom 300 800 M25").unwrap()],
            unreadable: vec![],
            needs: vec![],
            assignment: Assignment::default(),
            plate: (600.0, 800.0),
        }
    }

    #[test]
    fn a_click_inside_the_plate_snaps_to_the_nearest_wall() {
        assert_eq!(
            edge_point((600.0, 800.0), 300.0, 790.0),
            (Side::Bottom, 300.0, 800.0)
        );
        assert_eq!(
            edge_point((600.0, 800.0), 10.0, 400.0),
            (Side::Left, 0.0, 400.0)
        );
        assert_eq!(
            edge_point((600.0, 800.0), 590.0, 400.0),
            (Side::Right, 600.0, 400.0)
        );
        assert_eq!(
            edge_point((600.0, 800.0), 300.0, 5.0),
            (Side::Top, 300.0, 0.0)
        );
        assert_eq!(edge_point((600.0, 800.0), -50.0, 900.0).0, Side::Bottom);
    }

    #[test]
    fn a_new_entry_gets_a_free_name_and_a_gland() {
        let v = view();
        let e = new_entry(&v, 100.0, 790.0);
        assert_eq!(e.name, "e2");
        assert_eq!((e.side, e.x, e.y), (Side::Bottom, 100.0, 800.0));
        assert!(matches!(e.size, Size::Gland(_)));
    }

    #[test]
    fn the_ring_under_the_pointer_is_picked() {
        let v = view();
        let (x, y) = v.ring_at(&v.entries[0], (v.entries[0].x, v.entries[0].y));
        assert!(y > v.plate.1, "a bottom entry is drawn below the plate");
        assert_eq!(pick(&v, x + 5.0, y, 4.0).as_deref(), Some("e1"));
        // Not on the edge itself any more: that is where the ducts and terminals are.
        assert_eq!(pick(&v, x, v.plate.1 - 5.0, 4.0), None);
        assert_eq!(pick(&v, 100.0, 795.0, 4.0), None);
    }
}
