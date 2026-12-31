//! The schematic editor on screen: a `novo-canvas` canvas showing one page
//! with real symbol artwork, driven by the [`Editor`].
//!
//! The app shell (WS-01) owns the window and gives the central area to
//! [`SchematicView::show`] with the open document and page. Keys follow the
//! DESIGN.md §4 key table and act only while the drawing has the keyboard
//! (principle 10): I insert, W wire, M move, R rotate, X mirror, F2 rename,
//! Delete, Page Up / Page Down, Escape ladder. Enter is kept for accepting
//! proposals (DESIGN.md §4); repeat-last-tool is the first item of the
//! context menu on empty canvas. Ctrl chords (undo, save, palette)
//! stay with the shell.

use egui::{Key, Modifiers};
use novo_canvas::model::{
    self, LabelKind, ModelStyle, PageScene, PlaceholderArt, SheetContent, SymbolArt, SymbolNote,
    TitleRevisions, WireLook, WirePart, WirePartKind, item_id,
};
use novo_canvas::widget::{CanvasView, EscapeTarget};
use novo_canvas::{Anchor, Color, Item, ItemId, Label, Primitive, SelectOp, Shape, Stroke, Vec2};
use novo_core::{
    AnyId, ChangeSet, Command, DeviceId, Document, PageId, Point, SymbolId, SymbolRole,
    TextContent, WireId,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::art::LibraryArt;
use crate::catalog::Match;
use crate::edit::device_of;
use crate::potential::{PotentialMenu, PotentialSpec};
use crate::potential_menu::{self, FeedMenu, PeMenu, WireOverrideMenu};
use crate::tool::{Editor, EditorKey, LabelSource};

mod drag;
mod input;
mod insert;
mod menus;
mod rename;
mod render;
#[cfg(test)]
mod tests;

use self::drag::{label_drag_at, part_kind};

/// A label dragged on its own, from the press to the release.
struct LabelDrag {
    source: LabelSource,
    /// The label as drawn when it was picked up.
    label: Label,
    /// The press, and the pointer now (world, raw).
    from: Point,
    to: Point,
}

/// A wire part dragged from the press to the release.
struct PartDrag {
    part: WirePart,
    /// The press, and the pointer now (world, raw).
    from: Point,
    to: Point,
}

/// Rows shown in the insert search.
/// How long a press on a node must rest before a drag moves the node instead of drawing a wire.
const NODE_HOLD_SECS: f64 = 0.35;

const SEARCH_ROWS: usize = 14;
/// Room the part search keeps below its field, so it opens upward from
/// the bottom of the window instead of showing two rows.
const SEARCH_HEIGHT: f32 = 340.0;
/// Opacity of things that follow the pointer, in the hover colour.
const GHOST_ALPHA: u8 = 200;
/// The hint on the highlighted proposal (DESIGN.md §5).
const PROPOSAL_HINT: &str = "↵ accept · Tab next";
/// Hint text height, in screen points.
const HINT_PX: f32 = 11.0;
/// After Tab the highlight stays put until the pointer travels this far,
/// in screen points (DESIGN.md §5).
const HOLD_PX: f32 = 24.0;
/// A pin wins over the symbol body within this many screen points
/// (times the canvas's touch factor).
const PIN_RADIUS: f32 = 10.0;
/// And within this many where no symbol is under the pointer (on a wire or bare sheet): a press
/// just off a pin ring still takes the pin, not the wire or a selection band (B7-01, B5-09).
const PIN_RADIUS_OFF_SYMBOL: f32 = 15.0;
/// Radius on the screen, in pixels, of the ring on a pin that can take a wire.
const PIN_RING_PX: f32 = 6.0;
/// Radius on the screen of the ring on the pin the pointer is on.
const PIN_TARGET_PX: f32 = 8.5;

/// Radius in millimetres of a ring that is `px` pixels on the screen at `zoom`,
/// never smaller than `floor` (the drawn pin at high zoom).
fn ring_mm(px: f32, zoom: f32, floor: f32) -> f32 {
    (px / zoom.max(0.01)).max(floor)
}
/// A row drag switches axis only when the other distance leads by this
/// many screen points (DESIGN.md §4).
const ROW_HYSTERESIS_PX: f32 = 8.0;
/// First preview item id; previews count down from here.
const PREVIEW_BASE: u64 = u64::MAX - 16;

struct InsertSearch {
    query: String,
    anchor: egui::Pos2,
    selected: usize,
    focus: bool,
}

/// What the rename box edits.
#[derive(Clone, Copy)]
enum RenameTarget {
    Device(DeviceId),
    /// A wire's number; empty text clears it.
    Wire(WireId),
    /// A symbol's own label that is not a device tag: a terminal's name, a
    /// feed's potential, an interruption point's name.
    Label(SymbolId),
    /// A free text already on the page.
    Note(novo_core::TextId),
    /// A free text still to be added at this point (empty words add none).
    NewNote(PageId, Point),
}

struct RenameBox {
    target: RenameTarget,
    text: String,
    anchor: egui::Pos2,
    error: Option<String>,
    focus: bool,
}

struct ContextMenu {
    anchor: egui::Pos2,
    /// Nothing was selected: the menu is for the canvas itself.
    empty: bool,
    potentials: PotentialMenu,
    /// Selected potential feeds: the Set potential chips.
    feed: Option<FeedMenu>,
    /// Selected wires: the override rows.
    wire_override: Option<WireOverrideMenu>,
    /// The name typed under "New…".
    new_potential: String,
    /// Selected terminals: the PE rows.
    pe: Option<PeMenu>,
    device: Option<DeviceId>,
    /// The pin under the pointer when the menu opened: Connect from here starts a wire there.
    connect: Option<(novo_core::SymbolId, u16)>,
    /// Drawn terminals in the selection (terminal actions show for these).
    terminals: usize,
    /// Interruption points in the selection.
    interruptions: usize,
    /// The first of them, for Rename.
    interruption: Option<novo_core::SymbolId>,
    /// Selected wires (Re-route, Make cable apply to these).
    wires: Vec<novo_core::WireId>,
    /// Selected symbols (Duplicate, Copy, Save as macro apply to these).
    symbols: usize,
    /// Cross reference rows the one selected symbol offers.
    xref: Vec<novo_xref::XrefAction>,
    page: PageId,
    opened: bool,
    /// The menu's size last frame, to keep it on screen.
    size: egui::Vec2,
    /// Where the potential chips were drawn last frame, for the tests.
    #[cfg(test)]
    chip_rects: Vec<egui::Rect>,
}

/// One page of the schematic on screen, with the editor's tools.
pub struct SchematicView {
    pub editor: Editor,
    pub canvas: CanvasView,
    art: LibraryArt,
    /// How the page is drawn; the shell sets its theme's look.
    style: ModelStyle,
    scene: Option<PageScene>,
    /// The page of a scene that was dropped only to be drawn again with new art or style: the
    /// rebuilt scene is the same page, so the tool in hand, the selection and the zoom stay.
    redraw_page: Option<PageId>,
    revision: Option<u64>,
    previews: Vec<ItemId>,
    insert: Option<InsertSearch>,
    /// Give the drawing the keyboard on the next frame where nothing else has it.
    grab_keys: bool,
    rename: Option<RenameBox>,
    menu: Option<ContextMenu>,
    status: Option<String>,
    /// A page the view wants the shell to open (Page Up / Page Down, a new
    /// page).
    goto: Option<PageId>,
    /// The page command Page Up or Page Down stood for, when the editor read the key itself.
    page_key: Option<&'static str>,
    /// Where each page left was being looked at (centre and zoom).
    left_views: std::collections::HashMap<PageId, (Vec2, f32)>,
    /// The next page opened shows the view it was left at, not the whole page.
    restore_view: bool,
    /// Commands the context menu asked the shell to run, by workflow id.
    commands: Vec<&'static str>,
    /// The shell asked for the drawing to take the keyboard on the next frame.
    take_keys: bool,
    /// A double click on a cross-reference note the shell should follow.
    note_jump: Option<NoteJump>,
    /// Where on the page the right click that opened the context menu was
    /// (page coordinates, mm), for commands that act at that spot.
    pub menu_world: Option<novo_core::Point>,
    /// The key shown beside a context-menu row, by workflow id; the shell
    /// fills it from the keymap so the menu never names a key that is not
    /// bound.
    shortcuts: HashMap<&'static str, String>,
    /// Items a release would select while a selection box is dragged.
    band_count: Option<usize>,
    /// The keys of the marks under a primary click on a mark glyph, and where
    /// the pointer was, for the shell to open a popover.
    mark_click: Option<(Vec<u64>, egui::Pos2)>,
    /// The Preferences default for moving a symbol: its wires go along
    /// (Shift then leaves them) or stay (Shift then takes them).
    pub move_carries: bool,
    /// A window or dialog floats on top and Escape and Enter are its: the
    /// drawing leaves the keys alone, even with the pointer over it.
    pub yield_escape: bool,
    /// The press that closed a popup, until its release.
    swallow: bool,
    /// A meter is out: a click on a pin places a lead and must not start a
    /// wire or move the selection.
    pub probing: bool,
    /// The drawing is being worked, not edited (the live view): a press and drag moves no
    /// object. A drag from a pin still draws a wire, to repair one.
    pub no_drag_edits: bool,
    /// What is being worked on asks for a reading and the meter is not out: a click on a pin
    /// says so instead of starting a wire (B7-609).
    pub meter_wanted: bool,
    /// The last click that landed on a text label: when (egui time) and where.
    /// A card that opens between the two clicks of a double click (the
    /// Inspector docking on the first) can take the second press from the
    /// canvas, so egui never reports the pair; this makes the pair count anyway.
    text_click: Option<(f64, egui::Pos2)>,
    /// The symbol whose part number label the last click picked: Delete then
    /// hides that label instead of deleting the symbol.
    pub(crate) picked_part: Option<SymbolId>,
    /// The Corners/Lines switch on the wire guide, as drawn last frame, and
    /// whether a press began on it.
    guide_pill: Option<egui::Rect>,
    guide_pill_down: bool,
    /// The move in progress was picked up by dragging a selected object (no
    /// M key); releasing drops it.
    drag_move: bool,
    /// The corner or run of a wire a click selected; a double click selects
    /// the whole wire instead.
    wire_part: Option<WirePart>,
    /// A wire part being dragged: the corner, or the run with its two corners.
    part_drag: Option<PartDrag>,
    /// The wire part the scene shows emphasised now.
    wire_focus: Option<WirePart>,
    /// A label picked up on its own: only the text follows the pointer.
    label_drag: Option<LabelDrag>,
    /// The wire tool's wire was started by the press of a drag that is still held.
    tool_drag: Option<egui::Pos2>,
    /// Where the canvas was drawn last frame, in screen points.
    rect: egui::Rect,
    /// Text the shell draws next to symbols (cross references).
    notes: Vec<SymbolNote>,
    /// `notes` changed since they were last handed to the scene.
    notes_dirty: bool,
    /// What a generated page shows inside its frame (the shell sets it).
    sheet: Option<SheetContent>,
    /// `sheet` changed since it was last handed to the scene.
    sheet_dirty: bool,
    /// The title block's revision fields, set by the shell.
    revisions: Option<TitleRevisions>,
    /// `revisions` changed since it was last handed to the scene.
    revisions_dirty: bool,
    /// The background drawing of the shown page and the key it was made for.
    underlay: Option<(u64, novo_canvas::model::Underlay)>,
    underlay_dirty: bool,
    /// What "Show where it goes" lit up, with the selection it was shown
    /// for; any change of selection puts it out.
    where_shown: Option<(Vec<ItemId>, Vec<ItemId>)>,
    /// The last refused click: a thin cross where it was and the reason next
    /// to it, for [`REFUSAL_SHOWN`].
    refusal: Option<RefusalMark>,
    /// The snap target of the wire tool and what it is, for its label.
    snap_label: Option<(Point, String)>,
    /// Pins that can still take a wire, for the wire guide's words.
    free_pin_count: usize,
    /// Radius in pixels of the ring on the pin under the pointer, if one is.
    target_ring_px: Option<f32>,
    /// Where a wire was just connected and when: a ring that opens and fades
    /// ([`CONNECT_FLASH`]).
    connect_flash: Option<(Vec2, Instant)>,
    /// Wires on the page and whether the wire tool was on, as of the start of the
    /// last frame, to see a wire connect.
    wires_seen: usize,
    wiring_seen: bool,
    /// Reduce motion: the refusal mark then appears and goes without fading.
    pub reduce_motion: bool,
}

/// How long the ring that confirms a connected wire takes to open and fade.
const CONNECT_FLASH: Duration = Duration::from_millis(350);

/// How long the mark of a refused click stays.
const REFUSAL_SHOWN: Duration = Duration::from_millis(6000);
/// The last part of that time over which the mark fades out.
const REFUSAL_FADE: Duration = Duration::from_millis(150);

/// What a click on a pin says while a reading is asked for and the meter is not out.
const METER_FIRST: &str = "This step takes a reading: press Measure on the Live card first";

/// Where a click was refused, why, and when.
struct RefusalMark {
    at: Vec2,
    reason: String,
    since: Instant,
    /// Two potentials behind the refusal: the note then stays, wraps, and
    /// offers the fixes.
    clash: Option<crate::clash::PotentialClash>,
}

/// How long a note with fixes stays (a click elsewhere or Escape ends it).
const CLASH_SHOWN: Duration = Duration::from_secs(20);

/// A fix chosen on the note of a potential clash.
enum ClashFix {
    Merge {
        from: novo_core::PotentialId,
        into: novo_core::PotentialId,
    },
    Show(AnyId),
}

/// Opacity of the refusal mark `age` after the refusal: full, then a short
/// fade at the end (none with reduced motion), and gone after [`REFUSAL_SHOWN`].
fn refusal_alpha(age: Duration, reduced: bool) -> f32 {
    if age >= REFUSAL_SHOWN {
        return 0.0;
    }
    if reduced {
        return 1.0;
    }
    ((REFUSAL_SHOWN - age).as_secs_f32() / REFUSAL_FADE.as_secs_f32()).min(1.0)
}

impl Default for SchematicView {
    fn default() -> Self {
        SchematicView::new(Editor::default())
    }
}

/// Lets the canvas' Escape ladder ask the editor first.
struct Ladder<'a>(&'a mut Editor);

impl EscapeTarget for Ladder<'_> {
    fn cancel_step(&mut self) -> bool {
        self.0.cancel_step()
    }
    fn leave_tool(&mut self) -> bool {
        self.0.leave_tool()
    }
}

/// A double click on a cross-reference note: on a row of a coil's contact
/// table, `to` is the contact it stands for; on any other note (a
/// contact's reference to its coil) it is `None` and the jump goes from
/// `from` to its partner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteJump {
    pub from: SymbolId,
    pub to: Option<SymbolId>,
}

/// The words of a free text (not a label of something else), for editing.
fn free_text(project: &novo_core::Project, text: novo_core::TextId) -> Option<String> {
    let t = project.text(text)?;
    match (&t.content, t.attached_to) {
        (TextContent::Literal { text }, None) => Some(text.clone()),
        _ => None,
    }
}

/// The length of the shortest wire of `page` passing within `tolerance` of `at`.
fn short_wire_under(
    project: &novo_core::Project,
    page: PageId,
    at: Point,
    tolerance: f64,
) -> Option<f64> {
    project
        .page_contents(page)
        .wires
        .iter()
        .filter_map(|&w| crate::geometry::wire_points(project, w))
        .filter_map(|pts| {
            let (mut near, mut length) = (false, 0.0);
            for s in pts.windows(2) {
                let (dx, dy) = (s[1].x - s[0].x, s[1].y - s[0].y);
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    (((at.x - s[0].x) * dx + (at.y - s[0].y) * dy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                near |= (s[0].x + t * dx - at.x).hypot(s[0].y + t * dy - at.y) <= tolerance;
                length += len2.sqrt();
            }
            near.then_some(length)
        })
        .min_by(f64::total_cmp)
}

/// Whether `at` is on the middle half of a wire no longer than four times `tolerance`: a
/// wire that short is all within reach of the symbols at its ends (B7-226).
fn short_wire_middle(
    project: &novo_core::Project,
    page: PageId,
    at: Point,
    tolerance: f64,
) -> bool {
    project.page_contents(page).wires.iter().any(|&w| {
        let Some(pts) = crate::geometry::wire_points(project, w) else {
            return false;
        };
        let length: f64 = pts.windows(2).map(|s| s[0].distance(s[1])).sum();
        let ends = pts.first().zip(pts.last());
        length <= 4.0 * tolerance
            && short_wire_under(project, page, at, tolerance / 2.0).is_some()
            && ends.is_some_and(|(a, b)| at.distance(*a).min(at.distance(*b)) >= length / 4.0)
    })
}

fn point(v: Vec2) -> Point {
    Point::new(f64::from(v.x), f64::from(v.y))
}

impl SchematicView {
    /// [`PIN_RADIUS`], larger for a finger.
    fn pin_radius(&self) -> f32 {
        PIN_RADIUS * self.canvas.touch_scale()
    }

    /// "Show where it goes" is lighting something up (a lesson step waits for it).
    pub fn showing_where(&self) -> bool {
        self.where_shown.is_some()
    }

    /// Lights what carries the potential of the feed named `name` on `page`, as
    /// right-click, Show where it goes does. False when the page has no such feed.
    pub fn show_where_feed(
        &mut self,
        project: &novo_core::Project,
        page: PageId,
        name: &str,
    ) -> bool {
        let feed = project.symbols().find(|s| {
            s.page == page
                && matches!(&s.role, novo_core::SymbolRole::PotentialFeed { potential }
                    if project.potential(*potential).is_some_and(|p| p.name == name))
        });
        let Some(feed) = feed else {
            return false;
        };
        let lit = potential_menu::where_it_goes(project, page, feed.id)
            .into_iter()
            .map(item_id)
            .collect();
        self.show_where(lit, false);
        true
    }

    /// The F2 box is open on a device's tag (a lesson step waits for it).
    pub fn renaming_device(&self) -> bool {
        self.rename
            .as_ref()
            .is_some_and(|r| matches!(r.target, RenameTarget::Device(_)))
    }

    pub fn new(editor: Editor) -> Self {
        let style = ModelStyle {
            wires_pick_whole: false,
            ..ModelStyle::default()
        };
        let art = LibraryArt::new(editor.catalog.library(), style.symbol);
        SchematicView {
            editor,
            canvas: CanvasView::new(),
            art,
            style,
            scene: None,
            redraw_page: None,
            revision: None,
            previews: Vec::new(),
            insert: None,
            grab_keys: false,
            rename: None,
            menu: None,
            status: None,
            goto: None,
            page_key: None,
            left_views: Default::default(),
            restore_view: false,
            commands: Vec::new(),
            take_keys: false,
            note_jump: None,
            menu_world: None,
            shortcuts: HashMap::new(),
            band_count: None,
            mark_click: None,
            move_carries: true,
            yield_escape: false,
            swallow: false,
            probing: false,
            no_drag_edits: false,
            meter_wanted: false,
            text_click: None,
            picked_part: None,
            guide_pill: None,
            guide_pill_down: false,
            drag_move: false,
            wire_part: None,
            part_drag: None,
            wire_focus: None,
            label_drag: None,
            tool_drag: None,
            rect: egui::Rect::NOTHING,
            notes: Vec::new(),
            notes_dirty: false,
            sheet: None,
            sheet_dirty: false,
            revisions: None,
            revisions_dirty: false,
            underlay: None,
            underlay_dirty: false,
            where_shown: None,
            refusal: None,
            snap_label: None,
            free_pin_count: 0,
            target_ring_px: None,
            connect_flash: None,
            wires_seen: 0,
            wiring_seen: false,
            reduce_motion: false,
        }
    }

    /// Text drawn next to symbols on the shown page, such as cross
    /// references. It becomes part of the page scene, so it scales, prints
    /// and hit-tests like the symbols' own tags. Cheap to call every frame.
    pub fn set_notes(&mut self, notes: Vec<SymbolNote>) {
        if notes != self.notes {
            self.notes = notes;
            self.notes_dirty = true;
        }
    }

    /// The content of a generated page (a report sheet) drawn inside the
    /// page frame, or `None` for a schematic page. Cheap to call every
    /// frame; kept until changed, across page rebuilds.
    pub fn set_sheet(&mut self, sheet: Option<SheetContent>) {
        if sheet != self.sheet {
            self.sheet = sheet;
            self.sheet_dirty = true;
        }
    }

    /// Where objects were on `page` in another state of the project (an
    /// older revision), by id: the ghosts Changes mode outlines for what
    /// was removed. Ids the state does not draw on that page are left out.
    pub fn bounds_in(
        &self,
        state: &novo_core::Project,
        page: PageId,
        ids: &[AnyId],
    ) -> Vec<(AnyId, novo_canvas::Aabb)> {
        let scene = PageScene::new(state, page, &self.art);
        ids.iter()
            .filter_map(|&id| {
                let bounds = scene.scene().item_bounds(novo_canvas::model::item_id(id))?;
                Some((id, bounds))
            })
            .collect()
    }

    /// The revision fields of the title block (DESIGN §7). Cheap to call
    /// every frame; kept until changed, across page rebuilds.
    pub fn set_revisions(&mut self, revisions: Option<TitleRevisions>) {
        if revisions != self.revisions {
            self.revisions = revisions;
            self.revisions_dirty = true;
        }
    }

    /// The background drawing (an imported DXF) under the shown page.
    /// `key` identifies what `make` would build (`None`: no background); the
    /// drawing is only built when the key changes, so this is cheap to call
    /// every frame.
    pub fn set_underlay(
        &mut self,
        key: Option<u64>,
        make: impl FnOnce() -> Option<novo_canvas::model::Underlay>,
    ) {
        if key == self.underlay.as_ref().map(|(k, _)| *k) {
            return;
        }
        self.underlay = key.zip(make());
        self.underlay_dirty = true;
    }

    /// The sheet the page scene draws inside the frame, if any.
    pub fn sheet(&self) -> Option<&SheetContent> {
        self.scene.as_ref().and_then(PageScene::sheet)
    }

    /// The shell changed the document outside the view (undo, redo).
    pub fn document_changed(&mut self, document: &Document, changes: &ChangeSet) {
        // Undo and redo move things the proposals were measured against.
        self.editor.clear_proposals();
        if let Some(scene) = &mut self.scene {
            scene.apply(document.project(), changes, &self.art);
            self.revision = Some(document.project().revision());
        }
    }

    /// A different project was opened, created or closed.
    pub fn document_replaced(&mut self) {
        self.scene = None;
        self.redraw_page = None;
        self.revision = None;
        self.previews.clear();
        self.leave_page();
        self.canvas.zoom_to_sheet();
    }

    /// Drops everything tied to the page shown so far.
    fn leave_page(&mut self) {
        self.editor.page_changed();
        self.canvas.selection.clear();
        self.insert = None;
        self.rename = None;
        self.menu = None;
    }

    /// Drops the drawn scene so the next frame builds it again, remembering its page so the rebuild
    /// is not taken for a page change (which would end the tool in hand and refit the zoom).
    fn drop_scene_for_redraw(&mut self) {
        if let Some(scene) = self.scene.take() {
            self.redraw_page = Some(scene.page());
        }
        self.revision = None;
    }

    /// Draws symbols from the catalog's library again, after the catalog
    /// was replaced (a symbol folder was chosen).
    pub fn refresh_art(&mut self) {
        self.art = LibraryArt::new(self.editor.catalog.library(), self.style.symbol);
        // The scene already drawn used the old art (a placeholder for a symbol
        // the library did not have yet); draw it again on the next frame.
        self.drop_scene_for_redraw();
    }

    /// Draws the page with `style` (the app's theme) instead of the
    /// default look; the scene is rebuilt on the next frame.
    pub fn set_style(&mut self, style: ModelStyle) {
        self.art = LibraryArt::new(self.editor.catalog.library(), style.symbol);
        // A click picks a corner or a run of a wire, never the whole wire.
        self.style = ModelStyle {
            wires_pick_whole: false,
            ..style
        };
        self.wire_focus = None;
        self.drop_scene_for_redraw();
    }

    /// The page the user asked to open (Page Up / Page Down, "New page").
    /// The shell opens it and passes it to the next [`show`](Self::show).
    /// Going back or forward: the page opened next shows the view it was left at.
    pub fn restore_view_on_next_page(&mut self) {
        self.restore_view = true;
    }

    /// The command a page key just ran, so the shell can report it like any other.
    pub fn take_page_key(&mut self) -> Option<&'static str> {
        self.page_key.take()
    }

    pub fn take_page_request(&mut self) -> Option<PageId> {
        self.goto.take()
    }

    /// The workflow ids whose key the context menu shows. The shell passes
    /// their keys to [`set_shortcuts`](Self::set_shortcuts).
    pub const MENU_COMMANDS: &'static [&'static str] = &[
        "tool.place",
        "tool.connect",
        "tool.cable",
        "edit.cut",
        "edit.copy",
        "edit.paste",
        "edit.duplicate",
        "edit.select_all",
        "edit.delete",
        "edit.rename",
        "edit.rotate",
        "edit.mirror",
        "edit.undo",
        "edit.redo",
        "nav.partner",
        "nav.all_references",
        "xref.link",
        "view.fit",
        "notes.add",
        "proposal.accept_all",
        "terminal.toggle_pe",
        "terminal.strip_up",
        "terminal.strip_down",
        "terminal.strip_lowest",
    ];

    /// The drawing takes the keyboard on the next frame, as a click on it would: after a button
    /// outside it (a lesson card's Next) the learner's next key is meant for the drawing.
    pub fn take_keyboard(&mut self) {
        self.take_keys = true;
    }

    /// The keys shown beside context-menu rows, by workflow id.
    pub fn set_shortcuts(&mut self, keys: HashMap<&'static str, String>) {
        self.shortcuts = keys;
    }

    /// The commands the context menu chose that only the shell can run
    /// (Place component, Go to partner, Zoom to fit), by workflow id.
    pub fn take_commands(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.commands)
    }

    /// The cross-reference note the last double click landed on, for the
    /// shell to jump along (see [`NoteJump`]).
    pub fn take_note_jump(&mut self) -> Option<NoteJump> {
        self.note_jump.take()
    }

    /// How many items releasing the selection box being dragged would
    /// select; `None` when no box is being dragged.
    /// The marks (their keys) a primary click landed on, once.
    pub fn take_mark_click(&mut self) -> Option<(Vec<u64>, egui::Pos2)> {
        self.mark_click.take()
    }

    pub fn band_count(&self) -> Option<usize> {
        self.band_count
    }

    /// Sets the text of the open rename box (for tests).
    pub fn set_rename_text(&mut self, text: &str) {
        if let Some(r) = &mut self.rename {
            r.text = text.to_string();
        }
    }

    /// Opens the part search at `anchor` (the I key does this at the
    /// pointer).
    /// Keys such as W and M work without a first click on the drawing.
    pub fn grab_keys(&mut self) {
        self.grab_keys = true;
    }

    pub fn open_insert_at(&mut self, anchor: egui::Pos2) {
        self.insert = Some(InsertSearch {
            query: String::new(),
            anchor,
            selected: 0,
            focus: true,
        });
    }

    /// Whether the in-place rename box is open.
    pub fn renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// The scene being drawn, for queries on what is under a point.
    pub fn scene(&self) -> Option<&PageScene> {
        self.scene.as_ref()
    }

    /// Draws these wires in their own colour and width, in the wire layer
    /// under the symbols (the live view); an empty map restores them all.
    pub fn set_wire_looks(
        &mut self,
        project: &novo_core::Project,
        looks: HashMap<WireId, WireLook>,
    ) {
        if let Some(scene) = self.scene.as_mut() {
            scene.set_wire_looks(project, looks);
        }
    }

    pub fn zoom_to_fit(&mut self) {
        self.canvas.zoom_to_fit();
    }

    pub fn zoom_to_sheet(&mut self) {
        self.canvas.zoom_to_sheet();
    }

    /// The view now as `[x, y, zoom]`, to be remembered.
    pub fn view_state(&self) -> [f32; 3] {
        let (c, z) = self.canvas.view();
        [c.x, c.y, z]
    }

    /// Shows a remembered view on the next frame.
    pub fn restore_view(&mut self, state: [f32; 3]) {
        self.canvas
            .set_view(novo_canvas::Vec2::new(state[0], state[1]), state[2]);
    }

    /// What the next click does, for the status bar.
    pub fn status_text(&self) -> Option<String> {
        self.status.clone()
    }

    /// The model object the canvas picks under world point `w`.
    fn model_at(&self, w: Vec2) -> Option<AnyId> {
        let scene = self.scene.as_ref()?;
        let tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_points());
        let hit = scene.scene().pick(w, tol, self.canvas.viewport.zoom)?;
        scene.model_id(hit.id)
    }

    /// The symbol the canvas picks under world point `w`: its lines, its labels or, for a small
    /// symbol, the empty space between its poles.
    pub fn symbol_at(&self, w: Vec2) -> Option<novo_core::SymbolId> {
        match self.model_at(w)? {
            AnyId::Symbol(symbol) => Some(symbol),
            _ => None,
        }
    }

    /// What "Show where it goes" lights up now; empty once the selection
    /// has changed since.
    pub fn where_lit(&mut self) -> Vec<ItemId> {
        match &self.where_shown {
            Some((lit, at)) if at.as_slice() == self.canvas.selection.ids() => lit.clone(),
            _ => {
                self.where_shown = None;
                Vec::new()
            }
        }
    }

    /// Shows `lit` (what carries a feed's potential): selected when the
    /// person asked for that, else only lit, so a Delete right after must
    /// not remove every wire on the potential.
    fn show_where(&mut self, lit: Vec<ItemId>, select: bool) {
        if select {
            self.where_shown = None;
            self.canvas.selection.apply(lit, SelectOp::Replace);
        } else {
            self.where_shown = Some((lit, self.canvas.selection.ids().to_vec()));
        }
    }

    /// What the pins show, for the scene dump the QA scenarios read: the radius
    /// in pixels of the ring on the pin under the pointer, and how many pins a
    /// wire in hand can still land on.
    pub fn pin_feedback(&self) -> (Option<f32>, usize) {
        (self.target_ring_px, self.free_pin_count)
    }

    /// The selection as model ids.
    pub fn selection(&self) -> Vec<AnyId> {
        let Some(scene) = &self.scene else {
            return Vec::new();
        };
        self.canvas
            .selection
            .ids()
            .iter()
            .filter_map(|&i| scene.model_id(i))
            .collect()
    }

    /// Picks a wire part as a click on it does (a lesson's "Do it for me").
    pub fn pick_wire_part(&mut self, part: Option<novo_canvas::model::WirePart>) {
        self.wire_part = part;
    }

    /// The wire a click picked a corner or a run of, when one is picked.
    pub fn picked_wire_part(&self) -> Option<WireId> {
        self.wire_part.map(|p| p.wire)
    }

    /// Width and height in mm of the box around the selection.
    pub fn selection_size(&self) -> Option<(f64, f64)> {
        let scene = self.scene.as_ref()?;
        let mut bounds = novo_canvas::Aabb::EMPTY;
        for id in self.selection() {
            let b = scene.scene().item_bounds(item_id(id))?;
            bounds = bounds.union(&b);
        }
        let size = bounds.max - bounds.min;
        (size.x >= 0.0 && size.y >= 0.0).then(|| (f64::from(size.x), f64::from(size.y)))
    }

    /// Selects exactly `ids` (the copy after a duplicate).
    pub fn select_ids(&mut self, ids: &[AnyId]) {
        self.select(ids);
    }

    fn select(&mut self, ids: &[AnyId]) {
        self.canvas.selection.clear();
        self.canvas
            .selection
            .apply(ids.iter().map(|&id| item_id(id)), SelectOp::Replace);
    }

    /// Keeps the page scene in step with the document.
    fn sync(&mut self, document: &Document, page: PageId) {
        let project = document.project();
        // A picked wire run belongs to its page (wire commands act on it): another page ends it.
        if self
            .wire_part
            .is_some_and(|p| project.wire(p.wire).is_none_or(|w| w.page != page))
        {
            self.wire_part = None;
        }
        let stale = match &self.scene {
            Some(s) => s.page() != page || self.revision != Some(project.revision()),
            None => true,
        };
        if stale {
            let fresh = match &self.scene {
                Some(s) => s.page() != page,
                None => self.redraw_page.take() != Some(page),
            };
            if let Some(s) = &self.scene
                && s.page() != page
            {
                self.left_views.insert(s.page(), self.canvas.view());
            }
            match &mut self.scene {
                Some(s) if s.page() == page => s.rebuild(project, &self.art),
                _ => {
                    let mut scene = PageScene::new(project, page, &self.art);
                    scene.set_style(self.style, project, &self.art);
                    self.scene = Some(scene);
                    self.wire_focus = None;
                }
            }
            self.previews.clear();
            if fresh {
                // A page opened by the shell (page list, Page Up / Page
                // Down) or a new document: the tool, its proposals, the
                // selection and the popups all refer to the old page's
                // objects, so none of them carries over.
                self.leave_page();
                let restore = std::mem::take(&mut self.restore_view);
                match self.left_views.get(&page) {
                    Some(&(center, zoom)) if restore => self.canvas.set_view(center, zoom),
                    _ => self.canvas.zoom_to_fit(),
                }
            }
            self.revision = Some(project.revision());
            self.notes_dirty = true;
            self.sheet_dirty = true;
            self.revisions_dirty = true;
            self.underlay_dirty = true;
        }
        if self.underlay_dirty
            && let Some(scene) = &mut self.scene
        {
            scene.set_underlay(self.underlay.as_ref().map(|(_, u)| u.clone()));
            self.underlay_dirty = false;
        }
        if self.revisions_dirty
            && let Some(scene) = &mut self.scene
        {
            scene.set_revisions(project, self.revisions.clone());
            self.revisions_dirty = false;
        }
        if self.sheet_dirty
            && let Some(scene) = &mut self.scene
        {
            scene.set_sheet(project, self.sheet.clone());
            self.sheet_dirty = false;
        }
        if self.notes_dirty
            && let Some(scene) = &mut self.scene
        {
            scene.set_notes(project, self.notes.iter().cloned(), &self.art);
            self.notes_dirty = false;
        }
    }

    fn apply_changes(&mut self, document: &Document) -> ChangeSet {
        let changes = self.editor.take_changes();
        if let Some(scene) = &mut self.scene
            && !changes.is_empty()
        {
            scene.apply(document.project(), &changes, &self.art);
            self.revision = Some(document.project().revision());
        }
        if let Some(ids) = self.editor.take_selection() {
            self.select(&ids);
        }
        changes
    }

    /// Whether the right-click menu of the drawing is showing.
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    fn popup_open(&self) -> bool {
        self.insert.is_some() || self.rename.is_some() || self.menu.is_some()
    }

    /// Draws the page and handles the editing tools. Call once per frame
    /// with the open document and page; edits go through
    /// `Document::transact`, so they share the shell's undo history.
    /// Draws the page and runs the tools. Returns every change the editor
    /// made to `document` this frame, merged, so the shell can record it
    /// (incremental save, autosave) and tell its other views.
    pub fn show(&mut self, ui: &mut egui::Ui, document: &mut Document, page: PageId) -> ChangeSet {
        if document.project().page(page).is_none() {
            self.scene = None;
            self.redraw_page = None;
            return ChangeSet::default();
        }
        self.sync(document, page);
        // A wire was connected since the last frame by a tool that was on then:
        // a short ring where the pointer finished it.
        let wires_now = document.project().wires().count();
        if wires_now > self.wires_seen
            && self.wiring_seen
            && let Some(at) = self.editor.cursor()
        {
            self.connect_flash = Some((model::vec(at), Instant::now()));
        }
        self.wires_seen = wires_now;
        self.wiring_seen = self.editor.wire_step().is_some();
        self.update_preview(document, page);

        // The press that closes a popup only closes it: nothing on the
        // canvas acts on it, through to its release.
        let popup_before = self.popup_open();
        if popup_before && ui.input(|i| i.pointer.any_pressed()) {
            self.swallow = true;
        }
        // The Corners/Lines switch on the wire guide takes its own click: the
        // press must not start or end a wire under it.
        if let Some(pill) = self.guide_pill {
            let over = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| pill.contains(p)));
            if over && !self.guide_pill_down {
                // The canvas covers the whole drawing, so a widget under it
                // never counts as hovered: show the hint by hand once the
                // pointer rests on the switch.
                if ui.input(|i| i.pointer.time_since_last_movement()) > 0.4 {
                    egui::Tooltip::always_open(
                        ui.ctx().clone(),
                        ui.layer_id(),
                        ui.id().with("wire_shape_hint"),
                        egui::PopupAnchor::Pointer,
                    )
                    .show(|ui| {
                        ui.label(
                            "Switch between right-angle corners and straight lines, same as Shift+W.",
                        )
                    });
                } else {
                    ui.ctx().request_repaint_after(Duration::from_millis(450));
                }
            }
            if over && ui.input(|i| i.pointer.any_pressed()) {
                self.swallow = true;
                self.guide_pill_down = true;
            }
            if self.guide_pill_down && ui.input(|i| i.pointer.any_released()) {
                self.guide_pill_down = false;
                if over {
                    // The shell keeps the person's wiring mode in its settings.
                    self.commands.push("wire.mode");
                }
            }
        }
        self.canvas.interaction.select =
            !self.editor.tool_active() && !popup_before && !self.swallow;
        self.canvas.interaction.escape_on_hover = false;
        // The wheel changes the pitch of a row in progress; it does not zoom.
        let row_wheel = self.editor.row_active();
        self.canvas.interaction.zoom = !row_wheel;
        let Some(scene) = &self.scene else {
            return ChangeSet::default();
        };
        let out = self.canvas.show(ui, scene.scene());
        if out.cursor_raw.is_none() {
            self.editor.pointer_left();
        }
        self.band_count = out.band_count;
        if out.fingers {
            // Two fingers move the view: what one of them had begun is put
            // back and nothing else here reads the pointer.
            self.cancel_drags();
            let ctx = ui.ctx().clone();
            self.insert_popup(&ctx);
            self.rename_popup(&ctx, document);
            self.context_menu(&ctx, document);
            let changes = self.apply_changes(document);
            self.status = Some(self.editor.status(document, page));
            return changes;
        }
        let mut on_flag = false;
        // A wire or cable tool owns the click: a problem triangle drawn on a
        // pin ring must not swallow the click that starts or ends a wire.
        if out.response.clicked()
            && !self.editor.tool_active()
            && !out.hovered_marks.is_empty()
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            let keys: Vec<u64> = out
                .hovered_marks
                .iter()
                .filter_map(|&i| self.canvas.marks.list.get(i))
                .map(|m| m.key)
                .filter(|&k| k != 0)
                .collect();
            if !keys.is_empty() {
                self.mark_click = Some((keys, pos));
                on_flag = true;
            }
        }
        let response = out.response.clone();
        let rect = response.rect;
        self.rect = rect;
        if response.clicked() || response.secondary_clicked() || std::mem::take(&mut self.take_keys)
        {
            response.request_focus();
        }
        if self.grab_keys && ui.ctx().memory(|m| m.focused()).is_none() {
            response.request_focus();
            self.grab_keys = false;
        }
        // The arrow keys are the drawing's (terminal strip keys, nudge): egui
        // must not use them to move focus off it, which made Up work once
        // and then go to another widget.
        if response.has_focus() {
            response.ctx.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        // Tab picks the next pin while a wire is in progress: egui
                        // must not also move focus to a menu button, which then took
                        // the Enter that should end the wire.
                        tab: self.editor.is_wiring(),
                        ..Default::default()
                    },
                );
            });
        }
        let zoom = self.canvas.viewport.zoom;
        let reach = |view: &Self, w: Option<Vec2>| {
            let bare = w.is_some_and(|w| {
                let tol = view
                    .canvas
                    .viewport
                    .screen_to_world_len(view.canvas.pick_points());
                // Wires are not in the scene's pick: a press on a wire line is the wire's
                // (a click picks it for the wire commands), not a pin's from further off.
                let on_wire = matches!(
                    crate::geometry::target_at(
                        document.project(),
                        page,
                        point(w),
                        f64::from(view.canvas.pick_points().max(view.pin_radius()) / zoom),
                    ),
                    Some(crate::geometry::Target::Wire(..))
                );
                !on_wire
                    && view
                        .scene
                        .as_ref()
                        .is_some_and(|s| s.scene().pick(w, tol, zoom).is_none())
            });
            let radius = if bare {
                PIN_RADIUS_OFF_SYMBOL * view.canvas.touch_scale()
            } else {
                view.pin_radius()
            };
            // On a short wire the two pins' reach would cover all of it: keep the middle
            // half for the wire (B7-226).
            let short = w.and_then(|w| {
                short_wire_under(
                    document.project(),
                    page,
                    point(w),
                    f64::from(view.canvas.pick_points() / zoom),
                )
            });
            let radius = f64::from(view.canvas.pick_points().max(radius) / zoom);
            short.map_or(radius, |length| radius.min(length / 4.0))
        };
        let tolerance = reach(self, out.cursor_raw);
        // A new press while a drag still runs means its release was lost.
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.drop_lost_drag();
        }
        // A drag from a pin connects (DESIGN.md §4): the pin under the
        // press, not under the pointer once the drag is recognised.
        if response.drag_started_by(egui::PointerButton::Primary)
            && !self.swallow
            && !self.editor.tool_active()
            && let Some(o) = ui.input(|i| i.pointer.press_origin())
        {
            let local = o - rect.min;
            let w = self
                .canvas
                .viewport
                .screen_to_world(Vec2::new(local.x, local.y));
            let tolerance = reach(self, Some(w));
            self.editor.hover(document, page, point(w), tolerance);
            // A drag from a node starts a wire there; a node that is already selected,
            // Alt held, or a press held still for a moment before the drag moves it instead.
            let held = ui.input(|i| {
                i.pointer
                    .press_start_time()
                    .is_some_and(|t| i.time - t >= NODE_HOLD_SECS)
            });
            // Working the drawing, a drag still draws a wire from a pin (a repair), but it
            // does not take hold of a node.
            let node_ok = !self.no_drag_edits
                && self.editor.node_hovered().is_some_and(|j| {
                    !held
                        && !ui.input(|i| i.modifiers.alt)
                        && !self.selection().contains(&AnyId::Junction(j))
                });
            if self.editor.begin_drag_from(node_ok)
                || self
                    .editor
                    .begin_open_end(document, page, point(w), tolerance, true)
            {
                self.canvas.selection.clear();
                // The canvas started a selection band on the same press; a
                // wire drag must not also box-select on release.
                self.canvas.escape();
            }
        }
        // With the wire tool in hand, a press on a pin and a drag to another pin is the two
        // clicks (B7-56): the press starts the wire here and the release below finishes it.
        if response.drag_started_by(egui::PointerButton::Primary)
            && !self.swallow
            && matches!(self.editor.tool(), crate::tool::Tool::Wire(w) if w.start.is_none())
            && let Some(o) = ui.input(|i| i.pointer.press_origin())
        {
            let local = o - rect.min;
            let w = self
                .canvas
                .viewport
                .screen_to_world(Vec2::new(local.x, local.y));
            self.editor.hover(document, page, point(w), tolerance);
            if self.editor.wire_target_is_a_node() {
                self.editor.click(document, page, point(w), tolerance);
                self.tool_drag = Some(o);
                self.canvas.escape();
            }
        }
        // A press and drag with a symbol on the pointer places a row
        // (DESIGN.md §4): the first symbol at the press, the rest as far as
        // the pointer stretches.
        if response.drag_started_by(egui::PointerButton::Primary)
            && !self.swallow
            && !self.popup_open()
            && let Some(o) = ui.input(|i| i.pointer.press_origin())
        {
            let local = o - rect.min;
            let w = self
                .canvas
                .viewport
                .screen_to_world(Vec2::new(local.x, local.y));
            self.editor.hover(document, page, point(w), tolerance);
            if self.editor.begin_row() {
                self.canvas.escape();
            }
        }
        if self.editor.row_active()
            && let Some(w) = out.cursor_raw
        {
            self.editor.row_follow(
                point(w),
                f64::from(ROW_HYSTERESIS_PX / self.canvas.viewport.zoom),
            );
            let (more, less) = ui.input(|i| {
                (
                    i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals),
                    i.key_pressed(Key::Minus),
                )
            });
            let wheel = ui.input(|i| {
                i.events.iter().fold(0.0_f32, |acc, e| match e {
                    egui::Event::MouseWheel { delta, .. } => acc + delta.y,
                    _ => acc,
                })
            });
            if more || wheel > 0.0 {
                self.editor.row_step(1);
            }
            if wheel < 0.0 {
                self.editor.row_step(-1);
            }
            if less {
                self.editor.row_step(-1);
            }
        }
        if self.editor.row_active() && response.drag_stopped_by(egui::PointerButton::Primary) {
            let separate = ui.input(|i| i.modifiers.alt);
            self.editor.end_row_as(document, page, separate);
        }
        // Press on an object, drag: it is selected and moves with the
        // pointer, no M needed (DESIGN.md §4); Esc cancels, release drops.
        if response.drag_started_by(egui::PointerButton::Primary)
            && !self.swallow
            && !self.editor.tool_active()
            && !self.editor.dragging()
            && !self.no_drag_edits
            && let Some(o) = ui.input(|i| i.pointer.press_origin())
            && let Some(scene) = &self.scene
        {
            let local = o - rect.min;
            let w = self
                .canvas
                .viewport
                .screen_to_world(Vec2::new(local.x, local.y));
            let tol = self
                .canvas
                .viewport
                .screen_to_world_len(self.canvas.pick_points());
            if let Some(hit) = scene.scene().pick(w, tol, self.canvas.viewport.zoom)
                && scene.model_id(hit.id).is_some()
            {
                let label_drag = label_drag_at(scene, document, &hit, point(w));
                // Cancel the band the canvas may have begun, then select.
                // A press on a selected object keeps the whole selection.
                let kept = self.canvas.additive || self.canvas.selection.contains(hit.id);
                let mut keep: Vec<ItemId> = if kept {
                    self.canvas.selection.ids().to_vec()
                } else {
                    Vec::new()
                };
                if !keep.contains(&hit.id) {
                    keep.push(hit.id);
                }
                self.canvas.escape();
                self.canvas.selection.apply(keep, SelectOp::Replace);
                self.editor.hover(document, page, point(w), tolerance);
                let selection = self.selection();
                // Only devices and junction dots drag; a wire is selected and
                // nothing else (a moved wire would have to keep the no-overlap
                // rule).
                if label_drag.is_some() {
                    // A press on text moves the text and nothing else.
                    self.label_drag = label_drag;
                } else if matches!(
                    scene.model_id(hit.id),
                    Some(AnyId::Symbol(_) | AnyId::Junction(_))
                ) {
                    let carry = ui.input(|i| i.modifiers.shift) != self.move_carries;
                    self.drag_move = self.editor.begin_move_with(&selection, carry);
                }
            }
        }
        if matches!(self.editor.tool(), crate::tool::Tool::Move(_)) {
            let carry = ui.input(|i| i.modifiers.shift) != self.move_carries;
            self.editor.set_move_carry(carry);
        }
        if let Some(w) = out.cursor_raw {
            self.editor.hover(document, page, point(w), tolerance);
            self.editor
                .follow_pointer(point(w), f64::from(HOLD_PX / zoom));
        }
        if response.drag_stopped_by(egui::PointerButton::Primary)
            && let Some(from) = self.tool_drag.take()
            && self.editor.line_in_progress()
        {
            let to = ui.input(|i| i.pointer.interact_pos());
            let moved = to.is_some_and(|to| to.distance(from) > 6.0);
            match out.cursor_raw {
                // Released on the press point (a slow click): the wire stays started, as after
                // the first of two clicks.
                _ if !moved => {}
                // Released outside the canvas: the wire does not hang on the pointer.
                _ if !to.is_some_and(|to| rect.contains(to)) => {
                    self.editor.cancel_step();
                }
                Some(w) => {
                    self.editor.click(document, page, point(w), tolerance);
                }
                None => {
                    self.editor.cancel_step();
                }
            }
        }
        if self.editor.dragging() && response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(w) = out.cursor_raw {
                self.editor.click(document, page, point(w), tolerance);
            } else {
                // Released over the status bar, a dock or outside the window: the wire
                // is dropped, not left rubber-banding.
                self.editor.leave_tool();
            }
        }
        if let Some(drag) = &mut self.label_drag {
            if let Some(w) = out.cursor_raw {
                drag.to = point(w);
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                let delta = self.editor.label_delta(drag.from, drag.to);
                let source = drag.source.clone();
                self.label_drag = None;
                if let LabelSource::Note(symbol) = source {
                    // The note's offset comes from where it is drawn now.
                    let by = Vec2::new(delta.x as f32, delta.y as f32);
                    let offset = self
                        .scene
                        .as_ref()
                        .and_then(|s| s.note_offset_after(symbol, by));
                    if let Some(o) = offset.filter(|_| delta != Point::ZERO) {
                        let o = Point::new(f64::from(o.x), f64::from(o.y));
                        self.editor.set_note_offset(document, symbol, Some(o));
                    }
                } else {
                    self.editor.move_label(document, page, &source, delta);
                }
            }
        }
        if self.drag_move
            && let Some(w) = out.cursor_raw
        {
            let over = self.model_at(w);
            let selection = self.selection();
            self.editor.hint_link(document.project(), &selection, over);
        }
        if self.drag_move && response.drag_stopped_by(egui::PointerButton::Primary) {
            self.drag_move = false;
            if matches!(self.editor.tool(), crate::tool::Tool::Move(_))
                && let Some(w) = out.cursor_raw
            {
                // A contact dropped on a coil links to it; anything else
                // is an ordinary drop.
                let target = self.model_at(w);
                let selection = self.selection();
                let linked = target.is_some_and(|t| self.editor.drop_link(document, &selection, t));
                if !linked {
                    self.editor.click(document, page, point(w), tolerance);
                }
            }
        }
        // Clicks drive the active tool; with none, the canvas selects (and
        // the editor drops unaccepted proposals).
        // A double click while a wire is in progress ends it where the
        // first click put the last corner, instead of clicking again.
        let wiring = matches!(
            self.editor.tool(),
            crate::tool::Tool::Wire(w) if w.start.is_some()
        );
        // A click on a tag or other text beside a pin is on the text: it
        // selects (and a second click renames) instead of starting a wire on
        // the pin that is within reach of it.
        let on_text = matches!(self.editor.tool(), crate::tool::Tool::Select)
            && out
                .hit
                .as_ref()
                .zip(self.scene.as_ref())
                .is_some_and(|(hit, scene)| {
                    hit.label.is_some() && scene.label_hit(document.project(), hit).is_some()
                });
        // Shift or Ctrl with the select tool is "add to the selection" (or
        // toggle): it never starts a wire on a pin under the pointer, such as
        // the end of a wire running through a symbol.
        let selecting_more = matches!(self.editor.tool(), crate::tool::Tool::Select)
            && (self.canvas.additive
                || ui.input(|i| {
                    let held = novo_canvas::selection::click_modifiers(i);
                    held.shift || held.command
                }));
        if wiring && !self.swallow && response.double_clicked_by(egui::PointerButton::Primary) {
            let selection = self.selection();
            self.editor.key(document, EditorKey::FinishOpen, &selection);
        } else if !wiring
            && !self.swallow
            && matches!(self.editor.tool(), crate::tool::Tool::Wire(_))
            && response.double_clicked_by(egui::PointerButton::Primary)
        {
            let selection = self.selection();
            self.editor.key(document, EditorKey::StartFree, &selection);
        } else if !self.swallow
            && !self.probing
            && !self.popup_open()
            && matches!(self.editor.tool(), crate::tool::Tool::Select)
            && response.double_clicked_by(egui::PointerButton::Primary)
            && out.cursor_raw.is_some_and(|w| {
                self.editor.hover(document, page, point(w), tolerance);
                self.editor.begin_wire_at_node()
            })
        {
            // A double click on a node starts a wire from it.
            self.canvas.selection.clear();
        } else if !self.swallow
            && !self.popup_open()
            && matches!(self.editor.tool(), crate::tool::Tool::Select)
            && out.hit.is_none()
            && !self.wire_under(document, out.cursor_raw)
            && response.double_clicked_by(egui::PointerButton::Primary)
        {
            // A double click on bare grid starts a wire there, without the
            // wire tool; text, devices and wires keep their own double click.
            self.editor.begin_implicit_wire();
            let selection = self.selection();
            if !self.editor.key(document, EditorKey::StartFree, &selection) {
                self.editor.leave_tool();
            }
        } else if response.clicked_by(egui::PointerButton::Primary)
            && !self.swallow
            && self.meter_wanted
            && matches!(self.editor.tool(), crate::tool::Tool::Select)
            && self.editor.pin_hovered()
            && let Some(at) = out.cursor_raw
        {
            self.refusal = Some(RefusalMark {
                at,
                reason: METER_FIRST.to_string(),
                since: Instant::now(),
                clash: None,
            });
        } else if response.clicked_by(egui::PointerButton::Primary)
            && !self.swallow
            && !on_flag
            && !on_text
            && !selecting_more
            && !(self.probing
                && matches!(self.editor.tool(), crate::tool::Tool::Select)
                && self.editor.pin_hovered())
            && let Some(w) = out.cursor_raw
        {
            let clicked = self.editor.click(document, page, point(w), tolerance);
            self.refusal = match (clicked, self.editor.notice()) {
                (crate::tool::Clicked::Refused, Some(reason)) if !reason.is_empty() => {
                    Some(RefusalMark {
                        at: w,
                        reason: reason.to_string(),
                        since: Instant::now(),
                        clash: self.editor.notice_clash().cloned(),
                    })
                }
                _ => None,
            };
        }
        if let Some(fix) = self.paint_refusal(ui) {
            self.refusal = None;
            match fix {
                ClashFix::Merge { from, into } => {
                    self.editor.merge_potentials(document, from, into);
                }
                ClashFix::Show(id) => self.select_ids(&[id]),
            }
        }
        self.paint_snap_label(ui);
        self.paint_connect_flash(ui);
        self.paint_wire_guide(ui);
        // Pin under the pointer: the connect cursor.
        if !self.editor.tool_active() && self.editor.pin_hovered() && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        self.part_drag_step(document, &out, &response, ui);
        // The button is up and no release was handled: the drag is lost.
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drop_lost_drag();
        }
        let wire_tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_points());
        self.wire_parts(document, page, &out, &response);

        // Keys, only while the drawing has the keyboard.
        let ctx = ui.ctx().clone();
        let focus_elsewhere = ctx
            .memory(|m| m.focused())
            .is_some_and(|id| id != response.id);
        let keyboard =
            !focus_elsewhere && !self.popup_open() && (response.has_focus() || response.hovered());
        // Esc leaves the wire tool also from the lesson card: a click there takes the pointer and
        // the focus off the drawing, and the card itself says "Press Esc to leave the wire tool".
        if !keyboard
            && !focus_elsewhere
            && !self.yield_escape
            && !self.popup_open()
            && !egui::Popup::is_any_open(&ctx)
            && !ctx.text_edit_focused()
            && self.editor.wire_step().is_some()
            && ctx.input_mut(|i| input::consume_plain_key(i, Key::Escape))
        {
            self.canvas.escape_with(Some(&mut Ladder(&mut self.editor)));
        }
        if keyboard {
            self.handle_keys(&ctx, document, page, &out, rect);
        }

        // Double click on a cross reference follows it: a row of a coil's
        // contact table jumps to that contact, a contact's reference to its
        // coil. The first click of the pair has selected the symbol.
        let mut followed = false;
        if response.double_clicked_by(egui::PointerButton::Primary)
            && !self.editor.tool_active()
            && !self.popup_open()
            && let (Some(at), Some(scene)) = (out.cursor_raw, &self.scene)
        {
            let row = scene.note_row_at(at);
            let note = out
                .hit
                .as_ref()
                .and_then(|hit| {
                    Some((
                        scene.model_id(hit.id)?,
                        scene.label_hit(document.project(), hit)?,
                    ))
                })
                .filter(|(_, l)| l.kind == LabelKind::Note)
                .and_then(|(id, _)| match id {
                    AnyId::Symbol(s) => Some(s),
                    _ => None,
                });
            if let Some((from, to)) = row {
                self.note_jump = Some(NoteJump { from, to: Some(to) });
                followed = true;
            } else if let Some(from) = note {
                self.note_jump = Some(NoteJump { from, to: None });
                followed = true;
            }
        }

        // Double click on text renames it: a device tag in place, a wire
        // number in place. Other text and bare devices fall through.
        let release = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } => Some(*pos),
                _ => None,
            })
        });
        let now = ctx.input(|i| i.time);
        if response.clicked_by(egui::PointerButton::Primary) {
            self.picked_part = out
                .hit
                .as_ref()
                .zip(self.scene.as_ref())
                .and_then(|(hit, scene)| scene.label_hit(document.project(), hit))
                .filter(|l| l.kind == LabelKind::PartNumber)
                .and_then(|l| match l.owner {
                    AnyId::Symbol(s) => Some(s),
                    _ => None,
                });
        }
        let mut double = response.double_clicked_by(egui::PointerButton::Primary);
        if double {
            self.text_click = None;
        } else if response.clicked_by(egui::PointerButton::Primary) {
            self.text_click = on_text.then(|| (now, release.unwrap_or(rect.center())));
        } else if let (Some((at, pos)), Some(up)) = (self.text_click, release)
            && response.hovered()
            && now - at < 0.6
            && pos.distance(up) < 6.0
        {
            // The second press of the pair never reached the canvas.
            double = true;
            self.text_click = None;
        }
        if double
            && !followed
            && !self.editor.tool_active()
            && !self.popup_open()
            && let (Some(hit), Some(scene)) = (&out.hit, &self.scene)
            && let Some(label) = scene.label_hit(document.project(), hit)
        {
            let anchor = ctx.pointer_latest_pos().unwrap_or(rect.center());
            let start = match (label.kind, label.owner) {
                (LabelKind::DeviceTag | LabelKind::StripTag, owner) => {
                    device_of(document.project(), owner)
                        .and_then(|d| document.project().device(d))
                        .map(|d| (RenameTarget::Device(d.id), d.tag.to_string()))
                }
                (
                    LabelKind::TerminalName | LabelKind::InterruptionName | LabelKind::Potential,
                    AnyId::Symbol(s),
                ) => document
                    .project()
                    .symbol(s)
                    .and_then(|sym| model::symbol_text(document.project(), sym))
                    .map(|text| (RenameTarget::Label(s), text)),
                (LabelKind::Literal, _) => label.text.and_then(|t| {
                    free_text(document.project(), t).map(|words| (RenameTarget::Note(t), words))
                }),
                (LabelKind::WireNumber, AnyId::Wire(w)) => document.project().wire(w).map(|w| {
                    (
                        RenameTarget::Wire(w.id),
                        w.number.clone().unwrap_or_default(),
                    )
                }),
                _ => None,
            };
            if let Some((target, text)) = start {
                self.rename = Some(RenameBox {
                    target,
                    text,
                    anchor,
                    error: None,
                    focus: true,
                });
            }
        }

        // The click of the text tool: ask for the words where it landed.
        if let Some(at) = self.editor.take_text_request() {
            let anchor = ctx.pointer_latest_pos().unwrap_or(rect.center());
            self.rename = Some(RenameBox {
                target: RenameTarget::NewNote(page, at),
                text: String::new(),
                anchor,
                error: None,
                focus: true,
            });
        }

        // Double click on a device with nothing in hand opens its
        // properties, the cursor in the tag (DESIGN.md §4); the first click
        // of the pair has selected it. The shell owns the properties.
        if response.double_clicked_by(egui::PointerButton::Primary)
            && !followed
            && !self.editor.tool_active()
            && !self.popup_open()
            && let (Some(hovered), Some(scene)) = (out.hovered, &self.scene)
            && let Some(id) = scene.model_id(hovered)
            && device_of(document.project(), id).is_some()
        {
            self.commands.push("edit.properties");
        }

        // Right click with a wire or cable under way takes the step back, as
        // Esc does, instead of opening the menu.
        if out.context_click.is_some() && !self.popup_open() && self.editor.line_in_progress() {
            self.editor.cancel_step();
        } else if out.context_click.is_some() {
            // Right click: select what is under the pointer, then the menu.
            if let (Some(hovered), Some(scene)) = (out.hovered, &self.scene)
                && !self.canvas.selection.contains(hovered)
                && scene.model_id(hovered).is_some()
            {
                self.canvas.selection.apply([hovered], SelectOp::Replace);
            } else if out.hovered.is_none()
                && let (Some(w), Some(scene)) = (out.cursor_raw, &self.scene)
                && let Some(part) = scene.wire_part_at(document.project(), w, wire_tol)
                && !self.canvas.selection.contains(item_id(part.wire))
            {
                // A wire is not picked by its line; the menu still acts on
                // the whole wire under the pointer.
                self.canvas
                    .selection
                    .apply([item_id(part.wire)], SelectOp::Replace);
                self.wire_part = None;
            }
            let selection = self.selection();
            // The project rule decides whether a terminal named PE or N
            // offers its potential.
            self.editor.supply_names = document
                .project()
                .info()
                .rules
                .potentials
                .from_terminal_names;
            let potentials = self.editor.potential_menu(document, &selection);
            let device = selection
                .iter()
                .find_map(|&id| device_of(document.project(), id));
            let terminals = selection
                .iter()
                .filter(|&&id| match id {
                    AnyId::Symbol(s) => document
                        .project()
                        .symbol(s)
                        .is_some_and(|s| matches!(s.role, SymbolRole::Terminal { .. })),
                    _ => false,
                })
                .count();
            let interruptions = selection
                .iter()
                .filter(|&&id| match id {
                    AnyId::Symbol(s) => document
                        .project()
                        .symbol(s)
                        .is_some_and(|s| matches!(s.role, SymbolRole::Interruption { .. })),
                    _ => false,
                })
                .count();
            let interruption = selection.iter().find_map(|&id| match id {
                AnyId::Symbol(s)
                    if document
                        .project()
                        .symbol(s)
                        .is_some_and(|s| matches!(s.role, SymbolRole::Interruption { .. })) =>
                {
                    Some(s)
                }
                _ => None,
            });
            // A feed's name is renamed the same way (F2).
            let interruption = interruption.or_else(|| {
                selection.iter().find_map(|&id| match id {
                    AnyId::Symbol(s)
                        if document.project().symbol(s).is_some_and(|s| {
                            matches!(s.role, SymbolRole::PotentialFeed { .. })
                        }) =>
                    {
                        Some(s)
                    }
                    _ => None,
                })
            });
            let wires: Vec<novo_core::WireId> = selection
                .iter()
                .filter_map(|&id| match id {
                    AnyId::Wire(w) => Some(w),
                    _ => None,
                })
                .collect();
            let selected_symbols: Vec<novo_core::SymbolId> = selection
                .iter()
                .filter_map(|&id| match id {
                    AnyId::Symbol(s) => Some(s),
                    _ => None,
                })
                .collect();
            let symbols = selected_symbols.len();
            let xref = match selected_symbols.as_slice() {
                [only] => {
                    let index = novo_xref::XrefIndex::build(
                        document.project(),
                        self.editor.catalog.library(),
                    );
                    novo_xref::XrefAction::for_symbol(document.project(), &index, *only)
                }
                _ => Vec::new(),
            };
            let anchor = ctx.pointer_latest_pos().unwrap_or(rect.center());
            self.menu_world = out
                .cursor_raw
                .map(|w| novo_core::Point::new(f64::from(w.x), f64::from(w.y)));
            self.menu = Some(ContextMenu {
                anchor,
                empty: selection.is_empty(),
                potentials,
                wire_override: potential_menu::wire_override_menu(document.project(), &selection),
                new_potential: String::new(),
                feed: potential_menu::feed_menu(document.project(), &selection),
                pe: potential_menu::pe_menu(document.project(), &selection),
                device,
                connect: self.editor.pin_under_pointer(),
                terminals,
                interruptions,
                interruption,
                wires,
                symbols,
                xref,
                page,
                opened: true,
                size: egui::Vec2::ZERO,
                #[cfg(test)]
                chip_rects: Vec::new(),
            });
        }

        self.insert_popup(&ctx);
        self.rename_popup(&ctx, document);
        self.context_menu(&ctx, document);

        if self.swallow && !self.popup_open() && ctx.input(|i| !i.pointer.any_down()) {
            self.swallow = false;
        }
        let changes = self.apply_changes(document);
        self.status = Some(self.editor.status(document, page));
        changes
    }
}
