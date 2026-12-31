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

mod edits;
pub mod guides;
mod helpers;
mod keys;
mod pointer;
mod proposals;
mod rows;
mod session;
mod status;
mod steps;
mod wires;

use self::helpers::{
    SELF_OVERLAP_NOTICE, START_NOTICE, SUCCESS_NOTICES, already_joined, held_notice,
    join_left_plan, link_plan, link_target, move_ghosts, nearest_pin, overlap_notice, pair_name,
    part_at, pending_piece, picked_part_selected, pin_of, redundant_wire_reason, segments_touch,
};

pub use self::helpers::*;
pub use self::status::PIN_HINT;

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

/// The size, turn, alignment and colour of a text on a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLook {
    /// Character height in mm.
    pub height_mm: f64,
    pub rotation: novo_core::Rotation,
    pub anchor: TextAnchor,
    /// `None` is the ink of the drawing.
    pub color: Option<[u8; 3]>,
    /// Not printed and not in a PDF: a note to whoever draws.
    pub screen_only: bool,
}

impl Default for TextLook {
    fn default() -> Self {
        TextLook {
            height_mm: novo_core::Text::DEFAULT_HEIGHT_MM,
            rotation: novo_core::Rotation::default(),
            anchor: TextAnchor::default(),
            color: None,
            screen_only: false,
        }
    }
}

impl TextLook {
    pub fn of(text: &novo_core::Text) -> Self {
        use novo_symbols::page_shape::{SCREEN_ONLY_KEY, TEXT_COLOR_KEY, parse_color};
        TextLook {
            height_mm: text.height_mm,
            rotation: text.placement.rotation,
            anchor: text.placement.anchor,
            color: match text.properties.get(TEXT_COLOR_KEY) {
                Some(novo_core::Value::Text(own)) => parse_color(own),
                _ => None,
            },
            screen_only: text.properties.get(SCREEN_ONLY_KEY)
                == Some(&novo_core::Value::Bool(true)),
        }
    }

    pub fn put_on(&self, text: &mut novo_core::Text) {
        use novo_symbols::page_shape::{SCREEN_ONLY_KEY, TEXT_COLOR_KEY, color_text};
        text.height_mm = self.height_mm;
        text.placement.rotation = self.rotation;
        text.placement.anchor = self.anchor;
        match self.color {
            Some(color) => {
                text.properties.insert(
                    TEXT_COLOR_KEY.into(),
                    novo_core::Value::Text(color_text(color)),
                );
            }
            None => {
                text.properties.remove(TEXT_COLOR_KEY);
            }
        }
        if self.screen_only {
            let on = novo_core::Value::Bool(true);
            text.properties.insert(SCREEN_ONLY_KEY.into(), on);
        } else {
            text.properties.remove(SCREEN_ONLY_KEY);
        }
    }
}

/// A frame, line, arrow or ellipse being drawn: how it looks and, after the first click, where it
/// starts.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeInHand {
    /// The look of the next shape; `to` is not read.
    pub look: novo_symbols::page_shape::PageShape,
    pub from: Option<Point>,
    /// The cells and text height of the table to put in: one click places it.
    pub table: Option<(String, f64)>,
    /// The picture to put in, for a shape of that kind.
    pub picture: Option<PictureInHand>,
}

/// A picture file on its way to the page.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureInHand {
    /// The file as base64.
    pub data: String,
    /// Width over height; the picture keeps it.
    pub aspect: f64,
}

impl ShapeInHand {
    /// The shape from the first click to `to`.
    pub fn drawn_to(&self, from: Point, to: Point) -> novo_symbols::page_shape::PageShape {
        let to = to - from;
        let mut shape = novo_symbols::page_shape::PageShape {
            to: [to.x, to.y],
            ..self.look.clone()
        };
        if let Some(picture) = &self.picture {
            shape.keep_aspect(picture.aspect);
        }
        if shape.kind == novo_symbols::page_shape::ShapeKind::Qr {
            shape.keep_aspect(1.0);
        }
        shape
    }
}

/// Drawing a cable: a line over wires (DESIGN.md, C in the keys table and
/// the Cables drawer). Every wire the line
/// touches joins the cable when the line is finished.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CableTool {
    /// The points clicked so far, on the grid.
    pub points: Vec<Point>,
    /// What the line is on a floor plan page.
    pub kind: LineKind,
}

/// What a line drawn with the cable tool on a floor plan page is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineKind {
    /// A cable route (on any other page: the cable over the wires).
    #[default]
    Cable,
    /// A wall of the floor plan.
    Wall,
    /// The outline of a room.
    Room,
    /// Two clicks: a corner of a route or wall, and where it goes.
    MoveCorner,
}

impl Tool {
    /// The same tool with nothing in progress, for "repeat last tool".
    fn fresh(&self) -> Tool {
        match self {
            Tool::Wire(_) => Tool::Wire(WireTool::default()),
            Tool::Cable(c) => Tool::Cable(CableTool {
                kind: c.kind,
                ..CableTool::default()
            }),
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
    /// A dragged row of potential feeds: the name each would get, at its place.
    pub names: Vec<(Point, String)>,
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
    /// What the symbols in hand line up with.
    pub guides: Vec<guides::Guide>,
}

/// A corner (two arms) or T (three arms) piece of a wire in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct WirePiece {
    pub at: Point,
    pub arms: Vec<Direction>,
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
    /// Whether symbols in hand show what they line up with; the app sets the person's choice.
    pub align_guides: bool,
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
    /// The shown page takes cable lines as routes (a floor plan has no wires
    /// to gather); the app sets this as pages change.
    pub route_lines: bool,
    /// The corners of a finished route, until the app takes them.
    route_request: Option<(LineKind, Vec<Point>)>,
    paste_request: Option<Point>,
    /// What the text tool draws around or beside its words; see [`Editor::begin_shape`].
    pub(crate) shape: Option<ShapeInHand>,
    /// How the next text added with [`Editor::add_note`] looks.
    pub text_look: TextLook,
    /// Where the click of the text tool was, until the view takes it.
    text_request: Option<Point>,
    /// The QR code that was drawn last, until the app asked for its words.
    wants_words: Option<novo_core::TextId>,
    notice: Option<String>,
    /// The two potentials behind a refused wire, for the fixes the view offers.
    clash: Option<crate::clash::PotentialClash>,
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
