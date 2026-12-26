//! Placing a macro (docs/design/macros.md): copies a block definition loaded
//! from a macro file into the project when it is not there yet, places it
//! on a page and settles the wire numbers, as one undo step in the caller's
//! transaction. [`preview`] runs the same placement on a copy of the project
//! and reports what it would do, so the ghost can say it before anything
//! changes.
//!
//! Tags need no work here: `Tx::place_block` gives each device the next
//! free number for its letter code. Wire numbers in a macro are a
//! convenience of the source project, so they are cleared by default
//! ([`WireNumbers::Clear`]); the project has no wire numbering engine yet,
//! so cleared wires stay unnumbered until one numbers them. A macro can
//! keep its numbers ([`WireNumbers::Keep`]); a number that another wire
//! already carries is cleared and reported as a clash, never kept twice.

use std::collections::BTreeSet;

use novo_symbols::Library;

use novo_core::{
    AnyId, BlockDefinition, BlockDefinitionId, BlockInstanceId, DeviceId, DeviceTag, ModelError,
    PageId, PartId, Point, Project, Record, Result, Tx, Value, Wire, WireId,
};

/// What happens to the wire numbers stored in a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WireNumbers {
    /// The macro's numbers are dropped and the placed wires are numbered by
    /// the project's numbering scheme (`novo-numbering`), continuing the
    /// project's series without touching any existing number.
    #[default]
    Auto,
    /// Placed wires keep the macro's numbers, except where the project
    /// already uses the number; those are numbered by the scheme.
    Keep,
    /// Placed wires carry no number.
    Clear,
}

/// A part a macro's device carried when it was saved. Part ids belong to
/// one project, so the macro keeps the part itself (manufacturer, order
/// number and the text fields) beside the id of the device in the
/// definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartRef {
    /// The device's id in the definition.
    pub device: DeviceId,
    pub manufacturer: String,
    pub order_number: String,
    pub type_number: String,
    pub description: String,
}

/// The parts of the devices in a captured `definition`, read from the
/// `project` it was captured from (a definition's device ids are those of
/// the drawing, and its devices carry no parts).
pub fn captured_parts(project: &Project, definition: &BlockDefinition) -> Vec<PartRef> {
    let mut out = Vec::new();
    for member in &definition.members {
        let Record::Device(template) = member else {
            continue;
        };
        let Some(device) = project.device(template.id) else {
            continue;
        };
        for &part in &device.parts {
            if let Some(part) = project.part(part) {
                out.push(PartRef {
                    device: template.id,
                    manufacturer: part.manufacturer.clone(),
                    order_number: part.order_number.clone(),
                    type_number: part.type_number.clone(),
                    description: part.description.clone(),
                });
            }
        }
    }
    out
}

/// The JSON a macro file keeps under `parts`.
pub fn parts_to_json(parts: &[PartRef]) -> serde_json::Value {
    parts
        .iter()
        .map(|p| {
            serde_json::json!({
                "device": p.device.raw(),
                "manufacturer": p.manufacturer,
                "order_number": p.order_number,
                "type_number": p.type_number,
                "description": p.description,
            })
        })
        .collect()
}

/// Reads `parts` back. Entries that are not understood are skipped, so a
/// later version's extra fields never break a placement.
pub fn parts_from_json(value: &serde_json::Value) -> Vec<PartRef> {
    let text = |entry: &serde_json::Value, key: &str| {
        entry
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let device = entry.get("device")?.as_u64()?;
            let order_number = text(entry, "order_number");
            (!order_number.is_empty()).then(|| PartRef {
                device: DeviceId::from(device),
                manufacturer: text(entry, "manufacturer"),
                order_number,
                type_number: text(entry, "type_number"),
                description: text(entry, "description"),
            })
        })
        .collect()
}

/// How to place.
#[derive(Debug, Clone, Default)]
pub struct PlaceOptions {
    /// Parts to assign to the placed devices (empty: assign none).
    pub parts: Vec<PartRef>,
    /// Parameter values; unset ones take the definition's defaults.
    pub values: Vec<(String, Value)>,
    pub wire_numbers: WireNumbers,
    /// The grid the placed symbols, junctions and wire corners are put on, in
    /// mm. `None` is the connection grid ([`novo_symbols::GRID`]), on which
    /// every library pin lies, so the pins of a placed macro line up with
    /// each other and with the pins already on the page whatever the macro
    /// was drawn on. `Some(0.0)` leaves the macro as it was drawn.
    pub grid: Option<f64>,
}

impl PlaceOptions {
    /// The grid a placement snaps to, in mm (zero: none).
    pub fn snap_grid(&self) -> f64 {
        self.grid.unwrap_or(novo_symbols::GRID)
    }
}

/// What a placement did or would do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Tags the placed devices took, in tag order.
    pub tags: Vec<DeviceTag>,
    /// Wire numbers the placed wires carry.
    pub kept_wire_numbers: Vec<String>,
    /// Parts assigned to the placed devices.
    pub parts_assigned: usize,
    /// Number of wires whose macro number was dropped.
    pub cleared_wires: usize,
    /// Numbers the scheme gave to placed wires, in reading order.
    pub numbered_wires: Vec<String>,
    /// Macro wire numbers dropped because another wire already has them.
    pub clashes: Vec<String>,
    /// The project already had this definition, so it was not copied again.
    pub reused_definition: bool,
}

/// The result of a placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub definition: BlockDefinitionId,
    pub instance: BlockInstanceId,
    pub report: Report,
}

/// Places `definition` (as read from a macro file) on `page` with its
/// origin at `origin`. Use within `Document::transact` for one undo step.
///
/// A definition of the same name that is already in the project is reused
/// when its parameters and members are equal. A different one under the same
/// name is refused with `DuplicateBlock`: updating from the library is a
/// separate step.
pub fn place_macro(
    tx: &mut Tx<'_>,
    definition: BlockDefinition,
    page: PageId,
    origin: Point,
    options: &PlaceOptions,
) -> Result<Placed> {
    let existing = tx
        .project()
        .block_definition_by_name(&definition.name)
        .map(|d| {
            (
                d.id,
                d.parameters == definition.parameters && d.members == definition.members,
            )
        });
    let (id, reused_definition) = match existing {
        Some((id, true)) => (id, true),
        Some((_, false)) => return Err(ModelError::DuplicateBlock(definition.name)),
        None => (tx.adopt_block_definition(definition)?, false),
    };
    let instance = tx.place_block(id, page, origin, options.values.clone())?;
    snap_placed(tx, instance, options.snap_grid())?;
    let mut report = Report {
        reused_definition,
        ..Report::default()
    };
    settle_wire_numbers(tx, instance, options.wire_numbers, &mut report)?;
    report.parts_assigned = assign_parts(tx, instance, &options.parts)?;
    report.tags = placed_tags(tx.project(), instance);
    Ok(Placed {
        definition: id,
        instance,
        report,
    })
}

/// Puts what a placed block drew on `grid`: a macro drawn off the grid (by hand,
/// or on an older grid) would otherwise land with pins that miss each other and
/// the page's wires. The placed objects move by their own corrections and the
/// wires follow ([`novo_wiring::edit::snap_to_grid`]), so a macro that was drawn
/// on the grid is not touched.
fn snap_placed(tx: &mut Tx<'_>, instance: BlockInstanceId, grid: f64) -> Result<()> {
    if grid <= 0.0 {
        return Ok(());
    }
    let ids: Vec<AnyId> = tx
        .project()
        .block_instance(instance)
        .map(|i| i.members.iter().map(|m| m.actual).collect())
        .unwrap_or_default();
    novo_wiring::edit::snap_to_grid(tx, &ids, grid)?;
    Ok(())
}

/// What [`place_macro`] would do, computed on a copy of the project; the
/// project is not changed. It clones the project, and the report does not
/// depend on `origin`: compute it once when a ghost starts and again only
/// when the options or parameter values change, not on every pointer move.
pub fn preview(
    project: &Project,
    definition: &BlockDefinition,
    page: PageId,
    origin: Point,
    options: &PlaceOptions,
) -> Result<Report> {
    let mut copy = project.clone();
    let (placed, _) = copy.transact("Preview macro", |tx| {
        place_macro(tx, definition.clone(), page, origin, options)
    })?;
    Ok(placed.report)
}

/// Assigns the macro's parts to the placed devices, adding a part to the
/// project when it has none with that manufacturer and order number.
fn assign_parts(tx: &mut Tx<'_>, instance: BlockInstanceId, parts: &[PartRef]) -> Result<usize> {
    let mut assigned = 0;
    for part in parts {
        let device = tx.project().block_instance(instance).and_then(|i| {
            i.members.iter().find_map(|m| match (m.template, m.actual) {
                (AnyId::Device(t), AnyId::Device(a)) if t == part.device => Some(a),
                _ => None,
            })
        });
        let Some(device) = device else { continue };
        let id = match find_part(tx.project(), part) {
            Some(id) => id,
            None => {
                let id = tx.add_part(part.manufacturer.clone(), part.order_number.clone())?;
                tx.update::<novo_core::Part>(id, |p| {
                    p.type_number = part.type_number.clone();
                    p.description = part.description.clone();
                })?;
                id
            }
        };
        tx.assign_part(device, id)?;
        assigned += 1;
    }
    Ok(assigned)
}

fn find_part(project: &Project, part: &PartRef) -> Option<PartId> {
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    project
        .parts()
        .find(|p| {
            same(&p.manufacturer, &part.manufacturer) && same(&p.order_number, &part.order_number)
        })
        .map(|p| p.id)
}

fn placed_wires(project: &Project, instance: BlockInstanceId) -> Vec<WireId> {
    project
        .block_instance(instance)
        .map(|i| {
            i.members
                .iter()
                .filter_map(|m| match m.actual {
                    AnyId::Wire(w) => Some(w),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn placed_tags(project: &Project, instance: BlockInstanceId) -> Vec<DeviceTag> {
    let mut tags: Vec<DeviceTag> = project
        .block_instance(instance)
        .map(|i| {
            i.members
                .iter()
                .filter_map(|m| match m.actual {
                    AnyId::Device(d) => project.device(d).map(|d| d.tag.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    tags.sort();
    tags
}

/// Numbers the placed wires that have no number, with the project's scheme.
fn number_placed(tx: &mut Tx<'_>, placed: &BTreeSet<WireId>, report: &mut Report) -> Result<()> {
    let scheme = novo_numbering::Scheme::load(tx.project());
    let plan = novo_numbering::plan(
        tx.project(),
        &scheme,
        novo_numbering::Mode::Fill,
        &novo_numbering::Scope::Wires(placed.iter().copied().collect()),
    );
    plan.apply(tx)?;
    let mut numbers: Vec<String> = Vec::new();
    for g in plan.changed_groups() {
        if let Some(n) = &g.new
            && !numbers.contains(n)
        {
            numbers.push(n.clone());
        }
    }
    report.numbered_wires = numbers;
    Ok(())
}

fn settle_wire_numbers(
    tx: &mut Tx<'_>,
    instance: BlockInstanceId,
    mode: WireNumbers,
    report: &mut Report,
) -> Result<()> {
    let wires = placed_wires(tx.project(), instance);
    let own: BTreeSet<WireId> = wires.iter().copied().collect();
    let used: BTreeSet<String> = tx
        .project()
        .wires()
        .filter(|w| !own.contains(&w.id))
        .filter_map(|w| w.number.clone())
        .collect();
    for wire in wires {
        let number = tx.project().wire(wire).and_then(|w| w.number.clone());
        let Some(number) = number else { continue };
        let keep = mode == WireNumbers::Keep && !used.contains(&number);
        if keep {
            report.kept_wire_numbers.push(number);
            continue;
        }
        if mode == WireNumbers::Keep {
            report.clashes.push(number);
        }
        report.cleared_wires += 1;
        tx.update::<Wire>(wire, |w| w.number = None)?;
    }
    report.kept_wire_numbers.sort();
    report.clashes.sort();
    if mode != WireNumbers::Clear {
        number_placed(tx, &own, report)?;
    }
    Ok(())
}

/// The temporary name a capture is made under, so it can never clash with a
/// definition already in the project.
const CAPTURE_NAME: &str = "\u{1}capture";

/// Captures `items` (symbols, junctions and free texts; anything else in
/// the selection is skipped, wires between captured objects come with them)
/// as a block definition named `name`, relative to their top-left corner.
/// The project is not changed: the capture runs on a copy.
pub fn capture(
    project: &Project,
    name: &str,
    description: &str,
    items: &[AnyId],
) -> Result<BlockDefinition> {
    let items: Vec<AnyId> = items
        .iter()
        .copied()
        .filter(|i| matches!(i, AnyId::Symbol(_) | AnyId::Junction(_) | AnyId::Text(_)))
        .collect();
    let origin = selection_origin(project, &items);
    let mut copy = project.clone();
    let (mut definition, _) = copy.transact("Capture macro", |tx| {
        let id = tx.define_block(CAPTURE_NAME, &items, origin, Vec::new())?;
        tx.project()
            .block_definition(id)
            .cloned()
            .ok_or(ModelError::NotFound(id.into()))
    })?;
    definition.name = name.to_owned();
    definition.description = description.to_owned();
    Ok(definition)
}

/// The top-left corner of the drawn objects among `items`.
pub fn selection_origin(project: &Project, items: &[AnyId]) -> Point {
    let points = items.iter().filter_map(|&item| match item {
        AnyId::Symbol(s) => project.symbol(s).map(|s| s.placement.origin),
        AnyId::Junction(j) => project.junction(j).map(|j| j.position),
        _ => None,
    });
    corner(points)
}

/// Where a macro goes by default: right of what is on `page` (including the
/// reach of each symbol's pins), top aligned, one `gap` away. An empty page gets the origin.
pub fn free_origin(project: &Project, page: PageId, gap: f64) -> Point {
    let symbols = project.symbols().filter(|s| s.page == page);
    let mut right = f64::NEG_INFINITY;
    let mut points = Vec::new();
    for s in symbols {
        // Pins reach past the origin of a wide symbol.
        for pin in &s.pins {
            right = right.max(s.placement.apply(pin.offset).x);
        }
        right = right.max(s.placement.origin.x);
        points.push(s.placement.origin);
    }
    for j in project.junctions().filter(|j| j.page == page) {
        right = right.max(j.position.x);
        points.push(j.position);
    }
    if points.is_empty() {
        return Point::new(0.0, 0.0);
    }
    Point::new(right + gap, corner(points.into_iter()).y)
}

/// The box a macro's drawn objects cover, in the definition's own
/// coordinates: its top-left and its size in mm. It spans the symbols (their
/// origins and pins), junctions and wire bends, plus what a symbol itself
/// covers on every side (its tag text and body).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Point,
    pub size: (f64, f64),
}

impl Bounds {
    /// A box from `(0, 0)`, for a macro captured at its own top-left.
    pub fn at_origin(width: f64, height: f64) -> Self {
        Self {
            min: Point::new(0.0, 0.0),
            size: (width, height),
        }
    }
}

/// The [`Bounds`] of a macro. Placing it at `origin` puts the box's top-left at
/// `origin + bounds.min`; the starter circuits are drawn away from `(0, 0)`.
pub fn definition_bounds(definition: &BlockDefinition) -> Bounds {
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut reach = |p: Point| {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    };
    for member in &definition.members {
        match member {
            Record::Symbol(s) => {
                reach(s.placement.origin);
                // Pins reach past the origin of a tall or wide symbol.
                for pin in &s.pins {
                    reach(s.placement.apply(pin.offset));
                }
            }
            Record::Junction(j) => reach(j.position),
            Record::Wire(w) => w.route.iter().copied().for_each(&mut reach),
            _ => {}
        }
    }
    if !min_x.is_finite() {
        return Bounds::at_origin(2.0 * SYMBOL_REACH, 2.0 * SYMBOL_REACH);
    }
    let mut min = Point::new(min_x - SYMBOL_REACH, min_y - SYMBOL_REACH);
    let mut max = Point::new(max_x + SYMBOL_REACH, max_y + SYMBOL_REACH);
    // A body can hang further from its pins than the margin (a motor's circle
    // below its terminals): the drawn artwork counts too.
    for point in definition.members.iter().flat_map(artwork) {
        min = Point::new(min.x.min(point.x), min.y.min(point.y));
        max = Point::new(max.x.max(point.x), max.y.max(point.y));
    }
    Bounds {
        min,
        size: (max.x - min.x, max.y - min.y),
    }
}

/// The corners of what a library symbol draws, where the macro puts it.
fn artwork(member: &Record) -> Vec<Point> {
    static LIBRARY: std::sync::OnceLock<Option<Library>> = std::sync::OnceLock::new();
    let Record::Symbol(s) = member else {
        return Vec::new();
    };
    let library = LIBRARY.get_or_init(|| Library::builtin().ok());
    let Some(symbol) = library.as_ref().and_then(|l| l.get(&s.symbol.0)) else {
        return Vec::new();
    };
    let ([x0, y0], [x1, y1]) = symbol.bounds();
    [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
        .map(|(x, y)| s.placement.apply(Point::new(x, y)))
        .to_vec()
}

/// The title block in the bottom right corner of a sheet, in mm, with its margin.
const TITLE_BLOCK_WIDTH: f64 = 150.0;
const TITLE_BLOCK_HEIGHT: f64 = 50.0;

/// What one symbol covers beyond its origin, for the room a macro needs.
/// What a symbol covers around its origin and pins (body and tag text), mm.
pub const SYMBOL_REACH: f64 = 15.0;

/// Where the first thing placed on an empty page starts, from the sheet's top-left corner (mm):
/// inside the frame, with room for the tag text left of a symbol.
const EMPTY_PAGE_START: f64 = 20.0;

/// What decides where a macro lands: the part of the page on screen, where
/// the pointer last was on the drawing, the sheet and the grid.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlaceView {
    /// The part of the page on screen, top-left and bottom-right.
    pub visible: Option<(Point, Point)>,
    /// Where the pointer last was on the drawing (mm).
    pub pointer: Option<Point>,
    /// The sheet, width and height in mm; `None` leaves it unbounded.
    pub sheet: Option<(f64, f64)>,
    /// Grid step in mm; zero is free.
    pub grid: f64,
}

/// The top-left `at` of a box of `extent` moved so the whole box is on the
/// sheet with a margin, clear of the title block in the bottom right corner,
/// and snapped to the grid.
pub fn fit_on_sheet(at: Point, extent: (f64, f64), sheet: Option<(f64, f64)>, grid: f64) -> Point {
    let snap = |v: f64| {
        if grid > 0.0 {
            (v / grid).round() * grid
        } else {
            v
        }
    };
    let clamp = |v: f64, room: Option<f64>| match room {
        Some(r) => v.min(r).max(10.0),
        None => v.max(10.0),
    };
    let x = snap(clamp(at.x, sheet.map(|s| s.0 - extent.0 - 10.0)));
    let under_title = sheet.is_some_and(|s| x + extent.0 > s.0 - TITLE_BLOCK_WIDTH);
    let bottom = if under_title {
        TITLE_BLOCK_HEIGHT
    } else {
        10.0
    };
    let y = snap(clamp(at.y, sheet.map(|s| s.1 - extent.1 - bottom)));
    Point::new(x, y)
}

/// Where a macro goes (the origin to place it at) for a person looking at
/// `view.visible`: the top-left of its box ([`Bounds`])
/// at the pointer when that is on screen, else at the top-left of the view,
/// snapped to the grid and kept inside the sheet margin, when the room the
/// macro covers there is empty. Otherwise (and on an empty page with nothing
/// to aim at) it is [`free_origin`], beside what is drawn. The flag says the
/// view had no room, so the macro landed outside it and the view should follow.
pub fn origin_in_view(
    project: &Project,
    page: PageId,
    bounds: Bounds,
    view: &PlaceView,
    gap: f64,
) -> (Point, bool) {
    let extent = bounds.size;
    // The box's top-left becomes the origin once the box's own offset is taken off.
    let to_origin = |at: Point| Point::new(at.x - bounds.min.x, at.y - bounds.min.y);
    let drawn =
        project.symbols().any(|s| s.page == page) || project.junctions().any(|j| j.page == page);
    // Beside what is drawn. An empty page has nothing to be beside: its first place is inside
    // the frame (the corner of the sheet is the ruler), not on the sheet's own corner.
    let beside = if drawn {
        to_origin(free_origin(project, page, gap))
    } else {
        let free = free_origin(project, page, gap);
        to_origin(fit_on_sheet(
            Point::new(free.x.max(EMPTY_PAGE_START), free.y.max(EMPTY_PAGE_START)),
            extent,
            view.sheet,
            view.grid,
        ))
    };
    let on_screen = |p: Point| {
        view.visible
            .is_none_or(|(min, max)| p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y)
    };
    let pointer = view.pointer.filter(|&p| on_screen(p));
    let corner = view
        .visible
        .filter(|_| drawn)
        .map(|(min, _)| Point::new(min.x.max(10.0) + 10.0, min.y.max(10.0) + 10.0));
    let fit = |p: Point| fit_on_sheet(p, extent, view.sheet, view.grid);
    // The origin, not only the box corner, sits on the grid: the box's own
    // offset is rarely a multiple of the step.
    let grid = view.grid;
    let to_origin = |at: Point| {
        let o = to_origin(at);
        if grid > 0.0 {
            Point::new((o.x / grid).round() * grid, (o.y / grid).round() * grid)
        } else {
            o
        }
    };
    let beside = if grid > 0.0 {
        Point::new(
            (beside.x / grid).round() * grid,
            (beside.y / grid).round() * grid,
        )
    } else {
        beside
    };
    if pointer.is_none() && corner.is_none() {
        return (beside, false);
    }
    let blocked = |at: Point| {
        let (right, bottom) = (at.x + extent.0 + gap, at.y + extent.1 + gap);
        let reach =
            |p: Point| p.x >= at.x - gap && p.x <= right && p.y >= at.y - gap && p.y <= bottom;
        project.symbols().filter(|s| s.page == page).any(|s| {
            reach(s.placement.origin)
                || s.pins
                    .iter()
                    .any(|pin| reach(s.placement.apply(pin.offset)))
        }) || project
            .junctions()
            .filter(|j| j.page == page)
            .any(|j| reach(j.position))
    };
    // The pointer first, then the corner of the view; an empty page has no
    // corner to fall back on, so the pointer is the only try.
    for at in pointer.into_iter().chain(corner).map(fit) {
        if !blocked(at) {
            return (to_origin(at), false);
        }
    }
    // No room where the person is looking: the first free place on the sheet
    // (beside what is drawn when that is still inside it), so circuits do not
    // pile up outside the frame or over the title block.
    if let Some((w, h)) = view.sheet {
        let same = |a: Point, b: Point| (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5;
        let beside_at = free_origin(project, page, gap);
        let on_sheet = beside_at.x >= 0.0
            && beside_at.y >= 0.0
            && beside_at.x + extent.0 <= w
            && beside_at.y + extent.1 <= h
            && !(beside_at.x + extent.0 > w - TITLE_BLOCK_WIDTH
                && beside_at.y + extent.1 > h - TITLE_BLOCK_HEIGHT);
        if on_sheet {
            return (beside, true);
        }
        let mut y = 10.0;
        while y + extent.1 <= h - 10.0 {
            let mut x = 10.0;
            while x + extent.0 <= w - 10.0 {
                let at = Point::new(x, y);
                if same(fit_on_sheet(at, extent, view.sheet, 0.0), at) && !blocked(at) {
                    return (to_origin(at), true);
                }
                x += 10.0;
            }
            y += 10.0;
        }
    }
    (beside, true)
}

fn corner(points: impl Iterator<Item = Point>) -> Point {
    let (mut x, mut y) = (f64::INFINITY, f64::INFINITY);
    for p in points {
        x = x.min(p.x);
        y = y.min(p.y);
    }
    if x.is_finite() && y.is_finite() {
        Point::new(x, y)
    } else {
        Point::new(0.0, 0.0)
    }
}
