//! The Cabinet canvas (Ctrl+2): a panel's mounting plate, rails and placed
//! devices, drawn by novo-canvas from the layout novo-layout reads out of the
//! model. `Place all` previews a plan on the canvas; Enter accepts it as one
//! undo step, Escape drops it (docs/design/cabinet-layout.md).

use eframe::egui;
use novo_canvas::cabinet::{
    BoxState, BoxView, CabinetScene, CabinetView, DuctView, PlateView, RailView, view_bounds,
};
use novo_canvas::widget::CanvasView;
use novo_canvas::{Vec2, vec2};
use novo_core::{AnyId, Command, Device, DeviceId, DeviceTag, MountingPlate, Project, StructureId};
use novo_layout::model::{
    apply_plan, candidates, load, place_device, rotate_device, set_enclosure, set_plate,
    unplace_device,
};
use novo_layout::model::{panel_enclosure, panel_of, panel_structure};
use novo_layout::plan::Plan;
use novo_layout::state::CabinetLayout;
use novo_layout::surfaces::MAIN_PLATE;

use self::bar::{self as cabinet_bar, Foldable};
use self::door::DoorState;
use self::inspector as cabinet_inspector;
use self::routes as cabinet_routes;
use self::rules as cabinet_rules;
use super::{Level, NovoApp};
use crate::theme;

pub(in crate::app) mod arrange;
pub(in crate::app) mod bar;
pub(in crate::app) mod busbar_card;
pub(in crate::app) mod door;
pub(in crate::app) mod entries;
pub(in crate::app) mod flags;
pub(in crate::app) mod group;
pub(in crate::app) mod heat_panel;
pub(in crate::app) mod hinge_loops;
pub(in crate::app) mod inspector;
pub(in crate::app) mod layouts;
pub(in crate::app) mod maker_plate;
pub(in crate::app) mod menu;
pub(in crate::app) mod openings;
pub(in crate::app) mod overflow;
pub(in crate::app) mod panel;
pub(in crate::app) mod rail_ends;
pub(in crate::app) mod rails;
#[allow(dead_code)] // called from cabinet_show once the duct drawing PR is in
pub(in crate::app) mod routes;
pub(in crate::app) mod rules;
pub(in crate::app) mod rules_panel;
pub(in crate::app) mod side_tabs;
pub(in crate::app) mod surface_move;
pub(in crate::app) mod surface_size;
pub(in crate::app) mod surfaces;
use novo_theme::icons;

/// The plate a new cabinet gets, in millimetres: a common 600 x 800 panel.
const DEFAULT_PLATE: MountingPlate = MountingPlate {
    width: 600.0,
    height: 800.0,
    margin: 10.0,
};

/// The most cabinets Place all adds for one project in one go.
const MAX_OVERFLOW_CABINETS: usize = 20;

/// Whether a panel with `left` devices left out and `count` placed is the one
/// to show after All panels, over the best so far (`(left, count)`): a panel
/// with devices left out wins over one without, and among panels of the same
/// kind the first with the most placed devices wins.
pub(super) fn lands_before(best: Option<(bool, usize)>, left: bool, count: usize) -> bool {
    match best {
        None => true,
        Some((best_left, _)) if left != best_left => left,
        Some((true, _)) => false,
        Some((false, best_count)) => count > best_count,
    }
}

/// What the plate Place all would need was worked out for: the panel, its
/// plate, how many devices are placed and not, and the rules.
type FitKey = (
    StructureId,
    [u64; 3],
    usize,
    usize,
    novo_layout::rules::RuleSet,
);

pub(super) struct CabinetState {
    pub(super) view: CanvasView,
    pub(super) scene: CabinetScene,
    /// The panel shown, by its location (`+CAB1`).
    pub(super) location: Option<DeviceTag>,
    /// A `Place all` plan waiting for Enter.
    pub(super) preview: Option<Plan>,
    /// The part of that plan for other surfaces (the door, a side wall):
    /// devices the surface rules send there, stored together with it.
    pub(super) surface_preview: Vec<(String, Plan)>,
    /// The plate that would hold every device, kept until its key changes.
    /// Plate that holds everything, and how many devices the plan leaves out
    /// on the current plate.
    fit: Option<(FitKey, Option<MountingPlate>, usize)>,
    /// What the last All panels did, shown as a banner until closed: a toast
    /// fades, and the status bar is easy to miss after a one-click action.
    pub(super) result: Option<(String, bool)>,
    /// Set by the project tree's "Place all" on the Not-on-the-plate folder: the next
    /// frame of the panel runs Place all as if its button was clicked.
    pub(super) place_all_next: bool,
    /// The panel the drawing was last fitted to.
    /// The surface the view was last fitted to.
    fitted_surface: (Option<String>, u8),
    fitted: Option<DeviceTag>,
    /// The canvas size, zoom and centre right after the last fit: while the view is still exactly
    /// that and the canvas changes size (the Learn card or a panel opens), the plate is fitted again,
    /// so its bottom row is not cut off (RW-07).
    fit_state: Option<(novo_canvas::Vec2, f32, novo_canvas::Vec2)>,
    /// A placed device being dragged, with where it would land.
    drag: Option<Drag>,
    /// An unplaced device being dragged over the plate, with the snapped
    /// top left it would land on: drawn as the landing box.
    pub(super) ghost: Option<(u64, f64, f64)>,
    /// Keys the shell left for the Cabinet this frame (`edit.rotate`,
    /// `edit.delete`).
    pub(super) keys: Vec<String>,
    /// The door and depth panel: its form and the model value it follows.
    pub(super) door: DoorState,
    /// Text buffers of the inspector's panel-data section.
    pub(super) panel_fields: self::panel::PanelFields,
    /// The table face (Ctrl+T) is shown instead of the plate.
    pub(super) table: bool,
    /// The Unplaced list beside the plate is folded to a thin strip.
    pub(super) unplaced_folded: bool,
    /// The plate card of the inspector is shown with nothing selected.
    pub(super) plate_card: bool,
    /// The plate selection of the last frame, to tell a new pick (lesson signal
    /// `cabinet_device_picked`) from a selection that was already there.
    pub(super) last_picked: Vec<u64>,
    /// How many devices stood on the plate last frame (for `cabinet_unplaced`).
    pub(super) last_placed: Option<usize>,
    /// How many `DevicesTooClose` problems stood last frame (for `cabinet_spacing_warned`).
    pub(super) last_close: usize,
    /// A device went back to the Unplaced list; the signal goes out next frame.
    pub(super) went_back: bool,
    /// Mounting plate parts of the user's catalog, for the plate card.
    pub(super) maker_plates: self::maker_plate::MakerPlates,
    /// The surface picked in the header (`None` is the mounting plate) and
    /// the picker asked to open by `cabinet.surface`.
    pub(super) surface: Option<String>,
    pub(super) surface_open: bool,
    /// The id of the picker's popup, as egui's combo box keys it.
    pub(super) surface_popup: Option<egui::Id>,
    /// Every wire's route is drawn over the plate, with the route table
    /// beside it (Route all).
    pub(super) routes: bool,
    /// The tab of the right panel that was open last frame (see `side_tabs`).
    pub(super) side_prev: Option<side_tabs::SideTab>,
    /// The wire clicked on the plate while the routes show (its run stays highlighted).
    pub(super) picked_wire: Option<u64>,
    /// Where the plate was drawn this frame.
    pub(super) canvas_rect: Option<egui::Rect>,
    /// What the plate drew last frame, as text for the scene dump: every wire's hover line,
    /// the one under the pointer and the picked one.
    pub(super) wires_seen: (Vec<String>, Option<String>, Option<String>),
    /// How many drawn wires got their colour from the model's potential, from a guess at
    /// their pin names, or from nothing (scene dump).
    pub(super) wire_basis: String,
    routes_cache: cabinet_routes::OverlayCache,
    /// The EMC view over the plate (the same picture as in 3D).
    pub(super) emc: super::emc::view::EmcState,
    /// The place rules, why `Place all` chose what it did, and the cut list.
    pub(super) rules: cabinet_rules::RulesState,
    /// The Heat view over the plate.
    pub(super) heat: super::heat::HeatState,
    /// What the Heat panel over the plate keeps between frames.
    heat_panel: self::heat_panel::Cache,
    /// The list for adding, moving, resizing and deleting rails and ducts.
    pub(super) rails: self::rails::RailsState,
    /// The Entries tab of the right panel is open, and what it holds between frames.
    pub(super) entries_open: bool,
    /// Compare layouts, while its window is open.
    pub(super) layouts: Option<layouts::Comparison>,
    /// Compare layouts was asked for; answered once the Cabinet has drawn its plate.
    pub(super) layouts_asked: bool,
    pub(super) entries: self::entries::EntriesState,
    /// The right-click menu of the plate, while open.
    pub(super) menu: Option<self::menu::PlateMenu>,
    /// The menu was open at the last press: that click only closes it.
    press_closes_menu: bool,
    /// Where the plate canvas was drawn last frame (for tests and menus).
    pub(super) plate_rect: Option<egui::Rect>,
    /// New holes marked briefly after an edit drills them.
    drill_cue: super::drill_cue::DrillCue,
}

/// A placed device being dragged across the plate.
#[derive(Clone)]
struct Drag {
    id: u64,
    /// The selected devices carried along, with where each started (empty:
    /// only this one moves).
    group: Vec<(u64, f64, f64)>,
    /// The cursor's offset from the footprint's top left, in mm.
    grab: Vec2,
    /// The snapped top left it would land on.
    at: (f64, f64),
}

impl CabinetState {
    /// The next frame fits the plate again.
    pub(super) fn forget_fit(&mut self) {
        self.fitted = None;
        self.fit_state = None;
    }

    /// The theme changed: the plate view and scene take the new colours
    /// (the scene is filled again every frame).
    pub(super) fn restyle(&mut self) {
        self.view.style = theme::canvas_style();
        self.scene = CabinetScene::new(theme::cabinet_style());
    }

    /// The smallest text on screen, in points (Preferences).
    pub(super) fn set_text_floor(&mut self, px: f32) {
        self.view.min_text_px = px;
    }

    pub(super) fn new() -> Self {
        let mut view = CanvasView::new();
        view.style = theme::canvas_style();
        // Showing a device (a click on a problem row) pans to it but never zooms the plate in
        // past what the person has: a plate is a few hundred millimetres and the drawing's
        // readable zoom fills the screen with two boxes (PC2-264).
        view.reveal_zoom = 0.0;
        view.grid.spacing = novo_layout::state::DEFAULT_GRID_MM as f32;
        view.grid.visible = false;
        Self {
            view,
            scene: CabinetScene::new(theme::cabinet_style()),
            location: None,
            preview: None,
            surface_preview: Vec::new(),
            fit: None,
            result: None,
            place_all_next: false,
            fitted_surface: (None, 0),
            fitted: None,
            fit_state: None,
            drag: None,
            ghost: None,
            keys: Vec::new(),
            door: DoorState::default(),
            panel_fields: Default::default(),
            table: false,
            unplaced_folded: false,
            plate_card: false,
            last_picked: Vec::new(),
            last_placed: None,
            last_close: 0,
            went_back: false,
            maker_plates: Default::default(),
            surface: None,
            surface_open: false,
            surface_popup: None,
            routes: false,
            side_prev: None,
            picked_wire: None,
            canvas_rect: None,
            wires_seen: Default::default(),
            wire_basis: String::new(),
            routes_cache: Default::default(),
            emc: Default::default(),
            rules: cabinet_rules::RulesState::new(),
            heat: super::heat::HeatState::new(),
            heat_panel: Default::default(),
            rails: Default::default(),
            entries_open: false,
            layouts: None,
            layouts_asked: false,
            entries: Default::default(),
            menu: None,
            press_closes_menu: false,
            plate_rect: None,
            drill_cue: Default::default(),
        }
    }
}

/// How far a press on the plate must have moved, in points, before it is a drag (egui's own is about
/// 6, more than 5 mm on a full plate); a click with a little jitter stays a click.
const SHORT_DRAG_POINTS: f32 = 2.0;

/// Whether a press at `press` that is now at `now` has become a drag.
pub(super) fn moved_enough_to_drag(press: egui::Pos2, now: egui::Pos2) -> bool {
    press.distance(now) >= SHORT_DRAG_POINTS
}

/// Where a device with its top left at `at` lands: snapped onto a DIN rail
/// when its centre is near the rail's line (the rail runs through the middle
/// of the device) and it is over the rail's run, lined up with a neighbour or
/// the end of the rail; else where it is.
pub(super) fn rail_landing(
    layout: &CabinetLayout,
    device: u64,
    size: (f64, f64),
    at: (f64, f64),
) -> (f64, f64) {
    let usable = layout.plate.usable();
    novo_layout::mount::snap_to_rail_extending(
        &layout.rails,
        &layout.placements,
        device,
        size,
        at,
        novo_layout::mount::SNAP_GAP_MM,
        Some((usable.x + usable.w, usable.y + usable.h)),
    )
    .map_or(at, |m| m.at)
}

/// What the header strip asked for this frame.
pub(super) enum Ask {
    Panel(DeviceTag),
    CreateCabinet(DeviceTag),
    /// The Pages > New > Cabinet form, from the empty state.
    NewCabinetForm,
    SetPlate(StructureId),
    /// Set the plate to new dimensions from the inspector.
    SetPlateSize(StructureId, MountingPlate),
    /// Move the devices that do not fit to a new cabinet with the same plate
    /// and enclosure.
    MoveToNewCabinet(StructureId),
    /// Store the wall thickness of the enclosure, mm (heat needs it).
    SetWall(f64),
    /// "Use this enclosure" from Size the enclosure: plate, inside size and
    /// wall in one undo step.
    UseEnclosure(MountingPlate, novo_layout::enclosure::Enclosure, f64),
    /// Use a maker's mounting plate part: its size and its factory holes.
    UsePlatePart(StructureId, self::maker_plate::PlateChoice),
    PlaceAll,
    /// An arrange tool (`cabinet.arrange_*`) on these devices (none: all).
    AutoArrange(&'static str, Vec<u64>),
    /// Set a plate where a panel has none or too small a one, and place every
    /// device of every panel, as one undo step.
    PlaceEveryPanel,
    /// Export the plate drawing PDF of the shown enclosure.
    ExportPlate,
    ExportPlateDxf,
    /// Export the hand drilling plan (A4, for the bench) of the shown enclosure.
    ExportDrillPlan,
    Accept,
    Cancel,
    ToggleTable,
    TogglePlateCard,
    /// The inspector's close button: no plate card, nothing selected.
    CloseInspector,
    ToggleRoutes,
    ToggleEmc,
    ExportWireCut,
    /// Set a wire production rule of the project (`None` back to its default).
    SetWireRule(&'static str, Option<f64>),
    /// Set or clear the cabinet entry point of a plate (mm, plate coordinates).
    SetEntryPoint(StructureId, Option<(f64, f64)>),
    /// Put a section in a cabinet row (name, place) with the side-wall passage height, or take it out.
    SetRow(StructureId, Option<(String, i64)>, Option<f64>),
    /// Set or clear the stated wire length outside the entry (mm).
    SetEntryOutside(StructureId, Option<f64>),
    /// Set or clear the wall the gland is in (the way out is drawn through it).
    SetEntryWall(StructureId, Option<novo_routing::entry::Wall>),
    /// Cable entries (Entries tab): add or change one, take one away, put the proposed
    /// entries in, write the proposed assignment, give a cable an entry (`None`: the proposal).
    EntrySet(StructureId, novo_layout::entries::Entry),
    EntryRemove(StructureId, String),
    EntryPropose(StructureId),
    EntryAssign(StructureId),
    EntryMoveCable(StructureId, String, Option<String>),
    /// Hinge loops (Entries tab): change what one carries, take one away, add one for a class.
    HingeLoopSet(StructureId, novo_layout::openings::Opening),
    HingeLoopRemove(StructureId, String),
    HingeLoopAdd(StructureId, novo_emc::EmcClass),
    ExportWireProduction,
    OpenBench,
    /// The chips' fixes: the same windows, with the next step said.
    SizeWires,
    DetectPins,
    ExportWiringDxf(StructureId),
    /// Select a placed device (from the problems list), on the plate.
    Select(u64),
    /// Place or move a device with its top left at `(x, y)` mm.
    Drop(u64, f64, f64),
    /// Move several devices together to these top lefts: one undo step.
    MoveGroup(Vec<(u64, f64, f64)>),
    /// Align or spread the selected devices.
    Arrange(crate::app::view3d::align::Op),
    Rotate(Vec<u64>),
    Remove(Vec<u64>),
    SetEnclosure(novo_layout::enclosure::Enclosure),
    /// Set a panel-building value (power loss, mounting, clearance) of a device.
    SetPanelValue(self::panel::PanelEdit),
    /// Put a placed device on another surface of the cabinet (plate, door, ...).
    SetSurface(u64, String),
    /// Say where a device is mounted: the cabinet, its door or the field.
    SetSite(u64, novo_layout::site::Site),
    /// The size of a surface other than the plate (`None`: planning values).
    SetSurfaceSize(
        StructureId,
        String,
        Option<novo_layout::surfaces::SurfaceSize>,
    ),
    /// The surface rules of a cabinet as text (`None`: back to the default).
    SetSurfaceRules(StructureId, Option<String>),
    /// Cut rails to new lengths (rail id, length in mm), from the cut list.
    SetRailLengths(Vec<(u64, f64)>),
    /// Put a pair of openings from the cooling advice in the project's Vents and fans.
    CoolingPair(novo_thermal::sweep::Candidate),
    /// Put the devices of an accepted cooler layout at their new places.
    CoolerLayout(StructureId, Vec<novo_thermal::placement::Move>),
}

/// Whether two views of the plate (centre, zoom) look the same: the canvas snaps the drawing to
/// whole pixels, which nudges the centre by a fraction of a pixel.
fn same_view(a: (novo_canvas::Vec2, f32), b: (novo_canvas::Vec2, f32)) -> bool {
    (a.1 / b.1 - 1.0).abs() < 0.001 && (a.0 - b.0).abs().max_element() * a.1 < 1.0
}

/// A device that lies over a busbar is a collision (a bar is a solid piece
/// on the plate; the free-place search never puts one on a device).
fn mark_devices_on_busbars(view: &mut CabinetView) {
    for b in &view.busbars {
        let (min, max) = b.corners();
        for d in &mut view.boxes {
            let over =
                d.x < max.x && d.x + d.width > min.x && d.y < max.y && d.y + d.height > min.y;
            if over && d.state == BoxState::Ok {
                d.state = BoxState::Collision;
            }
        }
    }
}

/// The busbars of a cabinet as strips for the plate drawing.
fn busbar_views(project: &novo_core::Project, structure: StructureId) -> Vec<DuctView> {
    project
        .all::<novo_core::Rail>()
        .filter(|r| r.structure == structure && r.kind == novo_core::RailKind::Busbar)
        .map(|r| DuctView {
            id: r.id.raw(),
            x: r.x as f32,
            y: r.y as f32,
            length: r.length as f32,
            width: r.width as f32,
            vertical: r.vertical,
        })
        .collect()
}

/// The Cabinet drawing of a layout, with the layout's problems as box states.
pub(super) fn cabinet_view(layout: &CabinetLayout, tag_of: &impl Fn(u64) -> String) -> CabinetView {
    let report = layout.report();
    let deep: Vec<u64> = layout
        .door_report()
        .map(|d| d.too_deep.iter().map(|&(id, _)| id).collect())
        .unwrap_or_default();
    let state = |id: u64| {
        if report.collisions.iter().any(|&(a, b)| a == id || b == id)
            || report.busbar_hits.iter().any(|&(_, d)| d == id)
            || report.outside.contains(&id)
        {
            if report.outside.contains(&id) {
                BoxState::Outside
            } else {
                BoxState::Collision
            }
        } else if deep.contains(&id) {
            BoxState::TooDeep
        } else if report.too_close.iter().any(|&(a, b, _)| a == id || b == id) {
            BoxState::TooClose
        } else {
            BoxState::Ok
        }
    };
    CabinetView {
        plate: Some(PlateView {
            width: layout.plate.width as f32,
            height: layout.plate.height as f32,
            margin: layout.plate.margin as f32,
        }),
        rails: layout
            .rails
            .iter()
            .map(|r| RailView {
                id: r.id,
                x: r.x as f32,
                y: r.y as f32,
                length: r.length as f32,
                vertical: r.vertical,
            })
            .collect(),
        ducts: layout
            .ducts
            .iter()
            .map(|d| DuctView {
                id: d.id,
                x: d.x as f32,
                y: d.y as f32,
                length: d.length as f32,
                width: d.width as f32,
                vertical: d.vertical,
            })
            .collect(),
        busbars: Vec::new(),
        boxes: layout
            .placements
            .iter()
            .map(|p| {
                let f = p.footprint();
                BoxView {
                    id: p.id,
                    x: f.x as f32,
                    y: f.y as f32,
                    width: f.w as f32,
                    height: f.h as f32,
                    tag: tag_of(p.id),
                    guessed: p.size.guessed,
                    clearance: p.max_need() as f32,
                    state: state(p.id),
                    turned: p.rotated,
                }
            })
            .collect(),
    }
}

/// The table face (Ctrl+T): every device of the panel with where it is and
/// what is wrong.
/// A sort key in which numbers count by value: -K2 comes before -K10.
pub(super) fn natural_key(tag: &str) -> String {
    let mut key = String::new();
    let mut digits = String::new();
    for ch in tag.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_digit() {
            digits.push(ch);
            continue;
        }
        if !digits.is_empty() {
            key.push_str(&format!("{digits:0>12}"));
            digits.clear();
        }
        key.push(ch);
    }
    key.pop();
    key
}

/// Said when the table is asked for and the cabinet has no mounting plate.
const TABLE_NEEDS_PLATE: &str = "The table lists the devices of the mounting plate. Set the plate first (Cabinet, Plate setup).";

/// The table's Rail cell: the mark the plate drawing uses (R1, R2...), never the
/// internal id (F30-6).
pub(super) fn rail_cell(
    marks: &std::collections::BTreeMap<u64, String>,
    rail: Option<u64>,
) -> String {
    rail.map(|r| {
        marks
            .get(&r)
            .cloned()
            .unwrap_or_else(|| "A rail".to_owned())
    })
    .unwrap_or_default()
}

pub(super) fn cabinet_table(
    ui: &mut egui::Ui,
    layout: &CabinetLayout,
    cands: &[novo_layout::plan::Candidate],
    tag_of: &impl Fn(u64) -> String,
    selected: &[u64],
    flags: &dyn Fn(u64) -> Vec<self::flags::DeviceFlag>,
) -> (Option<u64>, Option<(novo_flags::FlagId, egui::Pos2)>) {
    let mut clicked = None;
    let mut flag_clicked = None;
    let mut rows: Vec<_> = cands.iter().collect();
    rows.sort_by_key(|c| natural_key(&tag_of(c.id)));
    // Numbers read best flush right.
    let num = |ui: &mut egui::Ui, text: String| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(text);
        });
    };
    // The rail column names a rail as the plate drawing does (R1, R2...), not
    // by its internal id.
    let rail_marks = novo_layout::marks::rail_marks(&layout.rails);
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("cabinet_table")
            .striped(true)
            .num_columns(7)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                for head in [
                    "Device",
                    "Size (mm)",
                    "X",
                    "Y",
                    "Turned",
                    "Rail",
                    "Problems",
                ] {
                    ui.strong(head);
                }
                ui.end_row();
                for c in rows {
                    // A very long tag is cut short with its whole text on hover,
                    // so it cannot push the other columns off the screen.
                    let tag = tag_of(c.id);
                    let label = ui
                        .scope(|ui| {
                            ui.set_max_width(220.0);
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            ui.selectable_label(selected.contains(&c.id), tag.as_str())
                        })
                        .inner;
                    if tag.chars().count() > 28 {
                        label.clone().on_hover_text(tag.as_str());
                    }
                    if label.clicked() {
                        clicked = Some(c.id);
                    }
                    let size = mm_pair(c.size.width, c.size.height);
                    match layout.placements.iter().find(|p| p.id == c.id) {
                        Some(p) => {
                            // As it stands on the plate: a turned device is
                            // shown with its sides swapped.
                            let f = p.footprint();
                            num(ui, mm_pair(f.w, f.h));
                            num(ui, mm(p.x));
                            num(ui, mm(p.y));
                            ui.label(if p.rotated { "yes" } else { "" });
                            ui.label(rail_cell(&rail_marks, p.rail));
                            // A triangle in the row; the numbers are in its popover.
                            let here = flags(c.id);
                            if here.is_empty() {
                                ui.label("");
                            } else {
                                let red = here.iter().any(|f| f.red);
                                let dashed = !red && here.iter().all(|f| f.unchecked);
                                let (slot, r) = ui.allocate_exact_size(
                                    egui::vec2(20.0, 20.0),
                                    egui::Sense::click(),
                                );
                                novo_theme::widgets::flag_triangle(
                                    ui.painter(),
                                    slot.center(),
                                    14.0,
                                    red,
                                    dashed,
                                    novo_theme::Palette::of(ui),
                                );
                                r.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        true,
                                        format!("{} for {}", here[0].title, tag_of(c.id)),
                                    )
                                });
                                let text = here
                                    .iter()
                                    .map(|f| format!("{}: {}", f.title, f.detail))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                if r.on_hover_text(text).clicked() {
                                    flag_clicked = Some((here[0].id, slot.center()));
                                }
                            }
                        }
                        None => {
                            num(ui, size);
                            ui.weak("");
                            ui.weak("");
                            ui.weak("");
                            ui.weak("");
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                "Unplaced (use Place all, or drag it in)",
                            );
                        }
                    }
                    ui.end_row();
                }
            });
    });
    (clicked, flag_clicked)
}

/// A length in millimetres to 0.1 mm: a sum of 5.2 mm terminals is 66.8, not
/// 66.80000000000001.
pub(crate) fn mm(v: f64) -> String {
    novo_util::fmt::trim_decimals(v, 1)
}

/// `W x H` in millimetres, each to 0.1 mm.
pub(crate) fn mm_pair(w: f64, h: f64) -> String {
    format!("{} x {}", mm(w), mm(h))
}

/// A drop this far from where the device stood counts as "moved away", not nudged.
const MOVED_FAR_MM: f64 = 70.0;

impl NovoApp {
    /// The devices selected on the plate.
    pub(super) fn cabinet_selected(&self) -> Vec<u64> {
        self.cabinet
            .view
            .selection
            .ids()
            .iter()
            .filter_map(|i| novo_canvas::cabinet::box_of(*i))
            .collect()
    }

    /// The Cabinet canvas, in place of the schematic canvas.
    pub(super) fn cabinet_show(&mut self, ui: &mut egui::Ui) {
        // The open redlines are outlined on the plate, so their store has to
        // be there even when Commissioning has not been visited.
        self.load_commissioning();
        // The triangles on the plate come from the one flag store: bring it up
        // to the current checks first.
        let close = self
            .shown_problems()
            .iter()
            .filter(|p| p.kind == novo_checks::ProblemKind::DevicesTooClose)
            .count();
        // A spacing warning that was not there a frame ago (lesson signal).
        if close > self.cabinet.last_close {
            self.learn_signal("cabinet_spacing_warned");
        }
        self.cabinet.last_close = close;
        self.sync_flags();
        // A device newly picked on the plate (not one that was already selected).
        let picked = self.cabinet_selected();
        if picked.iter().any(|i| !self.cabinet.last_picked.contains(i)) {
            self.learn_signal("cabinet_device_picked");
        }
        self.cabinet.last_picked = picked;
        if std::mem::take(&mut self.cabinet.went_back) {
            self.learn_signal("cabinet_unplaced");
        }
        // The plate is the full working project, so the spot of equipment an
        // option leaves out stays reserved (veiled below). Heat, the part
        // that counts what is in the machine, follows the choice.
        if self.cabinet.heat.on {
            // The openings stored in the project are the truth for the Heat run, also when
            // the 3D view has not been drawn yet.
            self.sync_openings_now();
        }
        let choice = self.machine_variant();
        let generation = self.machine_generation();
        let left_out = self.machine_inactive();
        let Some(doc) = self.backend.document() else {
            return;
        };
        let project = doc.project();
        let heat_project: &Project = choice.as_deref().unwrap_or(project);

        let locations = surfaces::panel_locations(project);
        // A panel set from a full structure tag is the same panel.
        if let Some(l) = &mut self.cabinet.location {
            *l = panel_of(l);
        }
        if self
            .cabinet
            .location
            .as_ref()
            .is_none_or(|l| !locations.contains(l))
        {
            self.cabinet.location = surfaces::default_panel(project, &locations);
            self.cabinet.result = None;
            self.cabinet.preview = None;
            self.cabinet.surface_preview.clear();
        }
        // What each section holds, to tell the sections of a lineup apart in the Panel list
        // (the generic "Control cabinet" says nothing).
        let panel_notes: Vec<String> = locations
            .iter()
            .map(|l| {
                panel_enclosure(project, l)
                    .map(|s| s.description.trim())
                    .filter(|d| !d.is_empty() && *d != "Control cabinet")
                    .map(|d| format!("  {d}"))
                    .unwrap_or_default()
            })
            .collect();
        let location = self.cabinet.location.clone();
        let structure: Option<StructureId> = location
            .as_ref()
            .and_then(|l| panel_enclosure(project, l))
            .map(|s| s.id);
        let layout = structure.and_then(|s| load(project, s));
        // The same flags the top bar counts, the ones that lie on this plate.
        let plate_roll = match (&layout, structure) {
            (Some(l), Some(st)) => self::flags::roll_up(&self.wb.flags.store, l, st),
            _ => novo_flags::RollUp::default(),
        };
        let surfaces = structure.and_then(|s| self::surfaces::summarize(project, s));
        // Said once the frame is done with the project borrow.
        let mut notices: Vec<String> = Vec::new();
        if let Some(sum) = &surfaces
            && let Some(gone) = self
                .cabinet
                .surface
                .clone()
                .filter(|n| sum.row(n).is_none())
        {
            self.cabinet.surface = None;
            notices.push(format!(
                "Surface '{gone}' no longer exists; showing the mounting plate."
            ));
        }
        // A picked surface other than the plate is drawn from its own
        // layout; the stored plate layout is untouched.
        let on_surface: Option<String> = self
            .cabinet
            .surface
            .clone()
            .filter(|n| n.as_str() != MAIN_PLATE);
        let layout = match (&on_surface, &surfaces, &layout) {
            (Some(n), Some(sum), Some(l)) => {
                let found = self::surfaces::surface_layout(l, sum, n);
                if found.is_none() {
                    // The surface is gone: say so, and go back to the plate
                    // instead of drawing the plate under another name.
                    self.cabinet.surface = None;
                    notices.push(format!(
                        "Surface '{n}' no longer exists; showing the mounting plate."
                    ));
                }
                found.or(layout)
            }
            // The plate view draws what is mounted on the plate; devices put
            // on the door or a wall show on that surface instead.
            (None, Some(sum), Some(_)) => layout.map(|mut l| {
                l.placements.retain(|p| {
                    sum.assigned
                        .get(&p.id)
                        .is_none_or(|name| name.as_str() == MAIN_PLATE)
                });
                l
            }),
            _ => layout,
        };
        self.cabinet.rules.ensure_loaded();
        let judged = match (structure, &layout) {
            (Some(s), Some(_)) if on_surface.is_none() => {
                Some(cabinet_rules::judge(project, s, &self.cabinet.rules.rules))
            }
            _ => None,
        };
        let mut cands = structure
            .map(|s| candidates(project, s))
            .unwrap_or_default();
        if let Some(l) = on_surface.as_ref().and(layout.as_ref()) {
            cands.retain(|c| l.placements.iter().any(|p| p.id == c.id));
        } else if let Some(sum) = &surfaces {
            // A device mounted on the door or a wall is placed, not waiting
            // for a spot on the plate.
            self::surface_move::keep_plate_candidates(&mut cands, sum);
        }
        let sizing_devices = structure
            .map(|s| novo_layout::sizing_model::sizing_devices(project, s))
            .unwrap_or_default();
        let tag_of = |id: u64| {
            project
                .get::<Device>(DeviceId::from(id))
                .and_then(|d| d.tag.device_code().map(str::to_owned))
                .unwrap_or_default()
        };

        // The cabinet's devices that live out on the machine (motors, valves,
        // sensors): they take no room on the plate, so they are listed under
        // Unplaced instead of waiting for a spot.
        let mut field_list: Vec<String> = structure
            .map(|s| {
                novo_layout::model::in_the_field(project, s)
                    .into_iter()
                    // One put on the plate by hand is on the plate (the
                    // inspector warns about it), not waiting in the field.
                    .filter(|d| {
                        !layout
                            .as_ref()
                            .is_some_and(|l| l.placements.iter().any(|p| p.id == d.id.raw()))
                    })
                    .filter_map(|d| d.tag.device_code().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        field_list.sort_by_key(|t| natural_key(t));

        // What is drawn: the stored layout, or the layout with the plan applied.
        // On the door or a wall the preview is that surface's part of the
        // plan, not the plate plan.
        let all_cands = structure
            .map(|s| candidates(project, s))
            .unwrap_or_default();
        let shown = layout
            .as_ref()
            .map(|l| match (&self.cabinet.preview, &on_surface) {
                (Some(plan), None) => {
                    let mut preview = l.clone();
                    preview.accept(plan, &cands);
                    preview
                }
                (Some(_), Some(name)) => {
                    let mut preview = l.clone();
                    if let Some((_, plan)) = self
                        .cabinet
                        .surface_preview
                        .iter()
                        .find(|(surface, _)| surface == name)
                    {
                        preview.accept(plan, &all_cands);
                    }
                    preview
                }
                _ => l.clone(),
            });
        let shown = shown.map(|mut s| {
            if let (Some(d), None) = (&self.cabinet.drag, &self.cabinet.preview) {
                if d.group.len() > 1 {
                    for (id, x, y) in self::group::landings(&s, &d.group, d.id, d.at) {
                        s.move_to(id, x, y);
                    }
                } else {
                    s.move_to(d.id, d.at.0, d.at.1);
                }
            }
            if let (Some((id, x, y)), None) = (self.cabinet.ghost, &self.cabinet.preview)
                && let Some(c) = cands.iter().find(|c| c.id == id)
                && !s.placements.iter().any(|p| p.id == id)
            {
                s.drop_device(id, c.size, x, y);
            }
            s
        });
        let (placed, unplaced) = match (&layout, &shown) {
            (Some(l), Some(_)) => (l.placements.len(), l.unplaced(&cands).len()),
            _ => (0, cands.len()),
        };
        // A device went back to the Unplaced list (an undo, a removal): lesson signal.
        if self
            .cabinet
            .last_placed
            .is_some_and(|before| placed < before)
        {
            // Raised at the start of the next frame (the document is borrowed here).
            self.cabinet.went_back = true;
            // "Placed 8 devices" is no longer true once they are back in the list.
            self.cabinet.result = None;
        }
        self.cabinet.last_placed = Some(placed);
        let mut open_issues = false;
        let has_plan = self.cabinet.preview.is_some();
        let current_plate = layout.as_ref().map(|l| MountingPlate {
            width: l.plate.width,
            height: l.plate.height,
            margin: l.plate.margin,
        });
        // Some devices do not fit: the plate that would hold them, found by
        // planning on bigger plates (what Place all would really do), offered
        // as one button instead of making the person do sums. Kept until the
        // plate, the devices or the rules change.
        let plate_offer = match (&layout, structure) {
            (Some(l), Some(s)) if unplaced > 0 => {
                self.cabinet.rules.ensure_loaded();
                let key = (
                    s,
                    [
                        l.plate.width.to_bits(),
                        l.plate.height.to_bits(),
                        l.plate.margin.to_bits(),
                    ],
                    placed,
                    unplaced,
                    self.cabinet.rules.rules.clone(),
                );
                if self.cabinet.fit.as_ref().is_none_or(|(k, ..)| *k != key) {
                    let found =
                        cabinet_rules::plate_that_holds(project, s, l, &self.cabinet.rules.rules);
                    let left = cabinet_rules::plan(project, s, l, &self.cabinet.rules.rules)
                        .0
                        .unplaced
                        .len();
                    self.cabinet.fit = Some((key, found, left));
                }
                // A plate wider than the enclosure's inside is no answer: the
                // devices need another cabinet instead (offered below).
                let inside = l.enclosure.as_ref().map(|e| (e.width, e.height));
                self.cabinet
                    .fit
                    .as_ref()
                    .and_then(|(_, p, _)| *p)
                    .filter(|p| inside.is_none_or(|(w, h)| p.width <= w && p.height <= h))
            }
            _ => None,
        };
        // Devices the plan leaves out of this plate (not the ones still without a
        // placement), when no plate that fits the enclosure would hold them.
        let more_cabinet = match (&self.cabinet.fit, unplaced > 0, plate_offer) {
            (Some((_, _, left)), true, None) if *left > 0 => Some(*left),
            _ => None,
        };
        let homeless = structure.map_or(0, |s| {
            novo_layout::model::without_enclosure(project, s).len()
        });

        let all_panels_button = offers_all_panels(project, more_cabinet.is_some());

        let mut ask: Option<Ask> = None;
        // A narrow pane of a split view has no room for the key hint.
        let narrow_pane = self.split.active() && ui.available_width() < 600.0;
        let place_key = self
            .command_shortcut_text(ui.ctx(), "cabinet.place-all")
            .filter(|_| !narrow_pane);
        let plate_face = !self.cabinet.table;
        let mut anchors: Vec<cabinet_bar::Anchor> = Vec::new();
        let fold = {
            use cabinet_bar::{Foldable, GROUP_GAP, button_width, text_width};
            let pad = 2.0 * ui.spacing().button_padding.x;
            let panel = text_width(
                ui,
                &location
                    .as_ref()
                    .map_or_else(|| "No panel".to_owned(), ToString::to_string),
            ) + pad
                + ui.spacing().icon_width
                + 8.0;
            let place = 1.2 * button_width(ui, icons::SQUARES_FOUR, "Place all")
                + place_key
                    .as_deref()
                    .map_or(0.0, |k| text_width(ui, k) + 12.0);
            // With more than one panel the All panels button joins Place all and never folds.
            let all_panels = if all_panels_button {
                button_width(ui, icons::SQUARES_FOUR, "All panels")
            } else {
                0.0
            };
            let route = if plate_face {
                GROUP_GAP + button_width(ui, icons::PATH, "Route all")
            } else {
                0.0
            };
            let view = button_width(ui, "", "Plate") + button_width(ui, "", "Table") + pad;
            let fixed = 4.0 + GROUP_GAP * 3.0 + panel + place + all_panels + route + view;
            let more = GROUP_GAP + button_width(ui, icons::DOTS_THREE, "More");
            let mut items = vec![
                (
                    Foldable::Rules,
                    button_width(ui, icons::SLIDERS_HORIZONTAL, "Rules"),
                ),
                (
                    Foldable::Rails,
                    button_width(ui, icons::ROWS, "Rails and ducts"),
                ),
                (
                    Foldable::CutList,
                    button_width(ui, icons::SCISSORS, "Cut list"),
                ),
                (
                    Foldable::Export,
                    GROUP_GAP + button_width(ui, icons::EXPORT, "Export") + 8.0,
                ),
            ];
            if plate_face {
                items.push((
                    Foldable::Arrange,
                    GROUP_GAP
                        + button_width(ui, icons::RULER, "Plate setup")
                        + button_width(ui, icons::ARROWS_OUT, "Size enclosure"),
                ));
                items.push((Foldable::Heat, button_width(ui, icons::FLAME, "Heat")));
                items.push((Foldable::Emc, button_width(ui, icons::PLUGS, "EMC")));
            }
            if layout.is_none() || has_plan {
                items.clear();
            }
            cabinet_bar::Fold::plan(ui.available_width(), fixed, more, &items)
        };
        let captions = ui.available_width() >= cabinet_bar::WIDE;
        let caption = |c: &'static str| captions.then_some(c);
        let mut all_placed_note = false;
        let mut place_all_keyed = false;
        let mut delete_rail: Option<u64> = None;
        let mut move_rail: Option<self::rails::RailDrag> = None;
        let mut edit_ask: Option<self::rails::RailAsk> = None;
        // Narrower than the fixed part of the bar (a 683 point window), the bar
        // scrolls sideways instead of running off the pane and the window.
        egui::ScrollArea::horizontal()
            .id_salt("cabinet_bar_scroll")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.add_space(4.0);
                    cabinet_bar::group(ui, caption("Panel"), |ui| {
                        let current = location
                            .as_ref()
                            .map_or_else(|| "No panel".to_owned(), ToString::to_string);
                        egui::ComboBox::from_id_salt("cabinet_panel")
                            .selected_text(current)
                            .show_ui(ui, |ui| {
                                for (l, note) in locations.iter().zip(&panel_notes) {
                                    if ui
                                        .selectable_label(
                                            location.as_ref() == Some(l),
                                            format!("{l}{note}"),
                                        )
                                        .clicked()
                                    {
                                        ask = Some(Ask::Panel(l.clone()));
                                    }
                                }
                            });
                    });
                    if layout.is_none() {
                        return;
                    }
                    if let Some(sum) = surfaces.as_ref().filter(|s| s.rows.len() > 1) {
                        cabinet_bar::group(ui, caption("Surface"), |ui| {
                            let picked = self.cabinet.surface.clone();
                            let current = picked.clone().unwrap_or_else(|| MAIN_PLATE.to_owned());
                            let combo = egui::ComboBox::from_id_salt("cabinet_surface")
                                .selected_text(current.clone());
                            let r = combo.show_ui(ui, |ui| {
                                for row in &sum.rows {
                                    let on = row.name == current;
                                    let line = ui.selectable_label(on, row.label());
                                    if line.clicked() {
                                        self.cabinet.pick_surface(
                                            (row.name != MAIN_PLATE).then(|| row.name.clone()),
                                        );
                                    }
                                }
                            });
                            // egui's own id of the list; one made from the salt by hand
                            // did not match, so the command opened nothing (PW-C-078).
                            let popup = r.response.id.with("popup");
                            self.cabinet.surface_popup = Some(popup);
                            if std::mem::take(&mut self.cabinet.surface_open) {
                                egui::Popup::open_id(ui.ctx(), popup);
                            }
                            let r = r.response.on_hover_text(
                                "Surface to work on (View > Cabinet > Cabinet surfaces)",
                            );
                            cabinet_bar::note(&mut anchors, "cabinet.surface", "Surface", &r);
                            if !sum.problems.is_empty() {
                                let text = format!("{} surface problems", sum.problems.len());
                                cabinet_bar::pill(
                                    ui,
                                    &text,
                                    Some(novo_theme::widgets::Level::Warning),
                                )
                                .on_hover_text(sum.problems.join("\n"));
                            }
                        });
                    }
                    if has_plan {
                        return;
                    }
                    cabinet_bar::group(ui, caption("Place"), |ui| {
                        let r = cabinet_bar::primary(
                            ui,
                            icons::SQUARES_FOUR,
                            "Place all",
                            place_key.as_deref(),
                            unplaced > 0 || homeless > 0,
                        );
                        let r = if unplaced > 0 {
                            r.on_hover_text(format!(
                        "Place the {unplaced} unplaced devices by the rules. You review the \
                         preview before anything is stored."
                    ))
                        } else if homeless > 0 {
                            r.on_hover_text(format!(
                        "{homeless} devices have no cabinet: Place all names them and says why."
                    ))
                        } else {
                            r
                        };
                        cabinet_bar::note(&mut anchors, "cabinet.place_all", "Place all", &r);
                        if r.clicked() {
                            ask = Some(Ask::PlaceAll);
                        }
                        if all_panels_button {
                            let all = cabinet_bar::button(ui, icons::SQUARES_FOUR, "All panels", false)
                                .on_hover_text(
                                    "Set a plate where a panel has none or too small a one, and place \
                                     every device of every panel (one undo step). Empty panels are skipped. \
                                     A plate that is full at its biggest sends the rest to a next cabinet.",
                                );
                            if all.clicked() {
                                ask = Some(Ask::PlaceEveryPanel);
                            }
                        }
                        if !fold.has(Foldable::Rules) {
                            let rules =
                                cabinet_bar::button(ui, icons::SLIDERS_HORIZONTAL, "Rules", false)
                                    .on_hover_text("Where Place all puts each kind of device");
                            if cabinet_bar::note(&mut anchors, "cabinet.rules", "Rules", &rules)
                                .clicked()
                            {
                                self.cabinet.rules.editor_open ^= true;
                            }
                        }
                    });
                    if plate_face && !fold.has(Foldable::Arrange) {
                        cabinet_bar::group(ui, caption("Arrange"), |ui| {
                            let plate = cabinet_bar::button(
                                ui,
                                icons::RULER,
                                "Plate setup",
                                self.cabinet.plate_card,
                            )
                            .on_hover_text("Size, fill and door of the mounting plate");
                            if cabinet_bar::note(
                                &mut anchors,
                                "cabinet.plate",
                                "Plate setup",
                                &plate,
                            )
                            .clicked()
                            {
                                ask = Some(Ask::TogglePlateCard);
                            }
                            let size = cabinet_bar::button(
                                ui,
                                icons::ARROWS_OUT,
                                "Size enclosure",
                                self.sizing.panel_open,
                            );
                            if cabinet_bar::note(
                                &mut anchors,
                                "cabinet.sizing",
                                "Size enclosure",
                                &size,
                            )
                            .clicked()
                            {
                                self.sizing.panel_open = !self.sizing.panel_open;
                            }
                        });
                    }
                    // A narrow split pane keeps Route all and Plate | Table in More.
                    let route_group = (plate_face && !narrow_pane)
                        || !(fold.has(Foldable::Rails) && fold.has(Foldable::CutList));
                    if route_group {
                        cabinet_bar::group(ui, caption("Route"), |ui| {
                            if plate_face && !narrow_pane {
                                let routes = cabinet_bar::button(
                            ui,
                            icons::PATH,
                            "Route all",
                            self.cabinet.routes,
                        )
                        .on_hover_text(
                            "Route every wire through the ducts: lengths, duct fill and problems",
                        );
                                if cabinet_bar::note(
                                    &mut anchors,
                                    "cabinet.routes",
                                    "Route all",
                                    &routes,
                                )
                                .clicked()
                                {
                                    ask = Some(Ask::ToggleRoutes);
                                }
                                if !fold.has(Foldable::Emc) {
                                let emc = cabinet_bar::button(
                                    ui,
                                    icons::PLUGS,
                                    "EMC",
                                    self.cabinet.emc.on,
                                )
                                .on_hover_text(
                                    "Show which wires are noisy and which sensitive, and where they run side by side. An indicative model, not a field solver",
                                );
                                if cabinet_bar::note(&mut anchors, "cabinet.emc", "EMC", &emc)
                                    .clicked()
                                {
                                    ask = Some(Ask::ToggleEmc);
                                }
                                }
                            }
                            if !fold.has(Foldable::Rails) {
                                let rails = cabinet_bar::button(
                                    ui,
                                    icons::ROWS,
                                    "Rails and ducts",
                                    self.cabinet.rails.open,
                                )
                                .on_hover_text(super::tips::hover(
                                    ui.ctx(),
                                    "Add, move, resize and delete rails and ducts",
                                    "cabinet.rails",
                                ));
                                if cabinet_bar::note(
                                    &mut anchors,
                                    "cabinet.rails",
                                    "Rails and ducts",
                                    &rails,
                                )
                                .clicked()
                                {
                                    self.cabinet.rails.open ^= true;
                                }
                            }
                            if !fold.has(Foldable::CutList) {
                                let cut = cabinet_bar::button(
                                    ui,
                                    icons::SCISSORS,
                                    "Cut list",
                                    self.cabinet.rules.cut_open,
                                )
                                .on_hover_text("Bars of rail and duct to buy and cut");
                                if cabinet_bar::note(
                                    &mut anchors,
                                    "cabinet.cutlist",
                                    "Cut list",
                                    &cut,
                                )
                                .clicked()
                                {
                                    self.cabinet.rules.cut_open ^= true;
                                }
                            }
                        });
                    }
                    if !narrow_pane {
                    cabinet_bar::group(ui, caption("View"), |ui| {
                        ui.scope(|ui| {
                            // One joined control: no gap between the two halves.
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if cabinet_bar::segment(ui, "Plate", plate_face).clicked()
                                && !plate_face
                            {
                                ask = Some(Ask::ToggleTable);
                            }
                            let table = cabinet_bar::segment(ui, "Table", !plate_face)
                                .on_hover_text(super::tips::hover(
                                    ui.ctx(),
                                    "Devices as a table",
                                    "view.cabinet_table",
                                ));
                            if cabinet_bar::note(&mut anchors, "cabinet.table", "Table", &table)
                                .clicked()
                                && plate_face
                            {
                                ask = Some(Ask::ToggleTable);
                            }
                        });
                        if plate_face && !fold.has(Foldable::Heat) {
                            let heat = super::heat::toggle(ui, &mut self.cabinet.heat);
                            cabinet_bar::note(&mut anchors, "cabinet.heat", "Heat", &heat);
                        }
                    });
                    }
                    if fold.any() || narrow_pane {
                        cabinet_bar::group(ui, caption("More"), |ui| {
                            let more =
                                ui.menu_button(format!("{}  More", icons::DOTS_THREE), |ui| {
                                    if narrow_pane {
                                        if plate_face
                                            && cabinet_bar::button(
                                                ui,
                                                icons::PATH,
                                                "Route all",
                                                self.cabinet.routes,
                                            )
                                            .clicked()
                                        {
                                            ask = Some(Ask::ToggleRoutes);
                                            ui.close();
                                        }
                                        let other = if plate_face { "Table view" } else { "Plate view" };
                                        if ui.button(other).clicked() {
                                            ask = Some(Ask::ToggleTable);
                                            ui.close();
                                        }
                                    }
                                    if fold.has(Foldable::Rules) {
                                        let r = cabinet_bar::button(
                                            ui,
                                            icons::SLIDERS_HORIZONTAL,
                                            "Rules",
                                            self.cabinet.rules.editor_open,
                                        )
                                        .on_hover_text("Where Place all puts each kind of device");
                                        if cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.rules",
                                            "Rules",
                                            &r,
                                        )
                                        .clicked()
                                        {
                                            self.cabinet.rules.editor_open ^= true;
                                            ui.close();
                                        }
                                    }
                                    if fold.has(Foldable::Arrange) {
                                        let plate = cabinet_bar::button(
                                            ui,
                                            icons::RULER,
                                            "Plate setup",
                                            self.cabinet.plate_card,
                                        )
                                        .on_hover_text("Size, fill and door of the mounting plate");
                                        if cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.plate",
                                            "Plate setup",
                                            &plate,
                                        )
                                        .clicked()
                                        {
                                            ask = Some(Ask::TogglePlateCard);
                                            ui.close();
                                        }
                                        let size = cabinet_bar::button(
                                            ui,
                                            icons::ARROWS_OUT,
                                            "Size enclosure",
                                            self.sizing.panel_open,
                                        );
                                        if cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.sizing",
                                            "Size enclosure",
                                            &size,
                                        )
                                        .clicked()
                                        {
                                            self.sizing.panel_open = !self.sizing.panel_open;
                                            ui.close();
                                        }
                                    }
                                    if fold.has(Foldable::Rails) {
                                        let rails = cabinet_bar::button(
                                            ui,
                                            icons::ROWS,
                                            "Rails and ducts",
                                            self.cabinet.rails.open,
                                        )
                                        .on_hover_text(super::tips::hover(
                                            ui.ctx(),
                                            "Add, move, resize and delete rails and ducts",
                                            "cabinet.rails",
                                        ));
                                        if cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.rails",
                                            "Rails and ducts",
                                            &rails,
                                        )
                                        .clicked()
                                        {
                                            self.cabinet.rails.open ^= true;
                                            ui.close();
                                        }
                                    }
                                    if fold.has(Foldable::CutList) {
                                        let cut = cabinet_bar::button(
                                            ui,
                                            icons::SCISSORS,
                                            "Cut list",
                                            self.cabinet.rules.cut_open,
                                        )
                                        .on_hover_text("Bars of rail and duct to buy and cut");
                                        if cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.cutlist",
                                            "Cut list",
                                            &cut,
                                        )
                                        .clicked()
                                        {
                                            self.cabinet.rules.cut_open ^= true;
                                            ui.close();
                                        }
                                    }
                                    if fold.has(Foldable::Emc) {
                                        let emc = cabinet_bar::button(
                                            ui,
                                            icons::PLUGS,
                                            "EMC",
                                            self.cabinet.emc.on,
                                        )
                                        .on_hover_text(
                                            "Show which wires are noisy and which sensitive. An indicative model, not a field solver",
                                        );
                                        cabinet_bar::note(&mut anchors, "cabinet.emc", "EMC", &emc);
                                        if emc.clicked() {
                                            ask = Some(Ask::ToggleEmc);
                                            ui.close();
                                        }
                                    }
                                    if fold.has(Foldable::Heat) {
                                        let heat = super::heat::toggle(ui, &mut self.cabinet.heat);
                                        cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.heat",
                                            "Heat",
                                            &heat,
                                        );
                                    }
                                    if fold.has(Foldable::Export) {
                                        let item = cabinet_bar::button(
                                            ui,
                                            icons::EXPORT,
                                            "Plate drawing (PDF)",
                                            false,
                                        )
                                        .on_hover_text("Plate drawing with drill table");
                                        cabinet_bar::note(
                                            &mut anchors,
                                            "cabinet.plate_drawing",
                                            "Plate drawing",
                                            &item,
                                        );
                                        if item.clicked() {
                                            ask = Some(Ask::ExportPlate);
                                            ui.close();
                                        }
                                    }
                                    if cabinet_bar::button(
                                        ui,
                                        icons::EXPORT,
                                        "Plate drawing (DXF)",
                                        false,
                                    )
                                    .on_hover_text(
                                        "Plate drawing for a CNC or CAD, with the drill table",
                                    )
                                    .clicked()
                                    {
                                        ask = Some(Ask::ExportPlateDxf);
                                        ui.close();
                                    }
                                    if cabinet_bar::button(
                                        ui,
                                        icons::EXPORT,
                                        "Drill plan (hand, PDF)",
                                        false,
                                    )
                                    .on_hover_text(
                                        "A4 bench sheet: datum, tools and a check-off list of every hole",
                                    )
                                    .clicked()
                                    {
                                        ask = Some(Ask::ExportDrillPlan);
                                        ui.close();
                                    }
                                });
                            cabinet_bar::note(&mut anchors, "cabinet.more", "More", &more.response);
                            // Lessons point at folded controls: until the menu is open
                            // the More button stands in for them.
                            for (f, id, label) in [
                                (Foldable::Rules, "cabinet.rules", "Rules"),
                                (Foldable::Arrange, "cabinet.plate", "Plate setup"),
                                (Foldable::Arrange, "cabinet.sizing", "Size enclosure"),
                                (Foldable::Rails, "cabinet.rails", "Rails and ducts"),
                                (Foldable::CutList, "cabinet.cutlist", "Cut list"),
                                (Foldable::Heat, "cabinet.heat", "Heat"),
                                (Foldable::Emc, "cabinet.emc", "EMC"),
                                (Foldable::Export, "cabinet.plate_drawing", "Plate drawing"),
                            ] {
                                if fold.has(f) && !anchors.iter().any(|a| a.id == id) {
                                    anchors.push(cabinet_bar::Anchor {
                                        id,
                                        label,
                                        rect: more.response.rect,
                                        clicked: false,
                                    });
                                }
                            }
                        });
                    } else {
                        cabinet_bar::group(ui, caption("Output"), |ui| {
                            let export =
                                ui.menu_button(format!("{}  Export", icons::EXPORT), |ui| {
                                    let item = ui
                                        .button("Plate drawing (PDF)")
                                        .on_hover_text("Plate drawing with drill table");
                                    cabinet_bar::note(
                                        &mut anchors,
                                        "cabinet.plate_drawing",
                                        "Plate drawing",
                                        &item,
                                    );
                                    if item.clicked() {
                                        ask = Some(Ask::ExportPlate);
                                        ui.close();
                                    }
                                    if ui
                                        .button("Plate drawing (DXF)")
                                        .on_hover_text(
                                            "Plate drawing for a CNC or CAD, with the drill table",
                                        )
                                        .clicked()
                                    {
                                        ask = Some(Ask::ExportPlateDxf);
                                        ui.close();
                                    }
                                    if ui
                                        .button("Drill plan (hand, PDF)")
                                        .on_hover_text(
                                            "A4 bench sheet: datum, tools and a check-off list of every hole",
                                        )
                                        .clicked()
                                    {
                                        ask = Some(Ask::ExportDrillPlan);
                                        ui.close();
                                    }
                                });
                            // The menu button stands in until the menu is open.
                            let at = cabinet_bar::Anchor {
                                id: "cabinet.plate_drawing",
                                label: "Plate drawing",
                                rect: export.response.rect,
                                clicked: false,
                            };
                            if !anchors.iter().any(|a| a.id == at.id) {
                                anchors.push(at);
                            }
                        });
                    }
                });
            });
        if has_plan {
            let arranging = self
                .cabinet
                .preview
                .as_ref()
                .and_then(self::arrange::banner);
            let (n, left) = self
                .cabinet
                .preview
                .as_ref()
                .map_or((0, 0), |p| (p.placements.len(), p.unplaced.len()));
            // An arrange tool says nothing about heat: the last Place all
            // explanation does not belong to its preview.
            let heat = self
                .cabinet
                .rules
                .explain
                .as_ref()
                .and_then(|e| e.heat.as_ref())
                .map(|h| h.message())
                .filter(|_| arranging.is_none());
            // The banner keeps the count; what the preview means sits behind
            // its "?".
            let mut help = String::new();
            let mut text = arranging.unwrap_or_else(|| {
                help.push_str("Nothing is stored until you accept.");
                if heat.is_some() {
                    help.push_str(
                        " Heat-aware: hot devices are kept apart using their power loss.",
                    );
                }
                format!("Preview: {n} {}", if n == 1 { "device" } else { "devices" })
            });
            // Place all: empty rails of yours it could not use, and why. Said
            // first: the banner is one line and the heat advice is long.
            if let Some(p) = self.cabinet.preview.as_ref().filter(|p| p.title.is_none()) {
                for note in &p.notes {
                    text.push_str(" · ");
                    text.push_str(note);
                }
            }
            // The heat advice is a result of the search: it stays in the banner.
            if let Some(heat) = heat {
                text.push(' ');
                text.push_str(&heat);
            }
            if left > 0 {
                text.push_str(&format!(" · {left} do not fit"));
            }
            let mut accept = None;
            novo_theme::widgets::banner(ui, novo_theme::widgets::Level::Info, &text, |ui| {
                if !help.trim().is_empty() {
                    super::window_help::mark(ui, help.trim());
                }
                let r = cabinet_bar::primary(ui, icons::CHECK, "Accept", Some("Enter"), true);
                if cabinet_bar::note(&mut anchors, "cabinet.accept", "Accept", &r).clicked() {
                    accept = Some(Ask::Accept);
                }
                if ui.button(format!("{}  Cancel   Esc", icons::X)).clicked() {
                    accept = Some(Ask::Cancel);
                }
                if let Some(plate) = plate_offer {
                    let apply = ui
                        .button(format!("Apply plate {} x {} mm", plate.width, plate.height))
                        .on_hover_text(
                            "Cancels this preview and sets a plate that holds every device",
                        );
                    let apply = cabinet_bar::note(
                        &mut anchors,
                        "cabinet.plate_apply",
                        "Apply plate",
                        &apply,
                    );
                    if apply.clicked()
                        && let Some(s) = structure
                    {
                        accept = Some(Ask::SetPlateSize(s, plate));
                    }
                }
                // The preview's own count: the devices this plan leaves out.
                if let Some(n) = (left > 0 && plate_offer.is_none()).then_some(left)
                    && let Some(s) = structure
                    && ui
                        .button(format!("Move {n} to a new cabinet"))
                        .on_hover_text(
                            "Cancels this preview, makes a cabinet with the same plate and \
                             enclosure and moves the devices that do not fit into it",
                        )
                        .clicked()
                {
                    accept = Some(Ask::MoveToNewCabinet(s));
                }
            });
            ask = accept.or(ask);
        } else if plate_offer.is_some() || more_cabinet.is_some() {
            let text = match (plate_offer, more_cabinet) {
                (None, Some(n)) => format!(
                    "{n} {} not fit on this plate and no plate that fits the enclosure holds {}",
                    if n == 1 { "device does" } else { "devices do" },
                    if n == 1 { "it" } else { "them" },
                ),
                _ => format!(
                    "Plate too small: {} x {} mm",
                    current_plate.map_or(0.0, |c| c.width),
                    current_plate.map_or(0.0, |c| c.height)
                ),
            };
            let banner_top = ui.cursor().top();
            novo_theme::widgets::banner(ui, novo_theme::widgets::Level::Warning, &text, |ui| {
                if let Some(plate) = plate_offer {
                    let apply = ui
                        .button(format!("Apply plate {} x {} mm", plate.width, plate.height))
                        .on_hover_text("Sets the plate of this panel to that size (one undo step)");
                    let apply = cabinet_bar::note(
                        &mut anchors,
                        "cabinet.plate_apply",
                        "Apply plate",
                        &apply,
                    );
                    if apply.clicked()
                        && let Some(s) = structure
                    {
                        ask = Some(Ask::SetPlateSize(s, plate));
                    }
                }
                if plate_offer.is_none()
                    && let Some(n) = more_cabinet
                    && let Some(s) = structure
                    && ui
                        .button(format!("Move {n} to a new cabinet"))
                        .on_hover_text(
                            "Makes a cabinet with the same plate and enclosure and moves them into it (one undo step)",
                        )
                        .clicked()
                {
                    ask = Some(Ask::MoveToNewCabinet(s));
                }
            });
            let area = ui.min_rect();
            let check = ui.interact(
                egui::Rect::from_min_max(
                    egui::pos2(area.left(), banner_top),
                    egui::pos2(area.right(), ui.cursor().top()),
                ),
                egui::Id::new("plate_size_check"),
                egui::Sense::hover(),
            );
            cabinet_bar::note(
                &mut anchors,
                "cabinet.plate_check",
                "Plate size check",
                &check,
            );
        }
        if !has_plan && let Some((text, warn)) = self.cabinet.result.clone() {
            let level = if warn {
                novo_theme::widgets::Level::Warning
            } else {
                novo_theme::widgets::Level::Info
            };
            let mut close = false;
            novo_theme::widgets::banner(ui, level, &text, |ui| {
                close = ui.button(format!("{}  Close", icons::X)).clicked();
            });
            if close {
                self.cabinet.result = None;
            }
        }
        // Devices that are not on this plate by their own location (in the
        // field, on the door): the header counts them, never "all placed"
        // while one is missing from the plate.
        let off_plate = structure
            .map(|s| novo_layout::sizing_model::left_out(project, s))
            .map(|l| l.field.len() + l.door.len())
            .unwrap_or(0);
        if layout.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                cabinet_bar::pill(ui, &format!("{placed} placed"), None);
                if unplaced > 0 {
                    cabinet_bar::pill(
                        ui,
                        &format!("{unplaced} unplaced"),
                        Some(novo_theme::widgets::Level::Warning),
                    );
                } else if homeless > 0 {
                    cabinet_bar::pill(
                        ui,
                        &format!("{homeless} without a cabinet"),
                        Some(novo_theme::widgets::Level::Warning),
                    );
                } else if cands.is_empty() && off_plate == 0 {
                    ui.weak("No devices on this panel");
                } else if off_plate == 0 {
                    ui.weak("Every device of this panel is placed");
                }
                if off_plate > 0 {
                    cabinet_bar::pill(
                        ui,
                        &format!("{off_plate} in the field or on the door"),
                        Some(novo_theme::widgets::Level::Info),
                    );
                }
                // One triangle pill, like the top bar's: the flags of this
                // plate. A click opens the same list.
                let pill = if self.learn.quiet_checks() && plate_roll.red + plate_roll.yellow == 0 {
                    // Nothing was checked, so "No issues" would be a claim (R2B37-6).
                    ui.weak("Checks off")
                        .on_hover_text(crate::app::checks::CHECKS_OFF)
                } else {
                    // The top bar counts the whole project: say this count is the plate's (B7-104).
                    if plate_roll.red + plate_roll.yellow > 0 {
                        ui.weak("On this plate:");
                    }
                    novo_theme::widgets::issue_pill(ui, plate_roll.red, plate_roll.yellow)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                };
                if pill.clicked() {
                    open_issues = true;
                }
                cabinet_bar::note(&mut anchors, "cabinet.problems", "Problems", &pill);
            });
        }
        // The picked surface and what is wrong with surface names, in full
        // and wrapped to the width (not squeezed into the status strip).
        if let Some(sum) = &surfaces {
            let note = self.cabinet.surface.as_deref().and_then(|n| sum.note(n));
            if note.is_some() || !sum.problems.is_empty() {
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    if let Some(note) = note {
                        ui.add(egui::Label::new(note).wrap());
                        super::window_help::mark(
                            ui,
                            "Drag, turn or take off its devices here. Put a device on this surface with Inspector > On surface.",
                        );
                    }
                    for problem in &sum.problems {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(problem)
                                    .color(novo_theme::Palette::of(ui).warning),
                            )
                            .wrap(),
                        );
                    }
                });
            }
        }
        ui.separator();

        self.sizing.left_out = structure
            .map(|s| novo_layout::sizing_model::left_out(project, s))
            .unwrap_or_default();
        let sizing_chip = self.learn.chip("sizing");
        let rails_chip = self.learn.chip("rails");
        let missing_loss: Vec<(u64, String)> = structure
            .and_then(|s| novo_layout::model::load(project, s))
            .map(|l| {
                l.placements
                    .iter()
                    .filter_map(|p| {
                        let d =
                            project.get::<novo_core::Device>(novo_core::DeviceId::from(p.id))?;
                        novo_thermal::bridge::device_loss_w(project, d)
                            .is_none()
                            .then(|| (p.id, d.tag.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let sizing_was_open = self.sizing.panel_open;
        let side = side_tabs::show(
            ui,
            &mut self.cabinet,
            &mut self.sizing,
            project,
            structure,
            side_tabs::SizeInput {
                devices: &sizing_devices,
                plate: current_plate,
                fit: plate_offer,
                chip: sizing_chip.as_ref(),
                missing_loss: &missing_loss,
            },
        );
        if let Some(a) = side.ask {
            ask = Some(a);
        }
        let sizing_lesson = side.lesson;
        // The right panel's Size tab opens what the command opens (reported further down).
        let size_tab_opened = !sizing_was_open && self.sizing.panel_open;

        match shown {
            Some(shown) if self.cabinet.table => {
                // Keys, drags and the landing box belong to the plate: none
                // may wait there while the table is shown.
                self.cabinet.keys.clear();
                self.cabinet.drag = None;
                self.cabinet.ghost = None;
                // Escape leaves the table for the plate.
                let leave = !self.wb.field.is_open()
                    && !self.modal_open()
                    && !ui.ctx().egui_wants_keyboard_input()
                    && ui.input(|i| i.key_pressed(egui::Key::Escape));
                if leave {
                    ask = Some(Ask::ToggleTable);
                }
                let selected = self.cabinet_selected();
                let store = &self.wb.flags.store;
                let flags_of = |id: u64| match structure {
                    Some(st) => self::flags::device_flags(store, &shown, st, id),
                    None => Vec::new(),
                };
                let (row, flag) = cabinet_table(ui, &shown, &cands, &tag_of, &selected, &flags_of);
                if let Some(id) = row {
                    // A row is its device: select it and show it on the plate.
                    ask = Some(Ask::Select(id));
                }
                if let Some((id, at)) = flag {
                    self.wb.flags.open = Some((id, at));
                }
            }
            Some(shown) => {
                let unplaced_list: Vec<(u64, String, String)> = layout
                    .as_ref()
                    .map(|l| {
                        l.unplaced(&cands)
                            .into_iter()
                            .map(|c| {
                                let size = format!("{} mm", mm_pair(c.size.width, c.size.height));
                                // One banner says what "~" means, not a word on every row.
                                let size = if c.size.guessed {
                                    format!("~{size}")
                                } else {
                                    size
                                };
                                (c.id, tag_of(c.id), size)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                // Folded at first in a narrow pane of a split view; the button still unfolds it.
                let folded = self.cabinet.unplaced_folded
                    ^ (self.split.active() && ui.available_width() < 600.0);
                let mut fold_toggle = false;
                let picked_now = self.cabinet_selected();
                let mut picked_row = None;
                let unplaced_panel = if folded {
                    // A thin strip: the count and a button to bring the list back.
                    egui::Panel::left("cabinet_unplaced_strip")
                        .exact_size(34.0)
                        .resizable(false)
                        .show(ui, |ui| {
                            ui.add_space(6.0);
                            if novo_theme::widgets::icon_button(
                                ui,
                                icons::CARET_RIGHT,
                                &format!("Show Unplaced ({})", unplaced_list.len()),
                            )
                            .clicked()
                            {
                                fold_toggle = true;
                            }
                            ui.weak(unplaced_list.len().to_string());
                        })
                } else {
                    egui::Panel::left("cabinet_unplaced")
                        .default_size(150.0)
                        .size_range(150.0..=400.0)
                        .resizable(true)
                        .show(ui, |ui| {
                            ui.add_space(6.0);
                            let guessed = unplaced_list
                                .iter()
                                .any(|(_, _, size)| size.starts_with('~'));
                            ui.horizontal(|ui| {
                                ui.strong("Unplaced");
                                super::window_help::mark(
                                    ui,
                                    if guessed {
                                        "Drag a device onto the plate.\n\n~ Size guessed from the device type until a part is assigned."
                                    } else {
                                        "Drag a device onto the plate."
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if novo_theme::widgets::icon_button(
                                            ui,
                                            icons::CARET_LEFT,
                                            "Fold the Unplaced list",
                                        )
                                        .clicked()
                                        {
                                            fold_toggle = true;
                                        }
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            // The list scrolls, so the field section below it
                            // stays on screen with 60 devices waiting.
                            let reserve = if field_list.is_empty() {
                                0.0
                            } else {
                                48.0 + 22.0 * field_list.len().min(4) as f32
                            };
                            egui::ScrollArea::vertical()
                                .id_salt("cabinet_unplaced_scroll")
                                .max_height((ui.available_height() - reserve).max(80.0))
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    for (id, tag, size) in &unplaced_list {
                                        let row_id = egui::Id::new(("cabinet_device", *id));
                                        let picked = picked_now == [*id];
                                        let row = ui.dnd_drag_source(row_id, *id, |ui| {
                                            let _ = ui.selectable_label(picked, tag.as_str());
                                            ui.weak(size.as_str());
                                        });
                                        // A click picks the device, as a click on the plate does.
                                        if ui
                                            .interact(
                                                row.response.rect,
                                                row_id.with("pick"),
                                                egui::Sense::click(),
                                            )
                                            .clicked()
                                        {
                                            picked_row = Some(*id);
                                        }
                                        ui.add_space(2.0);
                                    }
                                });
                            if unplaced_list.is_empty() {
                                ui.weak("Every device is placed");
                            }
                            if !field_list.is_empty() {
                                ui.add_space(8.0);
                                egui::CollapsingHeader::new(format!(
                                    "In the field ({})",
                                    field_list.len()
                                ))
                                .id_salt("cabinet_field_list")
                                .default_open(unplaced_list.is_empty())
                                .show(ui, |ui| {
                                    for tag in &field_list {
                                        ui.weak(tag.as_str());
                                    }
                                })
                                .header_response
                                .on_hover_text(
                                    "Out on the machine, not on the plate. Set Mounted in the inspector to change one.",
                                );
                            }
                        })
                };
                if fold_toggle {
                    self.cabinet.unplaced_folded ^= true;
                }
                if let Some(id) = picked_row {
                    self.cabinet.view.selection.apply(
                        [novo_canvas::cabinet::box_item(id)],
                        novo_canvas::selection::SelectOp::Replace,
                    );
                }
                cabinet_bar::note_rect_in(
                    ui,
                    "cabinet.unplaced",
                    "Unplaced",
                    unplaced_panel.response.rect,
                    false,
                );

                let selected: Vec<u64> = self
                    .cabinet
                    .view
                    .selection
                    .ids()
                    .iter()
                    .filter_map(|i| novo_canvas::cabinet::box_of(*i))
                    .collect();
                // The inspector: with a selection, or the plate card when it
                // is switched on; otherwise the plate gets the whole window.
                let on_surface = self
                    .cabinet
                    .surface
                    .as_deref()
                    .is_some_and(|n| n != MAIN_PLATE);
                let inspector = match (&layout, structure) {
                    // A surface other than the plate with nothing selected:
                    // its size card.
                    (Some(_), Some(s)) if selected.is_empty() && on_surface => self
                        .cabinet
                        .surface
                        .as_deref()
                        .and_then(|n| {
                            let sum = surfaces.as_ref()?;
                            self::surface_size::card(project, s, sum, n)
                        })
                        .map(|card| (cabinet_inspector::Facts::Surface(card), false)),
                    (Some(stored), Some(s)) if !selected.is_empty() || self.cabinet.plate_card => {
                        let store = &self.wb.flags.store;
                        let flags_of = |id: u64| self::flags::device_flags(store, &shown, s, id);
                        let mut facts = cabinet_inspector::gather(
                            project, s, stored, &shown, &selected, &flags_of,
                        );
                        if let Some(j) = &judged {
                            cabinet_rules::annotate(&mut facts, &self.cabinet.rules, j);
                        }
                        self::surface_move::annotate(&mut facts, surfaces.as_ref());
                        // On the side away from the selection.
                        let centre = shown
                            .placements
                            .iter()
                            .filter(|p| selected.contains(&p.id))
                            .map(|p| p.footprint().x + p.footprint().w / 2.0)
                            .sum::<f64>()
                            / selected.len().max(1) as f64;
                        Some((facts, centre > shown.plate.width / 2.0))
                    }
                    _ => None,
                };

                // The rails, ducts and entries of the plate are not there to
                // pick on a door or a wall view.
                let plate_structure = structure.filter(|_| !on_surface);
                let mut view = cabinet_view(&shown, &tag_of);
                if let (Some(doc), Some(structure)) = (self.backend.document(), structure) {
                    // Bars, rails, ducts and entries are the plate's: a door or
                    // a wall view draws none of them.
                    if !on_surface {
                        view.busbars = busbar_views(doc.project(), structure);
                        mark_devices_on_busbars(&mut view);
                    }
                }
                self.cabinet.scene.set(&view);
                let untouched = self.cabinet.fit_state.is_some_and(|(size, zoom, centre)| {
                    let v = &self.cabinet.view.viewport;
                    same_view((v.center, v.zoom), (centre, zoom)) && (v.size - size).length() > 1.0
                });
                // Another surface has another size and place: fit it afresh,
                // and once more when its card has taken its share of the
                // window.
                if self.cabinet.fitted_surface.0 != self.cabinet.surface {
                    self.cabinet.fitted_surface = (self.cabinet.surface.clone(), 4);
                }
                if self.cabinet.fitted_surface.1 > 0 {
                    self.cabinet.fitted_surface.1 -= 1;
                    self.cabinet.fitted = None;
                    ui.ctx().request_repaint();
                }
                if self.cabinet.fitted != location || untouched {
                    // With the glands, which stand outside the plate.
                    let mut bounds = view_bounds(&view);
                    let rings = structure
                        .and_then(|s| self::entries::EntriesView::light(project, s))
                        .and_then(|v| v.ring_bounds());
                    if let Some(((x0, y0), (x1, y1))) = rings {
                        bounds = bounds.union(&novo_canvas::Aabb::new(
                            vec2(x0 as f32, y0 as f32),
                            vec2(x1 as f32, y1 as f32),
                        ));
                    }
                    self.cabinet.view.viewport.fit(&bounds, 24.0);
                    if rings.is_some() {
                        // The canvas's own first fit knows the scene only, not the
                        // glands: keep this view.
                        let v = self.cabinet.view.viewport;
                        self.cabinet.view.set_view(v.center, v.zoom);
                    }
                    self.cabinet.fitted = location.clone();
                    let v = &self.cabinet.view.viewport;
                    self.cabinet.fit_state = Some((v.size, v.zoom, v.center));
                }
                // Takes in what the solver published, whatever the bar shows:
                // at a narrow window the Heat toggle sits in More, unseen.
                self.cabinet.heat.poll(ui.ctx());
                let heat_input = self.cabinet.heat.on.then(|| {
                    // What the choice leaves out puts no heat in.
                    let mut in_machine = shown.clone();
                    in_machine
                        .placements
                        .retain(|p| !left_out.contains(&AnyId::Device(DeviceId::from(p.id))));
                    let items = super::heat::items_of(heat_project, &in_machine, &tag_of);
                    let air_rise_k = self.cabinet.heat.preview_air_rise(ui.ctx());
                    super::heat::Input {
                        plate: (shown.plate.width, shown.plate.height),
                        ambient: self.sizing.request().ambient_max,
                        items,
                        solution: self.cabinet.heat.solution(),
                        kept: self.cabinet.heat.kept(),
                        air_rise_k,
                    }
                });
                if let (Some(s), true) = (structure, heat_input.is_some()) {
                    let ambient = self.sizing.request().ambient_max;
                    let dragging = self.cabinet.drag.is_some();
                    self.cabinet.heat.machine = generation;
                    self.cabinet.heat.set_left_out(!left_out.is_empty());
                    self.cabinet.heat.sync_live(
                        heat_project,
                        s,
                        ambient,
                        dragging,
                        ui.input(|i| i.time),
                        ui.ctx(),
                    );
                }
                if self.cabinet.heat.take_request() {
                    match (structure, &heat_input) {
                        (Some(s), Some(input)) => {
                            super::heat::start_run(&mut self.cabinet.heat, heat_project, s, input)
                        }
                        _ => self
                            .cabinet
                            .heat
                            .fail("Open an enclosure with a mounting plate to simulate".into()),
                    }
                }
                self.cabinet.heat.advice.poll(ui.ctx());
                if self.cabinet.heat.advice.take_request() {
                    match structure {
                        Some(s) => {
                            let ambient = self.sizing.request().ambient_max;
                            let h = &mut self.cabinet.heat;
                            let fans =
                                crate::app::heat::sweep::fans_of(&mut h.cooling, heat_project);
                            h.advice
                                .start(heat_project, s, ambient, &h.settings, fans, &tag_of);
                        }
                        None => self.cabinet.heat.fail(
                            "Open an enclosure with a mounting plate to ask for cooling advice"
                                .into(),
                        ),
                    }
                }
                if self.cabinet.heat.whatif.pending() {
                    // The wizard previews its fixes in the 3D view.
                    self.switch_workspace(super::workspace::Workspace::View3d);
                    return;
                }
                self.cabinet.heat.layout.poll(ui.ctx());
                if self.cabinet.heat.layout.take_request() {
                    match structure {
                        Some(s) => {
                            let scenario = self.cabinet.heat.current_scenario();
                            self.cabinet
                                .heat
                                .layout
                                .start(heat_project, s, scenario, &tag_of);
                        }
                        None => self.cabinet.heat.fail(
                            "Open an enclosure with a mounting plate to search for a cooler layout"
                                .into(),
                        ),
                    }
                }
                if self.cabinet.heat.advice.is_open() {
                    let rows = crate::app::heat::sweep::three_d_rows(&self.cabinet.heat);
                    let heat = &mut self.cabinet.heat;
                    heat.advice
                        .observe(rows, &heat.settings.vents, project.revision());
                    let ambient = self.sizing.request().ambient_max;
                    let h = &mut self.cabinet.heat;
                    let fans = crate::app::heat::sweep::fans_of(&mut h.cooling, project);
                    let now_key = structure.map_or(0, |s| {
                        crate::app::heat::sweep::key_of(project, s, ambient, &h.settings, &fans)
                    });
                    let at = super::panel::right_of_left_card(
                        ui.ctx(),
                        ui.available_rect_before_wrap().min + egui::vec2(8.0, 8.0),
                    );
                    match self.cabinet.heat.advice.show(ui.ctx(), 1, now_key, at) {
                        Some(crate::app::heat::sweep::Ask::Again) => {
                            self.cabinet.heat.advice.request()
                        }
                        Some(crate::app::heat::sweep::Ask::Add(c)) => {
                            ask = Some(Ask::CoolingPair(c))
                        }
                        None => {}
                    }
                }
                let now_key = self.cabinet.heat.current_scenario().map(|(_, k)| k);
                if let Some(crate::app::heat::layout::Ask::Apply(s, moves)) =
                    self.cabinet.heat.layout.show(
                        ui.ctx(),
                        now_key,
                        super::panel::right_of_left_card(
                            ui.ctx(),
                            ui.available_rect_before_wrap().min + egui::vec2(8.0, 8.0),
                        ),
                    )
                {
                    ask = Some(Ask::CoolerLayout(s, moves));
                }
                let dragging = self.cabinet.drag.is_some();
                // The map goes under the canvas: it paints no background of
                // its own while the map is on.
                let backdrop = theme::canvas_style().background;
                self.cabinet.view.style.background = if self.cabinet.heat.under_canvas() {
                    novo_canvas::Color([0, 0, 0, 0])
                } else {
                    backdrop
                };
                let canvas_rect = ui.available_rect_before_wrap();
                if self.cabinet.heat.take_fit()
                    && let Some(input) = &heat_input
                {
                    let extent = self.cabinet.heat.extent_mm(input.plate.0);
                    let bounds = novo_canvas::Aabb::new(
                        vec2(0.0, 0.0),
                        vec2(extent as f32, input.plate.1 as f32),
                    );
                    self.cabinet.view.viewport.fit(&bounds, 24.0);
                }
                if let Some(input) = &heat_input {
                    let [r, g, b, a] = backdrop.0;
                    super::heat::paint_under(
                        ui,
                        canvas_rect,
                        &self.cabinet.view.viewport,
                        &mut self.cabinet.heat,
                        input,
                        dragging,
                        egui::Color32::from_rgba_unmultiplied(r, g, b, a),
                    );
                }
                self.cabinet.view.glide_secs =
                    super::motion::glide_secs(self.settings.reduce_motion);
                // The Align row docks under the plate while two or more
                // devices are selected.
                if layout.is_some()
                    && !has_plan
                    && !on_surface
                    && let n = self.cabinet_selected().len()
                    && n >= 2
                    && let Some(op) = self::group::align_bar(ui, n)
                {
                    ask = Some(Ask::Arrange(op));
                }
                // A fixed id: the Align row above comes and goes with the
                // selection and must not renumber the canvas (a drag in
                // progress would be lost).
                // Whether the view is still the fit: the canvas may adjust it while it takes
                // its new size (a pane opened beside it), and that must not count as the
                // person having moved it, or the plate is never fitted to the room left
                // (R2B31-7).
                let before = {
                    let v = &self.cabinet.view.viewport;
                    (v.size, v.zoom, v.center)
                };
                let fitted_view = self.cabinet.fit_state.is_some_and(|(_, zoom, centre)| {
                    same_view((before.2, before.1), (centre, zoom))
                });
                // What was picked before this frame's click, for a click on a run.
                let held = (
                    self.cabinet.view.selection.ids().to_vec(),
                    self.cabinet.rails.selected,
                );
                // While a tool takes clicks (Trim at point, an open menu, a ring or the plate
                // edge with the Entries tab open) a click is the tool's alone: it changes nothing that is picked. Read before
                // the frame, as a click can end the tool.
                // The menu closes on the press, before the click lands: remember it.
                if ui.input(|i| i.pointer.any_pressed()) {
                    self.cabinet.press_closes_menu = self.cabinet.menu.is_some();
                }
                let tool = self.cabinet.rails.trim || self.cabinet.press_closes_menu;
                // Set by a click on a wire's run in a split: whether it adds.
                let mut run_click = None;
                let out = ui
                    .push_id("cabinet_plate_canvas", |ui| {
                        self.cabinet.view.show(ui, self.cabinet.scene.scene())
                    })
                    .inner;
                let tool = tool
                    || !on_surface
                        && !out.fingers
                        && structure.is_some_and(|s| {
                            self::entries::takes_click(&self.cabinet, &out.response, project, s)
                        });
                let v = &self.cabinet.view.viewport;
                if fitted_view
                    && (v.size - before.0).length() > 1.0
                    && let Some((size, _, _)) = self.cabinet.fit_state
                {
                    self.cabinet.fit_state = Some((size, v.zoom, v.center));
                }
                if out.fingers {
                    // Two fingers move the view: what one of them had picked
                    // up is put back.
                    self.cabinet.drag = None;
                    self.cabinet.ghost = None;
                    self.cabinet.rails.drag = None;
                    self.cabinet.rails.resize = None;
                    self.cabinet.entries.drag = None;
                }
                cabinet_bar::note_rect_in(ui, "cabinet.canvas", "Plate", out.response.rect, false);
                self.cabinet.canvas_rect = Some(out.response.rect);
                if self.cabinet.heat.on
                    && !has_plan
                    && !on_surface
                    && let Some(s) = structure
                {
                    self::heat_panel::show(
                        ui.ctx(),
                        &mut self.cabinet.heat_panel,
                        &mut self.cabinet.heat,
                        heat_project,
                        s,
                        out.response.rect,
                    );
                }
                self.cabinet.heat.layout.paint(
                    &ui.painter_at(out.response.rect),
                    out.response.rect,
                    &self.cabinet.view.viewport,
                );
                let live = self.wb.live.on && !has_plan && !on_surface;
                // A wire followed across the split shows its run without the routes panel.
                // The run is the plate's: not over a door or wall, nor over a placing preview.
                let followed = self.split.active()
                    && self.cabinet.picked_wire.is_some()
                    && !has_plan
                    && !on_surface;
                if (self.cabinet.routes || live || followed)
                    && let Some(s) = structure
                {
                    let overlay = self.cabinet.routes_cache.get(project, s);
                    let rect = out.response.rect;
                    // A wire followed from another view is shown on its own, so it stands out:
                    // the other runs are the routes panel's.
                    let under = if followed && !live && !self.cabinet.routes {
                        cabinet_routes::hit(
                            out.response.hover_pos(),
                            rect,
                            &self.cabinet.view.viewport,
                            overlay,
                        )
                        .filter(|w| {
                            cabinet_routes::lit(project, overlay, self.cabinet.picked_wire)
                                .0
                                .contains(w)
                        })
                    } else {
                        cabinet_routes::draw(
                            &ui.painter_at(rect),
                            rect,
                            &self.cabinet.view.viewport,
                            overlay,
                            self.cabinet.picked_wire,
                            (live && !self.wb.live.cabinet.parts.colours_off)
                                .then_some(&self.wb.live.cabinet.parts),
                            self.cabinet.routes,
                            out.response.hover_pos(),
                        )
                    };
                    if followed && !live {
                        cabinet_routes::light(
                            ui,
                            rect,
                            &self.cabinet.view.viewport,
                            project,
                            overlay,
                            self.cabinet.picked_wire,
                        );
                    }
                    // The canvas's own click: one on a mark, card or window over it is not.
                    let clicked = out.response.clicked_by(egui::PointerButton::Primary) && !tool;
                    let line = |id: Option<u64>| {
                        id.and_then(|id| overlay.routes.iter().find(|r| r.wire == id))
                            .map(|r| r.hover())
                    };
                    self.cabinet.wires_seen = (
                        overlay
                            .routes
                            .iter()
                            .filter(|r| !r.free_air)
                            .map(|r| r.hover())
                            .collect(),
                        line(under),
                        line(self.cabinet.picked_wire),
                    );
                    {
                        use novo_routing::look::Basis;
                        let n = |b: Basis| {
                            overlay
                                .routes
                                .iter()
                                .filter(|r| !r.free_air && r.basis == b)
                                .count()
                        };
                        self.cabinet.wire_basis = format!(
                            "potential {}, pins {}, none {}",
                            n(Basis::Potential),
                            n(Basis::Pins),
                            n(Basis::None)
                        );
                    }
                    // In a split the pick is shared, so one click picks one thing: a click
                    // on a run takes the run, not also the device or duct under it.
                    if clicked && under.is_some() && self.split.active() {
                        run_click = Some(adding(ui));
                    }
                    // Ctrl or Shift on bare plate adds nothing and takes nothing out.
                    if clicked && (under.is_some() || !adding(ui)) {
                        // A click on a wire picks it; a second click on it, or on bare
                        // plate, lets go.
                        self.cabinet.picked_wire =
                            under.filter(|w| Some(*w) != self.cabinet.picked_wire);
                    }
                } else if on_surface && out.response.clicked() && !tool && !adding(ui) {
                    // No run is drawn over a door or wall: a click there is off the wire.
                    self.cabinet.picked_wire = None;
                }
                if self.wb.live.on && !has_plan {
                    let rect = out.response.rect;
                    let painter = ui.painter_at(rect);
                    let viewport = &self.cabinet.view.viewport;
                    let at = |x: f64, y: f64| {
                        let s = viewport.world_to_screen(vec2(x as f32, y as f32));
                        egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
                    };
                    let places: Vec<(u64, egui::Rect)> = shown
                        .placements
                        .iter()
                        .map(|p| {
                            let f = p.footprint();
                            let area =
                                egui::Rect::from_two_pos(at(f.x, f.y), at(f.x + f.w, f.y + f.h));
                            (p.id, area)
                        })
                        .collect();
                    for (id, area) in &places {
                        if let Some(state) = self.wb.live.cabinet.parts.devices.get(id) {
                            crate::app::live::cabinet::paint_device(&painter, *area, *state);
                        }
                    }
                    // The tags again, so no wire runs over a device's name.
                    let scene = self.cabinet.scene.scene();
                    let floor = self.cabinet.view.min_text_px;
                    for p in &shown.placements {
                        let item = scene.get(novo_canvas::cabinet::box_item(p.id));
                        for l in item.into_iter().flat_map(|i| &i.labels) {
                            let f = l.anchor.fractions();
                            crate::app::live::cabinet::paint_tag(
                                &painter,
                                at(f64::from(l.pos.x), f64::from(l.pos.y)),
                                egui::vec2(f.x, f.y),
                                &l.text,
                                (l.height * viewport.zoom).max(floor),
                            );
                        }
                    }
                    ui.scope(|ui| {
                        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                        self.wb.live.plate_controls(ui, project, &places);
                    });
                }
                // The pointer is on a mark of the EMC view (ring, badge, bond).
                let mut on_emc_mark = false;
                if self.cabinet.emc.on
                    && let Some(s) = structure
                {
                    let rect = out.response.rect;
                    let dark = ui.visuals().dark_mode;
                    let cache = &mut self.cabinet.routes_cache;
                    self.cabinet
                        .emc
                        .sync_plate(project, s, || cache.get(project, s).routes.clone());
                    let field = self.cabinet.emc.exposure();
                    if let Some(pic) = self.cabinet.emc.picture().cloned() {
                        let devices = self.emc_plate_devices(rect, &shown.placements);
                        let shown = super::emc::plate::Shown {
                            devices: &devices,
                            pic: &pic,
                            field: field.as_deref(),
                            layers: &self.cabinet.emc.layers,
                            selected: self.cabinet.emc.selected,
                        };
                        let picked = super::emc::plate::draw(
                            ui,
                            rect,
                            &self.cabinet.view.viewport,
                            &shown,
                            dark,
                            &mut on_emc_mark,
                        );
                        if let Some(h) = picked {
                            self.cabinet.emc.selected =
                                (self.cabinet.emc.selected != Some(h)).then_some(h);
                        }
                        let tag_of = |raw: u64| {
                            project
                                .get::<novo_core::Device>(novo_core::DeviceId::from(raw))
                                .and_then(|d| d.tag.device_code().map(|c| format!("-{c}")))
                                .unwrap_or_else(|| format!("device {raw}"))
                        };
                        // The plate has no view cube, so the panel starts at the top.
                        super::emc::view::panel(
                            ui.ctx(),
                            rect,
                            8.0,
                            &mut self.cabinet.emc,
                            &tag_of,
                        );
                        for (id, rect, label, clicked) in
                            std::mem::take(&mut self.cabinet.emc.marks)
                        {
                            anchors.push(cabinet_bar::Anchor {
                                id,
                                label,
                                rect,
                                clicked,
                            });
                        }
                        super::emc::view::legend(ui.ctx(), rect, &self.cabinet.emc, dark);
                    }
                }
                if let Some(mode) = self.wb.modes.commissioning.as_ref() {
                    let marks = super::commissioning::cabinet::marks(&mode.store, project, &shown);
                    if !marks.is_empty() {
                        let rect = out.response.rect;
                        let hovered = super::commissioning::cabinet::draw(
                            &ui.painter_at(rect),
                            rect,
                            &self.cabinet.view.viewport,
                            &marks,
                            novo_theme::Palette::of(ui).warning,
                            ui.ctx()
                                .pointer_hover_pos()
                                .filter(|_| out.response.hovered()),
                        );
                        if let Some(text) = hovered {
                            out.response.clone().on_hover_text(text);
                        }
                    }
                }
                let veiled = super::machine::left_out_boxes(project, &left_out, &shown);
                // Said in the device's own hover, so only one tooltip shows.
                let mut left_out_note: Option<String> = None;
                if !veiled.is_empty() {
                    let rect = out.response.rect;
                    let hovered = super::machine::draw_left_out(
                        &ui.painter_at(rect),
                        rect,
                        &self.cabinet.view.viewport,
                        &veiled,
                        ui.ctx()
                            .pointer_hover_pos()
                            .filter(|_| out.response.hovered()),
                    );
                    left_out_note = hovered;
                }
                if let (Some(s), false) = (structure, on_surface) {
                    let revision = project.revision();
                    let plate = s.raw();
                    let now = ui.input(|i| i.time);
                    if self.cabinet.drill_cue.stale(plate, revision) {
                        let holes = super::drill_cue::plate_holes(project, s);
                        self.cabinet.drill_cue.observe(plate, revision, &holes, now);
                    }
                    if let Some(now) = super::motion::clock(ui.ctx(), self.settings.reduce_motion)
                        && self.cabinet.drill_cue.running(now)
                    {
                        self.cabinet.drill_cue.paint(
                            &ui.painter_at(out.response.rect),
                            out.response.rect,
                            &self.cabinet.view.viewport,
                            now,
                            crate::theme::ui_palette().info,
                        );
                        ui.ctx()
                            .request_repaint_after(super::motion::frame_spacing(ui.ctx()));
                    } else if self.settings.reduce_motion || crate::control::still_pictures() {
                        self.cabinet.drill_cue.cues.clear();
                    }
                }
                if let Some(s) = structure {
                    let rect = out.response.rect;
                    let zoom = f64::from(self.cabinet.view.viewport.zoom.max(0.01));
                    if !on_surface {
                        self::rails::draw_grips(
                            &ui.painter_at(rect),
                            rect,
                            &self.cabinet.view.viewport,
                            project,
                            s,
                            (self.cabinet.rails.hover, self.cabinet.rails.selected),
                            ((14.0 / zoom).max(8.0), novo_theme::Palette::of(ui)),
                        );
                    }
                    let (openings, _) = novo_layout::model::openings_of(project, s);
                    let opening_tip = self::openings::draw(
                        &ui.painter_at(rect),
                        rect,
                        &self.cabinet.view.viewport,
                        &openings,
                        (
                            self.cabinet.surface.as_deref().unwrap_or(MAIN_PLATE),
                            &shown
                                .placements
                                .iter()
                                .map(|p| p.footprint())
                                .collect::<Vec<_>>(),
                            &shown
                                .ducts
                                .iter()
                                .map(|d| d.footprint())
                                .collect::<Vec<_>>(),
                        ),
                        novo_theme::Palette::of(ui),
                        ui.input(|i| i.pointer.hover_pos())
                            .filter(|_| out.response.hovered()),
                    );
                    if let Some(tip) = opening_tip {
                        out.response.clone().on_hover_text(tip);
                    }
                    if !on_surface
                        && !out.fingers
                        && let Some(a) =
                            self::entries::plate(&mut self.cabinet, ui, &out.response, project, s)
                    {
                        ask = Some(a);
                    }
                    if self.cabinet.rails.hover.is_some() {
                        out.response
                            .clone()
                            .on_hover_text("Drag to move. Click to select, Delete removes.");
                    }
                }
                if let Some(rail) = self.cabinet.rails.selected.filter(|_| !on_surface) {
                    let rect = out.response.rect;
                    let moved = self
                        .cabinet
                        .rails
                        .drag
                        .filter(|d| d.id == rail)
                        .map(|d| d.at);
                    let palette = novo_theme::Palette::of(ui);
                    let painter = ui.painter_at(rect);
                    let view = &self.cabinet.view.viewport;
                    let resizing = self.cabinet.rails.resize.filter(|r| r.id == rail);
                    let current = project.get::<novo_core::Rail>(novo_core::RailId::from(rail));
                    if let Some(edit) = resizing.and_then(|r| r.edit) {
                        // The piece the drag would leave, with its length.
                        self::rail_ends::draw_piece(
                            &painter,
                            (rect, view),
                            project,
                            rail,
                            (edit.x, edit.y, edit.length),
                            (
                                &self::rail_ends::edit_text(project, &edit),
                                edit.stop.is_some(),
                            ),
                            palette,
                        );
                    } else if let Some(r) = current {
                        let (x, y) = moved.unwrap_or((r.x, r.y));
                        let stopped = self
                            .cabinet
                            .rails
                            .drag
                            .filter(|d| d.id == rail)
                            .is_some_and(|d| d.stop.is_some());
                        let note = if stopped {
                            " - kept clear of what is in the way"
                        } else {
                            ""
                        };
                        self::rail_ends::draw_piece(
                            &painter,
                            (rect, view),
                            project,
                            rail,
                            (x, y, r.length),
                            (&format!("{:.0} mm{note}", r.length), stopped),
                            palette,
                        );
                    }
                    if current.is_some() {
                        let zoom = f64::from(view.zoom.max(0.01));
                        self::rail_ends::draw_handles(
                            &painter,
                            rect,
                            view,
                            project,
                            rail,
                            (self::rail_ends::handle_size(zoom), resizing.map(|r| r.end)),
                            palette,
                        );
                    }
                }
                if let Some(input) = &heat_input {
                    super::heat::paint_over(
                        ui,
                        out.response.rect,
                        &self.cabinet.view.viewport,
                        &mut self.cabinet.heat,
                        input,
                        dragging,
                    );
                }
                if let Some((facts, left)) = &inspector
                    && let Some(a) = cabinet_inspector::overlay(
                        ui.ctx(),
                        out.response.rect,
                        cabinet_inspector::Room {
                            left: *left,
                            ..Default::default()
                        },
                        facts,
                        project,
                        &mut self.cabinet.panel_fields,
                        cabinet_inspector::DoorView {
                            state: {
                                self.cabinet.door.stored_wall = structure
                                    .and_then(|s| project.get::<novo_core::Structure>(s))
                                    .and_then(|s| {
                                        s.properties.get(novo_layout::model::keys::WALL_THICKNESS)
                                    })
                                    .and_then(|v| match v {
                                        novo_core::Value::Float(f) => Some(*f),
                                        novo_core::Value::Int(i) => Some(*i as f64),
                                        _ => None,
                                    });
                                &mut self.cabinet.door
                            },
                            layout: &shown,
                            tag_of: &tag_of,
                            plates: &mut self.cabinet.maker_plates,
                        },
                    )
                {
                    ask = Some(a);
                }
                self.cabinet.plate_rect = Some(out.response.rect);
                // Right-click: select what is under the pointer and open the
                // plate menu for it.
                if let Some(click) = out.context_click.as_ref().filter(|_| layout.is_some()) {
                    use self::menu::{Face, PlateMenu, Target};
                    // The raw pointer, not the snapped point, which may sit on a
                    // grid line outside the box it was meant for.
                    let raw = ui.ctx().pointer_latest_pos().unwrap_or(egui::Pos2::ZERO);
                    let rect = out.response.rect;
                    let w = self
                        .cabinet
                        .view
                        .viewport
                        .screen_to_world(vec2(raw.x - rect.min.x, raw.y - rect.min.y));
                    let (wx, wy) = (f64::from(w.x), f64::from(w.y));
                    let _ = click;
                    let zoom = f64::from(self.cabinet.view.viewport.zoom.max(0.01));
                    let device = shown.placements.iter().rev().find(|p| {
                        let f = p.footprint();
                        wx >= f.x && wx <= f.right() && wy >= f.y && wy <= f.bottom()
                    });
                    let target = if let Some(p) = device {
                        // Right-click inside a selection keeps it, so the
                        // menu acts on the whole group.
                        if !self.cabinet_selected().contains(&p.id) {
                            self.cabinet.view.selection.apply(
                                [novo_canvas::cabinet::box_item(p.id)],
                                novo_canvas::selection::SelectOp::Replace,
                            );
                        }
                        self.cabinet.rails.selected = None;
                        Target::Device(p.id)
                    } else if let Some(rail) = plate_structure.and_then(|s| {
                        let slack = 3.0 * f64::from(self.cabinet.view.touch_scale()) / zoom;
                        self::rails::pick(project, s, wx, wy, slack)
                    }) {
                        self.cabinet.view.selection.clear();
                        self.cabinet.rails.selected = Some(rail);
                        Target::Rail(rail)
                    } else {
                        Target::Plate
                    };
                    let anchor = ui
                        .ctx()
                        .pointer_latest_pos()
                        .unwrap_or_else(|| out.response.rect.center());
                    self.cabinet.menu = Some(PlateMenu::new(Face::Plate, target, anchor));
                }
                if let Some(command) =
                    self::menu::show(ui.ctx(), &mut self.cabinet.menu, &self.wb.keymap)
                {
                    self.wb.queued.push(command);
                }
                // The problem triangles of this plate, over everything else.
                let drawn = match structure {
                    Some(st) if !on_surface => {
                        let clusters = self::flags::clusters(&self.wb.flags.store, &shown, st);
                        let open = self.wb.flags.open.map(|(id, _)| id);
                        self::flags::draw(
                            ui,
                            out.response.rect,
                            &self.cabinet.view.viewport,
                            &shown,
                            &clusters,
                            open,
                        )
                    }
                    _ => {
                        self::flags::set_drawn(0, 0);
                        Default::default()
                    }
                };
                if let Some(opened) = drawn.clicked {
                    self.wb.flags.open = Some(opened);
                }
                if let Some(id) = out.hovered.and_then(novo_canvas::cabinet::box_of)
                    && !drawn.hovered
                    && !on_emc_mark
                {
                    let flags = match structure {
                        Some(st) if !on_surface => {
                            self::flags::device_flags(&self.wb.flags.store, &shown, st, id)
                        }
                        _ => Vec::new(),
                    };
                    out.response.clone().on_hover_ui_at_pointer(|ui| {
                        // A floor on the width: next to the screen edge the
                        // tooltip used to shrink to one word per line (F30-1).
                        ui.set_min_width(260.0);
                        ui.set_max_width(420.0);
                        ui.strong(tag_of(id));
                        if let Some(note) = &left_out_note {
                            ui.label(note);
                            return;
                        }
                        // The triangle on the device has the numbers; the
                        // tooltip repeats them for a pointer on the box.
                        for f in &flags {
                            ui.label(format!("{}: {}", f.title, f.detail));
                        }
                    });
                }
                // Enter and Escape belong to the palette or a text field when
                // one is open.
                let typing = self.wb.field.is_open()
                    || self.wb.jump.occurrences.is_some()
                    || self.modal_open()
                    || ui.ctx().egui_wants_keyboard_input();
                let (enter, escape) = ui.input(|i| {
                    (
                        !typing && i.key_pressed(egui::Key::Enter),
                        !typing && i.key_pressed(egui::Key::Escape),
                    )
                });
                // Escape closes the plate card, then the rules panel, before
                // it does anything else.
                // A drag in progress takes the Escape first (it cancels the
                // drag below), whatever card is open.
                let dragging = self.cabinet.drag.is_some()
                    || self.cabinet.rails.drag.is_some()
                    || self.cabinet.rails.resize.is_some();
                if escape
                    && !has_plan
                    && !dragging
                    && (self.cabinet.plate_card || self.cabinet.rules.editor_open)
                {
                    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                    if self.cabinet.plate_card {
                        self.cabinet.plate_card = false;
                        self.cabinet.maker_plates.reset();
                    } else {
                        self.cabinet.rules.editor_open = false;
                    }
                }
                if has_plan && enter {
                    ask = Some(Ask::Accept);
                } else if has_plan && escape {
                    ask = Some(Ask::Cancel);
                } else if let Some(layout) = &layout {
                    let on_plate = shown;
                    // Dropping a device from the list.
                    if let (Some(id), Some(at)) =
                        (out.response.dnd_release_payload::<u64>(), out.cursor_raw)
                        && let Some(c) = cands.iter().find(|c| c.id == *id)
                    {
                        let (x, y) = rail_landing(
                            layout,
                            c.id,
                            (c.size.width, c.size.height),
                            layout.snapped_clear(
                                c.id,
                                c.size,
                                f64::from(at.x) - c.size.width / 2.0,
                                f64::from(at.y) - c.size.height / 2.0,
                            ),
                        );
                        ask = Some(Ask::Drop(*id, x, y));
                    }
                    // The landing box of a device dragged in from the list.
                    self.cabinet.ghost = None;
                    // While the list row is being dragged egui counts no other widget as
                    // hovered, so the canvas reports no cursor: take the pointer itself
                    // (PC2-284).
                    let under_drag = out.cursor_raw.or_else(|| {
                        let p = out
                            .response
                            .contains_pointer()
                            .then(|| ui.input(|i| i.pointer.latest_pos()))
                            .flatten()?;
                        let rect = out.response.rect;
                        Some(
                            self.cabinet
                                .view
                                .viewport
                                .screen_to_world(vec2(p.x - rect.min.x, p.y - rect.min.y)),
                        )
                    });
                    if let (Some(id), Some(at)) =
                        (out.response.dnd_hover_payload::<u64>(), under_drag)
                        && let Some(c) = cands.iter().find(|c| c.id == *id)
                    {
                        let (x, y) = rail_landing(
                            layout,
                            c.id,
                            (c.size.width, c.size.height),
                            layout.snapped_clear(
                                c.id,
                                c.size,
                                f64::from(at.x) - c.size.width / 2.0,
                                f64::from(at.y) - c.size.height / 2.0,
                            ),
                        );
                        self.cabinet.ghost = Some((*id, x, y));
                    }
                    // Dragging a placed device: egui starts a drag a few
                    // points after the press, so the box is the one under
                    // the press, not under the pointer now.
                    let press = ui.input(|i| i.pointer.press_origin());
                    // egui only calls it a drag after about 6 points, which on a full plate is
                    // more than 5 mm: a short drag moved nothing (F30-8). A press held on the
                    // plate that has moved 2 points starts the drag too.
                    let short_drag = self.cabinet.drag.is_none()
                        && ui.rect_contains_pointer(out.response.rect)
                        && ui.input(|i| {
                            i.pointer.primary_down()
                                && i.pointer
                                    .press_origin()
                                    .zip(i.pointer.latest_pos())
                                    .is_some_and(|(a, b)| moved_enough_to_drag(a, b))
                        });
                    // Only once per drag: `on_plate` shows the dragged device where it
                    // would land, so starting again (egui's own start comes a few points
                    // after the short one) would measure the grip from there and the
                    // device would jump past the pointer.
                    if (out.response.drag_started_by(egui::PointerButton::Primary) || short_drag)
                        && self.cabinet.drag.is_none()
                        && !out.fingers
                        && let Some(press) = press
                    {
                        let rect = out.response.rect;
                        let world = self
                            .cabinet
                            .view
                            .viewport
                            .screen_to_world(vec2(press.x - rect.min.x, press.y - rect.min.y));
                        let (wx, wy) = (f64::from(world.x), f64::from(world.y));
                        let zoom = f64::from(self.cabinet.view.viewport.zoom.max(0.01));
                        // Grips are wider for a finger.
                        let finger = f64::from(self.cabinet.view.touch_scale());
                        let on_entry = self.cabinet.entries_open
                            && plate_structure.is_some_and(|s| {
                                self::entries::EntriesView::light(project, s)
                                    .and_then(|v| {
                                        self::entries::pick(&v, wx, wy, 6.0 * finger / zoom)
                                    })
                                    .is_some()
                            });
                        let on_grip = on_entry
                            || plate_structure.is_some_and(|s| {
                                self::rails::pick_grip(
                                    project,
                                    s,
                                    wx,
                                    wy,
                                    3.0 * finger / zoom,
                                    (14.0 * finger / zoom).max(8.0),
                                )
                                .is_some()
                            })
                            || self
                                .cabinet
                                .rails
                                .selected
                                .filter(|_| !on_surface)
                                .is_some_and(|id| {
                                    self::rail_ends::pick_end(
                                        project,
                                        id,
                                        wx,
                                        wy,
                                        3.0 * finger / zoom,
                                        self::rail_ends::handle_size(zoom),
                                    )
                                    .is_some()
                                });
                        if !on_grip
                            && let Some(p) = on_plate.placements.iter().rev().find(|p| {
                                let f = p.footprint();
                                wx >= f.x && wx <= f.right() && wy >= f.y && wy <= f.bottom()
                            })
                        {
                            let f = p.footprint();
                            // A device in a selection of several carries the
                            // selection; any other device is picked first.
                            let mut group = Vec::new();
                            if self.cabinet_selected().contains(&p.id) {
                                let picked = self.cabinet_selected();
                                group = on_plate
                                    .placements
                                    .iter()
                                    .filter(|q| picked.contains(&q.id))
                                    .map(|q| (q.id, q.x, q.y))
                                    .collect();
                            } else {
                                self.cabinet.view.selection.apply(
                                    [novo_canvas::cabinet::box_item(p.id)],
                                    novo_canvas::selection::SelectOp::Replace,
                                );
                                self.cabinet.rails.selected = None;
                            }
                            self.cabinet.drag = Some(Drag {
                                id: p.id,
                                group,
                                grab: vec2(world.x - f.x as f32, world.y - f.y as f32),
                                at: (f.x, f.y),
                            });
                        }
                    }
                    // A rail or duct is picked by a click on it, away from the
                    // devices, and dragged to move it.
                    if let Some(s) = plate_structure {
                        let rect = out.response.rect;
                        let to_world = |p: egui::Pos2| {
                            let w = self
                                .cabinet
                                .view
                                .viewport
                                .screen_to_world(vec2(p.x - rect.min.x, p.y - rect.min.y));
                            (f64::from(w.x), f64::from(w.y))
                        };
                        let on_device = |(wx, wy): (f64, f64)| {
                            layout.placements.iter().any(|p| {
                                let f = p.footprint();
                                wx >= f.x && wx <= f.right() && wy >= f.y && wy <= f.bottom()
                            })
                        };
                        let zoom = f64::from(self.cabinet.view.viewport.zoom.max(0.01));
                        let finger = f64::from(self.cabinet.view.touch_scale());
                        let slack = 3.0 * finger / zoom;
                        let grip = (14.0 * finger / zoom).max(8.0);
                        // A grip wins over the devices on its rail; the rail
                        // itself only where no device is.
                        let pick_at = |w: (f64, f64)| {
                            self::rails::pick_grip(project, s, w.0, w.1, slack, grip).or_else(
                                || {
                                    if on_device(w) {
                                        None
                                    } else {
                                        self::rails::pick(project, s, w.0, w.1, slack)
                                    }
                                },
                            )
                        };
                        self.cabinet.rails.hover = if self.cabinet.drag.is_some() {
                            None
                        } else {
                            out.response.hover_pos().and_then(|p| pick_at(to_world(p)))
                        };
                        let hs = self::rail_ends::handle_size(zoom);
                        let selected_rail = self.cabinet.rails.selected;
                        let end_at = |w: (f64, f64)| {
                            selected_rail.and_then(|id| {
                                self::rail_ends::pick_end(project, id, w.0, w.1, slack, hs)
                                    .map(|end| (id, end))
                            })
                        };
                        let horizontal = |id: u64| {
                            project
                                .get::<novo_core::Rail>(novo_core::RailId::from(id))
                                .is_some_and(|r| !r.vertical)
                        };
                        let over_end = out
                            .response
                            .hover_pos()
                            .and_then(|p| end_at(to_world(p)))
                            .filter(|_| self.cabinet.drag.is_none());
                        if self.cabinet.rails.trim {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                self.cabinet.rails.trim = false;
                            }
                        } else if let Some(r) = self.cabinet.rails.resize {
                            ui.ctx().set_cursor_icon(if horizontal(r.id) {
                                egui::CursorIcon::ResizeHorizontal
                            } else {
                                egui::CursorIcon::ResizeVertical
                            });
                        } else if let Some((id, _)) = over_end {
                            ui.ctx().set_cursor_icon(if horizontal(id) {
                                egui::CursorIcon::ResizeHorizontal
                            } else {
                                egui::CursorIcon::ResizeVertical
                            });
                        } else if self.cabinet.rails.drag.is_some() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        } else if self.cabinet.rails.hover.is_some() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        if out.response.clicked_by(egui::PointerButton::Primary)
                            && !out.fingers
                            && let Some(p) = out.response.interact_pointer_pos()
                        {
                            let w = to_world(p);
                            if self.cabinet.rails.trim {
                                // Trim at point: the shorter side of the click
                                // comes off. A click off the piece ends it.
                                let hit = self.cabinet.rails.selected.filter(|&id| {
                                    self::rails::pick(project, s, w.0, w.1, slack) == Some(id)
                                });
                                if let Some(id) = hit
                                    && let Some(r) =
                                        project.get::<novo_core::Rail>(novo_core::RailId::from(id))
                                {
                                    let (along, start) =
                                        if r.vertical { (w.1, r.y) } else { (w.0, r.x) };
                                    let end = if along - start < r.length / 2.0 {
                                        novo_layout::railedit::End::Start
                                    } else {
                                        novo_layout::railedit::End::Finish
                                    };
                                    let at = if layout.grid > 0.0 {
                                        (along / layout.grid).round() * layout.grid
                                    } else {
                                        along
                                    };
                                    edit_ask = Some(self::rails::RailAsk::TrimAt { id, end, at });
                                } else {
                                    self.cabinet.rails.trim = false;
                                }
                            } else {
                                self.cabinet.rails.selected = pick_at(w);
                            }
                        }
                        if self.cabinet.drag.is_none()
                            && !out.fingers
                            && out.response.drag_started_by(egui::PointerButton::Primary)
                            && let Some(press) = press
                        {
                            let w = to_world(press);
                            if let Some((id, end)) = end_at(w).filter(|_| !self.cabinet.rails.trim)
                            {
                                self.cabinet.rails.resize = Some(self::rail_ends::ResizeDrag {
                                    id,
                                    end,
                                    edit: None,
                                });
                            } else if !self.cabinet.rails.trim
                                && let Some(id) = pick_at(w)
                                && let Some(r) =
                                    project.get::<novo_core::Rail>(novo_core::RailId::from(id))
                            {
                                self.cabinet.rails.selected = Some(id);
                                self.cabinet.rails.drag = Some(self::rails::RailDrag {
                                    id,
                                    grab: (w.0 - r.x, w.1 - r.y),
                                    at: (r.x, r.y),
                                    stop: None,
                                });
                            }
                        }
                        let tol = 8.0 / zoom;
                        if let (Some(d), Some(at)) =
                            (self.cabinet.rails.drag.as_mut(), out.cursor_raw)
                            && let Some(m) = novo_layout::railedit::move_to(
                                layout,
                                d.id,
                                f64::from(at.x) - d.grab.0,
                                f64::from(at.y) - d.grab.1,
                                tol,
                            )
                        {
                            d.at = (m.x, m.y);
                            d.stop = m.stop;
                        }
                        if let (Some(d), Some(at)) =
                            (self.cabinet.rails.resize.as_mut(), out.cursor_raw)
                            && let Some(r) =
                                project.get::<novo_core::Rail>(novo_core::RailId::from(d.id))
                        {
                            let target = if r.vertical {
                                f64::from(at.y)
                            } else {
                                f64::from(at.x)
                            };
                            d.edit =
                                novo_layout::railedit::resize_end(layout, d.id, d.end, target, tol);
                        }
                        if out.response.drag_stopped()
                            && let Some(d) = self.cabinet.rails.drag.take()
                        {
                            move_rail = Some(d);
                        }
                        if out.response.drag_stopped()
                            && let Some(d) = self.cabinet.rails.resize.take()
                            && let Some(edit) = d.edit
                        {
                            edit_ask = Some(self::rails::RailAsk::Resize(d.id, edit));
                        }
                    }
                    // After the canvas and the ducts have had the click.
                    // A tool's click gives back what the canvas and the ducts took of it.
                    let tools_click = tool && out.response.clicked_by(egui::PointerButton::Primary);
                    if let Some(keeps) = run_click.or(tools_click.then_some(true)) {
                        let (devices, duct) = if keeps {
                            (held.0, held.1)
                        } else {
                            (Vec::new(), None)
                        };
                        self.cabinet
                            .view
                            .selection
                            .apply(devices, novo_canvas::selection::SelectOp::Replace);
                        self.cabinet.rails.selected = duct;
                    }
                    if let (Some(d), Some(at)) = (self.cabinet.drag.as_mut(), out.cursor_raw) {
                        let at = layout.snapped_clear(
                            d.id,
                            novo_layout::Size {
                                width: 0.0,
                                height: 0.0,
                                guessed: true,
                            },
                            f64::from(at.x - d.grab.x),
                            f64::from(at.y - d.grab.y),
                        );
                        d.at = layout
                            .placements
                            .iter()
                            .find(|p| p.id == d.id)
                            .map_or(at, |p| {
                                let f = p.footprint();
                                rail_landing(layout, d.id, (f.w, f.h), at)
                            });
                    }
                    if out.response.drag_stopped()
                        && let Some(d) = self.cabinet.drag.take()
                    {
                        ask = Some(if d.group.len() > 1 {
                            Ask::MoveGroup(self::group::landings(layout, &d.group, d.id, d.at))
                        } else {
                            Ask::Drop(d.id, d.at.0, d.at.1)
                        });
                    }
                    // Arrow keys nudge the selected rail or duct by a grid
                    // step (1 mm with Shift) when no device is selected and
                    // no text field has the keys.
                    if self.cabinet.rails.drag.is_none()
                        && self.cabinet_selected().is_empty()
                        && !ui.ctx().egui_wants_keyboard_input()
                        && let Some(id) = self.cabinet.rails.deletable(project)
                        && let Some(r) = project.get::<novo_core::Rail>(novo_core::RailId::from(id))
                    {
                        // Plain Up and Down are the schematic's strip keys, so
                        // the app hands them over as commands.
                        let from_keys = |name: &str| {
                            f64::from(self.cabinet.keys.iter().filter(|k| *k == name).count() as i32)
                        };
                        let (up, down) = (
                            from_keys("terminal.strip_up"),
                            from_keys("terminal.strip_down"),
                        );
                        let (dx, dy, fine) = ui.input(|i| {
                            let key = |k| i.key_pressed(k);
                            (
                                f64::from(
                                    i32::from(key(egui::Key::ArrowRight))
                                        - i32::from(key(egui::Key::ArrowLeft)),
                                ),
                                f64::from(
                                    i32::from(key(egui::Key::ArrowDown))
                                        - i32::from(key(egui::Key::ArrowUp)),
                                ) + down
                                    - up,
                                i.modifiers.shift
                                    || i.events.iter().any(|e| {
                                        matches!(e, egui::Event::Key { pressed: true, modifiers, .. } if modifiers.shift)
                                    }),
                            )
                        });
                        if dx != 0.0 || dy != 0.0 {
                            let step = if fine || layout.grid <= 0.0 {
                                1.0
                            } else {
                                layout.grid
                            };
                            move_rail = Some(self::rails::RailDrag {
                                id,
                                grab: (0.0, 0.0),
                                at: (r.x + dx * step, r.y + dy * step),
                                stop: None,
                            });
                        }
                    }
                    // Rotate and delete act on the selected devices, and
                    // Delete on the selected rail when no device is.
                    let selected = self.cabinet_selected();
                    // Arrow keys nudge the selected devices by a grid step
                    // (1 mm with Shift).
                    if !selected.is_empty()
                        && self.cabinet.drag.is_none()
                        && !ui.ctx().egui_wants_keyboard_input()
                    {
                        let (dx, dy, fine) = ui.input(|i| {
                            let key = |k| f64::from(i32::from(i.key_pressed(k)));
                            (
                                key(egui::Key::ArrowRight) - key(egui::Key::ArrowLeft),
                                key(egui::Key::ArrowDown) - key(egui::Key::ArrowUp),
                                // Shift as held, or as the arrow key itself
                                // says it was pressed (a key event carries its
                                // own modifiers).
                                i.modifiers.shift
                                    || i.events.iter().any(|e| {
                                        matches!(e, egui::Event::Key { pressed: true, modifiers, .. } if modifiers.shift)
                                    }),
                            )
                        });
                        if dx != 0.0 || dy != 0.0 {
                            let step = if fine || layout.grid <= 0.0 {
                                1.0
                            } else {
                                layout.grid
                            };
                            let moves =
                                self::group::nudged(layout, &selected, dx * step, dy * step);
                            if !moves.is_empty() {
                                ask = Some(Ask::MoveGroup(moves));
                            }
                        }
                    }
                    for key in std::mem::take(&mut self.cabinet.keys) {
                        match key.as_str() {
                            "edit.select_all" => {
                                self.cabinet.view.selection.apply(
                                    on_plate
                                        .placements
                                        .iter()
                                        .map(|p| novo_canvas::cabinet::box_item(p.id)),
                                    novo_canvas::selection::SelectOp::Replace,
                                );
                                self.cabinet.rails.selected = None;
                            }
                            "edit.rotate" if !selected.is_empty() => {
                                ask = Some(Ask::Rotate(selected.clone()));
                            }
                            "edit.delete" if !selected.is_empty() => {
                                ask = Some(Ask::Remove(selected.clone()));
                            }
                            "cabinet.plate" => {
                                ask = Some(Ask::TogglePlateCard);
                            }
                            id if id.starts_with("cabinet.arrange_") && !has_plan => {
                                if let Some(tool) = self::arrange::tool_id(id) {
                                    ask = Some(Ask::AutoArrange(tool, selected.clone()));
                                }
                            }
                            "cabinet.place-all" if (unplaced > 0 || homeless > 0) && !has_plan => {
                                ask = Some(Ask::PlaceAll);
                                place_all_keyed = true;
                            }
                            "cabinet.place-all" if !has_plan => {
                                all_placed_note = true;
                            }
                            "edit.delete" => {
                                delete_rail = self.cabinet.rails.deletable(project);
                            }
                            _ => {}
                        }
                    }
                } else {
                    self.cabinet.drag = None;
                    self.cabinet.ghost = None;
                    self.cabinet.keys.clear();
                }
                // A safety net for a drag the canvas never saw end: the
                // button went up where no canvas response saw it (over a
                // docked window or panel, outside the program, with a
                // modal open), or Enter/Escape took the frame. Without it
                // the part stayed on the pointer and could not be put down.
                // Escape cancels; a released button drops where it last was.
                // The same for a rail or duct being moved or resized.
                if (self.cabinet.rails.drag.is_some() || self.cabinet.rails.resize.is_some())
                    && ui.input(|i| !i.pointer.primary_down() || i.key_pressed(egui::Key::Escape))
                {
                    self.cabinet.rails.drag = None;
                    self.cabinet.rails.resize = None;
                }
                if let Some(d) = self.cabinet.drag.clone() {
                    let (down, escape, focused) = ui.input(|i| {
                        (
                            i.pointer.primary_down(),
                            i.key_pressed(egui::Key::Escape),
                            i.focused,
                        )
                    });
                    if escape || !focused {
                        self.cabinet.drag = None;
                        self.cabinet.ghost = None;
                    } else if !down {
                        self.cabinet.drag = None;
                        self.cabinet.ghost = None;
                        if ask.is_none() {
                            ask = Some(match (&layout, d.group.len() > 1) {
                                (Some(l), true) => {
                                    Ask::MoveGroup(self::group::landings(l, &d.group, d.id, d.at))
                                }
                                _ => Ask::Drop(d.id, d.at.0, d.at.1),
                            });
                        }
                    }
                }
            }
            None => {
                // A search asked for here (also from the 3D Heat panel) has
                // nothing to run on: drop it, or the 3D view would send the
                // person back here on every visit.
                self.cabinet.heat.layout.drop_for_missing_plate();
                // Ctrl+T and the command field switch the table on without
                // asking the bar, so the plate is checked here: there is no
                // table without a plate, and silence reads as a dead key.
                if structure.is_some() && ask.is_none() && std::mem::take(&mut self.cabinet.table) {
                    ask = Some(Ask::ToggleTable);
                }
                let search_asked = self.cabinet.heat.layout.needs_plate();
                // The empty state names the next step and puts its button
                // right under the sentence, not at the far end of the bar.
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        let (short, long) = match (&location, structure) {
                            (None, _) => (
                                "No panel yet",
                                "Create a cabinet, or give a page a panel name (+K1), to lay it out.",
                            ),
                            (Some(_), None) => (
                                "No cabinet yet",
                                "Create a cabinet to set its plate and place devices.",
                            ),
                            _ => (
                                "No mounting plate yet",
                                "Set the size of the mounting plate to start placing devices. You can change the size later under Plate setup.",
                            ),
                        };
                        ui.label(short);
                        super::window_help::mark(ui, long);
                    });
                    if search_asked {
                        ui.horizontal(|ui| {
                            ui.label("Cooler layout needs a plate");
                            super::window_help::mark(
                                ui,
                                "Set the plate size, then search again.",
                            );
                        });
                    }
                    ui.add_space(8.0);
                    match (&location, structure) {
                        (None, _) => {
                            // The same form as Pages > New > Cabinet: it names the
                            // panel and gives its first page the name.
                            if cabinet_bar::primary(ui, icons::CUBE, "New cabinet...", None, true)
                                .clicked()
                            {
                                ask = Some(Ask::NewCabinetForm);
                            }
                        }
                        (Some(l), None) => {
                            if cabinet_bar::primary(ui, icons::CUBE, "Create cabinet", None, true)
                                .clicked()
                            {
                                ask = Some(Ask::CreateCabinet(l.clone()));
                            }
                        }
                        (Some(_), Some(s)) => {
                            if cabinet_bar::primary(
                                ui,
                                icons::RULER,
                                "Set plate 600 x 800 mm",
                                None,
                                true,
                            )
                            .clicked()
                            {
                                ask = Some(Ask::SetPlate(s));
                            }
                            ui.add_space(4.0);
                            if locations.len() > 1 {
                                ui.add_space(10.0);
                                if ui
                                    .button(format!(
                                        "{}  Set plates and place every panel",
                                        icons::SQUARES_FOUR
                                    ))
                                    .on_hover_text(
                                        "Gives each panel with devices a plate that holds them and \
                                         places them by the rules (one undo step). Empty panels are skipped.",
                                    )
                                    .clicked()
                                {
                                    ask = Some(Ask::PlaceEveryPanel);
                                }
                            }
                        }
                    }
                });
            }
        }

        if let (Some(plate), Some(s)) = (self.sizing.apply.take(), structure) {
            ask = Some(Ask::SetPlateSize(s, plate));
        }
        if let (Some(e), Some(_)) = (self.sizing.use_enclosure.take(), structure) {
            ask = Some(super::sizing::use_enclosure_ask(&e));
        }
        if let (Some((device, text)), Some(_)) = (self.sizing.set_loss.take(), structure) {
            ask = Some(Ask::SetPanelValue(self::panel::PanelEdit {
                device,
                key: novo_parts::keys::POWER_LOSS_W,
                text,
            }));
        }
        super::sizing::show_editor(ui.ctx(), &mut self.sizing);
        let rules_canvas = self
            .cabinet
            .plate_rect
            .unwrap_or_else(|| ui.ctx().content_rect());
        let surface_rules =
            structure.map(|s| (s, novo_layout::rules::model::surface_rules(project, s).0));
        if let Some(a) = cabinet_rules::show_rules_window(
            ui.ctx(),
            &mut self.cabinet.rules,
            rules_canvas,
            surface_rules.as_ref().map(|(s, r)| (*s, r)),
        ) {
            ask = Some(a);
        }
        let mut rail_ask = self::rails::show_window(
            ui.ctx(),
            &mut self.cabinet.rails,
            project,
            structure,
            rails_chip.as_ref(),
        );

        if let Some(id) = delete_rail {
            rail_ask = Some(self::rails::RailAsk::Delete(id));
        }
        if let Some(d) = move_rail {
            rail_ask = Some(self::rails::RailAsk::MoveTo(d.id, d.at.0, d.at.1));
        }
        if edit_ask.is_some() {
            rail_ask = edit_ask;
        }
        if all_placed_note {
            let text = if off_plate > 0 {
                format!(
                    "Every device that belongs on the plate is placed; {off_plate} in the field or on the door"
                )
            } else {
                "Every device of this panel is placed".to_owned()
            };
            self.message(Level::Info, text);
        }
        anchors.extend(cabinet_bar::take_noted(ui.ctx()));
        // The shortcut ticks a lesson's "click Place all" step like the button.
        if place_all_keyed {
            self.learn_event(novo_learn::Event::Clicked("cabinet.place_all".into()));
        }
        for a in anchors {
            self.anchor(a.id, a.rect, a.label);
            if a.clicked {
                self.learn_event(novo_learn::Event::Clicked(a.id.to_owned()));
                self.learn_bar_button(a.id);
            }
        }
        for text in notices {
            self.message(Level::Warning, text);
        }
        if open_issues {
            self.learn_command("check.problems");
            self.show_issues(true);
            // The plate's own count lists the flags it counted (F30-4).
            self.wb.issue_ui.plate_only = layout.as_ref().zip(structure).map(|(l, st)| {
                self::flags::plate_flags(&self.wb.flags.store, l, st)
                    .into_iter()
                    .map(|f| f.id)
                    .collect()
            });
        }
        let ask = ask
            .or_else(|| std::mem::take(&mut self.cabinet.place_all_next).then_some(Ask::PlaceAll));
        if let Some(ask) = ask {
            self.cabinet_ask(ask, structure, layout, &cands);
        }
        self.show_cabinet_layouts(ui.ctx());
        if let Some(rail_ask) = rail_ask {
            self.cabinet_rail_ask(structure, rail_ask);
        }
        if let Some(id) = sizing_lesson {
            self.learn_run_command_lesson(&id);
        }
        if size_tab_opened {
            self.learn_command("cabinet.size-enclosure");
        }
    }

    /// Tells what the surface rules did to `Place all`: the devices that
    /// belong on another surface and are not on the plate plan, and rules
    /// that could not be used. Returns how many devices were sent to another
    /// surface.
    fn surface_rule_messages(
        &mut self,
        structure: Option<StructureId>,
        layout: &CabinetLayout,
    ) -> usize {
        self.cabinet.surface_preview.clear();
        let (Some(s), Some(project)) = (structure, self.backend.document().map(|d| d.project()))
        else {
            return 0;
        };
        let split = cabinet_rules::surface_split(project, s, layout);
        let plans = cabinet_rules::surface_plans(project, s, layout, &split);
        let tag = |id: u64| {
            project
                .get::<novo_core::Device>(novo_core::DeviceId::from(id))
                .map_or_else(|| format!("device {id}"), |d| d.tag.to_string())
        };
        let sent: usize = split.others.iter().map(|(_, specs)| specs.len()).sum();
        let mut notes: Vec<(Level, String)> = split
            .problems
            .iter()
            .map(|p| (Level::Warning, p.clone()))
            .collect();
        for (surface, specs) in &split.others {
            let tags: Vec<String> = specs.iter().map(|sp| tag(sp.id)).collect();
            let rule = novo_layout::surface_rules::RULE_SURFACE;
            let plan = plans
                .iter()
                .find(|(name, _)| name == surface)
                .map(|(_, p)| p);
            notes.push(match plan {
                Some(plan) => {
                    let left: Vec<String> = plan.unplaced.iter().map(|&id| tag(id)).collect();
                    let fits = format!(
                        "By the surface rules {} go on the {surface} [{rule}]; Enter places them there with the plate plan; pick the {surface} in the Surface picker to see them",
                        tags.join(", ")
                    );
                    if left.is_empty() {
                        (Level::Info, fits)
                    } else {
                        (
                            Level::Warning,
                            format!("{fits}. {} do not fit on the {surface}", left.join(", ")),
                        )
                    }
                }
                None => (
                    Level::Info,
                    format!(
                        "By the surface rules {} belong on the {surface} [{rule}] and are not placed on the plate",
                        tags.join(", ")
                    ),
                ),
            });
        }
        for (level, text) in notes {
            self.message(level, text);
        }
        self.cabinet.surface_preview = plans
            .into_iter()
            .filter(|(_, p)| !p.placements.is_empty())
            .collect();
        sent
    }

    /// What Place all leaves off the plate, by name with the reason: devices
    /// that do not fit, and devices no cabinet takes because their tag has
    /// no location while the project has several. `None` when all is placed.
    fn left_out_text(
        &self,
        structure: Option<StructureId>,
        plan: &novo_layout::plan::Plan,
    ) -> Option<String> {
        let project = self.backend.document()?.project();
        let tag = |id: u64| {
            project
                .get::<novo_core::Device>(novo_core::DeviceId::from(id))
                .map_or_else(|| format!("device {id}"), |d| d.tag.to_string())
        };
        // One entry per reason: a few devices are named, many are counted, so
        // a plate that is too small gives one line and not a page of them.
        let mut by_reason: Vec<(String, Vec<String>)> = Vec::new();
        for &id in &plan.unplaced {
            let why = self
                .cabinet
                .rules
                .explain
                .as_ref()
                .and_then(|e| e.unplaced.iter().find(|(u, _)| *u == id))
                .map_or("no room left on the plate", |(_, why)| why.text());
            match by_reason.iter_mut().find(|(w, _)| w == why) {
                Some((_, tags)) => tags.push(tag(id)),
                None => by_reason.push((why.to_owned(), vec![tag(id)])),
            }
        }
        const NAMED: usize = 5;
        let mut parts: Vec<String> = by_reason
            .into_iter()
            .flat_map(|(why, tags)| {
                if tags.len() <= NAMED {
                    tags.into_iter()
                        .map(|t| format!("{t} ({why})"))
                        .collect::<Vec<_>>()
                } else {
                    vec![format!(
                        "{} devices ({why}), for example {} and {} more",
                        tags.len(),
                        tags[..3].join(", "),
                        tags.len() - 3
                    )]
                }
            })
            .collect();
        if let Some(s) = structure {
            parts.extend(novo_layout::model::without_enclosure(project, s).into_iter().map(
                |id| {
                    format!(
                        "{} (its tag has no location, and the project has several cabinets: add the cabinet's, for example +CAB1)",
                        tag(id)
                    )
                },
            ));
        }
        // Devices that did not fit have a way out: a bigger box.
        let hint = if plan.unplaced.is_empty() {
            ""
        } else {
            ". Size enclosure picks a box that holds them"
        };
        (!parts.is_empty()).then(|| format!("Not placed: {}{hint}", parts.join("; ")))
    }

    /// The plate the Cabinet shows, with its stored layout and the devices
    /// that could go on it: what a canvas action works on. Used by lesson
    /// steps ("Do it for me" and the replays), which act without the canvas.
    pub(super) fn cabinet_plate(
        &self,
    ) -> Option<(
        StructureId,
        Option<CabinetLayout>,
        Vec<novo_layout::plan::Candidate>,
    )> {
        let project = self.backend.document()?.project();
        let location = self.cabinet.location.as_ref()?;
        let structure = panel_enclosure(project, location)?.id;
        Some((
            structure,
            load(project, structure),
            candidates(project, structure),
        ))
    }

    /// The sentence for a refused drop: nothing was changed.
    pub(super) fn drop_refusal_text(
        &self,
        device: u64,
        why: novo_layout::state::DropRefusal,
    ) -> String {
        use novo_layout::state::DropRefusal;
        let tag = |id: u64| {
            self.backend
                .document()
                .and_then(|d| d.project().get::<Device>(DeviceId::from(id)))
                .and_then(|d| d.tag.device_code().map(str::to_owned))
                .unwrap_or_else(|| "a device".to_owned())
        };
        let me = tag(device);
        match why {
            DropRefusal::OnDevice(other) => {
                format!("Not placed: {me} would lie on {}.", tag(other))
            }
            DropRefusal::OnDuct(_) => format!("Not placed: {me} would lie on a duct."),
            DropRefusal::OffPlate => format!("Not placed: {me} would be off the plate."),
        }
    }

    /// The plate's devices as the EMC layer keeps them readable: footprint and names on screen.
    fn emc_plate_devices(
        &self,
        rect: egui::Rect,
        placements: &[novo_layout::Placement],
    ) -> Vec<super::emc::plate::Device> {
        let viewport = &self.cabinet.view.viewport;
        let at = |x: f64, y: f64| {
            let s = viewport.world_to_screen(vec2(x as f32, y as f32));
            egui::pos2(rect.min.x + s.x, rect.min.y + s.y)
        };
        let scene = self.cabinet.scene.scene();
        let floor = self.cabinet.view.min_text_px;
        placements
            .iter()
            .map(|p| {
                let f = p.footprint();
                let item = scene.get(novo_canvas::cabinet::box_item(p.id));
                super::emc::plate::Device {
                    footprint: egui::Rect::from_two_pos(at(f.x, f.y), at(f.x + f.w, f.y + f.h)),
                    names: item
                        .into_iter()
                        .flat_map(|i| &i.labels)
                        .map(|l| {
                            let a = l.anchor.fractions();
                            (
                                at(f64::from(l.pos.x), f64::from(l.pos.y)),
                                egui::vec2(a.x, a.y),
                                l.text.clone(),
                                (l.height * viewport.zoom).max(floor),
                            )
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// The Cabinet tab opens the cabinet of what the person comes from: the selected device's,
    /// else the current page's (B7-77). A page outside every enclosure leaves the panel as it was.
    pub(super) fn cabinet_follow_schematic(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let device = crate::app::inspector::selected_device(project, &self.selection())
            .and_then(|id| project.device(id))
            .map(|d| d.tag.location.clone());
        let page = self
            .current_page
            .and_then(|id| project.page(id))
            .map(|p| p.structure.location.clone());
        let found = [device, page].into_iter().flatten().find(|location| {
            !location.is_empty()
                && project
                    .structures()
                    .any(|s| s.enclosure && s.tag.location == *location)
        });
        let Some(location) = found else {
            return;
        };
        let tag = DeviceTag {
            location,
            ..Default::default()
        };
        if self.cabinet.location.as_ref() != Some(&tag) {
            self.cabinet.location = Some(tag);
            self.cabinet.result = None;
            self.cabinet.preview = None;
            self.cabinet.surface_preview.clear();
            self.cabinet.rails.selected = None;
        }
    }

    pub(super) fn cabinet_ask(
        &mut self,
        ask: Ask,
        structure: Option<StructureId>,
        layout: Option<CabinetLayout>,
        cands: &[novo_layout::plan::Candidate],
    ) {
        // A surface other than the plate is drawn from its own layout. Moving,
        // turning and taking off its devices work as on the plate (they act
        // on the device's own placement); the plan, the rails and the
        // enclosure belong to the plate. Accepting a Place all preview stores
        // a plan made on the plate, so it goes through from the door view too.
        if self
            .cabinet
            .surface
            .as_deref()
            .is_some_and(|n| n != MAIN_PLATE)
            && (matches!(ask, Ask::Accept) && self.cabinet.preview.is_none()
                || matches!(
                    ask,
                    Ask::PlaceAll
                        | Ask::AutoArrange(..)
                        | Ask::PlaceEveryPanel
                        | Ask::SetRailLengths(_)
                        | Ask::CoolerLayout(..)
                        | Ask::SetPlate(_)
                        | Ask::SetPlateSize(..)
                        | Ask::MoveToNewCabinet(_)
                        | Ask::SetWall(_)
                        | Ask::UseEnclosure(..)
                        | Ask::UsePlatePart(..)
                        | Ask::SetEnclosure(_)
                ))
        {
            self.message(
                Level::Info,
                "Place all, rails, plate size and the enclosure can only be changed on the plate. Pick the plate first.",
            );
            return;
        }
        // Editing the plate while a Place all preview is up takes the
        // preview first (one undo step), so a drag, turn or take-off never
        // acts on a layout that is not stored yet.
        if self.cabinet.preview.is_some()
            && matches!(
                ask,
                Ask::Drop(..)
                    | Ask::MoveGroup(_)
                    | Ask::Arrange(_)
                    | Ask::Rotate(_)
                    | Ask::Remove(_)
            )
        {
            self.cabinet_ask(Ask::Accept, structure, None, cands);
        }
        match ask {
            Ask::Panel(l) => {
                self.cabinet.location = Some(l);
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
                self.cabinet.rules.explain = None;
            }
            Ask::Cancel => {
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
            }
            Ask::ToggleTable if structure.is_some() && layout.is_none() && !self.cabinet.table => {
                // The table lists the devices of the plate; with no plate
                // there is nothing to show, and silence reads as a dead button.
                self.message(Level::Info, TABLE_NEEDS_PLATE);
            }
            // The Table and Plate buttons are `view.cabinet_table` too: a lesson step that waits
            // for it, or for the way back, ticks from them (PC2-51).
            Ask::ToggleTable => {
                let showing = self.cabinet.table;
                self.cabinet.table = !showing;
                self.learn_command("view.cabinet_table");
                if showing {
                    self.learn_signal("cabinet_table_closed");
                }
            }
            Ask::TogglePlateCard => {
                // Plate setup opens the card and never closes it (F31-2): a lesson
                // that says "click Plate setup" while the card is open must not
                // close it. The card's own close button and Escape close it.
                self.cabinet.plate_card = true;
                self.cabinet.maker_plates.reset();
            }
            Ask::CloseInspector => {
                self.cabinet.plate_card = false;
                self.cabinet.maker_plates.reset();
                self.cabinet.view.selection.clear();
            }
            Ask::ExportPlate => {
                self.learn_command("export.plate");
                self.export_plate_pdf();
            }
            Ask::ExportPlateDxf => {
                self.learn_command("export.plate_dxf");
                self.export_plate_dxf();
            }
            Ask::ExportDrillPlan => {
                self.learn_command("export.drill_plan");
                self.learn_command("export.drill_plan");
                self.export_drill_plan_pdf();
            }
            Ask::ToggleRoutes => self.cabinet.routes ^= true,
            Ask::ToggleEmc => self.cabinet.emc.on ^= true,
            Ask::SetWireRule(key, value) => {
                if value.is_none_or(|v| {
                    novo_routing::project_rules::RULES
                        .iter()
                        .any(|r| r.key == key && r.default == v)
                }) {
                    self.learn_signal("wire_rule_restored");
                }
                self.cabinet_edit("Wire rule", move |tx| {
                    novo_routing::project_rules::set_rule(tx, key, value)
                });
            }
            Ask::SetEntryPoint(plate, point) => {
                self.cabinet_edit("Cabinet entry point", move |tx| {
                    novo_routing::entry::set_entry_point(
                        tx,
                        plate,
                        point.map(|(x, y)| novo_routing::Point::new(x, y)),
                    )
                });
            }
            Ask::SetRow(plate, row, link_y) => {
                self.cabinet_edit("Cabinet row", move |tx| {
                    novo_routing::lineup::set_place(
                        tx,
                        plate,
                        row.as_ref().map(|(n, o)| (n.as_str(), *o)),
                        link_y,
                    )
                });
            }
            Ask::SetEntryOutside(plate, mm) => {
                self.cabinet_edit("Wire outside the cabinet entry", move |tx| {
                    novo_routing::entry::set_outside_mm(tx, plate, mm)
                });
            }
            Ask::HingeLoopSet(s, o) => {
                self.cabinet_edit("Hinge loop", move |tx| {
                    tx.set_property(
                        s,
                        novo_layout::openings::key(&o.name),
                        Some(novo_core::Value::Text(o.text())),
                    )
                });
            }
            Ask::HingeLoopRemove(s, name) => {
                self.cabinet_edit("Remove hinge loop", move |tx| {
                    tx.set_property(s, novo_layout::openings::key(&name), None)
                });
            }
            Ask::HingeLoopAdd(s, class) => {
                self.cabinet_edit("Add hinge loop", move |tx| {
                    let fix = novo_emc::Fix::AddHingeLoop {
                        plate: s.raw(),
                        class,
                    };
                    novo_emc::project::apply(tx, &fix).map(|_| ())
                });
            }
            Ask::EntrySet(s, e) => {
                self.cabinet_edit("Cable entry", move |tx| {
                    novo_layout::entry_project::set_entry(tx, s, &e)
                });
            }
            Ask::EntryRemove(s, name) => {
                self.cabinet.entries.selected = None;
                self.cabinet_edit("Remove cable entry", move |tx| {
                    novo_layout::entry_project::remove_entry(tx, s, &name)
                });
            }
            Ask::EntryPropose(s) => {
                let needs = self
                    .backend
                    .document()
                    .map(|d| self::entries::needs(d.project(), s))
                    .unwrap_or_default();
                let list = novo_layout::entry_project::propose_entries(
                    self.backend
                        .document()
                        .map(|d| d.project())
                        .unwrap_or(&Default::default()),
                    s,
                    &needs,
                );
                if list.is_empty() {
                    self.message(
                        Level::Info,
                        "Every cable that leaves the cabinet has an entry, or has no diameter yet",
                    );
                } else {
                    let n = list.len();
                    if self.cabinet_edit("Propose cable entries", move |tx| {
                        for e in &list {
                            novo_layout::entry_project::set_entry(tx, s, e)?;
                        }
                        Ok(())
                    }) {
                        self.message(Level::Info, format!("{n} cable entries added"));
                    }
                }
            }
            Ask::EntryAssign(s) => {
                let mut done = 0;
                if self.cabinet_edit("Assign cables to entries", |tx| {
                    let (list, _) = novo_layout::entry_project::read(tx.project(), s);
                    let needs = self::entries::needs(tx.project(), s);
                    let a = novo_layout::entries::assign(&list, &needs);
                    done = novo_layout::entry_project::write_assignment(tx, s, &a)?;
                    Ok(())
                }) {
                    self.message(Level::Info, format!("{done} cables assigned to entries"));
                }
            }
            Ask::EntryMoveCable(s, cable, entry) => {
                self.cabinet_edit("Cable entry of a cable", move |tx| {
                    novo_layout::entry_project::move_cable(tx, s, &cable, entry.as_deref())
                });
            }
            Ask::SetEntryWall(plate, wall) => {
                self.cabinet_edit("Wall of the cabinet entry", move |tx| {
                    novo_routing::entry::set_wall(tx, plate, wall)
                });
            }
            Ask::ExportWireCut => {
                self.export_wire_cut();
            }
            Ask::ExportWireProduction => {
                self.export_wire_production();
            }
            Ask::OpenBench => {
                self.learn_command("view.bench");
                self.open_bench();
            }
            Ask::SizeWires => {
                self.open_bench();
                self.message(
                    Level::Info,
                    "Bench output: pick a size under \"Wire size or colour not set\", then Fill in",
                );
            }
            Ask::DetectPins => {
                self.open_parts_browser();
                self.message(
                    Level::Info,
                    "Parts: pick the part and use Detect connection points",
                );
            }
            Ask::ExportWiringDxf(s) => {
                self.export_wiring_dxf(s);
            }
            Ask::Select(device) => {
                self.cabinet.table = false;
                self.cabinet.view.selection.apply(
                    [novo_canvas::cabinet::box_item(device)],
                    novo_canvas::selection::SelectOp::Replace,
                );
            }
            Ask::PlaceEveryPanel => self.place_every_panel(),
            Ask::AutoArrange(tool, ids) => {
                if let Some(layout) = layout {
                    self.arrange_preview(tool, structure, &ids, &layout, cands);
                }
            }
            Ask::PlaceAll => {
                if let Some(layout) = layout {
                    self.cabinet.rules.ensure_loaded();
                    let project = self.backend.document().map(|d| d.project());
                    let plan = match (structure, project) {
                        (Some(s), Some(project)) => {
                            let (plan, why) =
                                cabinet_rules::plan(project, s, &layout, &self.cabinet.rules.rules);
                            self.cabinet.rules.explain = Some(why);
                            plan
                        }
                        _ => layout.preview(cands),
                    };
                    // A new answer replaces the old "Not placed" lines: two
                    // of them with different reasons for the same devices
                    // told the person nothing.
                    self.dismiss_not_placed();
                    let sent_elsewhere = self.surface_rule_messages(structure, &layout);
                    let left_out = self.left_out_text(structure, &plan);
                    if plan.placements.is_empty() && !self.cabinet.surface_preview.is_empty() {
                        // Only the other surfaces have something to place.
                        if let Some(text) = left_out {
                            self.message(Level::Warning, text);
                        }
                        self.cabinet.preview = Some(plan);
                    } else if plan.placements.is_empty() {
                        match left_out {
                            Some(text) => self.message(Level::Warning, text),
                            None if !cands.is_empty()
                                && cands
                                    .iter()
                                    .all(|c| layout.placements.iter().any(|p| p.id == c.id)) =>
                            {
                                self.message(Level::Info, "Every device is already on the plate");
                            }
                            // Everything that was left went to another surface;
                            // the surface message above already said so.
                            None if sent_elsewhere > 0 => {}
                            None => self.message(Level::Info, "Nothing fits on the plate"),
                        }
                    } else {
                        if let Some(text) = left_out {
                            self.message(Level::Warning, text);
                        }
                        if self
                            .cabinet
                            .rules
                            .explain
                            .as_ref()
                            .is_some_and(|e| e.separation_relaxed)
                        {
                            self.message(
                                Level::Warning,
                                "The plate is too small to keep power and signal ducts apart; \
                                 the separation was given up to fit every device",
                            );
                        }
                        self.cabinet.preview = Some(plan);
                    }
                }
            }
            Ask::Accept => {
                let (Some(plan), Some(structure)) = (self.cabinet.preview.take(), structure) else {
                    return;
                };
                let others = std::mem::take(&mut self.cabinet.surface_preview);
                let label = plan.title.clone().unwrap_or_else(|| "Place all".into());
                let mut looped = Ok(false);
                let added = &mut looped;
                if self.cabinet_edit(&label, move |tx| {
                    apply_plan(tx, structure, &plan)?;
                    for (surface, plan) in &others {
                        apply_plan(tx, structure, plan)?;
                        for p in &plan.placements {
                            self::surface_move::set(tx, structure, p.id, surface)?;
                        }
                    }
                    // Devices that went to the door need a way across for their wires.
                    if !others.is_empty() {
                        *added = self::hinge_loops::add_loop_if_needed(tx, structure);
                    }
                    Ok(())
                }) {
                    self.learn_signal("cabinet_plan_accepted");
                    self.say_hinge_loop(looped);
                }
            }
            Ask::Drop(device, x, y) => {
                let Some(structure) = structure else {
                    return;
                };
                let rotated = layout
                    .as_ref()
                    .and_then(|l| l.placements.iter().find(|p| p.id == device))
                    .is_some_and(|p| p.rotated);
                if let Some(l) = &layout {
                    let size = l
                        .placements
                        .iter()
                        .find(|p| p.id == device)
                        .map(|p| p.size)
                        .or_else(|| cands.iter().find(|c| c.id == device).map(|c| c.size));
                    if let Some(why) =
                        size.and_then(|size| l.drop_refusal(device, size, x, y, rotated))
                    {
                        let text = self.drop_refusal_text(device, why);
                        self.message(Level::Info, text);
                        return;
                    }
                }
                // How far it went, for the lesson that asks for a real move.
                let far = layout
                    .as_ref()
                    .and_then(|l| l.placements.iter().find(|p| p.id == device))
                    .is_some_and(|p| (x - p.x).hypot(y - p.y) >= MOVED_FAR_MM);
                if self.cabinet_edit("Place device", move |tx| {
                    place_device(tx, structure, device, x, y, rotated)
                }) {
                    self.learn_signal("cabinet_dropped");
                    if far {
                        self.learn_signal("cabinet_moved_far");
                    }
                }
            }
            Ask::MoveGroup(devices) => {
                if let Some(structure) = structure {
                    self.view3d_move_group(structure, devices, Vec::new());
                }
            }
            Ask::Arrange(op) => {
                let Some(structure) = structure else {
                    return;
                };
                let picked = self.cabinet_selected();
                let edit = layout
                    .as_ref()
                    .and_then(|l| crate::app::view3d::align::arrange_devices(l, &picked, op));
                match edit {
                    Some(crate::app::view3d::moves::Edit::Group { devices, .. }) => {
                        self.view3d_move_group(structure, devices, Vec::new());
                    }
                    _ => {
                        let ids: Vec<u64> = picked.to_vec();
                        self.arrange_failed(layout.as_ref(), &ids, op, false);
                    }
                }
            }
            Ask::CoolingPair(c) => {
                // Read the project's list first, so adding to a list the 3D
                // view has not looked at yet keeps what is already there.
                self.sync_openings_now();
                crate::app::heat::sweep::add_pair(&mut self.cabinet.heat.settings, &c);
                self.sync_openings_now();
                // The 3D view opens with the list showing the pair.
                self.cabinet.heat.on = true;
                self.cabinet
                    .heat
                    .advice
                    .set_added(crate::app::heat::sweep::added_text(&c));
                let heat = &mut self.cabinet.heat;
                heat.advice.record_added(&c, &heat.settings.vents);
            }
            Ask::CoolerLayout(enclosure, moves) => self.apply_cooler_layout(enclosure, moves),
            Ask::SetRailLengths(lengths) => {
                self.cabinet_edit("Cut rails to length", move |tx| {
                    for (id, length) in lengths {
                        let rail = novo_core::RailId::from(id);
                        let Some(r) = tx.project().get::<novo_core::Rail>(rail) else {
                            continue;
                        };
                        let (width, height) = (r.width, r.height);
                        tx.execute(Command::SetRailSize {
                            rail,
                            length,
                            width,
                            height,
                        })?;
                    }
                    Ok(())
                });
            }
            Ask::Rotate(devices) => {
                // Turning keeps the top left corner, so a device near the right or lower edge
                // would stick out of the plate (R2B33-1). On the plate it is pushed back in,
                // in the same undo step, and the status line says so.
                let on_plate = self
                    .cabinet
                    .surface
                    .as_deref()
                    .is_none_or(|n| n == MAIN_PLATE);
                let nudges: Vec<(u64, f64, f64, bool, bool)> = match (&layout, structure) {
                    (Some(layout), Some(_)) if on_plate => devices
                        .iter()
                        .filter_map(|d| turned_back_in(layout, *d))
                        .collect(),
                    _ => Vec::new(),
                };
                let names: Vec<String> = nudges
                    .iter()
                    .filter(|n| n.4)
                    .map(|(d, ..)| {
                        self.backend
                            .document()
                            .and_then(|doc| doc.project().get::<Device>(DeviceId::from(*d)))
                            .and_then(|dev| dev.tag.device_code().map(str::to_owned))
                            .unwrap_or_else(|| "a device".to_owned())
                    })
                    .collect();
                let structure_id = structure;
                if self.cabinet_edit("Rotate device", move |tx| {
                    for d in &devices {
                        match nudges.iter().find(|n| n.0 == *d) {
                            Some((_, x, y, rotated, _)) => {
                                let s = structure_id.expect("nudges need the plate's structure");
                                novo_layout::model::place_device(tx, s, *d, *x, *y, *rotated)?;
                            }
                            None => rotate_device(tx, *d)?,
                        }
                    }
                    Ok(())
                }) {
                    self.learn_signal("cabinet_rotated");
                    if !names.is_empty() {
                        self.message(
                            Level::Info,
                            format!(
                                "Turned {}: it would have stuck out of the plate, so it was moved back inside. Undo turns it back.",
                                names.join(", ")
                            ),
                        );
                    }
                }
            }
            Ask::Remove(devices) => {
                if self.cabinet_edit("Remove from plate", move |tx| {
                    devices.iter().try_for_each(|d| unplace_device(tx, *d))
                }) {
                    self.learn_signal("cabinet_removed");
                }
            }
            Ask::SetWall(wall) => {
                let Some(structure) = structure else {
                    return;
                };
                self.cabinet_edit("Set wall thickness", move |tx| {
                    tx.set_property(
                        structure,
                        novo_layout::model::keys::WALL_THICKNESS,
                        Some(novo_core::Value::Float(wall)),
                    )
                });
            }
            Ask::UseEnclosure(plate, enclosure, wall) => {
                let Some(structure) = structure else {
                    return;
                };
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
                self.cabinet_edit("Use enclosure", move |tx| {
                    novo_layout::model::set_plate_following(tx, structure, plate)?;
                    set_enclosure(tx, structure, &enclosure)?;
                    tx.set_property(
                        structure,
                        novo_layout::model::keys::WALL_THICKNESS,
                        Some(novo_core::Value::Float(wall)),
                    )
                });
            }
            Ask::SetEnclosure(enclosure) => {
                let Some(structure) = structure else {
                    return;
                };
                self.cabinet_edit("Set inside and door", move |tx| {
                    set_enclosure(tx, structure, &enclosure)
                });
            }
            Ask::SetPanelValue(edit) => {
                let Some(doc) = self.backend.document() else {
                    return;
                };
                match self::panel::command(doc.project(), &edit) {
                    Ok(Some(command)) => {
                        self.cabinet_edit("Set panel data", move |tx| {
                            tx.execute(command).map(|_| ())
                        });
                    }
                    Ok(None) => {}
                    Err(e) => self.message(Level::Warning, e.to_string()),
                }
            }
            Ask::SetSite(device, site) => {
                let tag = self
                    .backend
                    .document()
                    .and_then(|d| d.project().get::<Device>(DeviceId::from(device)))
                    .and_then(|d| d.tag.device_code().map(str::to_owned))
                    .unwrap_or_else(|| "The device".to_owned());
                if self.cabinet_edit("Set mounting site", move |tx| {
                    self::surface_move::set_site(tx, device, site)
                }) && site == novo_layout::site::Site::Field
                {
                    // It is off the plate and not on the Unplaced list: said
                    // once, so it does not look as if it vanished.
                    self.message(
                        Level::Info,
                        format!(
                            "{tag} is in the field now, off the plate. Mounted > In the cabinet brings it back; Undo does too."
                        ),
                    );
                }
            }
            Ask::SetSurface(device, surface) => {
                let Some(structure) = structure else {
                    return;
                };
                self.cabinet_edit("Set surface", move |tx| {
                    self::surface_move::set(tx, structure, device, &surface)
                });
            }
            Ask::SetSurfaceRules(s, text) => {
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
                self.cabinet_edit("Set surface rules", move |tx| {
                    tx.set_property(
                        novo_core::AnyId::Structure(s),
                        novo_layout::surface_rules::SURFACE_RULES_KEY,
                        text.map(novo_core::Value::Text),
                    )
                });
            }
            Ask::SetSurfaceSize(s, name, size) => {
                self.cabinet_edit("Set surface size", move |tx| {
                    self::surface_size::set(tx, s, &name, size)
                });
            }
            Ask::SetPlateSize(s, plate) => {
                // A preview was made for the old plate; when there was one the
                // person was placing devices, so plan again on the new plate
                // instead of leaving an empty plate and no hint to press Place all.
                let had_preview = self.cabinet.preview.is_some();
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
                let mut resized = 0;
                let applied = self.cabinet_edit("Set plate size", |tx| {
                    resized = novo_layout::model::set_plate_following(tx, s, plate)?;
                    Ok(())
                });
                if applied && had_preview {
                    let fresh = self
                        .backend
                        .document()
                        .and_then(|d| novo_layout::model::load(d.project(), s));
                    self.cabinet_ask(Ask::PlaceAll, Some(s), fresh, cands);
                }
                if applied && resized > 0 {
                    self.message(
                        Level::Info,
                        format!(
                            "{resized} {} that ran across the old plate now {} the new size. Undo restores the plate and the {}.",
                            if resized == 1 { "rail or duct" } else { "rails and ducts" },
                            if resized == 1 { "follows" } else { "follow" },
                            if resized == 1 { "rail or duct" } else { "rails and ducts" },
                        ),
                    );
                }
            }
            Ask::MoveToNewCabinet(s) => {
                // The devices the plan could not place (the preview's list when
                // one is up), else those with no placement.
                let ids: Vec<u64> = match &self.cabinet.preview {
                    Some(plan) => plan.unplaced.clone(),
                    None => match (self.backend.document(), layout.as_ref()) {
                        (Some(d), Some(l)) => {
                            self.cabinet.rules.ensure_loaded();
                            cabinet_rules::plan(d.project(), s, l, &self.cabinet.rules.rules)
                                .0
                                .unplaced
                        }
                        _ => Vec::new(),
                    },
                };
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
                let mut made = None;
                if self.cabinet_edit("Move devices to a new cabinet", |tx| {
                    made = novo_layout::model::move_to_new_cabinet(tx, s, &ids)?;
                    Ok(())
                }) && let Some((_, tag, moved)) = made
                {
                    self.message(
                        Level::Info,
                        format!(
                            "Moved {moved} {} to the new cabinet {}. Switch the Panel list to it and press Place all. Undo puts them back.",
                            if moved == 1 { "device" } else { "devices" },
                            tag.location.join("")
                        ),
                    );
                }
            }
            Ask::UsePlatePart(s, choice) => {
                self.cabinet.preview = None;
                self.cabinet.surface_preview.clear();
                self.cabinet_edit("Use maker plate", move |tx| {
                    novo_layout::model::set_plate_part(
                        tx,
                        s,
                        &choice.label,
                        choice.width,
                        choice.height,
                        choice.holes.as_deref(),
                    )
                    .map(|_| ())
                });
            }
            Ask::SetPlate(s) => {
                self.cabinet_edit("Set plate", move |tx| set_plate(tx, s, DEFAULT_PLATE));
            }
            Ask::NewCabinetForm => self.open_cabinet_form(Vec::new()),
            Ask::CreateCabinet(tag) => {
                // An imported project already has the node, as a plain
                // location: it becomes the cabinet instead of a second node.
                let existing = self
                    .backend
                    .document()
                    .and_then(|d| panel_structure(d.project(), &tag).map(|s| s.id));
                self.cabinet_edit("Create cabinet", move |tx| match existing {
                    Some(id) => tx.set_enclosure(id, true),
                    None => tx
                        .execute(Command::AddStructure {
                            tag,
                            description: String::new(),
                            enclosure: true,
                        })
                        .map(|_| ()),
                });
            }
        }
    }

    /// EMC view on the plate (Ctrl+K): shows the Cabinet with the EMC picture.
    pub(super) fn toggle_cabinet_emc(&mut self) {
        if self.backend.document().is_none() {
            return;
        }
        if self.workspace() == super::workspace::Workspace::Cabinet && self.cabinet.emc.on {
            self.cabinet.emc.on = false;
            return;
        }
        self.switch_workspace(super::workspace::Workspace::Cabinet);
        self.cabinet.table = false;
        self.cabinet.emc.on = true;
    }

    /// Route all (Ctrl+K): shows the Cabinet with every wire's route.
    pub(super) fn toggle_cabinet_routes(&mut self) {
        if self.backend.document().is_none() {
            return;
        }
        if self.workspace() == super::workspace::Workspace::Cabinet && self.cabinet.routes {
            self.cabinet.routes = false;
            return;
        }
        self.switch_workspace(super::workspace::Workspace::Cabinet);
        self.cabinet.table = false;
        self.cabinet.routes = true;
    }

    /// Gives every panel with devices a plate that holds them (the default
    /// where it has none, a bigger one found by planning where it is too
    /// small; a plate that is big enough stays) and places the devices by the
    /// rules, as one undo step. Empty panels are skipped and named.
    fn place_every_panel(&mut self) {
        self.cabinet.rules.ensure_loaded();
        let rules = self.cabinet.rules.rules.clone();
        let mut placed = 0;
        let mut panels = 0;
        let mut left_out = 0;
        let mut guessed = 0;
        // The panel to show afterwards: the first with devices left out, else
        // the one with the most devices.
        let mut land: Option<(bool, usize, DeviceTag)> = None;
        let mut enlarged = 0;
        let mut added = 0;
        let mut new_cabinets: Vec<String> = Vec::new();
        let mut empty: Vec<String> = Vec::new();
        let done = self.cabinet_edit("Place all panels", |tx| {
            let mut queue: std::collections::VecDeque<_> = tx
                .project()
                .structures()
                .filter(|s| s.enclosure)
                .map(|s| (s.id, s.tag.clone()))
                .collect();
            while let Some((id, panel)) = queue.pop_front() {
                let tag = panel.to_string();
                let cands = novo_layout::model::candidates(tx.project(), id);
                if cands.is_empty() {
                    empty.push(tag);
                    continue;
                }
                guessed += cands.iter().filter(|c| c.size.guessed).count();
                if load(tx.project(), id).is_none() {
                    set_plate(tx, id, DEFAULT_PLATE)?;
                }
                let Some(layout) = load(tx.project(), id) else {
                    continue;
                };
                let mut plan = cabinet_rules::plan(tx.project(), id, &layout, &rules).0;
                if !plan.unplaced.is_empty()
                    && let Some(bigger) =
                        cabinet_rules::plate_that_holds(tx.project(), id, &layout, &rules)
                {
                    set_plate(tx, id, bigger)?;
                    enlarged += 1;
                    if let Some(layout) = load(tx.project(), id) {
                        plan = cabinet_rules::plan(tx.project(), id, &layout, &rules).0;
                    }
                } else if !plan.unplaced.is_empty()
                    && let Some(biggest) = cabinet_rules::biggest_plate(&layout)
                {
                    // Nothing up to the limit holds them all: fill the biggest
                    // plate and let the rest go to a next cabinet.
                    set_plate(tx, id, biggest)?;
                    enlarged += 1;
                    if let Some(layout) = load(tx.project(), id) {
                        plan = cabinet_rules::plan(tx.project(), id, &layout, &rules).0;
                    }
                }
                if !plan.placements.is_empty() {
                    panels += 1;
                    placed += plan.placements.len();
                    apply_plan(tx, id, &plan)?;
                }
                // A plate at its biggest that is still full gets a next cabinet
                // for what is left, as long as each round places something.
                let mut overflow = 0;
                if !plan.unplaced.is_empty()
                    && !plan.placements.is_empty()
                    && added < MAX_OVERFLOW_CABINETS
                    && let Some((next, next_tag, moved)) =
                        self::overflow::move_to_next(tx, id, &plan.unplaced)?
                {
                    added += 1;
                    overflow = moved;
                    new_cabinets.push(next_tag.to_string());
                    queue.push_back((next, next_tag));
                }
                left_out += plan.unplaced.len() - overflow;
                let (left, count) = (!plan.unplaced.is_empty(), plan.placements.len());
                if lands_before(land.as_ref().map(|&(l, n, _)| (l, n)), left, count) {
                    land = Some((left, count, panel));
                }
            }
            Ok(())
        });
        if !done {
            return;
        }
        self.cabinet.preview = None;
        self.cabinet.surface_preview.clear();
        if let Some((_, _, panel)) = land {
            self.cabinet.location = Some(panel);
        }
        let mut text = if placed == 0 {
            "Nothing to place: every panel with devices is already placed.".to_owned()
        } else {
            format!(
                "Placed {placed} {} on {panels} {}.",
                if placed == 1 { "device" } else { "devices" },
                if panels == 1 { "panel" } else { "panels" }
            )
        };
        if enlarged > 0 {
            text.push_str(&format!(
                " {enlarged} {} enlarged.",
                if enlarged == 1 { "plate" } else { "plates" }
            ));
        }
        if !new_cabinets.is_empty() {
            text.push_str(&format!(
                " The plate was full, so the rest moved to {} and those devices took its location in their tags (undo puts them back): set its plate and enclosure.",
                new_cabinets.join(", ")
            ));
        }
        if !empty.is_empty() {
            text.push_str(&format!(" No devices on {}, skipped.", empty.join(", ")));
        }
        if left_out > 0 {
            text.push_str(&format!(
                " {left_out} could not be placed; open the panel and press Place all for the reasons."
            ));
        }
        if guessed > 0 {
            text.push_str(&format!(
                " {guessed} {} no size in {} part, so {} placed at a guessed {} x {} mm: \
                 give the parts a size and place again for a true layout.",
                if guessed == 1 {
                    "device has"
                } else {
                    "devices have"
                },
                if guessed == 1 { "its" } else { "their" },
                if guessed == 1 { "it was" } else { "they were" },
                novo_layout::DEFAULT_FOOTPRINT_MM.0,
                novo_layout::DEFAULT_FOOTPRINT_MM.1,
            ));
        }
        let level = if left_out > 0 || guessed > 0 {
            Level::Warning
        } else {
            Level::Info
        };
        // The banner is one line; the toast and the status bar carry the rest.
        let mut line = format!(
            "Placed {placed} {} on {panels} {}",
            if placed == 1 { "device" } else { "devices" },
            if panels == 1 { "panel" } else { "panels" }
        );
        if guessed > 0 {
            line.push_str(&format!(
                ", {guessed} at a guessed {} x {} mm",
                novo_layout::DEFAULT_FOOTPRINT_MM.0,
                novo_layout::DEFAULT_FOOTPRINT_MM.1
            ));
        }
        if !new_cabinets.is_empty() {
            line.push_str(&format!(", moved to {}", new_cabinets.join(", ")));
        }
        if left_out > 0 {
            line.push_str(&format!(", {left_out} not placed"));
        }
        line.push('.');
        self.cabinet.result = Some((line, level == Level::Warning));
        self.dismiss_not_placed();
        self.message(level, text);
    }

    /// Runs an edit of the model from the Cabinet canvas as one undo step.
    /// True when the edit was made.
    pub(super) fn cabinet_edit(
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
                self.message(Level::Error, format!("{label} failed: {e}"));
                false
            }
        }
    }
}

/// Where a device that is turned by 90 degrees must stand to stay inside the usable plate:
/// `(device, x, y, rotated after turning, pushed)`; `None` when it needs no placing of its own
/// (it is not on the plate, or it is off a rail and fits where it is). A device on a rail turns
/// about its middle, so the rail still runs through it, and is placed again like a drop; `pushed`
/// says it also had to be moved back onto the plate.
fn turned_back_in(layout: &CabinetLayout, device: u64) -> Option<(u64, f64, f64, bool, bool)> {
    let p = layout.placements.iter().find(|p| p.id == device)?;
    let turned = novo_layout::Placement {
        rotated: !p.rotated,
        ..p.clone()
    };
    let (old, new) = (p.footprint(), turned.footprint());
    let (mut x, mut y) = if p.rail.is_some() {
        (old.x + (old.w - new.w) / 2.0, old.y + (old.h - new.h) / 2.0)
    } else {
        (new.x, new.y)
    };
    let usable = layout.plate.usable();
    let (cx, cy) = (
        x.min(usable.x + usable.w - new.w).max(usable.x),
        y.min(usable.y + usable.h - new.h).max(usable.y),
    );
    let pushed = (cx - x).abs() > 1e-9 || (cy - y).abs() > 1e-9;
    (x, y) = (cx, cy);
    (pushed || p.rail.is_some()).then_some((device, x, y, !p.rotated, pushed))
}

impl NovoApp {
    /// Moves the devices of a Cooler layout finding in one undo step.
    pub(super) fn apply_cooler_layout(
        &mut self,
        enclosure: StructureId,
        moves: Vec<novo_thermal::placement::Move>,
    ) {
        let count = moves.len();
        let mut skipped = Vec::new();
        if self.cabinet_edit("Cooler layout", |tx| {
            skipped = novo_thermal::placement_project::apply_moves(tx, enclosure, &moves)?;
            Ok(())
        }) {
            let text = if skipped.is_empty() {
                format!(
                    "Moved {count} {} for a cooler layout. Undo puts {} back.",
                    if count == 1 { "device" } else { "devices" },
                    if count == 1 { "it" } else { "them" }
                )
            } else {
                format!(
                    "Nothing moved: {} target rail(s) are gone. Search again.",
                    skipped.len()
                )
            };
            self.message(Level::Info, text);
        }
    }
}

/// Whether the bar offers All panels beside Place all. It places without a
/// preview, so it is only there when it can do something Place all cannot: a
/// there is a second cabinet, or one full cabinet needs a next one. A field
/// location (a motor outside any cabinet) is not a second cabinet.
fn offers_all_panels(project: &Project, needs_next_cabinet: bool) -> bool {
    needs_next_cabinet || project.structures().filter(|s| s.enclosure).count() > 1
}

/// Ctrl or Shift is held: a click adds to the pick.
fn adding(ui: &egui::Ui) -> bool {
    ui.input(|i| {
        let held = novo_canvas::selection::click_modifiers(i);
        held.shift || held.command
    })
}

#[cfg(test)]
pub(in crate::app) mod tests {
    mod arrange;
    mod busbar_collision;
    pub(in crate::app) mod cabinet;
    mod door_loop;
    mod entries;
    mod flags;
    mod follow;
    mod group;
    mod layouts;
    mod overflow;
    mod place_fix;
    mod plant;
    mod rails;
    mod routes;
    mod rules;
    mod surface_edit;
    mod surface_move;
    mod surface_plan;
    mod surface_size;
    mod surfaces;
    mod undo_names;
}

#[cfg(test)]
mod short_drag_tests {
    use super::moved_enough_to_drag;
    use eframe::egui::pos2;

    #[test]
    fn a_jittery_click_is_not_a_drag_and_a_short_drag_is() {
        let press = pos2(100.0, 100.0);
        // One point of jitter, either way: still a click.
        assert!(!moved_enough_to_drag(press, pos2(101.0, 100.0)));
        assert!(!moved_enough_to_drag(press, pos2(99.2, 100.9)));
        assert!(!moved_enough_to_drag(press, press));
        // Four points (about 5 mm on a full plate) is a drag.
        assert!(moved_enough_to_drag(press, pos2(104.0, 100.0)));
        assert!(moved_enough_to_drag(press, pos2(100.0, 98.0)));
    }
}
