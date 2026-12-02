//! The editing tools as a state machine, independent of any window.
//!
//! The view (or a test) feeds pointer positions, clicks and keys in; the
//! [`Editor`] edits the [`Document`] one gesture per undo step and says what
//! to preview and what the status bar should read. Tools are sticky
//! (DESIGN.md §4): after a placement or a wire the tool stays active, and
//! Escape climbs the ladder: proposals or the step in progress, then the
//! tool, then the selection.

use novo_core::{
    AnyId, ChangeSet, DeviceId, DeviceTag, Direction, Document, Endpoint, PageId, PinRef,
    Placement, Point, Project, Rotation, SymbolId, SymbolInstance, SymbolKey, SymbolRole,
    TextAnchor, TextContent, TextId, TextPlacement, WireId,
};

use crate::catalog::{Catalog, SymbolClass, classify, model_groups, model_pins};
use crate::edit::{self, PlaceOptions, Transform};
use crate::geometry::{self, EPS, Target, endpoint_direction, route_through, snap, target_at};
use crate::lines::{self, exact_bends, lock_axis};
use crate::naming::{self, Numbering, parse_tag_input, tag_conflict};
use crate::overlap::Refusal;
use crate::potential::{self, FEED_PE_SYMBOL, FEED_SYMBOL, FeedSymbols, PotentialMenu, Suggestion};
use crate::row::{self, RowDrag};

/// Placing one symbol, over and over.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceTool {
    /// Library id.
    pub symbol: String,
    /// Parent device of a child symbol (`K1 no`).
    pub parent: Option<DeviceTag>,
    pub rotation: Rotation,
    pub mirrored: bool,
}

/// Drawing wires pin to pin.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WireTool {
    /// Where the wire in progress starts.
    pub start: Option<Target>,
    /// Corners clicked in empty space so far.
    pub corners: Vec<Point>,
    /// Started by dragging from a pin (DESIGN.md §4): the release ends the
    /// wire and the editor goes back to selecting.
    pub drag: bool,
    /// Corners: R flipped the elbow of the leg in progress to run along the
    /// other axis first (DESIGN.md §4). Cleared by the next click.
    pub flip: bool,
    /// The pin Q will end the wire on: set by Tab on the part under the
    /// pointer, dropped when the pointer leaves that part.
    pub aim: Option<(SymbolId, u16)>,
    /// An existing wire this one replaces on commit (pulling or resuming
    /// an open end, DESIGN.md §4): it keeps its number, colour and
    /// potential, and nothing changes if the new one is refused.
    pub replacing: Option<WireId>,
    /// Pulling an open end: a release on nothing leaves the end open
    /// where the pointer is, instead of cancelling.
    pub pull: bool,
    /// Started by a plain click on a pin with nothing in hand. A click that lands
    /// on a small part near its pin starts a wire by design, so R and X on such a
    /// wire turn the selected part, which is what the click was meant to pick.
    pub picked: bool,
}

/// How the wire tool turns clicks into a route (DESIGN.md §4, "Wiring
/// modes"). A preference of the person at the keyboard, not of the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WiringMode {
    /// Click where the wire should turn; the lines between the clicks
    /// connect by themselves (EPLAN style).
    #[default]
    Corners,
    /// Each click commits one straight segment locked to an axis; nothing is
    /// routed (AutoCAD style).
    Lines,
}

/// What happens to the wires between facing free pins after a drop
/// (DESIGN.md §2). Joining pins that touch, and splitting a wire a pin lands
/// in, happen in every mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectMode {
    /// Draw them with the drop, as one undo step.
    Draw,
    /// Propose each one; Enter accepts, Delete declines. The default: a
    /// placement never draws a wire the person did not accept.
    #[default]
    Ask,
    /// Draw and propose nothing.
    Never,
}

/// Moving the selection: it follows the pointer until the next click.
#[derive(Debug, Clone, PartialEq)]
pub struct MoveTool {
    pub ids: Vec<AnyId>,
    /// Where the move was picked up (snapped).
    pub from: Point,
    /// Quarter turns and mirroring applied on drop.
    pub turns: u8,
    pub mirrored: bool,
    /// Shift: the wires on the moved pins stretch along instead of staying
    /// behind as open ends.
    pub carry: bool,
    /// Shift+M chose to carry the wires: the choice stays after Shift is
    /// released, so the per-frame default and Shift sync leaves it alone.
    pub pinned: bool,
}

/// A label that is dragged on its own, leaving what it names where it is.
#[derive(Debug, Clone, PartialEq)]
pub enum LabelSource {
    /// A text record: its offset changes.
    Record(TextId),
    /// Text the canvas draws by itself (a symbol's tag, a wire's number):
    /// the first drag gives it a record at the place it is drawn.
    Drawn {
        owner: AnyId,
        content: TextContent,
        /// Where it is drawn now, and which point of its box sits there.
        at: Point,
        anchor: TextAnchor,
    },
    /// The cross-reference note next to a symbol: kept as an offset in the
    /// symbol's properties (see [`Editor::set_note_offset`]), so it is
    /// not moved by [`Editor::move_label`].
    Note(SymbolId),
}

/// The active tool.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Tool {
    #[default]
    Select,
    Place(PlaceTool),
    Wire(WireTool),
    Move(MoveTool),
    Cable(CableTool),
    Paste(PasteTool),
    /// Free text: one click says where, the view asks for the words.
    Text,
}

/// A paste in hand: the copied drawing follows the pointer until the next
/// click, which asks the app to paste it there ([`Editor::take_paste_request`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PasteTool {
    /// The copied symbols as drawn at their source.
    pub symbols: Vec<SymbolInstance>,
    /// One polyline per copied wire, at the source.
    pub paths: Vec<Vec<Point>>,
    /// The source point the pointer holds (the top-left corner).
    pub origin: Point,
    /// Where to draw the paste instead of at the pointer (the app keeps a
    /// circuit on the sheet); a click is still reported at the pointer.
    pub hold: Option<Point>,
}

/// Drawing a cable: a line over wires (DESIGN.md, C in the keys table and
/// the Cables drawer). Every wire the line
/// touches joins the cable when the line is finished.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CableTool {
    /// The points clicked so far, on the grid.
    pub points: Vec<Point>,
}

impl Tool {
    /// The same tool with nothing in progress, for "repeat last tool".
    fn fresh(&self) -> Tool {
        match self {
            Tool::Wire(_) => Tool::Wire(WireTool::default()),
            Tool::Cable(_) => Tool::Cable(CableTool::default()),
            Tool::Move(_) | Tool::Select | Tool::Paste(_) => Tool::Select,
            Tool::Text => Tool::Text,
            Tool::Place(p) => Tool::Place(p.clone()),
        }
    }
}

/// Keys the editor understands while the drawing has focus. The view maps
/// physical keys to these (DESIGN.md §4 keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKey {
    /// R: rotate what is being placed or moved, else the selection.
    Rotate,
    /// X: mirror.
    Mirror,
    /// W: wire tool.
    Wire,
    /// M: move the selection.
    Move,
    /// Shift+M: move the selection with the wires on its pins.
    MoveWithWires,
    /// Delete.
    Delete,
    /// Repeat the last tool when nothing is in progress (the first item of
    /// the context menu on empty canvas; Enter is for proposals).
    Repeat,
    /// Shift+W: switch between Corners and Lines, also mid-wire.
    WireMode,
    /// Backspace: takes back the last corner or segment of the wire in
    /// progress.
    Back,
    /// Enter or a double click while a wire is in progress: finishes on the
    /// last point when it is on a pin or a wire.
    Finish,
    /// A double click while a wire is in progress: the click before it was
    /// the last corner; the wire ends there, on a pin or wire if one is
    /// there and as an open end if not (DESIGN.md §4, "Open ends").
    FinishOpen,
    /// A double click with the Connect tool and no wire in progress: on
    /// empty canvas it starts a wire there, open at that end.
    StartFree,
    /// Q while a wire is in progress: ends the wire on the part under the
    /// pointer, on the pin Tab picked or else the nearest one.
    EndOnPart,
    /// Tab while a wire is in progress: the next connection point of the
    /// part under the pointer.
    NextPin,
}

/// What a click did.
#[derive(Debug, Clone, PartialEq)]
pub enum Clicked {
    /// The tool did nothing with it; the canvas may select.
    Unhandled,
    /// A step of the tool (a wire start or corner).
    Step,
    /// An edit was committed.
    Edited,
    /// The click was refused; the reason is in [`Editor::notice`].
    Refused,
}

/// What to draw on top of the page while a tool is active.
#[derive(Debug, Clone, Default)]
pub struct Preview {
    /// Symbols following the pointer (placement or move), as they would be.
    pub symbols: Vec<SymbolInstance>,
    /// Model objects being moved, to dim in place.
    pub moving: Vec<AnyId>,
    /// The wire in progress: start, bends and the pointer.
    pub wire: Vec<Point>,
    /// Wires of a paste in hand, one polyline each.
    pub paths: Vec<Vec<Point>>,
    /// A pin, junction or wire point the next click would connect to.
    pub target: Option<Point>,
    /// What `target` is, in a few words (`-K1 A2`, `Junction`, `Wire 12`),
    /// for a small label beside the snap ring.
    pub target_label: Option<String>,
    /// Proposed wires between facing free pins ([`edit::facing_wires`]),
    /// drawn dashed: before a drop, what the drop would propose; after it,
    /// the proposals Enter accepts.
    pub proposals: Vec<(Point, Point)>,
    /// The proposal Enter would accept (an index into `proposals`).
    pub current: Option<usize>,
    /// Lines: the stretch of another wire the next line would lie over, to
    /// tint; `wire` is then kept up to the last legal point (DESIGN.md §4).
    pub blocked: Vec<(Point, Point)>,
    /// Corners: the corner or T piece the next click places, with the arms
    /// it would have (DESIGN.md §4 "Wiring modes"). R flips the elbow.
    pub piece: Option<WirePiece>,
    /// A row drag that stopped short: the footprint (corners) of the first
    /// position left out because it would overlap another device. Drawn as
    /// a red box with a cross so the missing symbol is explained.
    pub refused: Option<(Point, Point)>,
    /// The wire tool: every pin on the page that has no wire yet, drawn as a
    /// ring so the places a wire can start or end are visible.
    pub free_pins: Vec<Point>,
}

/// A corner (two arms) or T (three arms) piece of a wire in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct WirePiece {
    pub at: Point,
    pub arms: Vec<Direction>,
}

/// The direction of the axis-parallel stretch from `a` towards `b`.
fn arm(a: Point, b: Point) -> Option<Direction> {
    if a.approx_eq(b, EPS) {
        None
    } else if (a.x - b.x).abs() < EPS {
        Some(if b.y > a.y {
            Direction::Down
        } else {
            Direction::Up
        })
    } else if (a.y - b.y).abs() < EPS {
        Some(if b.x > a.x {
            Direction::Right
        } else {
            Direction::Left
        })
    } else {
        None
    }
}

/// The part under the pointer: the placed symbol on `page` whose pins,
/// widened by a few millimetres, contain `p`; the smallest one wins so a
/// small part inside a big frame is still reachable.
fn part_at(project: &Project, page: PageId, p: Point) -> Option<SymbolId> {
    const MARGIN: f64 = 6.0;
    project
        .page_contents(page)
        .symbols
        .into_iter()
        .filter_map(|id| {
            let s = project.symbol(id)?;
            let points: Vec<Point> = (0..s.pins.len() as u16)
                .filter_map(|i| s.pin_position(i))
                .chain([s.placement.origin])
                .collect();
            let min_x = points.iter().map(|q| q.x).fold(f64::MAX, f64::min) - MARGIN;
            let max_x = points.iter().map(|q| q.x).fold(f64::MIN, f64::max) + MARGIN;
            let min_y = points.iter().map(|q| q.y).fold(f64::MAX, f64::min) - MARGIN;
            let max_y = points.iter().map(|q| q.y).fold(f64::MIN, f64::max) + MARGIN;
            ((min_x..=max_x).contains(&p.x) && (min_y..=max_y).contains(&p.y))
                .then_some((id, (max_x - min_x) * (max_y - min_y)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Whether the segments `a`-`b` and `c`-`d` cross or come within `tolerance`.
fn segments_touch(a: Point, b: Point, c: Point, d: Point, tolerance: f64) -> bool {
    let cross =
        |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let (d1, d2) = (cross(a, b, c), cross(a, b, d));
    let (d3, d4) = (cross(c, d, a), cross(c, d, b));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return true;
    }
    let near = |p: Point, a: Point, b: Point| {
        let (q, _) = geometry::closest_on_segment(p, a, b);
        (q.x - p.x).hypot(q.y - p.y) <= tolerance
    };
    near(a, c, d) || near(b, c, d) || near(c, a, b) || near(d, a, b)
}

/// The pin nearest `p`.
/// Whether the part that holds the start pin of `w` is in `selection`, itself or as its device.
fn picked_part_selected(doc: &Document, w: &WireTool, selection: &[AnyId]) -> bool {
    let Some(Target::Endpoint(Endpoint::Pin { symbol, .. }, _)) = w.start else {
        return false;
    };
    let device = doc.project().symbol(symbol).and_then(|s| s.device());
    selection.iter().any(|id| match id {
        AnyId::Symbol(s) => *s == symbol,
        AnyId::Device(d) => Some(*d) == device,
        _ => false,
    })
}

fn nearest_pin(pins: &[(u16, Point)], p: Point) -> (u16, Point) {
    pins.iter()
        .copied()
        .min_by(|a, b| {
            let d = |q: Point| (q.x - p.x).hypot(q.y - p.y);
            d(a.1).total_cmp(&d(b.1))
        })
        .expect("callers pass at least one pin")
}

/// The piece at the last bend of `path` (start, bends, pointer), or the T
/// piece at the pointer when it is on another wire: the branch points back
/// the way the wire came, the other two arms run along the wire joined.
fn pending_piece(
    project: &Project,
    page: PageId,
    path: &[Point],
    on: Option<Target>,
) -> Option<WirePiece> {
    let n = path.len();
    if let Some(Target::Wire(w, at)) = on {
        let branch = arm(at, *path.get(n.checked_sub(2)?)?)?;
        let (_, seg) = geometry::wires_through(project, page, at)
            .into_iter()
            .find(|(id, _)| *id == w)?;
        let pts = geometry::wire_points(project, w)?;
        let (a, b) = (arm(at, pts[seg])?, arm(at, pts[seg + 1])?);
        return Some(WirePiece {
            at,
            arms: vec![branch, a, b],
        });
    }
    if n < 3 {
        return None;
    }
    let (prev, at, next) = (path[n - 3], path[n - 2], path[n - 1]);
    let arms = vec![arm(at, prev)?, arm(at, next)?];
    // Two arms on one line are a straight stretch, not a corner.
    (arms[0].vector() != -arms[1].vector()).then_some(WirePiece { at, arms })
}

/// The pin a target is, if it is one.
fn pin_of(target: Target) -> Option<Endpoint> {
    match target {
        Target::Endpoint(e @ Endpoint::Pin { .. }, _) => Some(e),
        _ => None,
    }
}

/// The reason shown when a wire is started on nothing.
const START_NOTICE: &str = "Start a wire on a pin, junction or wire";

/// The reason shown when a line would run back over the wire being drawn.
const SELF_OVERLAP_NOTICE: &str = "A line cannot run back over the wire";

/// What dropping the single selected contact on `target` would link: the
/// contact, the coil it joins and the coil's tag. `None` for any other drop.
fn link_target(
    project: &Project,
    selection: &[AnyId],
    target: AnyId,
) -> Option<(SymbolId, SymbolId, DeviceTag)> {
    let ([AnyId::Symbol(mine)], AnyId::Symbol(coil)) = (selection, target) else {
        return None;
    };
    let (a, b) = (project.symbol(*mine)?, project.symbol(coil)?);
    let (
        SymbolRole::Device { main: false, .. } | SymbolRole::Unassigned,
        SymbolRole::Device { device, main: true },
    ) = (&a.role, &b.role)
    else {
        return None;
    };
    if a.id == b.id || a.device() == Some(*device) {
        return None;
    }
    Some((*mine, coil, project.device(*device)?.tag.clone()))
}

/// What giving `device` the tag `tag` of another device would link: the
/// symbols of `device` and the first symbol of the device that has the tag
/// (its coil, when it has one). `None` when there is nothing to link.
fn link_plan(
    project: &Project,
    device: DeviceId,
    tag: &DeviceTag,
) -> Option<(Vec<SymbolId>, SymbolId)> {
    let other = *project.devices_by_tag(tag).iter().find(|&&d| d != device)?;
    let mine: Vec<SymbolId> = project
        .symbols_of_device(device)
        .iter()
        .map(|s| s.id)
        .collect();
    let partner = project.symbols_of_device(other).first().map(|s| s.id)?;
    (!mine.is_empty()).then_some((mine, partner))
}

/// How far apart (mm, vertically) two symbols' origins may be and still count
/// as standing on the same row.
const ROW_TOLERANCE: f64 = 5.0;

/// What clearing the tag of `device` joins: its symbols and the device on its
/// left. Left means the nearest symbol of another device, on the same page,
/// whose origin is further left than the device's leftmost symbol and no more
/// than [`ROW_TOLERANCE`] above or below it. A tie in distance goes to the
/// closer row, then the lower symbol id. Following the chain makes K1, K2, K3
/// side by side all end up on K1 when K2 and K3 are cleared. The reason when
/// there is nothing on the left is plain words.
fn join_left_plan(
    project: &Project,
    device: DeviceId,
) -> Result<(Vec<SymbolId>, SymbolId, DeviceId), String> {
    let mine: Vec<&SymbolInstance> = project.symbols_of_device(device);
    let Some(anchor) = mine
        .iter()
        .min_by(|a, b| {
            a.placement
                .origin
                .x
                .total_cmp(&b.placement.origin.x)
                .then(a.id.cmp(&b.id))
        })
        .copied()
    else {
        return Err("A tag cannot be empty: nothing is drawn for this device to join".into());
    };
    let origin = anchor.placement.origin;
    let found = project
        .page_contents(anchor.page)
        .symbols
        .into_iter()
        .filter_map(|id| project.symbol(id))
        .filter_map(|s| match s.role {
            SymbolRole::Device { device: d, .. } if d != device => Some((s, d)),
            _ => None,
        })
        .filter(|(s, _)| {
            let o = s.placement.origin;
            o.x < origin.x && (o.y - origin.y).abs() <= ROW_TOLERANCE
        })
        .min_by(|(a, _), (b, _)| {
            let key = |s: &SymbolInstance| {
                (
                    origin.x - s.placement.origin.x,
                    (s.placement.origin.y - origin.y).abs(),
                )
            };
            let (ka, kb) = (key(a), key(b));
            ka.0.total_cmp(&kb.0)
                .then(ka.1.total_cmp(&kb.1))
                .then(a.id.cmp(&b.id))
        });
    match found {
        Some((s, d)) => Ok((mine.iter().map(|s| s.id).collect(), s.id, d)),
        None => Err(
            "A tag cannot be empty: there is no device on its left to join (clear it \
             only next to the device it belongs to)"
                .into(),
        ),
    }
}

/// Starts of the notices that say an edit worked.
const SUCCESS_NOTICES: &[&str] = &["Linked to"];

/// The reason shown when a line would lie over another wire.
/// Why a wire between these two ends is refused: the two pins are already
/// wired together, or both are pins of one device with at most two pins
/// (a wire across it shorts it). `replacing` is the wire being moved, which
/// does not count.
fn redundant_wire_reason(
    project: &Project,
    replacing: Option<WireId>,
    start: Target,
    end: Target,
) -> Option<String> {
    let pin = |t: Target| match t {
        Target::Endpoint(Endpoint::Pin { symbol, pin }, _) => Some(PinRef::new(symbol, pin)),
        _ => None,
    };
    let (a, b) = (pin(start)?, pin(end)?);
    if a.symbol == b.symbol && project.symbol(a.symbol).is_some_and(|s| s.pins.len() <= 2) {
        return Some("A wire across one device would short it".into());
    }
    let twin = project.wires().any(|w| {
        Some(w.id) != replacing
            && matches!((w.from.as_pin(), w.to.as_pin()),
                (Some(f), Some(t)) if (f, t) == (a, b) || (f, t) == (b, a))
    });
    twin.then(|| "These pins are already wired together".into())
}

fn overlap_notice(_refusal: &Refusal) -> String {
    "Overlaps another wire".into()
}

/// Id used for preview symbols; never a real model id.
pub const PREVIEW_ID: u64 = u64::MAX - 1;

/// The schematic editor's state for one open page.
pub struct Editor {
    pub catalog: Catalog,
    tool: Tool,
    last: Option<Tool>,
    cursor: Option<Point>,
    target: Option<Target>,
    /// Snap grid for placement, in millimetres (the symbol grid).
    pub grid: f64,
    /// Connect pins that land on wires or face free pins.
    pub auto_connect: bool,
    /// How new devices are numbered (a project rule).
    pub numbering: Numbering,
    /// The rule that recognises PE, N and PEN from connection names
    /// (`-X4:PE`) without any action (DESIGN.md §2). On by default.
    pub supply_names: bool,
    /// Facing-pin wires proposed by the last drop, and the highlighted one.
    proposals: Vec<edit::FacingWire>,
    proposal: usize,
    /// Tab holds the highlight: where the pointer was when it did (once
    /// known), until the pointer travels away (DESIGN.md §5).
    held: Option<Option<Point>>,
    /// The wire tool was entered by a double click on bare grid, not
    /// chosen: cancelling its wire goes back to selecting.
    implicit_wire: bool,
    /// The pointer, as last given to [`Editor::follow_pointer`].
    pointer: Option<Point>,
    /// The terminal strip in use, once the user placed or chose one.
    pub strip: Option<DeviceId>,
    wire_mode: WiringMode,
    connect: ConnectMode,
    /// The page and pick radius of the last pointer move, for keys that act
    /// at the end of the wire in progress.
    hovered: Option<(PageId, f64)>,
    /// The raw pointer position of the last hover, for the keys that act on
    /// the part under it (Q, Tab while wiring).
    hover_raw: Option<Point>,
    /// The wires of a finished cable line, until the app takes them.
    cable_request: Option<Vec<WireId>>,
    paste_request: Option<Point>,
    /// Where the click of the text tool was, until the view takes it.
    text_request: Option<Point>,
    notice: Option<String>,
    wiring_note: Option<String>,
    /// Proposals that were dropped without being accepted or declined, once.
    dropped: Option<String>,
    link_hint: Option<String>,
    row: Option<RowDrag>,
    changes: ChangeSet,
    select: Option<Vec<AnyId>>,
}

impl Default for Editor {
    fn default() -> Self {
        Editor::new(Catalog::builtin())
    }
}

impl Editor {
    pub fn new(catalog: Catalog) -> Self {
        Editor {
            catalog,
            tool: Tool::Select,
            last: None,
            cursor: None,
            target: None,
            grid: novo_symbols::GRID,
            auto_connect: true,
            proposals: Vec::new(),
            proposal: 0,
            held: None,
            implicit_wire: false,
            pointer: None,
            supply_names: true,
            numbering: Numbering::default(),
            strip: None,
            wire_mode: WiringMode::default(),
            connect: ConnectMode::default(),
            hovered: None,
            hover_raw: None,
            cable_request: None,
            paste_request: None,
            text_request: None,
            notice: None,
            wiring_note: None,
            dropped: None,
            link_hint: None,
            row: None,
            changes: ChangeSet::default(),
            select: None,
        }
    }

    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// Whether a tool other than selection is active (the canvas turns its
    /// own selection off then).
    pub fn tool_active(&self) -> bool {
        !matches!(self.tool, Tool::Select)
    }

    /// A wire or cable has been started and not finished: the step Esc and a
    /// right click take back.
    pub fn line_in_progress(&self) -> bool {
        match &self.tool {
            Tool::Wire(w) => w.start.is_some(),
            Tool::Cable(c) => !c.points.is_empty(),
            _ => false,
        }
    }

    /// What repeat-last-tool (the first context menu row on empty canvas)
    /// would bring back.
    pub fn repeat_label(&self) -> Option<String> {
        match self.last.as_ref()? {
            Tool::Place(p) => Some(format!(
                "Place {}",
                self.catalog
                    .get(&p.symbol)
                    .map_or(p.symbol.as_str(), |s| s.name.as_str())
            )),
            Tool::Wire(_) => Some("Wire".into()),
            Tool::Cable(_) => Some("Cable".into()),
            Tool::Text => Some("Text".into()),
            _ => None,
        }
    }

    /// Whether a wire has been started and not finished: Q and Tab then
    /// steer it (end on a part, cycle its pins).
    pub fn is_wiring(&self) -> bool {
        matches!(&self.tool, Tool::Wire(w) if w.start.is_some())
    }

    /// Whether a step is in progress (a wire started, a move in hand).
    pub fn in_progress(&self) -> bool {
        match &self.tool {
            Tool::Wire(w) => w.start.is_some(),
            Tool::Cable(c) => !c.points.is_empty(),
            Tool::Move(_) | Tool::Paste(_) | Tool::Text => true,
            _ => false,
        }
    }

    /// What the last drop wired on its own and what it left alone and why.
    /// Information, not a refusal: the drop itself succeeded.
    pub fn wiring_note(&self) -> Option<&str> {
        self.wiring_note.as_deref()
    }

    /// Says once that proposed connections were dropped unanswered (Escape,
    /// undo, another edit or drop), so they never vanish silently.
    pub fn take_dropped_note(&mut self) -> Option<String> {
        self.dropped.take()
    }

    /// The last message for the user (a refused edit and why).
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Whether the last message is a refusal. A few messages report a success ("Linked to -K1")
    /// and must not be drawn like an error.
    pub fn notice_is_refusal(&self) -> bool {
        self.notice
            .as_deref()
            .is_some_and(|n| !SUCCESS_NOTICES.iter().any(|ok| n.starts_with(ok)))
    }

    /// Says why a key did nothing; shown like any refused edit.
    pub(crate) fn refuse(&mut self, why: impl Into<String>) {
        self.notice = Some(why.into());
    }

    /// What changed since the last call, for the canvas to redraw.
    pub fn take_changes(&mut self) -> ChangeSet {
        std::mem::take(&mut self.changes)
    }

    /// Adds a schematic page after `after`, named and formatted to follow
    /// it (`3` after `2`), as one undo step. Leaves any tool first.
    /// The change is buffered until [`Editor::take_changes`], as for
    /// [`Editor::rename_page`].
    pub fn new_page(&mut self, document: &mut Document, after: PageId) -> Option<PageId> {
        self.leave_tool();
        match document.transact("New page", |tx| crate::pages::add_page(tx, Some(after))) {
            Ok(((page, note), changes)) => {
                self.changes.merge(&changes);
                self.notice = note;
                Some(page)
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                None
            }
        }
    }

    /// Renames a page as one undo step. A dotted, empty or taken name is
    /// refused with the reason in the notice (DESIGN.md §3).
    ///
    /// Like [`Editor::new_page`], the change is buffered in the editor
    /// until [`Editor::take_changes`]: a caller outside the canvas frame
    /// (the page list, the command field) takes it at once so storage
    /// records the rename in the same frame.
    pub fn rename_page(&mut self, document: &mut Document, page: PageId, name: &str) -> bool {
        let mut refused = None;
        let result = document.transact("Rename page", |tx| {
            refused = crate::pages::rename_page(tx, page, name).err();
            Ok(())
        });
        match (refused, result) {
            (Some(problem), _) => {
                self.notice = Some(problem);
                false
            }
            (None, Ok((_, changes))) => {
                self.changes.merge(&changes);
                self.notice = None;
                self.wiring_note = None;
                true
            }
            (None, Err(e)) => {
                self.notice = Some(e.to_string());
                false
            }
        }
    }

    /// A selection the editor wants shown (the device just placed).
    pub fn take_selection(&mut self) -> Option<Vec<AnyId>> {
        self.select.take()
    }

    /// The pointer position after snapping, in page millimetres.
    pub fn cursor(&self) -> Option<Point> {
        self.cursor
    }

    /// The pin, junction or wire under the pointer (or the pin Tab aimed at
    /// while wiring), which the view highlights.
    pub fn target(&self) -> Option<Target> {
        self.target
    }

    fn set_tool(&mut self, tool: Tool) {
        if !matches!(tool, Tool::Select) {
            self.last = Some(tool.fresh());
        }
        self.tool = tool;
        self.implicit_wire = false;
        self.notice = None;
    }

    /// A double click on bare grid: the wire tool for one free wire. Esc
    /// on that wire goes back to selecting.
    pub fn begin_implicit_wire(&mut self) {
        self.begin_wire();
        self.implicit_wire = true;
    }

    /// Starts placing a library symbol; `parent` is the device code typed
    /// before it (`K1` in `K1 no`).
    pub fn begin_place(&mut self, symbol: &str, parent: Option<&str>) -> bool {
        if self.catalog.get(symbol).is_none() {
            self.notice = Some(format!("No symbol {symbol}"));
            return false;
        }
        let parent = match parent.map(|p| naming::parse_tag_input(p, &DeviceTag::default())) {
            None => None,
            Some(Ok(tag)) => Some(tag),
            Some(Err(e)) => {
                self.notice = Some(format!("Parent tag: {e}"));
                return false;
            }
        };
        self.set_tool(Tool::Place(PlaceTool {
            symbol: symbol.into(),
            parent,
            rotation: Rotation::R0,
            mirrored: false,
        }));
        true
    }

    /// What dropping a symbol does about facing free pins.
    pub fn connect_mode(&self) -> ConnectMode {
        self.connect
    }

    /// Chooses the facing-pin behavior (a per-user setting).
    pub fn set_connect_mode(&mut self, mode: ConnectMode) {
        self.connect = mode;
        if mode != ConnectMode::Ask {
            self.clear_proposals();
        }
    }

    /// Draws the facing wires of `symbols` inside the transaction that
    /// dropped them, when the mode is [`ConnectMode::Draw`]. A line that
    /// cannot be drawn is left out, not an error.
    fn draw_facing(&self, tx: &mut novo_core::Tx<'_>, symbols: &[SymbolId]) {
        if !self.auto_connect || self.connect != ConnectMode::Draw {
            return;
        }
        let placed: Vec<SymbolInstance> = symbols
            .iter()
            .filter_map(|&s| tx.project().symbol(s).cloned())
            .collect();
        let found = self.facing(tx.project(), &placed);
        for f in found.wires {
            let _ = edit::accept(tx, &f);
        }
    }

    /// How the wire tool turns clicks into a route.
    pub fn wire_mode(&self) -> WiringMode {
        self.wire_mode
    }

    /// Chooses the wiring mode. The points of a wire in progress stay and
    /// the next click follows the new mode; wires that exist do not change.
    pub fn set_wire_mode(&mut self, mode: WiringMode) {
        if self.wire_mode != mode {
            self.wire_mode = mode;
            if let Tool::Wire(w) = &mut self.tool {
                w.flip = false;
            }
        }
        self.notice = None;
    }

    /// Shift+W.
    pub fn toggle_wire_mode(&mut self) {
        self.set_wire_mode(match self.wire_mode {
            WiringMode::Corners => WiringMode::Lines,
            WiringMode::Lines => WiringMode::Corners,
        });
    }

    /// Starts the wire tool.
    pub fn begin_wire(&mut self) {
        self.set_tool(Tool::Wire(WireTool::default()));
    }

    /// The pin the pointer is on with nothing in hand (what a right click there would use).
    pub fn pin_under_pointer(&self) -> Option<(SymbolId, u16)> {
        match (&self.tool, self.target) {
            (Tool::Select, Some(Target::Endpoint(Endpoint::Pin { symbol, pin }, _))) => {
                Some((symbol, pin))
            }
            _ => None,
        }
    }

    /// Starts a wire at `pin` of `symbol` (the right-click menu's Connect from here).
    pub fn begin_wire_at_pin(&mut self, doc: &Document, symbol: SymbolId, pin: u16) -> bool {
        let Some(at) = doc
            .project()
            .symbol(symbol)
            .and_then(|s| s.pin_position(pin))
        else {
            return false;
        };
        self.set_tool(Tool::Wire(WireTool {
            start: Some(Target::Endpoint(Endpoint::Pin { symbol, pin }, at)),
            ..WireTool::default()
        }));
        true
    }

    /// C: draw a cable. Click points for a line over the wires that belong
    /// to it; click the last point again or press Enter to finish.
    pub fn begin_cable(&mut self) {
        self.set_tool(Tool::Cable(CableTool::default()));
    }

    /// Makes a cable out of these wires without drawing a line (the
    /// right-click menu's Make cable): the app takes the request as it takes
    /// a drawn cable's.
    pub fn request_cable(&mut self, wires: Vec<WireId>) {
        if !wires.is_empty() {
            self.cable_request = Some(wires);
        }
    }

    /// The wires a finished cable line touched, once: the app makes the
    /// cable out of them.
    pub fn take_cable_request(&mut self) -> Option<Vec<WireId>> {
        self.cable_request.take()
    }

    /// Puts a copied drawing on the pointer (Ctrl+V): it follows the grid
    /// until a click, which the app answers with the paste.
    pub fn begin_paste(
        &mut self,
        symbols: Vec<SymbolInstance>,
        paths: Vec<Vec<Point>>,
        origin: Point,
    ) {
        self.set_tool(Tool::Paste(PasteTool {
            symbols,
            paths,
            origin,
            hold: None,
        }));
    }

    /// Draws the paste in hand at `at` instead of at the pointer (`None`:
    /// at the pointer). Nothing happens when no paste is in hand.
    pub fn hold_paste_at(&mut self, at: Option<Point>) {
        if let Tool::Paste(p) = &mut self.tool {
            p.hold = at;
        }
    }

    /// Arms the text tool (`draw.text`): the next click on the page says
    /// where the text goes; Esc cancels.
    pub fn begin_text(&mut self) {
        self.set_tool(Tool::Text);
    }

    /// Whether the text tool is armed.
    pub fn placing_text(&self) -> bool {
        matches!(self.tool, Tool::Text)
    }

    /// Where the click of the text tool was (snapped), once: the view then
    /// asks for the words and adds the text.
    pub fn take_text_request(&mut self) -> Option<Point> {
        self.text_request.take()
    }

    /// Adds a free text with these words at `at` on `page`, one undo step,
    /// and returns it. Empty words add nothing.
    pub fn add_note(
        &mut self,
        doc: &mut Document,
        page: PageId,
        at: Point,
        words: &str,
    ) -> Option<novo_core::TextId> {
        let words = words.trim();
        if words.is_empty() {
            return None;
        }
        let mut made = None;
        let words = words.to_owned();
        self.run(doc, "Add text", |tx| {
            made = Some(tx.add_text(
                page,
                TextContent::Literal { text: words },
                TextPlacement {
                    offset: at,
                    ..Default::default()
                },
                None,
            )?);
            Ok(())
        });
        made
    }

    /// Whether a paste is in hand.
    pub fn pasting(&self) -> bool {
        matches!(self.tool, Tool::Paste(_))
    }

    /// Where the click that dropped a paste was (snapped), once: the app
    /// pastes there, offset by the clip's origin.
    pub fn take_paste_request(&mut self) -> Option<Point> {
        self.paste_request.take()
    }

    /// A press with a symbol on the pointer: a drag from here places a row
    /// (DESIGN.md §4, "Placing a row"). `false` when there is nothing to
    /// place in a row (no symbol, or a child symbol of a given device).
    pub fn begin_row(&mut self) -> bool {
        let (Tool::Place(p), Some(at)) = (&self.tool, self.cursor) else {
            return false;
        };
        if p.parent.is_some() {
            return false;
        }
        self.drop_proposals();
        self.row = Some(RowDrag::new(at));
        true
    }

    /// Whether a row is being dragged out.
    pub fn row_active(&self) -> bool {
        self.row.is_some() && matches!(self.tool, Tool::Place(_))
    }

    /// The pointer moved during a row drag.
    pub fn row_follow(&mut self, pointer: Point, hysteresis: f64) {
        if let Some(r) = &mut self.row {
            r.follow(pointer, hysteresis);
        }
    }

    /// `+` or `-` (or the wheel) during a row drag: one grid step wider or
    /// narrower.
    pub fn row_step(&mut self, delta: i32) {
        if let Some(r) = &mut self.row {
            r.extra_steps += delta;
        }
    }

    /// Where the row's symbols go now and the position it stopped before.
    fn row_plan(&self, doc: &Document, page: PageId) -> Option<(Vec<Point>, Option<Point>, f64)> {
        let (Tool::Place(p), Some(r)) = (&self.tool, &self.row) else {
            return None;
        };
        let symbol = self.catalog.get(&p.symbol)?;
        let placement = Placement {
            origin: r.press,
            rotation: p.rotation,
            mirrored: p.mirrored,
        };
        // A row of terminals matches the strip it joins.
        let strip_pitch = match classify(symbol) {
            SymbolClass::Terminal { .. } => edit::adjacent_strip(doc.project(), page, r.press)
                .and_then(|strip| row::strip_pitch(doc.project(), page, strip, r, self.grid)),
            _ => None,
        };
        let pitch = row::pitch(symbol, &placement, r, self.grid, strip_pitch);
        let (at, stopped) = row::positions(
            doc.project(),
            &self.catalog,
            page,
            symbol,
            placement,
            r,
            pitch,
        );
        Some((at, stopped, pitch))
    }

    /// A drag with a 1-pole symbol along its pole axis places one
    /// multi-pole symbol (poles at the strip pitch), not several 1-poles.
    fn pole_plan(&self) -> Option<row::PoleRow> {
        let (Tool::Place(p), Some(r)) = (&self.tool, &self.row) else {
            return None;
        };
        let placement = Placement {
            origin: r.press,
            rotation: p.rotation,
            mirrored: p.mirrored,
        };
        row::pole_row(&p.symbol, &placement, r)
    }

    /// Release: places the whole row as one undo step (a drag that never
    /// got past one pitch places the single symbol).
    pub fn end_row(&mut self, doc: &mut Document, page: PageId) -> Clicked {
        if let (Some(poles), Tool::Place(p)) = (self.pole_plan(), self.tool.clone()) {
            self.row = None;
            let multi = PlaceTool {
                symbol: poles.symbol.to_owned(),
                ..p
            };
            return self.commit_place(doc, page, &multi, poles.origin);
        }
        let Some((at, _, _)) = self.row_plan(doc, page) else {
            self.row = None;
            return Clicked::Unhandled;
        };
        let Tool::Place(p) = self.tool.clone() else {
            self.row = None;
            return Clicked::Unhandled;
        };
        let press = self.row.take().map_or(Point::ZERO, |r| r.press);
        if at.len() <= 1 {
            return self.commit_place(doc, page, &p, at.first().copied().unwrap_or(press));
        }
        let Some(symbol) = self.catalog.get(&p.symbol).cloned() else {
            return Clicked::Refused;
        };
        let options = PlaceOptions {
            parent: None,
            auto_connect: self.auto_connect,
            numbering: self.numbering,
            ..PlaceOptions::default()
        };
        let label = format!("Place {} x{}", symbol.name, at.len());
        let defaults = self.catalog.device_defaults(&p.symbol).cloned();
        let result = doc.transact(label, |tx| {
            let mut options = options.clone();
            let mut ids = Vec::new();
            for &origin in &at {
                let placement = Placement {
                    origin,
                    rotation: p.rotation,
                    mirrored: p.mirrored,
                };
                let id = edit::place(tx, page, &symbol, placement, &options)?;
                if let Some(defaults) = &defaults {
                    edit::apply_device_defaults(tx, id, defaults)?;
                }
                // The whole row is one strip, wherever its first terminal went.
                if options.strip.is_none() {
                    options.strip = edit::strip_of_symbol(tx.project(), id);
                }
                ids.push(id);
            }
            self.draw_facing(tx, &ids);
            Ok(ids)
        });
        let ids = result.as_ref().ok().map(|(ids, _)| ids.clone());
        if result.is_ok() {
            self.catalog.used(&p.symbol);
        }
        let r = self.finish(result.map(|(_, c)| c), None);
        if let Some(ids) = ids {
            self.propose(doc, &ids);
        }
        r
    }

    /// Picks up the selection to move it with the pointer.
    pub fn begin_move(&mut self, selection: &[AnyId]) -> bool {
        self.begin_move_with(selection, false)
    }

    /// Whether the move in hand takes the wires along; the view sets it
    /// from the default and the Shift key while the move runs.
    pub fn set_move_carry(&mut self, carry: bool) {
        if let Tool::Move(m) = &mut self.tool
            && !m.pinned
        {
            m.carry = carry;
        }
    }

    /// [`Self::begin_move`], with `carry` taking the wires along (Shift).
    pub fn begin_move_with(&mut self, selection: &[AnyId], carry: bool) -> bool {
        self.link_hint = None;
        let ids: Vec<AnyId> = selection
            .iter()
            .copied()
            .filter(|id| matches!(id, AnyId::Symbol(_) | AnyId::Junction(_) | AnyId::Wire(_)))
            .collect();
        let Some(from) = self.cursor else {
            return false;
        };
        if ids.is_empty() {
            self.notice = Some("Select something to move first".into());
            return false;
        }
        self.set_tool(Tool::Move(MoveTool {
            ids,
            from,
            turns: 0,
            mirrored: false,
            carry,
            pinned: false,
        }));
        true
    }

    /// Escape, first rung: cancels the step in progress.
    pub fn cancel_step(&mut self) -> bool {
        // Esc cancels a row drag and keeps the symbol on the pointer.
        if self.row.take().is_some() {
            return true;
        }
        if !self.proposals.is_empty() {
            self.drop_proposals();
            return true;
        }
        match &mut self.tool {
            Tool::Wire(w) if w.start.is_some() => {
                *w = WireTool::default();
                if self.implicit_wire {
                    self.tool = Tool::Select;
                    self.implicit_wire = false;
                }
                true
            }
            Tool::Cable(c) if !c.points.is_empty() => {
                c.points.clear();
                true
            }
            Tool::Move(_) | Tool::Paste(_) | Tool::Text => {
                self.tool = Tool::Select;
                true
            }
            _ => false,
        }
    }

    /// Escape, second rung: leaves the tool. Proposals go with it.
    pub fn leave_tool(&mut self) -> bool {
        self.clear_proposals();
        if matches!(self.tool, Tool::Select) {
            return false;
        }
        self.tool = Tool::Select;
        self.notice = None;
        self.wiring_note = None;
        true
    }

    /// Another page was opened (or the document replaced): everything that
    /// refers to the old page's objects goes. The tool is left (a move in
    /// hand, a wire in progress, a placement and its proposals), and the
    /// hover target, pointer position, pending selection and notice are
    /// dropped, so the next click on the new page starts from nothing.
    pub fn page_changed(&mut self) {
        self.leave_tool();
        self.target = None;
        self.cursor = None;
        self.select = None;
        self.notice = None;
        self.wiring_note = None;
    }

    /// The pointer moved to `raw` (page millimetres). `tolerance` is the
    /// pick radius in millimetres at the current zoom.
    pub fn hover(&mut self, doc: &Document, page: PageId, raw: Point, tolerance: f64) {
        self.hovered = Some((page, tolerance));
        self.hover_raw = Some(raw);
        let project = doc.project();
        self.target = match &self.tool {
            Tool::Wire(_) => target_at(project, page, raw, tolerance),
            // A pin wins over the symbol body near it: dragging from it
            // connects (DESIGN.md §4).
            Tool::Select => target_at(project, page, raw, tolerance)
                .filter(|t| matches!(t, Target::Endpoint(Endpoint::Pin { .. }, _))),
            _ => None,
        };
        // A wire is joined on the grid, not wherever the pointer crosses it.
        if let Some(Target::Wire(w, q)) = self.target {
            let at = geometry::snap_along_wire(project, w, q, self.grid);
            self.target = Some(Target::Wire(w, at));
        }
        // The pin Tab picked stays the target while the pointer is on its
        // part; leaving the part forgets it.
        if let Tool::Wire(w) = &mut self.tool
            && let Some((symbol, pin)) = w.aim
        {
            match (
                part_at(project, page, raw),
                project.symbol(symbol).and_then(|s| s.pin_position(pin)),
            ) {
                (Some(under), Some(at)) if under == symbol => {
                    self.target = Some(Target::Endpoint(Endpoint::Pin { symbol, pin }, at));
                }
                _ => w.aim = None,
            }
        }
        self.cursor = Some(match self.target {
            Some(t) => t.position(),
            None => snap(raw, self.grid),
        });
    }

    /// A primary click at `raw`.
    pub fn click(
        &mut self,
        doc: &mut Document,
        page: PageId,
        raw: Point,
        tolerance: f64,
    ) -> Clicked {
        self.hover(doc, page, raw, tolerance);
        let Some(at) = self.cursor else {
            return Clicked::Unhandled;
        };
        // Clicking elsewhere leaves proposals unaccepted.
        self.drop_proposals();
        match self.tool.clone() {
            // A click on a pin starts a wire there, with no tool switch; the
            // next click continues it.
            Tool::Select => match self.target {
                Some(start @ Target::Endpoint(Endpoint::Pin { .. }, _)) => {
                    self.tool = Tool::Wire(WireTool {
                        start: Some(start),
                        corners: Vec::new(),
                        drag: false,
                        flip: false,
                        aim: None,
                        replacing: None,
                        pull: false,
                        picked: true,
                    });
                    self.notice = None;
                    Clicked::Step
                }
                _ => Clicked::Unhandled,
            },
            Tool::Place(p) => self.commit_place(doc, page, &p, at),
            Tool::Paste(_) => {
                self.paste_request = Some(at);
                self.tool = Tool::Select;
                self.notice = None;
                Clicked::Step
            }
            Tool::Text => {
                self.text_request = Some(at);
                self.tool = Tool::Select;
                self.notice = None;
                Clicked::Step
            }
            Tool::Wire(mut w) => {
                let target = self.target;
                match (w.start, target) {
                    (None, Some(t)) => {
                        w.start = Some(t);
                        self.tool = Tool::Wire(w);
                        self.notice = None;
                        Clicked::Step
                    }
                    (None, None) => {
                        self.notice = Some(START_NOTICE.into());
                        Clicked::Refused
                    }
                    (Some(start), None) if w.drag && w.pull => {
                        // A pulled end released on nothing stays open there.
                        let end = Target::Endpoint(Endpoint::Free { at }, at);
                        if end.position().approx_eq(start.position(), EPS) {
                            self.tool = Tool::Select;
                            return Clicked::Step;
                        }
                        self.commit_wire(doc, page, w, start, end)
                    }
                    (Some(_), None) if w.drag => {
                        // A drag released on nothing connects nothing.
                        self.tool = Tool::Select;
                        Clicked::Step
                    }
                    (Some(start), None) => {
                        let last = w.corners.last().copied().unwrap_or(start.position());
                        match self.wire_mode {
                            WiringMode::Corners => {
                                if w.flip
                                    && let Some(e) = lines::flip_elbow(
                                        doc.project(),
                                        start,
                                        w.corners.is_empty(),
                                        last,
                                        at,
                                    )
                                {
                                    w.corners.push(e);
                                }
                                w.flip = false;
                                w.corners.push(at);
                            }
                            WiringMode::Lines => {
                                let p = lock_axis(last, at);
                                if p.approx_eq(last, EPS) {
                                    self.notice =
                                        Some("Move away from the last point to draw a line".into());
                                    return Clicked::Refused;
                                }
                                let mut so_far = vec![start.position()];
                                so_far.extend(w.corners.iter().copied());
                                so_far.push(p);
                                if lines::route_overlaps_itself(&so_far).is_some() {
                                    self.notice = Some(SELF_OVERLAP_NOTICE.into());
                                    return Clicked::Refused;
                                }
                                let from_pin = (w.corners.is_empty()).then(|| pin_of(start));
                                let check = lines::check_leg(
                                    doc.project(),
                                    page,
                                    last,
                                    p,
                                    from_pin.flatten(),
                                    None,
                                );
                                if let Err(r) = check {
                                    self.notice = Some(overlap_notice(&r));
                                    return Clicked::Refused;
                                }
                                w.corners.push(p);
                            }
                        }
                        self.tool = Tool::Wire(w);
                        self.notice = None;
                        Clicked::Step
                    }
                    (Some(start), Some(end)) => {
                        if start == end {
                            if w.drag {
                                self.tool = Tool::Select;
                                return Clicked::Step;
                            }
                            self.notice = Some("Pick a different end for the wire".into());
                            return Clicked::Refused;
                        }
                        // Ask first: a refused final click keeps the wire in
                        // progress instead of discarding every point.
                        if let Err(reason) = self.preflight(doc.project(), page, &w, start, end) {
                            self.notice = Some(reason);
                            if w.drag {
                                self.tool = Tool::Select;
                            }
                            return Clicked::Refused;
                        }
                        self.commit_wire(doc, page, w, start, end)
                    }
                }
            }
            Tool::Cable(mut c) => {
                // Clicking the last point again finishes the line.
                if c.points.last().is_some_and(|&last| last == at) {
                    self.tool = Tool::Cable(c);
                    return if self.finish_cable(doc, page, tolerance) {
                        Clicked::Step
                    } else {
                        Clicked::Refused
                    };
                }
                c.points.push(at);
                self.tool = Tool::Cable(c);
                self.notice = None;
                Clicked::Step
            }
            Tool::Move(m) => {
                let delta = at - m.from;
                let grid = self.grid;
                let open_before = edit::open_end_count(doc.project());
                let wires_before = doc.project().wires().count();
                let result = doc.transact("Move", |tx| {
                    if delta != Point::ZERO {
                        let how = Transform::Move(delta);
                        if m.carry {
                            edit::transform_interactive(tx, &m.ids, how)?;
                        } else {
                            edit::transform_detached(tx, &m.ids, how)?;
                        }
                    }
                    let pivot = edit::pivot(tx.project(), &m.ids, grid);
                    if let Some(c) = pivot {
                        for _ in 0..m.turns {
                            edit::transform_interactive(tx, &m.ids, Transform::Rotate(c))?;
                        }
                        if m.mirrored {
                            edit::transform_interactive(tx, &m.ids, Transform::Mirror(c))?;
                        }
                    }
                    // Nothing is put on top of another device: the whole move is
                    // taken back, with the reason.
                    if let Some(reason) =
                        self.device_clash(tx.project(), page, &edit::symbols_in(&m.ids))
                    {
                        return Err(reason);
                    }
                    if self.auto_connect {
                        edit::settle(tx, &edit::symbols_in(&m.ids))?;
                        self.draw_facing(tx, &edit::symbols_in(&m.ids));
                    }
                    Ok(())
                });
                self.tool = Tool::Select;
                let r = self.finish(result.map(|(_, c)| c), None);
                if r == Clicked::Edited {
                    self.propose(doc, &edit::symbols_in(&m.ids));
                    self.explain_facing(doc, &edit::symbols_in(&m.ids), wires_before);
                    let left = edit::open_end_count(doc.project()).saturating_sub(open_before);
                    if left > 0 {
                        self.notice = Some(if left == 1 {
                            "1 wire end left open".into()
                        } else {
                            format!("{left} wire ends left open")
                        });
                    }
                }
                self.select = Some(m.ids);
                r
            }
        }
    }

    /// The refusal for a symbol that would lie on another device's symbol, in
    /// the project as the edit has left it.
    fn device_clash(
        &self,
        project: &Project,
        page: PageId,
        mine: &[SymbolId],
    ) -> Option<novo_core::ModelError> {
        if let Some(reason) = row::sheet_clash(project, &self.catalog, page, mine) {
            return Some(novo_core::ModelError::Refused {
                what: "Not placed".into(),
                reason,
            });
        }
        let (a, b) = row::device_clash(project, &self.catalog, page, mine)?;
        let tag = |s: SymbolId| {
            project
                .symbol(s)
                .and_then(|s| match s.role {
                    SymbolRole::Device { device, .. } => project.device(device),
                    _ => None,
                })
                .map_or_else(|| "a device".to_owned(), |d| d.tag.to_string())
        };
        Some(novo_core::ModelError::Refused {
            what: "Not placed".into(),
            reason: format!("{} would lie on {}", tag(a), tag(b)),
        })
    }

    fn commit_place(
        &mut self,
        doc: &mut Document,
        page: PageId,
        p: &PlaceTool,
        at: Point,
    ) -> Clicked {
        let Some(symbol) = self.catalog.get(&p.symbol).cloned() else {
            return Clicked::Refused;
        };
        // A symbol outside the frame prints nowhere: it is placed, and the
        // status line says so.
        let outside = doc.project().page(page).is_some_and(|pg| {
            let (w, h) = pg.format.size_mm();
            at.x < 0.0 || at.y < 0.0 || at.x > w || at.y > h
        });
        let placement = Placement {
            origin: at,
            rotation: p.rotation,
            mirrored: p.mirrored,
        };
        let options = PlaceOptions {
            parent: p.parent.clone(),
            auto_connect: self.auto_connect,
            numbering: self.numbering,
            renumber_before_first: true,
            ..PlaceOptions::default()
        };
        if let Some(parent) = &options.parent {
            let tag = naming::complete_tag(doc.project(), page, parent);
            let project = doc.project();
            let device = project.devices_by_tag(&tag).first().copied();
            match (classify(&symbol), device) {
                (SymbolClass::Child { .. }, None) => {
                    self.notice = Some(format!("No device {tag}; place it first"));
                    return Clicked::Refused;
                }
                // A device has one main function (DESIGN.md: the coil is
                // where its contacts are referenced from).
                (SymbolClass::Main { .. }, Some(device)) => {
                    if let Some(main) =
                        edit::main_symbol(project, device).and_then(|s| project.symbol(s))
                    {
                        let page = project.page(main.page).map_or("", |p| p.name.as_str());
                        self.notice = Some(format!(
                            "{tag} already has its main function on page {page}; \
                             place a contact with `no {tag}`"
                        ));
                        return Clicked::Refused;
                    }
                }
                _ => {}
            }
        }
        let wires_before = doc.project().wires().count();
        let defaults = self.catalog.device_defaults(&p.symbol).cloned();
        let result = doc.transact(format!("Place {}", symbol.name), |tx| {
            let id = edit::place(tx, page, &symbol, placement, &options)?;
            if let Some(reason) = self.device_clash(tx.project(), page, &[id]) {
                return Err(reason);
            }
            if let Some(defaults) = &defaults {
                edit::apply_device_defaults(tx, id, defaults)?;
            }
            self.draw_facing(tx, &[id]);
            Ok(id)
        });
        let placed = result.as_ref().ok().map(|(id, _)| AnyId::Symbol(*id));
        if let Ok((id, _)) = &result {
            self.catalog.used(&p.symbol);
            if let Some(SymbolRole::Terminal { terminals }) =
                doc.project().symbol(*id).map(|s| &s.role)
            {
                self.strip = terminals
                    .first()
                    .and_then(|t| doc.project().terminal(*t))
                    .map(|t| t.strip);
            }
        }
        let r = self.finish(result.map(|(_, c)| c), placed);
        if let Some(AnyId::Symbol(s)) = placed {
            self.propose(doc, &[s]);
            self.explain_facing(doc, &[s], wires_before);
            if outside {
                self.notice = Some("Placed outside the sheet: it will not print".to_owned());
            }
        }
        r
    }

    /// The facing wires of `ghosts`, judged by what the pins are
    /// ([`crate::pinkind`]): different circuits are held back.
    fn facing(&self, project: &novo_core::Project, ghosts: &[SymbolInstance]) -> edit::Facing {
        edit::facing_checked(project, ghosts, &|s| self.outline(s), &|a, ai, b, bi| {
            let (Some(da), Some(db)) =
                (self.catalog.get(&a.symbol.0), self.catalog.get(&b.symbol.0))
            else {
                return crate::pinkind::Verdict::Wire;
            };
            let (Some(pa), Some(pb)) = (a.pins.get(ai as usize), b.pins.get(bi as usize)) else {
                return crate::pinkind::Verdict::Wire;
            };
            crate::pinkind::judge((da, &pa.name), (db, &pb.name))
        })
    }

    /// After a drop in [`ConnectMode::Draw`]: what was wired on its own and
    /// what was left alone and why, on the status line. The wires are part
    /// of the drop's undo step.
    fn explain_facing(&mut self, doc: &Document, symbols: &[SymbolId], wires_before: usize) {
        if !self.auto_connect || self.connect != ConnectMode::Draw {
            return;
        }
        let project = doc.project();
        let placed: Vec<SymbolInstance> = symbols
            .iter()
            .filter_map(|&s| project.symbol(s).cloned())
            .collect();
        let found = self.facing(project, &placed);
        let drew = project.wires().count().saturating_sub(wires_before);
        let doubts: Vec<String> = found
            .held
            .iter()
            .filter(|h| h.possible)
            .map(|h| format!("{} ({})", pair_name(project, &h.wire), h.reason))
            .collect();
        let refused: Vec<_> = found.held.iter().filter(|h| !h.possible).collect();
        let held = held_notice(project, &doubts, &refused, "Not wired, check");
        let did = (drew > 0).then(|| {
            format!(
                "Connected {drew} facing pin pair{} that belong together (Ctrl+Z undoes them with the drop)",
                if drew == 1 { "" } else { "s" }
            )
        });
        self.wiring_note = match (did, held) {
            (Some(a), Some(b)) => Some(format!("{a}. {b}")),
            (a, b) => a.or(b),
        };
    }

    /// Proposes the facing-pin wires of symbols just dropped.
    fn propose(&mut self, doc: &Document, symbols: &[SymbolId]) {
        if !self.auto_connect || self.connect != ConnectMode::Ask {
            return;
        }
        let project = doc.project();
        let placed: Vec<SymbolInstance> = symbols
            .iter()
            .filter_map(|&s| project.symbol(s).cloned())
            .collect();
        let found = self.facing(project, &placed);
        self.drop_proposals();
        self.proposals = found.wires;
        // Unusual pairs are asked about, with the reason on the status line.
        let mut doubts = Vec::new();
        for h in found.held.iter().filter(|h| h.possible) {
            doubts.push(format!("{} ({})", pair_name(project, &h.wire), h.reason));
            self.proposals.push(h.wire);
        }
        let refused: Vec<_> = found.held.iter().filter(|h| !h.possible).collect();
        self.wiring_note = held_notice(project, &doubts, &refused, "Check before accepting");
        self.proposal = 0;
        self.held = None;
    }

    /// The drawn extent of a placed symbol on its page.
    pub fn body(&self, sym: &SymbolInstance) -> Option<(Point, Point)> {
        let (a, b) = self.catalog.get(&sym.symbol.0)?.bounds();
        let corners = [[a[0], a[1]], [b[0], a[1]], [a[0], b[1]], [b[0], b[1]]]
            .map(|c| sym.placement.apply(Point::new(c[0], c[1])));
        let min = corners
            .iter()
            .fold(corners[0], |m, c| Point::new(m.x.min(c.x), m.y.min(c.y)));
        let max = corners
            .iter()
            .fold(corners[0], |m, c| Point::new(m.x.max(c.x), m.y.max(c.y)));
        Some((min, max))
    }

    /// The drawn lines of a placed symbol on its page, as segments: what a
    /// proposed wire may not run through. Curves are flattened; text and the
    /// empty space inside the bounding box do not count.
    pub fn outline(&self, sym: &SymbolInstance) -> Option<Vec<(Point, Point)>> {
        use novo_symbols::Graphic;
        let def = self.catalog.get(&sym.symbol.0)?;
        let at = |p: [f64; 2]| sym.placement.apply(Point::new(p[0], p[1]));
        let mut out = Vec::new();
        let mut chain = |pts: Vec<[f64; 2]>, closed: bool| {
            for w in pts.windows(2) {
                out.push((at(w[0]), at(w[1])));
            }
            if closed && pts.len() > 2 {
                out.push((at(pts[pts.len() - 1]), at(pts[0])));
            }
        };
        let curve = |c: [f64; 2], rx: f64, ry: f64, a0: f64, a1: f64| -> Vec<[f64; 2]> {
            const STEPS: usize = 24;
            (0..=STEPS)
                .map(|i| {
                    let a = (a0 + (a1 - a0) * i as f64 / STEPS as f64).to_radians();
                    [c[0] + rx * a.cos(), c[1] + ry * a.sin()]
                })
                .collect()
        };
        for g in &def.graphics {
            match g {
                Graphic::Line { from, to, .. } => chain(vec![*from, *to], false),
                Graphic::Polyline { points, closed, .. } => chain(points.clone(), *closed),
                Graphic::Rect { at: a, size, .. } => chain(
                    vec![
                        *a,
                        [a[0] + size[0], a[1]],
                        [a[0] + size[0], a[1] + size[1]],
                        [a[0], a[1] + size[1]],
                    ],
                    true,
                ),
                Graphic::Circle { center, r, .. } => {
                    chain(curve(*center, *r, *r, 0.0, 360.0), false)
                }
                Graphic::Ellipse { center, rx, ry, .. } => {
                    chain(curve(*center, *rx, *ry, 0.0, 360.0), false);
                }
                Graphic::Arc {
                    center,
                    r,
                    start,
                    end,
                    ..
                } => chain(curve(*center, *r, *r, *start, *end), false),
                Graphic::Text { .. } => {}
            }
        }
        Some(out)
    }

    /// The facing-pin wires the last drop proposes.
    pub fn proposals(&self) -> &[edit::FacingWire] {
        &self.proposals
    }

    /// Drops the proposals of the last drop. They belong to that drop only:
    /// a page change, undo or redo, or any other edit ends them, so Enter
    /// never draws a line the preview no longer shows.
    pub fn clear_proposals(&mut self) {
        self.drop_proposals();
        self.proposal = 0;
        self.held = None;
    }

    /// Empties the proposals and says so: they never vanish without a word.
    fn drop_proposals(&mut self) {
        let n = self.proposals.len();
        if n > 0 {
            self.proposals.clear();
            self.dropped = Some(format!(
                "{n} proposed connection{} dropped (place the part again to see {})",
                if n == 1 { "" } else { "s" },
                if n == 1 { "it" } else { "them" },
            ));
        }
    }

    /// The highlighted proposal: the one Enter accepts and Delete declines.
    pub fn highlighted(&self) -> Option<usize> {
        (!self.proposals.is_empty()).then(|| self.proposal.min(self.proposals.len() - 1))
    }

    /// The pointer moved to `at`: the highlight follows it to the nearest
    /// proposal, unless Tab holds it there; the hold ends once the pointer
    /// travels more than `hold` (24 px in world units) from where it was
    /// (DESIGN.md §5).
    pub fn follow_pointer(&mut self, at: Point, hold: f64) {
        self.pointer = Some(at);
        match self.held {
            Some(None) => {
                self.held = Some(Some(at));
                return;
            }
            Some(Some(from)) if from.distance(at) <= hold => return,
            _ => self.held = None,
        }
        let nearest = self
            .proposals
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let (q, _) = crate::geometry::closest_on_segment(at, f.a, f.b);
                (i, q.distance(at))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, _)) = nearest {
            self.proposal = i;
        }
    }

    /// Tab: highlights the next proposal and holds it there.
    pub fn next_proposal(&mut self) -> bool {
        if self.proposals.is_empty() {
            return false;
        }
        self.proposal = (self.proposal + 1) % self.proposals.len();
        self.held = Some(self.pointer);
        true
    }

    /// Whether `at` is on the highlighted proposal, within `tolerance`.
    pub fn on_highlighted(&self, at: Point, tolerance: f64) -> bool {
        self.highlighted().is_some_and(|i| {
            let f = &self.proposals[i];
            let (q, _) = crate::geometry::closest_on_segment(at, f.a, f.b);
            q.distance(at) <= tolerance
        })
    }

    /// Delete on the highlighted proposal: declines it for good, as one
    /// undo step, drawing nothing; it is not proposed again.
    pub fn decline_proposal(&mut self, doc: &mut Document) -> bool {
        let Some(i) = self.highlighted() else {
            return false;
        };
        let proposal = self.proposals.remove(i);
        if self.proposal >= self.proposals.len() {
            self.proposal = 0;
        }
        let result = doc.transact("Decline connection", |tx| edit::decline(tx, &proposal));
        self.finish(result.map(|(_, c)| c), None) == Clicked::Edited
    }

    /// Accepts every proposal that still holds, in one undo step. Returns
    /// how many wires were drawn.
    pub fn accept_all_proposals(&mut self, doc: &mut Document) -> usize {
        let proposals = std::mem::take(&mut self.proposals);
        self.proposal = 0;
        self.held = None;
        if proposals.is_empty() {
            return 0;
        }
        let result = doc.transact("Connect all", |tx| {
            let mut drawn = 0;
            for proposal in &proposals {
                if edit::proposal_holds(tx.project(), proposal)
                    && edit::accept(tx, proposal)?.is_some()
                {
                    drawn += 1;
                }
            }
            Ok(drawn)
        });
        match result {
            Ok((drawn, changes)) => {
                self.changes.merge(&changes);
                self.notice = None;
                drawn
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                0
            }
        }
    }

    /// Enter: accepts the highlighted proposal as one undo step.
    pub fn accept_proposal(&mut self, doc: &mut Document) -> bool {
        if self.proposals.is_empty() {
            return false;
        }
        let i = self.proposal.min(self.proposals.len() - 1);
        let proposal = self.proposals.remove(i);
        if self.proposal >= self.proposals.len() {
            self.proposal = 0;
        }
        // The pins moved or got a wire since the drop: what was shown is no
        // longer what Enter would draw, so the proposal just goes.
        if !edit::proposal_holds(doc.project(), &proposal) {
            return false;
        }
        let result = doc.transact("Connect", |tx| edit::accept(tx, &proposal));
        self.finish(result.map(|(_, c)| c), None) == Clicked::Edited
    }

    /// Starts a wire by dragging from the pin under the pointer (DESIGN.md
    /// §4). Returns whether a pin was there.
    pub fn begin_drag(&mut self) -> bool {
        let Some(start @ Target::Endpoint(Endpoint::Pin { .. }, _)) = self.target else {
            return false;
        };
        if !matches!(self.tool, Tool::Select) {
            return false;
        }
        self.proposals.clear();
        self.tool = Tool::Wire(WireTool {
            start: Some(start),
            corners: Vec::new(),
            drag: true,
            flip: false,
            aim: None,
            replacing: None,
            pull: false,
            picked: false,
        });
        self.notice = None;
        true
    }

    /// The open end of a wire under `raw` (within `tolerance`), if any: the
    /// wire, whether it is the wire's `from` end, and where the cap is.
    pub fn open_end_at(
        &self,
        doc: &Document,
        page: PageId,
        raw: Point,
        tolerance: f64,
    ) -> Option<(WireId, bool, Point)> {
        let project = doc.project();
        project
            .page_contents(page)
            .wires
            .into_iter()
            .filter_map(|id| {
                let w = project.wire(id)?;
                let mut ends = Vec::new();
                if let Endpoint::Free { at } = w.from {
                    ends.push((id, true, at));
                }
                if let Endpoint::Free { at } = w.to {
                    ends.push((id, false, at));
                }
                Some(ends)
            })
            .flatten()
            .map(|e| (e.2.distance(raw), e))
            .filter(|(d, _)| *d <= tolerance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e)
    }

    /// Takes hold of the open end under `raw`: with `pull` the end follows
    /// the pointer (a drag, released on a pin or wire it connects, else it
    /// stays open where it is dropped); without it the wire is resumed from
    /// that end and goes on with clicks. The wire is replaced when the new
    /// one is committed (DESIGN.md §4, "Open ends").
    pub fn begin_open_end(
        &mut self,
        doc: &Document,
        page: PageId,
        raw: Point,
        tolerance: f64,
        pull: bool,
    ) -> bool {
        if !matches!(self.tool, Tool::Select | Tool::Wire(_)) {
            return false;
        }
        if matches!(&self.tool, Tool::Wire(w) if w.start.is_some()) {
            return false;
        }
        let Some((id, is_from, at)) = self.open_end_at(doc, page, raw, tolerance) else {
            return false;
        };
        let project = doc.project();
        let (Some(w), Some(route)) = (project.wire(id), crate::geometry::wire_points(project, id))
        else {
            return false;
        };
        let other = if is_from { w.to } else { w.from };
        let Some(other_at) = project.endpoint_position(other) else {
            return false;
        };
        // The route from the other end to the cap, without both ends.
        let mut corners: Vec<Point> = route[1..route.len() - 1].to_vec();
        if is_from {
            corners.reverse();
        }
        if !pull {
            corners.push(at);
        }
        self.proposals.clear();
        self.tool = Tool::Wire(WireTool {
            start: Some(Target::Endpoint(other, other_at)),
            corners,
            drag: pull,
            flip: false,
            aim: None,
            replacing: Some(id),
            pull,
            picked: false,
        });
        self.notice = None;
        true
    }

    /// Whether the pointer is on a pin a drag would connect from.
    pub fn pin_hovered(&self) -> bool {
        matches!(self.tool, Tool::Select)
            && matches!(self.target, Some(Target::Endpoint(Endpoint::Pin { .. }, _)))
    }

    /// Whether a wire is being dragged from a pin.
    pub fn dragging(&self) -> bool {
        matches!(&self.tool, Tool::Wire(w) if w.drag)
    }

    /// Stores the wire in progress from `start` to `end`: Corners lets the
    /// router join the points, Lines stores them exactly as drawn.
    fn commit_wire(
        &mut self,
        doc: &mut Document,
        page: PageId,
        w: WireTool,
        start: Target,
        end: Target,
    ) -> Clicked {
        let mut corners = w.corners.clone();
        // A drag from a pin is always routed, in either mode (DESIGN.md §4).
        let mode = if w.drag {
            WiringMode::Corners
        } else {
            self.wire_mode
        };
        let replacing = w.replacing;
        // The wire being replaced goes first and its numbering and colour
        // come back on the new one, all in this one undo step.
        let old = replacing.and_then(|id| doc.project().wire(id).cloned());
        // The cable core the old wire is on: removing the wire frees it.
        let core = replacing.and_then(|id| doc.project().core_of_wire(id));
        let swap = |tx: &mut novo_core::Tx<'_>, new: WireId| -> novo_core::Result<()> {
            if let Some((cable, index)) = core {
                tx.assign_core(cable, index, Some(new))?;
            }
            if let Some(old) = &old {
                tx.update::<novo_core::Wire>(new, |n| {
                    n.number = old.number.clone();
                    n.color = old.color.clone();
                    n.cross_section_mm2 = old.cross_section_mm2;
                    n.potential = old.potential;
                    n.properties = old.properties.clone();
                })?;
            }
            Ok(())
        };
        let result = match mode {
            WiringMode::Corners => {
                if w.flip {
                    let last = corners.last().copied().unwrap_or(start.position());
                    if let Some(e) = lines::flip_elbow(
                        doc.project(),
                        start,
                        corners.is_empty(),
                        last,
                        end.position(),
                    ) {
                        corners.push(e);
                    }
                }
                doc.transact(
                    if old.is_some() {
                        "Move wire end"
                    } else {
                        "Draw wire"
                    },
                    |tx| {
                        if let Some(id) = replacing {
                            tx.remove(AnyId::Wire(id))?;
                        }
                        let new = edit::draw_wire(tx, page, start, &corners, end)?;
                        swap(tx, new)?;
                        Ok(new)
                    },
                )
            }
            WiringMode::Lines => doc.transact(
                if old.is_some() {
                    "Move wire end"
                } else {
                    "Draw wire"
                },
                |tx| {
                    if let Some(id) = replacing {
                        tx.remove(AnyId::Wire(id))?;
                    }
                    let new = lines::draw_wire_exact(tx, page, start, &corners, end)?;
                    swap(tx, new)?;
                    Ok(new)
                },
            ),
        };
        // A wire that could not be stored leaves the one in progress as it
        // was (a drag, which has nothing to go back to, ends).
        if result.is_ok() {
            self.tool = if w.drag {
                Tool::Select
            } else {
                Tool::Wire(WireTool::default())
            };
        } else if w.drag {
            self.tool = Tool::Select;
        }
        self.finish(result.map(|(_, c)| c), None)
    }

    /// Whether the wire in progress may end at `end`, asked of the same
    /// overlap rule the commit uses, as the reason to show when it may not.
    fn preflight(
        &self,
        project: &Project,
        page: PageId,
        w: &WireTool,
        start: Target,
        end: Target,
    ) -> std::result::Result<(), String> {
        if let Some(reason) = redundant_wire_reason(project, w.replacing, start, end) {
            return Err(reason);
        }
        let (a, b) = (start.position(), end.position());
        let lines = self.wire_mode == WiringMode::Lines && !w.drag;
        let corners = if lines {
            let drawn = exact_bends(a, &w.corners, b);
            let mut route = vec![a];
            route.extend(drawn.iter().copied());
            route.push(b);
            if lines::route_overlaps_itself(&route).is_some() {
                return Err(SELF_OVERLAP_NOTICE.into());
            }
            drawn
        } else {
            let mut corners = w.corners.clone();
            if w.flip && !w.drag {
                let last = corners.last().copied().unwrap_or(a);
                corners.extend(lines::flip_elbow(
                    project,
                    start,
                    w.corners.is_empty(),
                    last,
                    b,
                ));
            }
            corners
        };
        edit::check_draw(project, page, start, &corners, end).map_err(|r| overlap_notice(&r))
    }

    /// A double click with the Connect tool and no wire in progress starts
    /// a wire open at the pointer, on empty canvas only.
    fn start_free(&mut self) -> bool {
        let (Tool::Wire(w), Some(at)) = (&mut self.tool, self.cursor) else {
            return false;
        };
        if w.start.is_some() || self.target.is_some() {
            return false;
        }
        w.start = Some(Target::Endpoint(Endpoint::Free { at }, at));
        self.notice = None;
        true
    }

    /// Enter or a double click: finishes on the last point of the wire in
    /// progress when that point is on a pin or a wire.
    fn finish_wire_here(&mut self, doc: &mut Document, open_ok: bool) -> bool {
        let Tool::Wire(w) = self.tool.clone() else {
            return false;
        };
        let (Some(start), Some((page, tolerance))) = (w.start, self.hovered) else {
            return false;
        };
        let Some(&last) = w.corners.last() else {
            // A double click on a pin that has just started a wire has
            // nothing to finish yet, and nothing to complain about.
            if !open_ok {
                self.notice = Some("Click a pin or wire to finish".into());
            }
            return true;
        };
        let end = match target_at(doc.project(), page, last, tolerance) {
            Some(end) => end,
            // A double click on nothing leaves an open end.
            None if open_ok => Target::Endpoint(Endpoint::Free { at: last }, last),
            None => {
                self.notice = Some("The last point is not on a pin or a wire".into());
                return true;
            }
        };
        let mut rest = w;
        rest.corners.pop();
        if start == end {
            self.notice = Some("Pick a different end for the wire".into());
            return true;
        }
        if let Some(reason) = redundant_wire_reason(doc.project(), rest.replacing, start, end) {
            self.notice = Some(reason);
            return true;
        }
        self.commit_wire(doc, page, rest, start, end);
        true
    }

    /// Finishes the cable line: every wire on the page that is on no cable
    /// yet and that the line touches goes into [`Editor::take_cable_request`].
    fn finish_cable(&mut self, doc: &Document, page: PageId, tolerance: f64) -> bool {
        let Tool::Cable(c) = &mut self.tool else {
            return false;
        };
        let points = std::mem::take(&mut c.points);
        if points.len() < 2 {
            self.notice = Some("Click two or more points over the wires, then Enter".into());
            return false;
        }
        let project = doc.project();
        let wires: Vec<WireId> = project
            .page_contents(page)
            .wires
            .into_iter()
            .filter(|&w| project.cable_of_wire(w).is_none())
            .filter(|&w| {
                geometry::wire_points(project, w).is_some_and(|route| {
                    points.windows(2).any(|line| {
                        route
                            .windows(2)
                            .any(|seg| segments_touch(line[0], line[1], seg[0], seg[1], tolerance))
                    })
                })
            })
            .collect();
        if wires.is_empty() {
            self.notice = Some("The line touches no wire that is free for a cable".into());
            return false;
        }
        // A feed runs as one bundle: the free wires between the same two
        // parts as a wire the line touched are its other cores, so a line
        // over one of four wires takes all four.
        let ends = |w: WireId| -> Option<(SymbolId, SymbolId)> {
            let w = project.wire(w)?;
            let (a, b) = (w.from.as_pin()?.symbol, w.to.as_pin()?.symbol);
            Some(if a <= b { (a, b) } else { (b, a) })
        };
        let pairs: Vec<(SymbolId, SymbolId)> = wires.iter().filter_map(|&w| ends(w)).collect();
        let mut wires = wires;
        for w in project.page_contents(page).wires {
            if !wires.contains(&w)
                && project.cable_of_wire(w).is_none()
                && ends(w).is_some_and(|p| pairs.contains(&p))
            {
                wires.push(w);
            }
        }
        self.notice = None;
        self.cable_request = Some(wires);
        true
    }

    /// The part under the pointer and its pins a wire in progress could
    /// end on (not the pin it started from), in pin order.
    fn aim_candidates(&self, doc: &Document) -> Option<(SymbolId, Vec<(u16, Point)>)> {
        let (Tool::Wire(w), Some((page, _)), Some(raw)) =
            (&self.tool, self.hovered, self.hover_raw)
        else {
            return None;
        };
        w.start?;
        let project = doc.project();
        let symbol = part_at(project, page, raw)?;
        let s = project.symbol(symbol)?;
        let pins: Vec<(u16, Point)> = (0..s.pins.len() as u16)
            .filter(|&i| {
                !matches!(w.start, Some(Target::Endpoint(Endpoint::Pin { symbol: a, pin }, _))
                    if a == symbol && pin == i)
            })
            .filter_map(|i| s.pin_position(i).map(|p| (i, p)))
            .collect();
        (!pins.is_empty()).then_some((symbol, pins))
    }

    /// Tab while wiring: the next connection point of the part under the
    /// pointer. The first press takes the pin nearest the pointer.
    fn next_pin(&mut self, doc: &Document) -> bool {
        let Some((symbol, pins)) = self.aim_candidates(doc) else {
            if matches!(&self.tool, Tool::Wire(w) if w.start.is_some()) {
                self.notice = Some("Move the pointer over a part to pick a pin".into());
                return true;
            }
            return false;
        };
        let raw = self.hover_raw.unwrap_or_default();
        let current = match &self.tool {
            Tool::Wire(w) => w.aim.filter(|(s, _)| *s == symbol).map(|(_, pin)| pin),
            _ => None,
        };
        let pick = match current.and_then(|pin| pins.iter().position(|(i, _)| *i == pin)) {
            Some(at) => pins[(at + 1) % pins.len()],
            None => nearest_pin(&pins, raw),
        };
        let name = doc
            .project()
            .symbol(symbol)
            .and_then(|s| s.pins.get(usize::from(pick.0)))
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let place = pins.iter().position(|(i, _)| *i == pick.0).unwrap_or(0) + 1;
        if let Tool::Wire(w) = &mut self.tool {
            w.aim = Some((symbol, pick.0));
        }
        let target = Target::Endpoint(
            Endpoint::Pin {
                symbol,
                pin: pick.0,
            },
            pick.1,
        );
        self.target = Some(target);
        self.cursor = Some(pick.1);
        self.notice = Some(format!(
            "Pin {name} ({place} of {}): Tab for the next, Q to end here",
            pins.len()
        ));
        true
    }

    /// Q while wiring: ends the wire on the part under the pointer, on the
    /// pin Tab picked or else the nearest one.
    fn end_on_part(&mut self, doc: &mut Document) -> bool {
        let Some((symbol, pins)) = self.aim_candidates(doc) else {
            if matches!(&self.tool, Tool::Wire(w) if w.start.is_some()) {
                self.notice = Some("Move the pointer over a part to end the wire on it".into());
                return true;
            }
            return false;
        };
        let (Tool::Wire(w), Some((page, _)), Some(raw)) =
            (self.tool.clone(), self.hovered, self.hover_raw)
        else {
            return false;
        };
        let Some(start) = w.start else {
            return false;
        };
        let pick = w
            .aim
            .filter(|(s, _)| *s == symbol)
            .and_then(|(_, pin)| pins.iter().find(|(i, _)| *i == pin).copied())
            .unwrap_or_else(|| nearest_pin(&pins, raw));
        let end = Target::Endpoint(
            Endpoint::Pin {
                symbol,
                pin: pick.0,
            },
            pick.1,
        );
        if start == end {
            self.notice = Some("Pick a different end for the wire".into());
            return true;
        }
        self.commit_wire(doc, page, w, start, end);
        true
    }

    fn finish(&mut self, result: novo_core::Result<ChangeSet>, select: Option<AnyId>) -> Clicked {
        match result {
            Ok(changes) => {
                self.changes.merge(&changes);
                self.notice = None;
                if let Some(id) = select {
                    self.select = Some(vec![id]);
                }
                Clicked::Edited
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                Clicked::Refused
            }
        }
    }

    /// A key press while the drawing has focus. Returns whether it was used.
    pub fn key(&mut self, doc: &mut Document, key: EditorKey, selection: &[AnyId]) -> bool {
        match key {
            EditorKey::WireMode => {
                self.toggle_wire_mode();
                true
            }
            EditorKey::Back => match &mut self.tool {
                Tool::Wire(w) if w.start.is_some() && !w.drag => {
                    w.flip = false;
                    if w.corners.pop().is_none() {
                        // Nothing left to take back: the start goes too.
                        *w = WireTool::default();
                    }
                    true
                }
                _ => false,
            },
            EditorKey::Finish if matches!(self.tool, Tool::Cable(_)) => match self.hovered {
                Some((page, tolerance)) => self.finish_cable(doc, page, tolerance),
                None => false,
            },
            EditorKey::Finish => self.finish_wire_here(doc, false),
            EditorKey::FinishOpen => self.finish_wire_here(doc, true),
            EditorKey::StartFree => self.start_free(),
            EditorKey::EndOnPart => self.end_on_part(doc),
            EditorKey::NextPin => self.next_pin(doc),
            EditorKey::Rotate | EditorKey::Mirror => {
                let rotate = key == EditorKey::Rotate;
                let corners = self.wire_mode == WiringMode::Corners;
                // A wire that only a click on a pin started, with a part selected:
                // the click was a pick, so the key turns the part and the wire goes.
                // Only while the pointer is still on that part: once it has moved away
                // the wire is a real one and R flips its elbow.
                let on_part = match (&self.tool, self.hovered, self.hover_raw) {
                    (
                        Tool::Wire(WireTool {
                            start: Some(Target::Endpoint(Endpoint::Pin { symbol, .. }, _)),
                            ..
                        }),
                        Some((page, _)),
                        Some(raw),
                    ) => part_at(doc.project(), page, raw) == Some(*symbol),
                    _ => false,
                };
                if let Tool::Wire(w) = &self.tool
                    && w.picked
                    && on_part
                    && w.corners.is_empty()
                    && !w.drag
                    && picked_part_selected(doc, w, selection)
                {
                    self.tool = Tool::Select;
                    return if rotate {
                        self.rotate_selection(doc, selection)
                    } else {
                        self.mirror_selection(doc, selection)
                    };
                }
                match &mut self.tool {
                    // R flips the elbow of the leg in progress; in Lines it
                    // does nothing, and it never rotates the wire.
                    Tool::Wire(w) if rotate && w.start.is_some() => {
                        if corners {
                            w.flip = !w.flip;
                        }
                        true
                    }
                    Tool::Place(p) => {
                        if rotate {
                            p.rotation = p.rotation.then(Rotation::R90);
                        } else {
                            p.mirrored = !p.mirrored;
                        }
                        true
                    }
                    Tool::Move(m) => {
                        if rotate {
                            m.turns = (m.turns + 1) % 4;
                        } else {
                            m.mirrored = !m.mirrored;
                        }
                        true
                    }
                    _ if !selection.is_empty() => {
                        if rotate {
                            self.rotate_selection(doc, selection)
                        } else {
                            self.mirror_selection(doc, selection)
                        }
                    }
                    _ => false,
                }
            }
            EditorKey::Wire => {
                // W on an open end's cap resumes that wire (DESIGN.md §4).
                if let (Some((page, tolerance)), Some(at)) = (self.hovered, self.cursor)
                    && self.begin_open_end(doc, page, at, tolerance, false)
                {
                    return true;
                }
                self.begin_wire();
                true
            }
            EditorKey::Move => self.begin_move(selection),
            EditorKey::MoveWithWires => {
                let began = self.begin_move_with(selection, true);
                if let Tool::Move(m) = &mut self.tool {
                    m.pinned = true;
                }
                began
            }
            EditorKey::Delete => {
                if selection.is_empty() {
                    return false;
                }
                self.delete(doc, selection)
            }
            EditorKey::Repeat => {
                let idle = match &self.tool {
                    Tool::Select => true,
                    Tool::Wire(w) => w.start.is_none(),
                    _ => false,
                };
                match (&self.last, idle) {
                    (Some(last), true) if matches!(self.tool, Tool::Select) => {
                        self.tool = last.clone();
                        true
                    }
                    _ => false,
                }
            }
        }
    }

    fn run(
        &mut self,
        doc: &mut Document,
        label: &str,
        edit: impl FnOnce(&mut novo_core::Tx<'_>) -> novo_core::Result<()>,
    ) -> bool {
        // Rotating, mirroring, moving or deleting changes what the last drop
        // faced.
        self.clear_proposals();
        let result = doc.transact(label, edit);
        self.finish(result.map(|(_, c)| c), None) == Clicked::Edited
    }

    /// Rotates the selection a quarter turn (R with nothing in hand).
    pub fn rotate_selection(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        self.turn_selection(doc, selection, "Rotate", Transform::Rotate)
    }

    /// Mirrors the selection (X with nothing in hand).
    pub fn mirror_selection(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        self.turn_selection(doc, selection, "Mirror", Transform::Mirror)
    }

    /// Rotates or mirrors the selection about its centre. Wires on the turned
    /// parts are re-routed clear of other wires; where no route is clear the
    /// part still turns (the key must never be refused for a wire's sake) and
    /// the wire keeps the plain route, which `wire.overlap` reports.
    fn turn_selection(
        &mut self,
        doc: &mut Document,
        selection: &[AnyId],
        label: &str,
        how: impl Fn(Point) -> Transform,
    ) -> bool {
        // A device picked by its tag (search, the outline) turns by its
        // drawn symbols on this page.
        let page = self.hovered.map(|(page, _)| page);
        let expanded: Vec<AnyId> = selection
            .iter()
            .flat_map(|&id| match id {
                AnyId::Device(d) => doc
                    .project()
                    .symbols()
                    .filter(|s| s.device() == Some(d) && page.is_none_or(|p| s.page == p))
                    .map(|s| AnyId::Symbol(s.id))
                    .collect::<Vec<_>>(),
                other => vec![other],
            })
            .collect();
        let selection = expanded.as_slice();
        // Free text turns where it stands (R only; a mirrored text would
        // read backwards).
        let texts: Vec<novo_core::TextId> = if label == "Rotate" {
            selection
                .iter()
                .filter_map(|id| match id {
                    AnyId::Text(t) => Some(*t),
                    _ => None,
                })
                .filter(|t| {
                    doc.project()
                        .text(*t)
                        .is_some_and(|t| t.attached_to.is_none())
                })
                .collect()
        } else {
            Vec::new()
        };
        let Some(c) = edit::pivot(doc.project(), selection, self.grid)
            .or_else(|| (!texts.is_empty()).then_some(Point::ZERO))
        else {
            return false;
        };
        let settle = self.auto_connect;
        let how = &how;
        let texts = &texts;
        // The edit is repeatable: a refused first attempt rolled back.
        let attempt = |refuse: bool| {
            move |tx: &mut novo_core::Tx<'_>| {
                for &t in texts {
                    if let Some(mut placement) = tx.project().text(t).map(|t| t.placement) {
                        placement.rotation = placement.rotation.then(Rotation::R90);
                        tx.move_text(t, placement)?;
                    }
                }
                if refuse {
                    edit::transform_interactive(tx, selection, how(c))?;
                } else {
                    edit::transform(tx, selection, how(c))?;
                }
                // No preview here, so only pins dropped inside wires connect.
                if settle {
                    edit::settle(tx, &edit::symbols_in(selection))?;
                }
                Ok(())
            }
        };
        if self.run(doc, label, attempt(true)) {
            return true;
        }
        if !matches!(self.notice.as_deref(), Some(n) if n.contains("run along")) {
            return false;
        }
        let edited = self.run(doc, label, attempt(false));
        if edited {
            self.notice = Some(
                "Turned. A wire now runs along another; move a corner of it, the check lists it"
                    .into(),
            );
        }
        edited
    }

    /// How far a label dragged from `from` to `to` moves: both ends snap to
    /// the grid, as a moved symbol does.
    pub fn label_delta(&self, from: Point, to: Point) -> Point {
        snap(to, self.grid) - snap(from, self.grid)
    }

    /// Moves one label by `delta`, one undo step. The thing it names stays.
    pub fn move_label(
        &mut self,
        doc: &mut Document,
        page: PageId,
        source: &LabelSource,
        delta: Point,
    ) -> bool {
        if delta == Point::ZERO {
            return false;
        }
        self.run(doc, "Move label", |tx| {
            match source {
                LabelSource::Record(id) => {
                    let mut placement = tx
                        .project()
                        .text(*id)
                        .map(|t| t.placement)
                        .ok_or(novo_core::ModelError::NotFound(AnyId::Text(*id)))?;
                    placement.offset = placement.offset + delta;
                    tx.move_text(*id, placement)
                }
                // A note's offset is worked out from the scene it is drawn
                // in: see `set_note_offset`.
                LabelSource::Note(_) => Ok(()),
                LabelSource::Drawn {
                    owner,
                    content,
                    at,
                    anchor,
                } => {
                    let id = tx.add_text(
                        page,
                        content.clone(),
                        TextPlacement {
                            anchor: *anchor,
                            ..Default::default()
                        },
                        Some(*owner),
                    )?;
                    // The offset is from the host's own origin, whatever
                    // the host is: read it back instead of knowing it.
                    let origin = tx
                        .project()
                        .text_position(id)
                        .ok_or(novo_core::ModelError::NotFound(AnyId::Text(id)))?;
                    tx.move_text(
                        id,
                        TextPlacement {
                            offset: *at + delta - origin,
                            anchor: *anchor,
                            ..Default::default()
                        },
                    )
                }
            }
        })
    }

    /// Puts a symbol's note `offset` mm from its default place, or back
    /// there for `None`, one undo step. The note then stays where it was put
    /// whatever is drawn around it.
    #[cfg(feature = "art")]
    pub fn set_note_offset(
        &mut self,
        doc: &mut Document,
        symbol: SymbolId,
        offset: Option<Point>,
    ) -> bool {
        use novo_canvas::model::{NOTE_DX, NOTE_DY};
        use novo_core::{SymbolInstance, Value};
        self.run(doc, "Move note", |tx| {
            tx.update::<SymbolInstance>(symbol, |s| match offset {
                Some(o) => {
                    s.properties.insert(NOTE_DX.into(), Value::Float(o.x));
                    s.properties.insert(NOTE_DY.into(), Value::Float(o.y));
                }
                None => {
                    s.properties.remove(NOTE_DX);
                    s.properties.remove(NOTE_DY);
                }
            })
        })
    }

    /// Puts the notes of the selected symbols back to their default
    /// places, one undo step. False when none of them was moved.
    #[cfg(feature = "art")]
    pub fn reset_notes(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        use novo_canvas::model::{NOTE_DX, NOTE_DY};
        let moved: Vec<SymbolId> = selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .filter(|s| {
                doc.project().symbol(*s).is_some_and(|s| {
                    s.properties.contains_key(NOTE_DX) || s.properties.contains_key(NOTE_DY)
                })
            })
            .collect();
        if moved.is_empty() {
            self.notice = Some("No moved note on the selection".into());
            return false;
        }
        self.run(doc, "Reset note position", |tx| {
            for s in &moved {
                tx.update::<novo_core::SymbolInstance>(*s, |s| {
                    s.properties.remove(NOTE_DX);
                    s.properties.remove(NOTE_DY);
                })?;
            }
            Ok(())
        })
    }

    /// Drops a dragged wire part `delta` further on, one undo step.
    pub fn move_wire_part(
        &mut self,
        doc: &mut Document,
        wire: WireId,
        kind: edit::PartKind,
        delta: Point,
    ) -> bool {
        if delta == Point::ZERO {
            return false;
        }
        let square = self.wire_mode == WiringMode::Corners;
        self.run(doc, "Move wire", |tx| {
            edit::move_wire_part(tx, wire, kind, delta, square)
        })
    }

    /// The route a wire would have with a part dragged by `delta`: what the
    /// drop will store, in the current wiring mode.
    pub fn moved_route(
        &self,
        doc: &Document,
        wire: WireId,
        kind: edit::PartKind,
        delta: Point,
    ) -> Option<Vec<Point>> {
        let project = doc.project();
        let w = project.wire(wire)?;
        let a = project.endpoint_position(w.from)?;
        let b = project.endpoint_position(w.to)?;
        let square = self.wire_mode == WiringMode::Corners;
        Some(edit::moved_route(a, &w.route, b, kind, delta, square))
    }

    /// How far a wire part dragged from `from` to `to` moves.
    pub fn part_delta(
        &self,
        doc: &Document,
        wire: WireId,
        kind: edit::PartKind,
        from: Point,
        to: Point,
    ) -> Point {
        edit::part_delta(doc.project(), wire, kind, self.grid, from, to)
    }

    /// Removes one corner of a wire's route, one undo step.
    pub fn remove_corner(&mut self, doc: &mut Document, wire: WireId, index: usize) -> bool {
        self.run(doc, "Delete corner", |tx| {
            edit::remove_corner(tx, wire, index)
        })
    }

    /// Moves the selection by a distance in one step (arrow keys, scripts).
    pub fn move_selection(
        &mut self,
        doc: &mut Document,
        selection: &[AnyId],
        delta: Point,
    ) -> bool {
        let settle = self.auto_connect;
        self.run(doc, "Move", |tx| {
            edit::transform_interactive(tx, selection, Transform::Move(delta))?;
            // No preview here, so only pins dropped inside wires connect.
            if settle {
                edit::settle(tx, &edit::symbols_in(selection))?;
            }
            Ok(())
        })
    }

    /// [`Self::move_selection`] for a person's arrow key: `carry` takes the
    /// wires on the moved pins along, otherwise they stay behind as open
    /// ends, as when dragging (DESIGN.md §4).
    pub fn nudge_selection(
        &mut self,
        doc: &mut Document,
        selection: &[AnyId],
        delta: Point,
        carry: bool,
    ) -> bool {
        let settle = self.auto_connect;
        self.run(doc, "Move", |tx| {
            let how = Transform::Move(delta);
            if carry {
                edit::transform_interactive(tx, selection, how)?;
            } else {
                edit::transform_detached(tx, selection, how)?;
            }
            if settle {
                edit::settle(tx, &edit::symbols_in(selection))?;
            }
            Ok(())
        })
    }

    /// Deletes the selection; wires on deleted pins go with it.
    pub fn delete(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        let ok = self.run(doc, "Delete", |tx| edit::delete(tx, selection));
        if ok {
            self.select = Some(Vec::new());
        }
        ok
    }

    /// Renames a device from what the user typed (F2). A tag in use or a
    /// malformed one is refused with the reason, and nothing changes. An
    /// emptied tag makes the device part of the device on its left (the
    /// nearest on its row, see `join_left_plan`), as one undo step.
    pub fn rename(
        &mut self,
        doc: &mut Document,
        device: DeviceId,
        input: &str,
    ) -> Result<(), String> {
        let old = doc
            .project()
            .device(device)
            .map(|d| d.tag.clone())
            .ok_or("The device no longer exists")?;
        if input.trim().is_empty() {
            // An emptied tag joins the device on the left.
            let (mine, partner, other) = join_left_plan(doc.project(), device)?;
            let tag = doc
                .project()
                .device(other)
                .map(|d| d.tag.clone())
                .ok_or("The device on its left no longer exists")?;
            return self
                .check_link(doc.project(), &mine, partner)
                .and_then(|()| self.link_contacts(doc, &mine, partner, &tag));
        }
        let tag = parse_tag_input(input, &old)?;
        if tag == old {
            return Ok(());
        }
        if let Some(reason) = tag_conflict(doc.project(), device, &tag) {
            // A contact given its coil's tag joins the coil's device.
            return match link_plan(doc.project(), device, &tag) {
                Some((mine, partner)) => self
                    .check_link(doc.project(), &mine, partner)
                    .map_err(|why| format!("{reason}: {why}"))
                    .and_then(|()| self.link_contacts(doc, &mine, partner, &tag)),
                None => Err(reason),
            };
        }
        let result = doc.transact(format!("Rename {old} to {tag}"), |tx| {
            edit::rename(tx, device, tag)
        });
        match result {
            Ok((_, changes)) => {
                self.changes.merge(&changes);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Links each of `mine` to `partner`'s device as one undo step ("Linked
    /// to -K1"), or says in plain words why it cannot, changing nothing.
    pub fn link_contacts(
        &mut self,
        doc: &mut Document,
        mine: &[SymbolId],
        partner: SymbolId,
        tag: &DeviceTag,
    ) -> Result<(), String> {
        self.check_link(doc.project(), mine, partner)?;
        let result = doc.transact(format!("Link to {tag}"), |tx| {
            for &s in mine {
                let old = tx.project().symbol(s).and_then(SymbolInstance::device);
                let command =
                    novo_xref::link_command(tx.project(), self.catalog.library(), s, partner)
                        .map_err(|e| novo_core::ModelError::Refused {
                            what: "link".into(),
                            reason: e.to_string(),
                        })?;
                tx.execute(command)?;
                // The contact's own device is left empty (placing gave it a
                // description, which keeps the link from removing it).
                if let Some(old) = old
                    && tx.project().referrers(old).next().is_none()
                    && tx
                        .project()
                        .device(old)
                        .is_some_and(|d| d.parts.is_empty() && d.properties.is_empty())
                {
                    tx.execute(novo_core::Command::Remove {
                        id: AnyId::Device(old),
                    })?;
                }
            }
            Ok(())
        });
        match result {
            Ok((_, changes)) => {
                self.changes.merge(&changes);
                self.notice = Some(format!("Linked to {tag}"));
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// A contact dragged onto a coil (DESIGN.md §4, "row place and link"):
    /// links it to the coil's device instead of dropping it there. `true`
    /// when the drop was a link (done or refused with a notice), `false`
    /// when it is an ordinary drop. Esc has already cancelled nothing here:
    /// the caller ends the move.
    pub fn drop_link(&mut self, doc: &mut Document, selection: &[AnyId], target: AnyId) -> bool {
        let Some((mine, coil, tag)) = link_target(doc.project(), selection, target) else {
            return false;
        };
        if let Err(reason) = self.link_contacts(doc, &[mine], coil, &tag) {
            self.notice = Some(reason);
        }
        if matches!(self.tool, Tool::Move(_)) {
            self.tool = Tool::Select;
        }
        self.link_hint = None;
        true
    }

    /// While a contact is carried over a coil, the hint that dropping links
    /// it ("Link to -K1"); `None` clears it.
    pub fn hint_link(&mut self, project: &Project, selection: &[AnyId], over: Option<AnyId>) {
        self.link_hint = over
            .and_then(|t| link_target(project, selection, t))
            .map(|(_, _, tag)| format!("Link to {tag} · Esc cancels"));
    }

    /// Whether `mine` can be linked to `partner`, as the reason if not.
    fn check_link(
        &self,
        project: &Project,
        mine: &[SymbolId],
        partner: SymbolId,
    ) -> Result<(), String> {
        for &s in mine {
            novo_xref::link_command(project, self.catalog.library(), s, partner)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Checks what the user is typing as a new tag, for live feedback in
    /// the rename box.
    pub fn check_rename(
        &self,
        doc: &Document,
        device: DeviceId,
        input: &str,
    ) -> Result<DeviceTag, String> {
        let old = doc
            .project()
            .device(device)
            .map(|d| d.tag.clone())
            .ok_or("The device no longer exists")?;
        if input.trim().is_empty() {
            let (mine, partner, other) = join_left_plan(doc.project(), device)?;
            self.check_link(doc.project(), &mine, partner)?;
            return doc
                .project()
                .device(other)
                .map(|d| d.tag.clone())
                .ok_or_else(|| "The device on its left no longer exists".into());
        }
        let tag = parse_tag_input(input, &old)?;
        if tag != old
            && let Some(reason) = tag_conflict(doc.project(), device, &tag)
        {
            return match link_plan(doc.project(), device, &tag) {
                Some((mine, partner)) => {
                    self.check_link(doc.project(), &mine, partner).map(|()| tag)
                }
                None => Err(reason),
            };
        }
        Ok(tag)
    }

    /// Right-click potential choices for the selected wires.
    pub fn potential_menu(&self, doc: &Document, selection: &[AnyId]) -> PotentialMenu {
        let wires: Vec<WireId> = selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(*w),
                _ => None,
            })
            .collect();
        potential::menu(doc.project(), &wires, self.supply_names)
    }

    /// Right-click a feed, Set potential: one undo step for all `feeds`.
    pub fn set_feed_potential(
        &mut self,
        doc: &mut Document,
        feeds: &[novo_core::SymbolId],
        spec: &potential::PotentialSpec,
    ) -> bool {
        let label = format!("Set potential {}", spec.name);
        let symbols = FeedSymbols {
            line: self.catalog.in_pack(FEED_SYMBOL),
            earth: self.catalog.in_pack(FEED_PE_SYMBOL),
        };
        self.run(doc, &label, |tx| {
            potential::set_feed_potential(tx, feeds, spec, &symbols).map(|_| ())
        })
    }

    /// Right-click wires, Override potential: each wire takes `spec` for
    /// itself, or with `None` goes back to what its net carries. One step.
    pub fn override_wire_potential(
        &mut self,
        doc: &mut Document,
        wires: &[WireId],
        spec: Option<&potential::PotentialSpec>,
    ) -> bool {
        let label = match spec {
            Some(s) => format!("Override potential {}", s.name),
            None => "Remove potential override".to_string(),
        };
        self.run(doc, &label, |tx| {
            let id = match spec {
                Some(s) => Some(edit::find_or_add_potential(tx, &s.name, s.kind, s.voltage)?),
                None => None,
            };
            for &w in wires {
                tx.set_wire_potential(w, id)?;
            }
            Ok(())
        })
    }

    /// Applies a potential suggestion to wires in page order, as one step.
    pub fn assign_potentials(
        &mut self,
        doc: &mut Document,
        wires: &[WireId],
        suggestion: &Suggestion,
    ) -> bool {
        let Some(feed) = self
            .catalog
            .get(&self.catalog.in_pack(FEED_SYMBOL))
            .cloned()
        else {
            self.notice = Some("The symbol library has no potential feed".into());
            return false;
        };
        let Some(earth) = self
            .catalog
            .get(&self.catalog.in_pack(FEED_PE_SYMBOL))
            .cloned()
        else {
            self.notice = Some("The symbol library has no earth feed".into());
            return false;
        };
        let label = suggestion.label.clone();
        self.run(doc, &label, |tx| {
            potential::assign(tx, &feed, &earth, wires, &suggestion.specs)
        })
    }

    /// Lines: the points the pointer would add to the wire in progress, up
    /// to the first line that would lie over another wire, which is returned
    /// as the reason. A pin or wire under the pointer ends the wire, with one
    /// right-angle bend when the last point is not lined up with it.
    fn lines_pending(
        &self,
        doc: &Document,
        page: PageId,
        w: &WireTool,
        cursor: Point,
    ) -> (Vec<Point>, Option<(Point, Point)>) {
        let Some(start) = w.start else {
            return (Vec::new(), None);
        };
        let last = w.corners.last().copied().unwrap_or(start.position());
        let points = match self.target {
            Some(_) => {
                let mut v = exact_bends(last, &[], cursor);
                v.push(cursor);
                v
            }
            None => vec![lock_axis(last, cursor)],
        };
        let mut legal = Vec::new();
        let mut so_far = vec![start.position()];
        so_far.extend(w.corners.iter().copied());
        let mut prev = last;
        for (i, &q) in points.iter().enumerate() {
            so_far.push(q);
            if let Some(stretch) = lines::route_overlaps_itself(&so_far) {
                return (legal, Some(stretch));
            }
            let from_pin = (w.corners.is_empty() && i == 0).then(|| pin_of(start));
            let to_pin = (i + 1 == points.len())
                .then(|| self.target.and_then(pin_of))
                .flatten();
            if let Err(r) =
                lines::check_leg(doc.project(), page, prev, q, from_pin.flatten(), to_pin)
            {
                return (legal, Some((r.from, r.to)));
            }
            legal.push(q);
            prev = q;
        }
        (legal, None)
    }

    /// What the next click would do, for the status bar (principle 8).
    pub fn status(&self, doc: &Document, page: PageId) -> String {
        let text = match &self.tool {
            // Quiet until something is in hand (DESIGN.md §3).
            Tool::Select if self.pin_hovered() => "Drag from the pin to connect".into(),
            Tool::Select => String::new(),
            Tool::Place(_) if self.pole_plan().is_some() => {
                let poles = self.pole_plan().map_or(0, |p| p.poles);
                format!(
                    "{poles}-pole · pitch {} mm · R/X turn · Esc cancels",
                    row::POLE_PITCH
                )
            }
            Tool::Place(_) if self.row.is_some() => {
                match self.row_plan(doc, page) {
                    Some((at, stopped, pitch)) => format!(
                        "Row ×{} · pitch {pitch} mm{} · +/- or wheel spacing · R/X turn · Esc cancels",
                        at.len(),
                        if stopped.is_some() {
                            " · stops before another device"
                        } else {
                            ""
                        }
                    ),
                    None => String::new(),
                }
            }
            Tool::Place(p) => {
                let name = self
                    .catalog
                    .get(&p.symbol)
                    .map_or(p.symbol.as_str(), |s| s.name.as_str());
                let tag = self.catalog.get(&p.symbol).and_then(|s| match classify(s) {
                    SymbolClass::Main { letter } | SymbolClass::Child { letter } => Some(match &p
                        .parent
                    {
                        Some(t) => naming::complete_tag(doc.project(), page, t).to_string(),
                        None => naming::new_device_tag(
                            doc.project(),
                            page,
                            crate::catalog::letter_for(s, doc.project(), letter),
                            self.numbering,
                        )
                        .to_string(),
                    }),
                    _ => None,
                });
                match tag {
                    Some(tag) => format!(
                        "Click to place {name} as {tag} · R rotate · X mirror · Esc to stop"
                    ),
                    None => format!("Click to place {name} · R rotate · X mirror · Esc to stop"),
                }
            }
            Tool::Wire(w) if w.drag => "Release on a pin or wire to connect".into(),
            Tool::Wire(w) if w.start.is_none() => {
                "Click a pin, junction or wire to start a wire · Esc to stop".into()
            }
            Tool::Wire(w) if self.wire_mode == WiringMode::Lines && !w.drag => {
                let blocked = self.cursor.is_some_and(|c| {
                    self.lines_pending(doc, page, w, c)
                        .1
                        .is_some()
                });
                if blocked {
                    "Overlaps another wire · Backspace takes back the last line".into()
                } else {
                    "Lines: click a pin to finish, empty space for a line · Backspace undo · Esc or right-click cancels"
                        .into()
                }
            }
            Tool::Wire(_) => {
                "Corners: click a pin to finish, empty space to bend · R flips · Backspace undo · Esc or right-click cancels"
                    .into()
            }
            Tool::Cable(c) if c.points.is_empty() => {
                "Cable: click over one wire of the feed, Enter".into()
            }
            Tool::Cable(_) => {
                "Click the next point · Enter or click the last point again to finish · Esc or right-click cancels"
                    .into()
            }
            Tool::Text => "Text: click where it goes, then type · Esc cancels".into(),
            Tool::Paste(_) => {
                "Click to drop it · Esc cancels".into()
            }
            Tool::Move(m) => self.link_hint.clone().unwrap_or_else(|| {
                let wires = if m.carry {
                    String::new()
                } else {
                    match edit::detaching_ends(doc.project(), &m.ids) {
                        0 => String::new(),
                        1 => " · 1 wire end stays behind open".into(),
                        n => format!(" · {n} wire ends stay behind open"),
                    }
                };
                let shift = if m.carry {
                    "Shift: leave the wires"
                } else {
                    "Shift: take the wires along"
                };
                format!(
                    "Click to drop · R rotate · X mirror · {shift} · Esc cancels the move{wires}"
                )
            }),
        };
        let text = if self.proposals.is_empty() {
            text
        } else {
            let n = self.proposals.len();
            let what = if n == 1 {
                "1 connection proposed".to_string()
            } else {
                format!("{n} connections proposed")
            };
            [format!("{what} · ↵ accept · Tab next"), text]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let text = match &self.wiring_note {
            Some(n) if text.is_empty() => n.clone(),
            Some(n) => format!("{n} · {text}"),
            None => text,
        };
        match &self.notice {
            Some(n) if text.is_empty() => n.clone(),
            // The refusal of a start already says what to click: do not
            // repeat it in the same line.
            Some(n)
                if n == START_NOTICE
                    && matches!(&self.tool, Tool::Wire(w) if w.start.is_none()) =>
            {
                format!("{n} · Esc to stop")
            }
            // The hint may already say the same thing (Lines over a wire).
            Some(n) if text.starts_with(n.as_str()) => text,
            Some(n) => format!("{n} · {text}"),
            None => text,
        }
    }

    /// The wire tool's step for the guide: 0 start, 1 turn or finish while a
    /// wire is in progress, 2 when the pointer is on something to finish on.
    /// `None` when the wire tool is not on.
    pub fn wire_step(&self) -> Option<usize> {
        match &self.tool {
            Tool::Wire(w) if w.start.is_none() => Some(0),
            Tool::Wire(_) if self.target.is_some() => Some(2),
            Tool::Wire(_) => Some(1),
            _ => None,
        }
    }

    /// What to draw over the page for the active tool.
    pub fn preview(&self, doc: &Document, page: PageId) -> Preview {
        let mut preview = Preview {
            target: self.target.map(|t| t.position()),
            target_label: self.target.and_then(|t| target_label(doc.project(), t)),
            ..Preview::default()
        };
        if matches!(self.tool, Tool::Wire(_)) {
            preview.free_pins = free_pins(doc.project(), page);
        }
        let Some(cursor) = self.cursor else {
            return preview;
        };
        let project = doc.project();
        match &self.tool {
            Tool::Select | Tool::Text => {}
            Tool::Place(p) => {
                let pole_plan = self.pole_plan();
                let shown = pole_plan.as_ref().map_or(p.symbol.as_str(), |r| r.symbol);
                if let Some(symbol) = self.catalog.get(shown) {
                    let (bridges, pass_through) = model_groups(symbol);
                    let origins = match pole_plan.as_ref() {
                        Some(r) => vec![r.origin],
                        None => match self.row_plan(doc, page) {
                            Some((at, stopped, _)) => {
                                preview.refused = stopped.map(|origin| {
                                    row::bounds_on_page(
                                        symbol,
                                        &Placement {
                                            origin,
                                            rotation: p.rotation,
                                            mirrored: p.mirrored,
                                        },
                                    )
                                });
                                if at.is_empty() { vec![cursor] } else { at }
                            }
                            None => vec![cursor],
                        },
                    };
                    for origin in origins {
                        preview.symbols.push(SymbolInstance {
                            id: SymbolId::from(PREVIEW_ID),
                            page,
                            symbol: SymbolKey(symbol.id.clone()),
                            placement: Placement {
                                origin,
                                rotation: p.rotation,
                                mirrored: p.mirrored,
                            },
                            role: SymbolRole::Unassigned,
                            pins: model_pins(symbol),
                            bridges: bridges.clone(),
                            pass_through: pass_through.clone(),
                            feeds: Vec::new(),
                            properties: Default::default(),
                        });
                    }
                }
            }
            Tool::Cable(c) => {
                if !c.points.is_empty() {
                    preview.wire.extend(c.points.iter().copied());
                    preview.wire.push(cursor);
                }
            }
            Tool::Wire(w) => {
                if let Some(start) = w.start {
                    let a = start.position();
                    preview.wire.push(a);
                    if self.wire_mode == WiringMode::Lines && !w.drag {
                        let (legal, refusal) = self.lines_pending(doc, page, w, cursor);
                        preview.wire.extend(w.corners.iter().copied());
                        preview.wire.extend(legal);
                        preview.blocked.extend(refusal);
                    } else {
                        let from = match start {
                            Target::Endpoint(e, _) => endpoint_direction(project, e),
                            Target::Wire(..) => None,
                        };
                        let to = match self.target {
                            Some(Target::Endpoint(e, _)) => endpoint_direction(project, e),
                            _ => None,
                        };
                        // The elbow R flips is built toward the point the wire
                        // ends at: the target's position, as the commit does.
                        let corners_toward = |to_point: Point| {
                            let mut corners = w.corners.clone();
                            if w.flip {
                                let last = corners.last().copied().unwrap_or(a);
                                corners.extend(lines::flip_elbow(
                                    project,
                                    start,
                                    w.corners.is_empty(),
                                    last,
                                    to_point,
                                ));
                            }
                            corners
                        };
                        // On a pin or wire the preview is the route the click
                        // would store, nudged clear of other wires as the
                        // commit does; elsewhere (or when refused) the plain one.
                        let planned = self.target.and_then(|end| {
                            let corners = corners_toward(end.position());
                            edit::planned_bends(project, page, start, &corners, end)
                                .ok()
                                .map(|bends| (bends, end.position()))
                        });
                        let (bends, end_at) = planned.unwrap_or_else(|| {
                            let corners = corners_toward(cursor);
                            (route_through(a, from, &corners, cursor, to), cursor)
                        });
                        preview.wire.extend(bends);
                        preview.wire.push(end_at);
                        // A drag from a pin is the quick connection: the router
                        // picks the route, so there is no piece to place.
                        if !w.drag {
                            preview.piece =
                                pending_piece(project, page, &preview.wire, self.target);
                        }
                    }
                }
            }
            Tool::Paste(p) => {
                let by = p.hold.unwrap_or(cursor) - p.origin;
                preview.symbols = p
                    .symbols
                    .iter()
                    .map(|s| {
                        let mut s = s.clone();
                        s.id = SymbolId::from(PREVIEW_ID);
                        s.page = page;
                        s.placement.origin = s.placement.origin + by;
                        s
                    })
                    .collect();
                preview.paths = p
                    .paths
                    .iter()
                    .map(|path| path.iter().map(|&q| q + by).collect())
                    .collect();
            }
            Tool::Move(m) => {
                preview.moving = m.ids.clone();
                preview.symbols = move_ghosts(project, m, cursor, self.grid);
            }
        }
        if !self.proposals.is_empty() {
            preview.proposals = self.proposals.iter().map(|f| (f.a, f.b)).collect();
            preview.current = Some(self.proposal.min(self.proposals.len() - 1));
        } else if matches!(self.tool, Tool::Place(_) | Tool::Move(_))
            && self.auto_connect
            && self.connect != ConnectMode::Never
        {
            let found = self.facing(project, &preview.symbols);
            let ask = self.connect == ConnectMode::Ask;
            preview.proposals = found
                .wires
                .iter()
                .chain(
                    found
                        .held
                        .iter()
                        .filter(|h| ask && h.possible)
                        .map(|h| &h.wire),
                )
                .map(|f| (f.a, f.b))
                .collect();
        }
        preview
    }
}

/// What a wiring target is, in a few words: a pin by its device tag and pin
/// name, a junction, or a wire by its number.
/// The pins of the page's symbols that have no wire on them.
pub fn free_pins(project: &novo_core::Project, page: PageId) -> Vec<Point> {
    let mut out = Vec::new();
    for &sid in &project.page_contents(page).symbols {
        let Some(sym) = project.symbol(sid) else {
            continue;
        };
        for pin in 0..sym.pins.len() {
            let pin = pin as u16;
            if let Some(q) = sym.pin_position(pin)
                && project.wires_at(Endpoint::pin(sid, pin)).next().is_none()
            {
                out.push(q);
            }
        }
    }
    out
}

pub(crate) fn target_label(project: &novo_core::Project, target: Target) -> Option<String> {
    match target {
        Target::Endpoint(Endpoint::Pin { symbol, pin }, _) => {
            let s = project.symbol(symbol)?;
            let name = &s.pins.get(pin as usize)?.name;
            Some(match s.device().and_then(|d| project.device(d)) {
                Some(d) if !d.tag.is_empty() => format!("{} {name}", d.tag),
                _ => name.clone(),
            })
        }
        Target::Endpoint(Endpoint::Junction { .. }, _) => Some("Junction".into()),
        Target::Endpoint(Endpoint::Free { .. }, _) => None,
        Target::Wire(w, _) => Some(match project.wire(w)?.number.as_deref() {
            Some(n) if !n.is_empty() => format!("Wire {n}"),
            _ => "Wire".into(),
        }),
    }
}

/// `-K1 A2 to -M1 U1` for a facing pair.
fn pair_name(project: &novo_core::Project, w: &edit::FacingWire) -> String {
    let end = |e: novo_core::Endpoint| {
        e.as_pin()
            .and_then(|r| {
                let s = project.symbol(r.symbol)?;
                let tag = s
                    .device()
                    .and_then(|d| project.device(d))
                    .map_or_else(String::new, |d| format!("{} ", d.tag));
                Some(format!("{tag}{}", s.pins.get(r.pin as usize)?.name))
            })
            .unwrap_or_default()
    };
    format!("{} to {}", end(w.from), end(w.to))
}

/// The status line for pairs that were not wired on their own.
fn held_notice(
    project: &novo_core::Project,
    doubts: &[String],
    refused: &[&edit::HeldWire],
    doubt_lead: &str,
) -> Option<String> {
    let mut parts = Vec::new();
    if !doubts.is_empty() {
        parts.push(format!("{doubt_lead}: {}", doubts.join("; ")));
    }
    if !refused.is_empty() {
        let list: Vec<String> = refused
            .iter()
            .map(|h| format!("{} ({})", pair_name(project, &h.wire), h.reason))
            .collect();
        parts.push(format!(
            "Not wired: {}. Draw it with W if you mean it",
            list.join("; ")
        ));
    }
    (!parts.is_empty()).then(|| parts.join(". "))
}

/// The moved symbols as they would be with the pointer at `cursor`.
fn move_ghosts(
    project: &novo_core::Project,
    m: &MoveTool,
    cursor: Point,
    grid: f64,
) -> Vec<SymbolInstance> {
    let delta = cursor - m.from;
    let mut ghosts: Vec<SymbolInstance> = m
        .ids
        .iter()
        .filter_map(|id| match id {
            AnyId::Symbol(s) => project.symbol(*s).cloned(),
            _ => None,
        })
        .collect();
    for g in &mut ghosts {
        g.placement.origin = g.placement.origin + delta;
    }
    let pivot = edit::pivot(project, &m.ids, grid).map(|c| c + delta);
    if let Some(c) = pivot {
        for g in &mut ghosts {
            for _ in 0..m.turns {
                g.placement.origin = c + Rotation::R90.apply(g.placement.origin - c);
                g.placement.rotation = g.placement.rotation.then(Rotation::R90);
            }
            if m.mirrored {
                g.placement.origin =
                    Point::new(2.0 * c.x - g.placement.origin.x, g.placement.origin.y);
                g.placement.rotation =
                    Rotation::from_degrees(-i32::from(g.placement.rotation.degrees()))
                        .expect("quarter turn");
                g.placement.mirrored = !g.placement.mirrored;
            }
        }
    }
    ghosts
}
