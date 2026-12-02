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
/// A pin wins over the symbol body within this many screen points.
const PIN_RADIUS: f32 = 10.0;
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
    revision: Option<u64>,
    previews: Vec<ItemId>,
    insert: Option<InsertSearch>,
    rename: Option<RenameBox>,
    menu: Option<ContextMenu>,
    status: Option<String>,
    /// A page the view wants the shell to open (Page Up / Page Down, a new
    /// page).
    goto: Option<PageId>,
    /// Commands the context menu asked the shell to run, by workflow id.
    commands: Vec<&'static str>,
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
    /// Reduce motion: the refusal mark then appears and goes without fading.
    pub reduce_motion: bool,
}

/// How long the mark of a refused click stays.
const REFUSAL_SHOWN: Duration = Duration::from_millis(2500);
/// The last part of that time over which the mark fades out.
const REFUSAL_FADE: Duration = Duration::from_millis(150);

/// Where a click was refused, why, and when.
struct RefusalMark {
    at: Vec2,
    reason: String,
    since: Instant,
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

fn part_kind(kind: WirePartKind) -> crate::edit::PartKind {
    match kind {
        WirePartKind::Corner(i) => crate::edit::PartKind::Corner(i),
        WirePartKind::Segment(k) => crate::edit::PartKind::Segment(k),
    }
}

/// Whether the wire still has the corner or run `part` names.
fn part_exists(project: &novo_core::Project, part: WirePart) -> bool {
    project.wire(part.wire).is_some_and(|w| match part.kind {
        WirePartKind::Corner(i) => i < w.route.len(),
        WirePartKind::Segment(k) => k <= w.route.len(),
    })
}

/// The label a press at `at` picked up, when it is text that can move on its
/// own: a text record, or text the canvas draws for a tag or wire number.
fn label_drag_at(
    scene: &PageScene,
    document: &Document,
    hit: &novo_canvas::scene::Hit,
    at: Point,
) -> Option<LabelDrag> {
    let project = document.project();
    let found = scene.label_hit(project, hit)?;
    if found.kind == LabelKind::Fixed {
        return None;
    }
    let label = scene.scene().get(hit.id)?.labels.get(hit.label?)?.clone();
    let source = match found.text {
        _ if found.kind == LabelKind::Note => match found.owner {
            AnyId::Symbol(s) => LabelSource::Note(s),
            _ => return None,
        },
        Some(text) => LabelSource::Record(text),
        None => LabelSource::Drawn {
            owner: found.owner,
            content: match found.owner {
                AnyId::Wire(_) => TextContent::WireNumber,
                _ => TextContent::DeviceTag,
            },
            at: point(label.pos),
            anchor: model::text_anchor(label.anchor),
        },
    };
    Some(LabelDrag {
        source,
        label,
        from: at,
        to: at,
    })
}

/// The words of a free text (not a label of something else), for editing.
fn free_text(project: &novo_core::Project, text: novo_core::TextId) -> Option<String> {
    let t = project.text(text)?;
    match (&t.content, t.attached_to) {
        (TextContent::Literal { text }, None) => Some(text.clone()),
        _ => None,
    }
}

fn point(v: Vec2) -> Point {
    Point::new(f64::from(v.x), f64::from(v.y))
}

impl SchematicView {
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
            revision: None,
            previews: Vec::new(),
            insert: None,
            rename: None,
            menu: None,
            status: None,
            goto: None,
            commands: Vec::new(),
            note_jump: None,
            menu_world: None,
            shortcuts: HashMap::new(),
            band_count: None,
            mark_click: None,
            move_carries: true,
            yield_escape: false,
            swallow: false,
            guide_pill: None,
            guide_pill_down: false,
            drag_move: false,
            wire_part: None,
            part_drag: None,
            wire_focus: None,
            label_drag: None,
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

    /// Draws symbols from the catalog's library again, after the catalog
    /// was replaced (a symbol folder was chosen).
    pub fn refresh_art(&mut self) {
        self.art = LibraryArt::new(self.editor.catalog.library(), self.style.symbol);
        // The scene already drawn used the old art (a placeholder for a symbol
        // the library did not have yet); draw it again on the next frame.
        self.scene = None;
        self.revision = None;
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
        self.scene = None;
        self.revision = None;
    }

    /// The page the user asked to open (Page Up / Page Down, "New page").
    /// The shell opens it and passes it to the next [`show`](Self::show).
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
            .screen_to_world_len(self.canvas.pick_tolerance);
        let hit = scene.scene().pick(w, tol, self.canvas.viewport.zoom)?;
        scene.model_id(hit.id)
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
        let stale = match &self.scene {
            Some(s) => s.page() != page || self.revision != Some(project.revision()),
            None => true,
        };
        if stale {
            let fresh = self.scene.as_ref().is_none_or(|s| s.page() != page);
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
                self.canvas.zoom_to_fit();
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

    /// Draws the tool preview into the page scene, replacing last frame's.
    fn update_preview(&mut self, document: &Document, page: PageId) {
        let Some(scene) = &mut self.scene else {
            return;
        };
        let layer = scene.layers().symbols;
        for id in self.previews.drain(..) {
            scene.scene_mut().remove(id);
        }
        let preview = self.editor.preview(document, page);
        self.free_pin_count = preview.free_pins.len();
        self.snap_label = match (&preview.target, &preview.target_label) {
            (Some(at), Some(text)) if matches!(self.editor.tool(), crate::tool::Tool::Wire(_)) => {
                Some((*at, text.clone()))
            }
            _ => None,
        };
        let ghost_color = opacity(self.canvas.style.hover.color, GHOST_ALPHA);
        let ghost = Stroke::world(0.35, ghost_color);
        let mut items: Vec<Item> = Vec::new();
        for sym in &preview.symbols {
            let local = self
                .art
                .artwork(sym)
                .unwrap_or_else(|| PlaceholderArt::draw(sym, ghost));
            let place = model::placement(&sym.placement);
            let mut item = Item::new(layer).unselectable();
            item.primitives = local
                .iter()
                .map(|p| {
                    let mut p = p.transformed(&place);
                    p.stroke = p.stroke.map(|s| Stroke {
                        color: ghost_color,
                        ..s
                    });
                    p.fill = p.fill.map(|_| ghost_color);
                    p
                })
                .collect();
            items.push(item);
        }
        if let Some(drag) = &self.part_drag
            && let Some(w) = document.project().wire(drag.part.wire)
            && let (Some(a), Some(b)) = (
                document.project().endpoint_position(w.from),
                document.project().endpoint_position(w.to),
            )
        {
            let kind = part_kind(drag.part.kind);
            let delta = self
                .editor
                .part_delta(document, drag.part.wire, kind, drag.from, drag.to);
            let mut pts = vec![a];
            pts.extend(
                self.editor
                    .moved_route(document, drag.part.wire, kind, delta)
                    .unwrap_or_default(),
            );
            pts.push(b);
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::polyline(pts.iter().map(|p| model::vec(*p)), false),
                ghost,
            )));
        }
        if let Some(drag) = &self.label_drag {
            let d = self.editor.label_delta(drag.from, drag.to);
            let mut label = drag.label.clone();
            label.pos += Vec2::new(d.x as f32, d.y as f32);
            label.color = ghost_color;
            items.push(
                Item::new(scene.layers().texts)
                    .unselectable()
                    .with_label(label),
            );
        }
        for path in preview.paths.iter().filter(|p| p.len() >= 2) {
            let pts = path.iter().map(|p| model::vec(*p));
            items.push(
                Item::new(layer)
                    .unselectable()
                    .with(Primitive::stroked(Shape::polyline(pts, false), ghost)),
            );
        }
        if preview.wire.len() >= 2 {
            let pts = preview.wire.iter().map(|p| model::vec(*p));
            items.push(
                Item::new(layer)
                    .unselectable()
                    .with(Primitive::stroked(Shape::polyline(pts, false), ghost)),
            );
        }
        if let Some(piece) = &preview.piece {
            // The corner or T the next click places: its arms as short
            // stubs and a handle dot, so the pointer shows what R flips.
            let at = model::vec(piece.at);
            for d in &piece.arms {
                let v = d.vector();
                let end = model::vec(Point::new(piece.at.x + v.x * 3.0, piece.at.y + v.y * 3.0));
                items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                    Shape::polyline([at, end], false),
                    Stroke::screen(3.0, self.canvas.style.hover.color),
                )));
            }
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::circle(at, 0.8),
                Stroke::screen(2.0, self.canvas.style.hover.color),
            )));
        }
        if let Some((lo, hi)) = preview.refused {
            // The row stopped before this position: another device is in
            // the way. A red box with a cross where the next symbol would be.
            let red = Stroke::screen(2.0, self.canvas.style.error);
            let (a, b) = (model::vec(lo), model::vec(hi));
            let (c, d) = (Vec2::new(a.x, b.y), Vec2::new(b.x, a.y));
            for shape in [
                Shape::polyline([a, d, b, c, a], false),
                Shape::polyline([a, b], false),
                Shape::polyline([c, d], false),
            ] {
                items.push(
                    Item::new(layer)
                        .unselectable()
                        .with(Primitive::stroked(shape, red)),
                );
            }
        }
        if !preview.proposals.is_empty() {
            let zoom = self.canvas.viewport.zoom;
            items.push(proposal_item(
                layer,
                &preview.proposals,
                preview.current,
                zoom,
                self.canvas.style.proposal,
            ));
        }
        for at in &preview.free_pins {
            // A ring on every pin that can still take a wire.
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::circle(model::vec(*at), 0.9),
                Stroke::screen(1.5, opacity(self.canvas.style.hover.color, 140)),
            )));
        }
        if let Some(t) = preview.target {
            items.push(Item::new(layer).unselectable().with(Primitive::stroked(
                Shape::circle(model::vec(t), 1.2),
                Stroke::screen(2.0, self.canvas.style.hover.color),
            )));
        }
        for (i, item) in items.into_iter().enumerate() {
            let id = ItemId(PREVIEW_BASE - i as u64);
            scene.scene_mut().insert(id, item);
            self.previews.push(id);
        }
    }

    /// What the wire tool would connect to, in small text beside the snap
    /// ring. Shown at once and gone when the pointer leaves: no animation.
    fn paint_snap_label(&self, ui: &egui::Ui) {
        let Some((at, text)) = &self.snap_label else {
            return;
        };
        let s = self.canvas.viewport.world_to_screen(model::vec(*at));
        let pos = self.rect.min + egui::vec2(s.x, s.y) + egui::vec2(10.0, -22.0);
        let painter = ui.painter_at(self.rect);
        let visuals = ui.visuals();
        let galley = painter.layout_no_wrap(
            text.clone(),
            egui::FontId::proportional(12.0),
            visuals.text_color(),
        );
        let pad = egui::vec2(5.0, 2.0);
        let size = galley.size() + pad * 2.0;
        let x = pos
            .x
            .min(self.rect.right() - size.x - 4.0)
            .max(self.rect.left() + 4.0);
        let y = pos
            .y
            .min(self.rect.bottom() - size.y - 4.0)
            .max(self.rect.top() + 4.0);
        let frame = egui::Rect::from_min_size(egui::pos2(x, y), size);
        let [r, g, b, _] = self.canvas.style.hover.color.0;
        painter.rect(
            frame,
            3.0,
            visuals.window_fill,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(r, g, b)),
            egui::StrokeKind::Inside,
        );
        painter.galley(frame.min + pad, galley, visuals.text_color());
    }

    /// The three steps of a wire in words, over the top of the drawing while
    /// the wire tool is on, with the step the person is at lit. The keys
    /// stay in the status bar; this says what to do.
    fn paint_wire_guide(&mut self, ui: &egui::Ui) {
        let Some(step) = self.editor.wire_step() else {
            self.guide_pill = None;
            return;
        };
        let (current, other) = match self.editor.wire_mode() {
            crate::tool::WiringMode::Corners => ("Corners", "Lines"),
            crate::tool::WiringMode::Lines => ("Lines", "Corners"),
        };
        let pins = match self.free_pin_count {
            0 => "no free pins".to_owned(),
            1 => "1 free pin (ringed)".to_owned(),
            n => format!("{n} free pins (ringed)"),
        };
        let steps = [
            "1  Click a pin to start".to_owned(),
            "2  Click empty space to turn".to_owned(),
            "3  Click a pin to finish".to_owned(),
            pins,
            format!("Shape: {current} · click for {other}"),
        ];
        let painter = ui.painter_at(self.rect);
        let visuals = ui.visuals();
        let [r, g, b, _] = self.canvas.style.hover.color.0;
        let accent = egui::Color32::from_rgb(r, g, b);
        let font = egui::FontId::proportional(13.0);
        let galleys: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let color = if i == step {
                    accent
                } else {
                    visuals.weak_text_color()
                };
                // The step you are at is marked with an arrow, not only lit.
                let text = if i == step {
                    format!("→ {t}")
                } else {
                    t.clone()
                };
                painter.layout_no_wrap(text, font.clone(), color)
            })
            .collect();
        let gap = 18.0;
        let pad = egui::vec2(12.0, 6.0);
        let width: f32 =
            galleys.iter().map(|g| g.size().x).sum::<f32>() + gap * (galleys.len() as f32 - 1.0);
        let height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max);
        let size = egui::vec2(width, height) + pad * 2.0;
        let frame = egui::Rect::from_min_size(
            egui::pos2(
                self.rect.center().x - size.x / 2.0,
                self.rect.bottom() - size.y - 12.0,
            ),
            size,
        );
        painter.rect(
            frame,
            6.0,
            visuals.window_fill,
            egui::Stroke::new(1.0, visuals.window_stroke.color),
            egui::StrokeKind::Inside,
        );
        let mut x = frame.left() + pad.x;
        let last = galleys.len() - 1;
        for (i, g) in galleys.into_iter().enumerate() {
            let w = g.size().x;
            if i == last {
                // The switch: a framed word, so it reads as a button.
                let pill = egui::Rect::from_min_size(
                    egui::pos2(x - 6.0, frame.top() + 3.0),
                    egui::vec2(w + 12.0, frame.height() - 6.0),
                );
                let over = ui
                    .input(|i| i.pointer.hover_pos())
                    .is_some_and(|p| pill.contains(p));
                painter.rect(
                    pill,
                    4.0,
                    if over {
                        visuals.widgets.hovered.weak_bg_fill
                    } else {
                        egui::Color32::TRANSPARENT
                    },
                    egui::Stroke::new(1.0, accent),
                    egui::StrokeKind::Inside,
                );
                if over {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                self.guide_pill = Some(pill);
                painter.galley(egui::pos2(x, frame.top() + pad.y), g, visuals.text_color());
                break;
            }
            painter.galley(egui::pos2(x, frame.top() + pad.y), g, visuals.text_color());
            x += w + gap;
        }
    }

    /// A thin cross where the last click was refused and the reason beside
    /// it. Quiet on purpose: no motion, and gone after a moment or at the
    /// next click.
    fn paint_refusal(&mut self, ui: &egui::Ui) {
        let Some(mark) = &self.refusal else {
            return;
        };
        let age = mark.since.elapsed();
        let alpha = refusal_alpha(age, self.reduce_motion);
        if alpha <= 0.0 {
            self.refusal = None;
            return;
        }
        let s = self.canvas.viewport.world_to_screen(mark.at);
        let at = self.rect.min + egui::vec2(s.x, s.y);
        let painter = ui.painter_at(self.rect);
        let [r, g, b, _] = self.canvas.style.warning.0;
        let tint = egui::Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0) as u8);
        let stroke = egui::Stroke::new(1.5, tint);
        let h = 5.0;
        painter.line_segment([at + egui::vec2(-h, -h), at + egui::vec2(h, h)], stroke);
        painter.line_segment([at + egui::vec2(-h, h), at + egui::vec2(h, -h)], stroke);
        let mut text: String = mark.reason.chars().take(90).collect();
        if mark.reason.chars().count() > 90 {
            text.push('…');
        }
        let visuals = ui.visuals();
        let fade = |c: egui::Color32| c.gamma_multiply(alpha);
        let galley = painter.layout_no_wrap(
            text,
            egui::FontId::proportional(12.5),
            fade(visuals.text_color()),
        );
        let pad = egui::vec2(6.0, 3.0);
        let mut pos = at + egui::vec2(10.0, 8.0);
        // Keep the whole note inside the drawing.
        let size = galley.size() + pad * 2.0;
        pos.x = pos
            .x
            .min(self.rect.right() - size.x - 4.0)
            .max(self.rect.left() + 4.0);
        pos.y = pos
            .y
            .min(self.rect.bottom() - size.y - 4.0)
            .max(self.rect.top() + 4.0);
        let frame = egui::Rect::from_min_size(pos, size);
        painter.rect(
            frame,
            3.0,
            fade(visuals.window_fill),
            egui::Stroke::new(1.0, tint),
            egui::StrokeKind::Inside,
        );
        painter.galley(pos + pad, galley, visuals.text_color());
        // Repaint only when something changes: at the fade, then at the end.
        let fade_at = REFUSAL_SHOWN - REFUSAL_FADE;
        let wait = if self.reduce_motion {
            REFUSAL_SHOWN - age
        } else if age < fade_at {
            fade_at - age
        } else {
            Duration::from_millis(16)
        };
        ui.ctx()
            .request_repaint_after(wait.max(Duration::from_millis(1)));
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
            return ChangeSet::default();
        }
        self.sync(document, page);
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
        self.band_count = out.band_count;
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
        if response.clicked() || response.secondary_clicked() {
            response.request_focus();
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
                        ..Default::default()
                    },
                );
            });
        }
        let zoom = self.canvas.viewport.zoom;
        let tolerance = f64::from(self.canvas.pick_tolerance.max(PIN_RADIUS) / zoom);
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
            self.editor.hover(document, page, point(w), tolerance);
            if self.editor.begin_drag()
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
            self.editor.end_row(document, page);
        }
        // Press on an object, drag: it is selected and moves with the
        // pointer, no M needed (DESIGN.md §4); Esc cancels, release drops.
        if response.drag_started_by(egui::PointerButton::Primary)
            && !self.swallow
            && !self.editor.tool_active()
            && !self.editor.dragging()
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
                .screen_to_world_len(self.canvas.pick_tolerance);
            if let Some(hit) = scene.scene().pick(w, tol, self.canvas.viewport.zoom)
                && scene.model_id(hit.id).is_some()
            {
                let label_drag = label_drag_at(scene, document, &hit, point(w));
                // Cancel the band the canvas may have begun, then select.
                // A press on a selected object keeps the whole selection.
                let keep: Vec<ItemId> = if self.canvas.selection.contains(hit.id) {
                    self.canvas.selection.ids().to_vec()
                } else {
                    vec![hit.id]
                };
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
            && !on_flag
            && !on_text
            && let Some(w) = out.cursor_raw
        {
            let clicked = self.editor.click(document, page, point(w), tolerance);
            self.refusal = match (clicked, self.editor.notice()) {
                (crate::tool::Clicked::Refused, Some(reason)) if !reason.is_empty() => {
                    Some(RefusalMark {
                        at: w,
                        reason: reason.to_string(),
                        since: Instant::now(),
                    })
                }
                _ => None,
            };
        }
        self.paint_refusal(ui);
        self.paint_snap_label(ui);
        self.paint_wire_guide(ui);
        // Pin under the pointer: the connect cursor.
        if !self.editor.tool_active() && self.editor.pin_hovered() && response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        self.part_drag_step(document, &out, &response, ui);
        let wire_tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_tolerance);
        self.wire_parts(document, &out, &response);

        // Keys, only while the drawing has the keyboard.
        let ctx = ui.ctx().clone();
        let focus_elsewhere = ctx
            .memory(|m| m.focused())
            .is_some_and(|id| id != response.id);
        let keyboard =
            !focus_elsewhere && !self.popup_open() && (response.has_focus() || response.hovered());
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
        if response.double_clicked_by(egui::PointerButton::Primary)
            && !followed
            && !self.editor.tool_active()
            && !self.popup_open()
            && let (Some(hit), Some(scene)) = (&out.hit, &self.scene)
            && let Some(label) = scene.label_hit(document.project(), hit)
        {
            let anchor = ctx.pointer_latest_pos().unwrap_or(rect.center());
            let start = match (label.kind, label.owner) {
                (LabelKind::DeviceTag, owner) => device_of(document.project(), owner)
                    .and_then(|d| document.project().device(d))
                    .map(|d| (RenameTarget::Device(d.id), d.tag.to_string())),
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

    /// Press on a wire and drag: a corner moves alone, a run moves its two
    /// corners, snapped to the grid; release drops, Esc puts it back.
    fn part_drag_step(
        &mut self,
        document: &mut Document,
        out: &novo_canvas::widget::CanvasOutput,
        response: &egui::Response,
        ui: &egui::Ui,
    ) {
        let idle = !self.swallow
            && !self.popup_open()
            && !self.editor.tool_active()
            && !self.editor.dragging()
            && !self.drag_move
            && self.label_drag.is_none();
        if idle
            && self.part_drag.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some(o) = ui.input(|i| i.pointer.press_origin())
            && let Some(scene) = &self.scene
        {
            let local = o - self.rect.min;
            let w = self
                .canvas
                .viewport
                .screen_to_world(Vec2::new(local.x, local.y));
            let tol = self
                .canvas
                .viewport
                .screen_to_world_len(self.canvas.pick_tolerance);
            if scene
                .scene()
                .pick(w, tol, self.canvas.viewport.zoom)
                .is_none()
                && let Some(part) = scene.wire_part_at(document.project(), w, tol)
            {
                // The canvas began a band on the same press.
                self.canvas.escape();
                self.canvas.selection.clear();
                self.wire_part = Some(part);
                self.part_drag = Some(PartDrag {
                    part,
                    from: point(w),
                    to: point(w),
                });
            }
        }
        let Some(drag) = &mut self.part_drag else {
            return;
        };
        if let Some(w) = out.cursor_raw {
            drag.to = point(w);
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            let (part, kind) = (drag.part, part_kind(drag.part.kind));
            let delta = self
                .editor
                .part_delta(document, part.wire, kind, drag.from, drag.to);
            self.part_drag = None;
            // Bends may be added, so the index no longer names the part.
            self.wire_part = None;
            self.editor.move_wire_part(document, part.wire, kind, delta);
        }
    }

    /// Whether a wire's line is under the pointer. Wires are not canvas
    /// hits, so "bare grid" has to ask.
    fn wire_under(&self, document: &Document, at: Option<Vec2>) -> bool {
        let tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_tolerance);
        at.zip(self.scene.as_ref())
            .is_some_and(|(w, scene)| scene.wire_part_at(document.project(), w, tol).is_some())
    }

    /// Wires are picked by part: a click selects the corner or the run
    /// under the pointer, a double click all of the wire, Esc drops the
    /// part. The part under the pointer is emphasised while nothing else
    /// is going on.
    fn wire_parts(
        &mut self,
        document: &Document,
        out: &novo_canvas::widget::CanvasOutput,
        response: &egui::Response,
    ) {
        let project = document.project();
        let idle = !self.editor.tool_active()
            && !self.editor.dragging()
            && !self.drag_move
            && self.part_drag.is_none()
            && self.label_drag.is_none()
            && !self.popup_open()
            && !self.swallow;
        let tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_tolerance);
        let Some(scene) = &mut self.scene else {
            return;
        };
        if self.wire_part.is_some_and(|p| !part_exists(project, p)) {
            self.wire_part = None;
        }
        let under = out
            .cursor_raw
            .filter(|_| idle && out.hit.is_none())
            .and_then(|w| scene.wire_part_at(project, w, tol));
        if idle && response.double_clicked_by(egui::PointerButton::Primary) {
            if let Some(part) = under {
                self.canvas
                    .selection
                    .apply([item_id(part.wire)], SelectOp::Replace);
                self.wire_part = None;
            }
        } else if idle && response.clicked_by(egui::PointerButton::Primary) {
            self.wire_part = if out.clicked_hit.is_none() {
                under
            } else {
                None
            };
        }
        // Anything selected on its own takes over from a wire part.
        if !self.canvas.selection.is_empty() {
            self.wire_part = None;
        }
        let want = self.wire_part.or(under);
        if want != self.wire_focus {
            scene.set_wire_focus(project, want);
            self.wire_focus = want;
        }
    }

    fn handle_keys(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        page: PageId,
        out: &novo_canvas::widget::CanvasOutput,
        rect: egui::Rect,
    ) {
        // Exactly no modifiers: Shift+R is not R.
        let pressed = |key: Key| ctx.input_mut(|i| consume_plain_key(i, key));
        // Enter accepts the highlighted proposal, Tab moves to the next one
        // and Delete on it declines it (DESIGN.md §4, §5).
        if !self.editor.proposals().is_empty() {
            if pressed(Key::Enter) {
                self.editor.accept_proposal(document);
            } else if pressed(Key::Tab) {
                self.editor.next_proposal();
            } else if out.cursor_raw.is_some_and(|w| {
                // Only with the pointer on it; elsewhere Delete deletes.
                let zoom = self.canvas.viewport.zoom;
                let tolerance = f64::from(self.canvas.pick_tolerance.max(PIN_RADIUS) / zoom);
                self.editor.on_highlighted(point(w), tolerance)
            }) && pressed(Key::Delete)
            {
                self.editor.decline_proposal(document);
            }
        }
        let selection = self.selection();
        // Wiring (DESIGN.md §4): Shift+W switches mode, Backspace takes back
        // the last corner or line, Enter finishes on the last point.
        if consume_shift_key(ctx, Key::W) {
            self.editor.key(document, EditorKey::WireMode, &selection);
        }
        if pressed(Key::Backspace) {
            self.editor.key(document, EditorKey::Back, &selection);
        }
        if self.editor.proposals().is_empty() && !self.yield_escape && pressed(Key::Enter) {
            self.editor.key(document, EditorKey::Finish, &selection);
        }
        for (key, step) in [(Key::PageUp, -1), (Key::PageDown, 1)] {
            if pressed(key)
                && let Some(p) = crate::pages::neighbour(document.project(), page, step)
            {
                self.editor.leave_tool();
                self.goto = Some(p);
            }
        }
        if !self.yield_escape && pressed(Key::Escape) {
            // The first Esc puts a dragged label or wire part back, the next
            // drops a selected wire part.
            if self.label_drag.take().is_none()
                && self.part_drag.take().is_none()
                && self.wire_part.take().is_none()
            {
                self.canvas.escape_with(Some(&mut Ladder(&mut self.editor)));
            }
        }
        if pressed(Key::I) || pressed(Key::Q) {
            let anchor = ctx
                .pointer_latest_pos()
                .filter(|p| rect.contains(*p))
                .unwrap_or(rect.center());
            self.insert = Some(InsertSearch {
                query: String::new(),
                anchor,
                selected: 0,
                focus: true,
            });
        }
        let f2 = pressed(Key::F2);
        if f2 && selection.len() > 1 {
            // The menu row is greyed for this; the key says why too.
            self.editor.refuse("Select one device first");
        } else if f2 {
            let device = selection
                .iter()
                .find_map(|&id| device_of(document.project(), id));
            let note = selection.iter().find_map(|&id| match id {
                AnyId::Text(t) => free_text(document.project(), t).map(|w| (t, w)),
                _ => None,
            });
            if device.is_none()
                && let Some((t, words)) = note
            {
                let anchor = ctx.pointer_latest_pos().unwrap_or(rect.center());
                self.rename = Some(RenameBox {
                    target: RenameTarget::Note(t),
                    text: words,
                    anchor,
                    error: None,
                    focus: true,
                });
            } else if let Some(device) = device
                && let Some(d) = document.project().device(device)
            {
                let anchor = ctx.pointer_latest_pos().unwrap_or(rect.center());
                self.rename = Some(RenameBox {
                    target: RenameTarget::Device(device),
                    text: d.tag.to_string(),
                    anchor,
                    error: None,
                    focus: true,
                });
            }
        }
        if out.cursor_raw.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::M))
        {
            self.editor
                .key(document, EditorKey::MoveWithWires, &selection);
        }
        // Shift+arrows nudge the selection one grid step (DESIGN.md §4: plain
        // arrows stay with the terminal strip keys). The wires follow the
        // "Moving a symbol" preference; Ctrl+Shift+arrow does the other.
        if !selection.is_empty() && matches!(self.editor.tool(), crate::tool::Tool::Select) {
            let step = self.editor.grid;
            for (key, delta) in [
                (Key::ArrowLeft, Point::new(-step, 0.0)),
                (Key::ArrowRight, Point::new(step, 0.0)),
                (Key::ArrowUp, Point::new(0.0, -step)),
                (Key::ArrowDown, Point::new(0.0, step)),
            ] {
                let (plain, flipped) = ctx.input_mut(|i| {
                    (
                        i.consume_key(egui::Modifiers::SHIFT, key),
                        i.consume_key(egui::Modifiers::SHIFT | egui::Modifiers::COMMAND, key),
                    )
                });
                if plain || flipped {
                    let carry = flipped != self.move_carries;
                    self.editor
                        .nudge_selection(document, &selection, delta, carry);
                }
            }
        }
        for (key, action) in [
            (Key::W, EditorKey::Wire),
            (Key::M, EditorKey::Move),
            (Key::R, EditorKey::Rotate),
            (Key::X, EditorKey::Mirror),
            (Key::Delete, EditorKey::Delete),
        ] {
            if pressed(key) {
                if key == Key::M && out.cursor_raw.is_none() {
                    continue;
                }
                // Delete on a selected corner takes that bend out; on a run
                // it deletes the wire (DESIGN.md §4).
                if key == Key::Delete
                    && selection.is_empty()
                    && let Some(part) = self.wire_part
                {
                    match part.kind {
                        WirePartKind::Corner(i) => {
                            self.editor.remove_corner(document, part.wire, i);
                        }
                        WirePartKind::Segment(_) => {
                            self.editor.delete(document, &[AnyId::Wire(part.wire)]);
                        }
                    }
                    self.wire_part = None;
                    continue;
                }
                self.editor.key(document, action, &selection);
            }
        }
    }

    fn insert_popup(&mut self, ctx: &egui::Context) {
        let Some(search) = &mut self.insert else {
            return;
        };
        let mut pick: Option<Match> = None;
        let mut close = false;
        // Digits pick a favourite while nothing is typed.
        if search.query.is_empty() {
            for (n, key) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ]
            .into_iter()
            .enumerate()
            {
                if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key))
                    && let Some(id) = self.editor.catalog.favourite(n + 1)
                {
                    pick = Some(Match {
                        symbol: id.into(),
                        name: String::new(),
                        parent: None,
                        hint: String::new(),
                    });
                }
            }
        }
        let hits: Vec<Match> = self
            .editor
            .catalog
            .search(&search.query)
            .into_iter()
            .take(SEARCH_ROWS)
            .collect();
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        if up {
            search.selected = search.selected.saturating_sub(1);
        }
        if down && search.selected + 1 < hits.len() {
            search.selected += 1;
        }
        search.selected = search.selected.min(hits.len().saturating_sub(1));
        if enter && let Some(hit) = hits.get(search.selected) {
            pick = Some(hit.clone());
        }
        if escape {
            close = true;
        }
        let favourites: Vec<String> = self
            .editor
            .catalog
            .favourites()
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let name = self
                    .editor
                    .catalog
                    .get(id)
                    .map_or(id.as_str(), |s| s.name.as_str());
                format!("{} {}", i + 1, short(name))
            })
            .collect();
        egui::Area::new(egui::Id::new("novo-editor-insert"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(
                search.anchor.x,
                search
                    .anchor
                    .y
                    .min(ctx.content_rect().bottom() - SEARCH_HEIGHT - 60.0)
                    .max(ctx.content_rect().top() + 8.0),
            ))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(320.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut search.query)
                            .hint_text("Symbol: no, nc, coil, m3, K1 no …")
                            .desired_width(f32::INFINITY),
                    );
                    if search.focus {
                        edit.request_focus();
                        search.focus = false;
                    }
                    if edit.changed() {
                        search.selected = 0;
                    }
                    if search.query.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for f in &favourites {
                                ui.weak(f);
                            }
                        });
                    }
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(SEARCH_HEIGHT)
                        .min_scrolled_height(SEARCH_HEIGHT.min(hits.len() as f32 * 24.0))
                        .show(ui, |ui| {
                            for (i, hit) in hits.iter().enumerate() {
                                let text = match (&hit.parent, hit.hint.is_empty()) {
                                    (Some(p), _) => format!("{}  ·  of {p}", hit.name),
                                    (None, false) => format!("{}  ·  {}", hit.name, hit.hint),
                                    (None, true) => hit.name.clone(),
                                };
                                let r = ui.selectable_label(i == search.selected, text);
                                if i == search.selected && (up || down) {
                                    r.scroll_to_me(None);
                                }
                                if r.clicked() {
                                    pick = Some(hit.clone());
                                }
                            }
                        });
                    if hits.is_empty() {
                        ui.weak("No symbol matches");
                    }
                });
            });
        if let Some(hit) = pick {
            self.editor.begin_place(&hit.symbol, hit.parent.as_deref());
            close = true;
        }
        if close {
            self.insert = None;
        }
    }

    fn rename_popup(&mut self, ctx: &egui::Context, document: &mut Document) {
        let Some(rename) = &mut self.rename else {
            return;
        };
        let (enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::Escape),
            )
        });
        let mut close = escape;
        let opened_now = rename.focus;
        let area = egui::Area::new(egui::Id::new("novo-editor-rename"))
            .order(egui::Order::Foreground)
            .fixed_pos(rename.anchor)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(220.0);
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut rename.text).desired_width(f32::INFINITY),
                    );
                    if rename.focus {
                        edit.request_focus();
                        rename.focus = false;
                        // The old text is selected: typing replaces it instead
                        // of appending to it.
                        if let Some(mut state) = egui::TextEdit::load_state(ctx, edit.id) {
                            let all = egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(rename.text.chars().count()),
                            );
                            state.cursor.set_char_range(Some(all));
                            state.store(ctx, edit.id);
                        }
                    }
                    if edit.changed()
                        && let RenameTarget::Device(device) = rename.target
                    {
                        rename.error = self
                            .editor
                            .check_rename(document, device, &rename.text)
                            .err();
                    }
                    match &rename.error {
                        Some(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, e);
                            ui.weak("Esc cancels");
                        }
                        None => {
                            let feed = matches!(
                                rename.target,
                                RenameTarget::Label(s) if matches!(
                                    document.project().symbol(s).map(|s| &s.role),
                                    Some(novo_core::SymbolRole::PotentialFeed { .. })
                                )
                            );
                            ui.weak(if feed {
                                "Enter sets the feed's potential · Esc cancels"
                            } else if matches!(
                                rename.target,
                                RenameTarget::Note(_) | RenameTarget::NewNote(..)
                            ) {
                                "Enter sets the text · Esc cancels"
                            } else if rename.text.trim().is_empty() {
                                "Empty: Enter joins the device on its left · Esc cancels"
                            } else {
                                "Enter renames · Esc cancels"
                            });
                        }
                    }
                });
            });
        // A click anywhere else on the drawing closes the box, as for any popup.
        let clicked_outside = !opened_now
            && ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !area.response.rect.contains(p))
            });
        if clicked_outside {
            close = true;
        }
        if enter {
            let done = match rename.target {
                RenameTarget::Device(device) => self.editor.rename(document, device, &rename.text),
                RenameTarget::Label(symbol) => document
                    .transact("Rename", |tx| {
                        Ok(crate::edit::rename_label(tx, symbol, &rename.text))
                    })
                    .map_err(|e| e.to_string())
                    .and_then(|(r, _)| r),
                RenameTarget::NewNote(page, at) => {
                    self.editor.add_note(document, page, at, &rename.text);
                    Ok(())
                }
                RenameTarget::Note(text) => {
                    let words = rename.text.trim().to_owned();
                    if words.is_empty() {
                        Err("A text cannot be empty; Delete removes it".to_owned())
                    } else {
                        document
                            .transact("Edit text", |tx| {
                                tx.set_text(text, Some(TextContent::Literal { text: words }), None)
                            })
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    }
                }
                RenameTarget::Wire(wire) => {
                    let number = rename.text.trim();
                    let number = (!number.is_empty()).then(|| number.to_string());
                    document
                        .execute(Command::SetWireNumber { wire, number })
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                }
            };
            match done {
                Ok(()) => close = true,
                Err(e) => {
                    rename.error = Some(e);
                    // Enter took the focus out of the box: give it back so
                    // the text can be corrected without a click.
                    rename.focus = true;
                }
            }
        }
        if close {
            self.rename = None;
        }
    }

    fn context_menu(&mut self, ctx: &egui::Context, document: &mut Document) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.menu = None;
            return;
        }
        let repeat = self.editor.repeat_label();
        let proposals = self.editor.proposals().len();
        let mut chosen: Option<MenuChoice> = None;
        // egui's own constrain moves the drawing but not the hit areas of a
        // fixed-position area, so a tall menu low on the screen showed
        // shifted and ignored clicks. Place it within the screen here.
        let screen = ctx.content_rect();
        let at = egui::pos2(
            menu.anchor
                .x
                .min(screen.right() - menu.size.x)
                .max(screen.left()),
            menu.anchor
                .y
                .min(screen.bottom() - menu.size.y)
                .max(screen.top()),
        );
        let area = egui::Area::new(egui::Id::new("novo-editor-context"))
            .order(egui::Order::Foreground)
            .constrain(false)
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    ui.set_min_width(220.0);
                    // A menu taller than the window scrolls instead of running off it.
                    egui::ScrollArea::vertical()
                        .max_height((screen.height() - 16.0).max(120.0))
                        .auto_shrink([true, true])
                        .show(ui, |ui| {
                    // DESIGN.md §4: on an object its own actions come first;
                    // on empty canvas, repeat-last-tool.
                    if menu.empty {
                        if let Some(label) = &repeat
                            && ui.button(label.as_str()).clicked()
                        {
                            chosen = Some(MenuChoice::Repeat);
                        }
                        for (label, id) in [
                            ("Place symbol  ▸", "tool.place_wheel"),
                            ("Connect", "tool.connect"),
                            ("Cable", "tool.cable"),
                        ] {
                            if menu_row(ui, &self.shortcuts, label, id) {
                                chosen = Some(MenuChoice::Command(id));
                            }
                        }
                        ui.separator();
                        for (label, id) in [
                            ("Paste", "edit.paste"),
                            ("Select all", "edit.select_all"),
                            ("Add text", "draw.text"),
                        ] {
                            if menu_row(ui, &self.shortcuts, label, id) {
                                chosen = Some(MenuChoice::Command(id));
                            }
                        }
                        ui.menu_button("Paste special", |ui| {
                            for (label, id) in [
                                ("Paste, keep the original tags", "edit.paste_keep_tags"),
                                ("Paste in place", "edit.paste_in_place"),
                            ] {
                                if menu_row(ui, &self.shortcuts, label, id) {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                        if proposals > 0
                            && menu_row(
                                ui,
                                &self.shortcuts,
                                &format!("Accept all {proposals} proposals"),
                                "proposal.accept_all",
                            )
                        {
                            chosen = Some(MenuChoice::Command("proposal.accept_all"));
                        }
                        if menu_row(ui, &self.shortcuts, "Zoom to fit", "view.fit") {
                            chosen = Some(MenuChoice::Command("view.fit"));
                        }
                        if menu_row(ui, &self.shortcuts, "Add review note…", "notes.add") {
                            chosen = Some(MenuChoice::Command("notes.add"));
                        }
                        ui.menu_button("Page", |ui| {
                            if ui.button("New page after this").clicked() {
                                chosen = Some(MenuChoice::NewPage);
                                ui.close();
                            }
                            for (label, id) in [
                                ("Rename page", "page.rename"),
                                ("Duplicate page", "page.duplicate"),
                                ("Delete page", "page.delete"),
                                ("Move page up", "page.move_up"),
                                ("Move page down", "page.move_down"),
                            ] {
                                if ui.button(label).clicked() {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        return;
                    }
                    if let Some(pin) = menu.connect
                        && ui.button("Connect from here").clicked()
                    {
                        chosen = Some(MenuChoice::ConnectFrom(pin.0, pin.1));
                    }
                    let p = &menu.potentials;
                    if let Some(carried) = &p.carried {
                        ui.add_enabled(false, egui::Button::new(carried.as_str()));
                    }
                    for (i, s) in p.declare.iter().enumerate() {
                        let text = if i == 0 {
                            egui::RichText::new(&s.label).strong()
                        } else {
                            egui::RichText::new(&s.label)
                        };
                        if ui.button(text).clicked() {
                            chosen = Some(MenuChoice::Potential(i));
                        }
                    }
                    if p.carried.is_some() || !p.declare.is_empty() {
                        ui.separator();
                    }
                    if let Some(feed) = &menu.feed {
                        ui.add_enabled(
                            false,
                            egui::Button::new(match &feed.current {
                                Some(name) => format!("Potential: {name}"),
                                None => "Potential: mixed".to_string(),
                            }),
                        );
                        #[cfg(test)]
                        menu.chip_rects.clear();
                        // One row that sets the menu's width: a wrapping row asks
                        // for the width the menu is taking from it, wraps and
                        // unwraps every frame, and the menu jumps with it.
                        ui.horizontal(|ui| {
                            for (i, chip) in feed.chips.iter().enumerate() {
                                let on = feed.current.as_deref() == Some(chip.name.as_str());
                                let button = ui.add(egui::Button::selectable(on, &chip.name));
                                #[cfg(test)]
                                menu.chip_rects.push(button.rect);
                                if button.clicked() {
                                    chosen = Some(MenuChoice::Chip(i));
                                }
                            }
                        });
                        ui.menu_button("New…", |ui| {
                            let field = ui.add(
                                egui::TextEdit::singleline(&mut menu.new_potential)
                                    .hint_text("Potential name")
                                    .desired_width(140.0),
                            );
                            field.request_focus();
                            if ui.input(|i| i.key_pressed(Key::Enter))
                                && potential_menu::new_spec(&menu.new_potential).is_some()
                            {
                                chosen = Some(MenuChoice::New);
                                ui.close();
                            }
                        });
                        if !feed.others.is_empty() {
                            ui.menu_button("Other…  ▸", |ui| {
                                for (i, spec) in feed.others.iter().enumerate() {
                                    if ui.button(&spec.name).clicked() {
                                        chosen = Some(MenuChoice::Other(i));
                                        ui.close();
                                    }
                                }
                            });
                        }
                        if ui
                            .button("Show where it goes")
                            .on_hover_text("Lights up what carries it on this page")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::ShowWhere);
                        }
                        if ui
                            .button("Select where it goes")
                            .on_hover_text(
                                "Selects what carries it on this page, to act on together",
                            )
                            .clicked()
                        {
                            chosen = Some(MenuChoice::SelectWhere);
                        }
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::RenameLabel);
                        }
                        if ui
                            .button("Number automatically")
                            .on_hover_text("L1, L2, L3 ... from left to right")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("interruption.renumber"));
                        }
                        ui.separator();
                    }
                    if let Some(w) = &menu.wire_override {
                        ui.add_enabled(false, egui::Button::new("Override potential"));
                        ui.horizontal(|ui| {
                            for (i, chip) in w.chips.iter().enumerate() {
                                if ui.button(&chip.name).clicked() {
                                    chosen = Some(MenuChoice::WireOverride(i));
                                }
                            }
                        });
                        if w.overridden && ui.button("Remove override").clicked() {
                            chosen = Some(MenuChoice::WireOverride(usize::MAX));
                        }
                        ui.separator();
                    }
                    if let Some(pe) = &menu.pe {
                        let mark = if pe.all_pe { "✓ " } else { "" };
                        if ui
                            .add(
                                egui::Button::new(format!("{mark}Toggle PE terminal"))
                                    .shortcut_text(
                                        self.shortcuts
                                            .get("terminal.toggle_pe")
                                            .map_or("pe", String::as_str),
                                    ),
                            )
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("terminal.toggle_pe"));
                        }
                        if pe.overridden && ui.button("Reset PE override").clicked() {
                            chosen = Some(MenuChoice::Command("terminal.reset_pe"));
                        }
                        ui.separator();
                    }
                    if menu.device.is_some() {
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::Rename);
                        }
                        if ui
                            .button("Properties…")
                            .on_hover_text("Double-click the device does the same")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("edit.properties"));
                        }
                        if ui
                            .button("Choose part…")
                            .on_hover_text("Opens the parts browser for this device")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("parts.browser"));
                        }
                        if menu_row(ui, &self.shortcuts, "Go to partner", "nav.partner") {
                            chosen = Some(MenuChoice::Command("nav.partner"));
                        }
                    }
                    if menu.device.is_some() {
                        if ui.button("Show in Cabinet").clicked() {
                            chosen = Some(MenuChoice::Command("nav.show_cabinet"));
                        }
                        if ui.button("Show in 3D").clicked() {
                            chosen = Some(MenuChoice::Command("nav.show_3d"));
                        }
                    }
                    if menu.interruptions > 0 {
                        if menu_row(ui, &self.shortcuts, "Rename", "edit.rename") {
                            chosen = Some(MenuChoice::RenameLabel);
                        }
                        if ui.button("Number automatically").clicked() {
                            chosen = Some(MenuChoice::Command("interruption.renumber"));
                        }
                        ui.separator();
                    }
                    if menu.terminals > 0 {
                        if menu.terminals > 1 {
                            if ui.button("Connect terminals").clicked() {
                                chosen = Some(MenuChoice::Command("terminal.connect"));
                            }
                            if ui.button("Disconnect terminals").clicked() {
                                chosen = Some(MenuChoice::Command("terminal.disconnect"));
                            }
                        }
                        ui.menu_button("Strip number", |ui| {
                            for (label, id) in [
                                ("Up", "terminal.strip_up"),
                                ("Down", "terminal.strip_down"),
                                ("Lowest free", "terminal.strip_lowest"),
                            ] {
                                if menu_row(ui, &self.shortcuts, label, id) {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                    }
                    for action in &menu.xref {
                        // Go to partner is the row above.
                        let id = match action {
                            novo_xref::XrefAction::GoToPartner => continue,
                            novo_xref::XrefAction::AllReferences => "nav.all_references",
                            novo_xref::XrefAction::Link => "xref.link",
                        };
                        let text = match action.shortcut() {
                            Some(key) => format!("{}   {key}", action.label()),
                            None => action.label().to_owned(),
                        };
                        if ui.button(text).clicked() {
                            chosen = Some(MenuChoice::Command(id));
                        }
                    }
                    if !menu.wires.is_empty() {
                        if ui
                            .button("Re-route")
                            .on_hover_text("A fresh orthogonal route for the selected wires")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("draw.tidy"));
                        }
                        ui.menu_button("Wire number", |ui| {
                            for (label, id) in [
                                ("Set wire number…", "wires.set_number"),
                                ("Unlock wire number", "wires.unlock_number"),
                            ] {
                                if ui.button(label).clicked() {
                                    chosen = Some(MenuChoice::Command(id));
                                    ui.close();
                                }
                            }
                        });
                        if ui
                            .button("Make cable")
                            .on_hover_text("The selected wires become the cores of one cable")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::MakeCable);
                        }
                    }
                    // A selection of terminals already has a tall menu; its nets are
                    // one right-click away on the wire, and in Edit > Net.
                    if !menu.wires.is_empty() || menu.symbols > menu.terminals {
                        if ui
                            .button("Select net")
                            .on_hover_text("Every wire of this net on the page")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("net.select"));
                        }
                        if ui
                            .button("Pages and devices on this net")
                            .on_hover_text("A list with a jump to each device and page")
                            .clicked()
                        {
                            chosen = Some(MenuChoice::Command("net.trace"));
                        }
                    }
                    ui.separator();
                    for (label, id) in [
                        ("Cut", "edit.cut"),
                        ("Copy", "edit.copy"),
                        ("Duplicate", "edit.duplicate"),
                    ] {
                        if menu_row(ui, &self.shortcuts, label, id) {
                            chosen = Some(MenuChoice::Command(id));
                        }
                    }
                    // A selection of terminals already has a tall menu, so there the
                    // two short rows share a line.
                    let fault_row = !menu.wires.is_empty() || menu.symbols > 0;
                    let mut rows = |ui: &mut egui::Ui| {
                        if menu.symbols > 0 && ui.button("Save as macro").clicked() {
                            chosen = Some(MenuChoice::Command("macro.save"));
                        }
                        if menu.symbols == 1
                            && menu.terminals == 0
                            && ui
                                .button("Send to PLC")
                                .on_hover_text(
                                    "Draws the next free PLC channel of the right type beside the \
                                     contact, sensor or coil and connects it. Needs a PLC card \
                                     first (Draw > Add PLC card)",
                                )
                                .clicked()
                        {
                            chosen = Some(MenuChoice::Command("plc.to_plc"));
                        }
                        if fault_row
                            && ui
                                .button("Add fault...")
                                .on_hover_text(
                                    "Open circuit, short between phases, to neutral or to earth, stuck \
                                     contact: added to the fault list, run in Simulate > Fault \
                                     scenarios",
                                )
                                .clicked()
                        {
                            chosen = Some(MenuChoice::Command("sim.add_fault"));
                        }
                    };
                    if menu.terminals > 0 {
                        ui.horizontal(|ui| rows(ui));
                    } else {
                        rows(ui);
                    }
                    if menu_row(ui, &self.shortcuts, "Add review note…", "notes.add") {
                        chosen = Some(MenuChoice::Command("notes.add"));
                    }
                    ui.separator();
                    for (label, id, choice) in [
                        ("Move", "", MenuChoice::Key(EditorKey::Move)),
                        ("Rotate", "edit.rotate", MenuChoice::Key(EditorKey::Rotate)),
                        ("Mirror", "edit.mirror", MenuChoice::Key(EditorKey::Mirror)),
                        ("Delete", "edit.delete", MenuChoice::Key(EditorKey::Delete)),
                    ] {
                        if menu_row(ui, &self.shortcuts, label, id) {
                            chosen = Some(choice);
                        }
                    }
                    });
                });
            });
        let clicked_outside = !menu.opened
            && ctx.input(|i| i.pointer.any_pressed())
            && !area.response.contains_pointer();
        menu.opened = false;
        menu.size = area.response.rect.size();
        let anchor = menu.anchor;
        let wires = menu.potentials.wires.clone();
        let device = menu.device;
        let interruption = menu.interruption;
        let menu_wires = menu.wires.clone();
        let page = menu.page;
        let suggestion = |i: usize| menu.potentials.declare.get(i).cloned();
        let feed_pick: Option<(Vec<novo_core::SymbolId>, PotentialSpec)> =
            match (chosen, &menu.feed) {
                (Some(MenuChoice::Chip(i)), Some(f)) => {
                    f.chips.get(i).map(|c| (f.feeds.clone(), c.clone()))
                }
                (Some(MenuChoice::New), Some(f)) => {
                    potential_menu::new_spec(&menu.new_potential).map(|c| (f.feeds.clone(), c))
                }
                (Some(MenuChoice::Other(i)), Some(f)) => {
                    f.others.get(i).map(|c| (f.feeds.clone(), c.clone()))
                }
                _ => None,
            };
        let wire_override = menu.wire_override.clone();
        let menu_feed = menu.feed.clone();
        let choice_suggestion = match chosen {
            Some(MenuChoice::Potential(i)) => suggestion(i),
            _ => None,
        };
        if chosen.is_some() || clicked_outside {
            self.menu = None;
        }
        let selection = self.selection();
        match chosen {
            Some(MenuChoice::Repeat) => {
                self.editor.key(document, EditorKey::Repeat, &selection);
            }
            Some(MenuChoice::Potential(_)) => {
                if let Some(s) = choice_suggestion {
                    self.editor.assign_potentials(document, &wires, &s);
                }
            }
            Some(choice @ (MenuChoice::ShowWhere | MenuChoice::SelectWhere)) => {
                let found = menu_feed
                    .iter()
                    .flat_map(|f| f.feeds.iter())
                    .flat_map(|&feed| potential_menu::where_it_goes(document.project(), page, feed))
                    .collect::<Vec<_>>();
                let lit: Vec<ItemId> = found.iter().map(|&id| item_id(id)).collect();
                self.show_where(lit, matches!(choice, MenuChoice::SelectWhere));
            }
            Some(MenuChoice::WireOverride(i)) => {
                if let Some(w) = &wire_override {
                    let spec = w.chips.get(i);
                    if spec.is_some() || i == usize::MAX {
                        self.editor
                            .override_wire_potential(document, &w.wires, spec);
                    }
                }
            }
            Some(MenuChoice::Chip(_) | MenuChoice::Other(_) | MenuChoice::New) => {
                if let Some((feeds, spec)) = feed_pick {
                    self.editor.set_feed_potential(document, &feeds, &spec);
                }
            }
            Some(MenuChoice::Rename) => {
                if let Some(device) = device
                    && let Some(d) = document.project().device(device)
                {
                    self.rename = Some(RenameBox {
                        target: RenameTarget::Device(device),
                        text: d.tag.to_string(),
                        anchor,
                        error: None,
                        focus: true,
                    });
                }
            }
            Some(MenuChoice::RenameLabel) => {
                if let Some(symbol) = interruption
                    && let Some(text) = document
                        .project()
                        .symbol(symbol)
                        .and_then(|s| model::symbol_text(document.project(), s))
                {
                    self.rename = Some(RenameBox {
                        target: RenameTarget::Label(symbol),
                        text,
                        anchor,
                        error: None,
                        focus: true,
                    });
                }
            }
            Some(MenuChoice::Key(k)) => {
                self.editor.key(document, k, &selection);
            }
            Some(MenuChoice::ConnectFrom(symbol, pin)) => {
                self.editor.begin_wire_at_pin(document, symbol, pin);
            }
            Some(MenuChoice::Command(id)) => self.commands.push(id),
            Some(MenuChoice::MakeCable) => self.editor.request_cable(menu_wires),
            Some(MenuChoice::NewPage) => {
                if let Some(p) = self.editor.new_page(document, page) {
                    self.goto = Some(p);
                }
            }
            None => {}
        }
    }
}

/// One context-menu row: the label, and the command's key from the keymap
/// on the right. An empty `id` (Move: a key the drawing reads itself) shows
/// "M".
fn menu_row(
    ui: &mut egui::Ui,
    keys: &HashMap<&'static str, String>,
    label: &str,
    id: &str,
) -> bool {
    let mut button = egui::Button::new(label);
    match keys.get(id) {
        Some(key) => button = button.shortcut_text(key.as_str()),
        None if id.is_empty() => button = button.shortcut_text("M"),
        None => {}
    }
    ui.add(button).clicked()
}

#[derive(Clone, Copy)]
enum MenuChoice {
    Repeat,
    Potential(usize),
    /// A chip of the Set potential grid.
    Chip(usize),
    /// A project potential under Other…
    Other(usize),
    /// The name typed under New…
    New,
    /// Light up everything on the feed's potential.
    ShowWhere,
    /// Select everything on the feed's potential.
    SelectWhere,
    /// A chip of Override potential (`usize::MAX`: remove the override).
    WireOverride(usize),
    Rename,
    RenameLabel,
    Key(EditorKey),
    /// Start a wire at this pin.
    ConnectFrom(novo_core::SymbolId, u16),
    NewPage,
    MakeCable,
    Command(&'static str),
}

/// Consumes a press of `key` with no modifiers at all. egui's
/// `consume_key` ignores extra Shift and Alt, which would make Shift+R
/// rotate.
fn consume_plain_key(input: &mut egui::InputState, key: Key) -> bool {
    let found = input.events.iter().position(|e| {
        matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. }
            if *k == key && modifiers.is_none())
    });
    found.map(|i| input.events.remove(i)).is_some()
}

/// Shift plus `key`, once per press: a held key repeats and is swallowed, so
/// Shift+W never flips the wiring mode back and forth.
fn consume_shift_key(ctx: &egui::Context, key: Key) -> bool {
    ctx.input_mut(|input| {
        let mut pressed = false;
        input.events.retain(|e| match e {
            egui::Event::Key {
                key: k,
                pressed: true,
                repeat,
                modifiers,
                ..
            } if *k == key && modifiers.shift && !modifiers.ctrl && !modifiers.alt => {
                pressed |= !repeat;
                false
            }
            _ => true,
        });
        pressed
    })
}

/// A symbol name cut to a short favourite label.
fn short(name: &str) -> String {
    let s: String = name.chars().take(18).collect();
    if s.len() < name.len() {
        format!("{s}…")
    } else {
        s
    }
}

/// `color` at `alpha`.
fn opacity(color: Color, alpha: u8) -> Color {
    let [r, g, b, _] = color.0;
    Color::rgba(r, g, b, alpha)
}

/// Proposal marks (DESIGN.md §5), in the canvas style's proposal colour:
/// dashed at that strength (about 55%) and 1 px; the highlighted one, which
/// Enter takes, dashed at full strength and 2 px with the
/// "↵ accept · Tab next" hint. Never solid, so none reads as a drawn wire.
fn proposal_item(
    layer: novo_canvas::LayerId,
    proposals: &[(Point, Point)],
    current: Option<usize>,
    zoom: f32,
    color: Color,
) -> Item {
    let mut item = Item::new(layer).unselectable();
    let strong = opacity(color, 255);
    for (i, &(a, b)) in proposals.iter().enumerate() {
        let line = Shape::line(model::vec(a), model::vec(b));
        let stroke = if current == Some(i) {
            let gap = 4.0 / zoom;
            let mid = model::vec(a).lerp(model::vec(b), 0.5);
            item.labels.push(
                Label::new(mid + Vec2::new(gap, -gap), PROPOSAL_HINT, HINT_PX / zoom)
                    .anchored(Anchor::BottomLeft)
                    .colored(strong),
            );
            Stroke::screen(2.0, strong)
        } else {
            Stroke::screen(1.0, color)
        };
        item.primitives.extend(
            crate::art::dashes(&line)
                .into_iter()
                .map(|dash| Primitive::stroked(dash, stroke)),
        );
    }
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_art_makes_the_next_frame_draw_the_page_again() {
        // A scene built with placeholder art (the library lacked a symbol)
        // must not outlive a refresh with the library that has it.
        let mut view = SchematicView {
            revision: Some(7),
            ..SchematicView::default()
        };
        view.refresh_art();
        assert_eq!(view.revision, None);
        assert!(view.scene.is_none());
    }

    #[test]
    fn proposals_are_dashed_and_the_highlighted_one_stronger_with_the_hint() {
        let proposals = [
            (Point::new(0.0, 0.0), Point::new(40.0, 0.0)),
            (Point::new(0.0, 10.0), Point::new(40.0, 10.0)),
        ];
        let color = Color::rgba(70, 110, 160, 140);
        for current in [None, Some(0), Some(1)] {
            let item = proposal_item(novo_canvas::LayerId(0), &proposals, current, 4.0, color);
            for (i, &(a, b)) in proposals.iter().enumerate() {
                let y = a.y as f32;
                let mine: Vec<_> = item
                    .primitives
                    .iter()
                    .filter(|p| match &p.shape {
                        Shape::Line { a, b } => a.y == y && b.y == y,
                        _ => false,
                    })
                    .collect();
                // Never solid: each 40 mm proposal is several dashes.
                assert!(mine.len() > 1, "proposal {i} is not dashed ({current:?})");
                let full = model::vec(a).distance(model::vec(b));
                for p in &mine {
                    let Shape::Line { a, b } = &p.shape else {
                        unreachable!()
                    };
                    assert!(a.distance(*b) < full * 0.5);
                    let s = p.stroke.unwrap();
                    assert_eq!(&s.color.0[..3], &color.0[..3]);
                    assert_eq!(s.unit, novo_canvas::WidthUnit::Screen);
                    if current == Some(i) {
                        assert_eq!(s.color.0[3], 255);
                        assert_eq!(s.width, 2.0);
                    } else {
                        assert_eq!(s.color, color);
                        assert_eq!(s.width, 1.0);
                    }
                }
            }
            // One hint, on the highlighted proposal only, 11 px at any zoom.
            assert_eq!(item.labels.len(), usize::from(current.is_some()));
            if let (Some(i), Some(l)) = (current, item.labels.first()) {
                assert_eq!(l.text, PROPOSAL_HINT);
                assert_eq!(l.height * 4.0, HINT_PX);
                assert!((l.pos.y - proposals[i].0.y as f32).abs() < 2.0);
            }
        }
    }

    use crate::tool::Tool;
    use novo_core::SymbolRole;

    struct Harness {
        ctx: egui::Context,
        view: SchematicView,
        doc: Document,
        page: PageId,
        /// Everything `show` reported, for the shell's save path.
        reported: ChangeSet,
    }

    impl Harness {
        fn new() -> Self {
            let mut doc = Document::default();
            let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
            let mut h = Harness {
                ctx: egui::Context::default(),
                view: SchematicView::default(),
                doc,
                page,
                reported: ChangeSet::default(),
            };
            h.frame(Vec::new());
            h.frame(Vec::new());
            h
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let (view, doc, page) = (&mut self.view, &mut self.doc, self.page);
            let mut changes = ChangeSet::default();
            let mut out = self
                .ctx
                .run_ui(input, |ui| changes = view.show(ui, doc, page));
            self.reported.merge(&changes);
            out.textures_delta.clear();
        }

        fn screen(&self, x: f64, y: f64) -> egui::Pos2 {
            let s = self
                .view
                .canvas
                .viewport
                .world_to_screen(Vec2::new(x as f32, y as f32));
            self.view.rect.min + egui::vec2(s.x, s.y)
        }

        fn key(&mut self, key: Key) {
            self.frame(vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn drag(&mut self, from: (f64, f64), to: (f64, f64)) {
            let a = self.screen(from.0, from.1);
            let b = self.screen(to.0, to.1);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![egui::Event::PointerMoved(a)]);
            self.frame(vec![button(a, true)]);
            for i in 1..=8 {
                let t = i as f32 / 8.0;
                self.frame(vec![egui::Event::PointerMoved(a + (b - a) * t)]);
            }
            self.frame(vec![button(b, false)]);
            self.frame(Vec::new());
        }

        fn hover(&mut self, x: f64, y: f64) {
            let pos = self.screen(x, y);
            self.frame(vec![egui::Event::PointerMoved(pos)]);
        }

        fn click(&mut self, x: f64, y: f64, button: egui::PointerButton) {
            let pos = self.screen(x, y);
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![press(true)]);
            self.frame(vec![press(false)]);
            self.frame(Vec::new());
        }
    }

    #[test]
    fn insert_search_then_clicks_place_devices() {
        let mut h = Harness::new();
        h.hover(100.0, 100.0);
        h.key(Key::I);
        assert!(h.view.insert.is_some());
        h.frame(vec![egui::Event::Text("coil".into())]);
        assert_eq!(h.view.insert.as_ref().unwrap().query, "coil");
        h.key(Key::Enter);
        assert!(h.view.insert.is_none());
        assert!(h.view.editor.tool_active());
        h.click(100.0, 100.0, egui::PointerButton::Primary);
        h.click(140.0, 100.0, egui::PointerButton::Primary);
        let tags: Vec<String> = h
            .doc
            .project()
            .devices()
            .map(|d| d.tag.to_string())
            .collect();
        assert_eq!(tags, ["-K1", "-K2"]);
        // The shell hears of every edit, so storage can record it.
        for s in h.doc.project().symbols() {
            assert!(h.reported.added.contains(&AnyId::Symbol(s.id)));
        }
        // The scene shows both symbols, and the status bar the next tag.
        let scene = h.view.scene.as_ref().unwrap();
        for s in h.doc.project().symbols() {
            assert!(scene.scene().contains(item_id(s.id)));
        }
        assert!(h.view.status_text().unwrap().contains("-K3"));
        // Escape leaves the tool.
        h.hover(120.0, 120.0);
        h.key(Key::Escape);
        assert!(!h.view.editor.tool_active());
    }

    #[test]
    fn favourite_digit_picks_a_symbol() {
        let mut h = Harness::new();
        h.hover(100.0, 100.0);
        h.key(Key::I);
        h.key(Key::Num2);
        assert!(h.view.insert.is_none());
        h.click(100.0, 100.0, egui::PointerButton::Primary);
        let s = h.doc.project().symbols().next().unwrap();
        assert_eq!(s.symbol.0, "iec/contacts/no");
        assert!(matches!(s.role, SymbolRole::Device { main: false, .. }));
    }

    #[test]
    fn undo_from_the_shell_redraws_the_page() {
        let mut h = Harness::new();
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(100.0, 100.0, egui::PointerButton::Primary);
        let sym = h.doc.project().symbols().next().unwrap().id;
        assert!(
            h.view
                .scene
                .as_ref()
                .unwrap()
                .scene()
                .contains(item_id(sym))
        );
        let changes = h.doc.undo().unwrap().unwrap();
        h.view.document_changed(&h.doc, &changes);
        h.frame(Vec::new());
        assert!(
            !h.view
                .scene
                .as_ref()
                .unwrap()
                .scene()
                .contains(item_id(sym))
        );
    }

    #[test]
    fn f2_with_several_objects_selected_is_refused_with_a_reason() {
        let mut h = Harness::new();
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(100.0, 100.0, egui::PointerButton::Primary);
        h.click(140.0, 100.0, egui::PointerButton::Primary);
        h.hover(150.0, 150.0);
        h.key(Key::Escape);
        let all: Vec<_> = h.doc.project().symbols().map(|s| item_id(s.id)).collect();
        h.view
            .canvas
            .selection
            .apply(all, novo_canvas::SelectOp::Replace);
        h.frame(Vec::new());
        h.key(Key::F2);
        assert!(h.view.rename.is_none(), "no rename box for two devices");
        assert_eq!(h.view.editor.notice(), Some("Select one device first"));
    }

    #[test]
    fn f2_renames_in_place_and_refuses_a_used_tag() {
        let mut h = Harness::new();
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(100.0, 100.0, egui::PointerButton::Primary);
        h.click(140.0, 100.0, egui::PointerButton::Primary);
        h.hover(150.0, 150.0);
        h.key(Key::Escape);
        // The last placed device is selected; F2 opens the rename box.
        h.key(Key::F2);
        let rename = h.view.rename.as_mut().expect("rename box");
        assert_eq!(rename.text, "-K2");
        rename.text = "-K1".into();
        h.key(Key::Enter);
        assert!(
            h.view
                .rename
                .as_ref()
                .unwrap()
                .error
                .as_ref()
                .unwrap()
                .contains("already used")
        );
        h.view.rename.as_mut().unwrap().text = "-K7".into();
        h.key(Key::Enter);
        assert!(h.view.rename.is_none());
        let mut tags: Vec<String> = h
            .doc
            .project()
            .devices()
            .map(|d| d.tag.to_string())
            .collect();
        tags.sort();
        assert_eq!(tags, ["-K1", "-K7"]);
    }

    #[test]
    fn right_click_on_a_free_pin_opens_its_device_menu_not_the_canvas_menu() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/contactors/main_3p", None);
        h.click(40.0, 120.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let symbol = h.doc.project().symbols().next().expect("placed").id;
        let pin = h
            .doc
            .project()
            .symbol(symbol)
            .and_then(|s| {
                h.view
                    .editor
                    .catalog
                    .get(&s.symbol.0)
                    .map(|d| d.connections[0].at)
            })
            .expect("a pin");
        let at = h
            .doc
            .project()
            .symbol(symbol)
            .map(|s| s.placement.apply(novo_core::Point::new(pin[0], pin[1])))
            .unwrap();
        h.click(at.x, at.y, egui::PointerButton::Secondary);
        let menu = h.view.menu.as_ref().expect("a context menu opened");
        assert!(!menu.empty, "the pin belongs to the part: its own menu");
    }

    #[test]
    fn right_click_on_three_wires_offers_three_phase_first() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/protection/fuse_3p", None);
        h.click(40.0, 40.0, egui::PointerButton::Primary);
        h.view.editor.begin_place("iec/contactors/main_3p", None);
        h.click(40.0, 120.0, egui::PointerButton::Primary);
        h.view.editor.begin_wire();
        for x in [40.0, 48.0, 56.0] {
            h.click(x, 56.0, egui::PointerButton::Primary);
            h.click(x, 120.0, egui::PointerButton::Primary);
        }
        h.view.editor.leave_tool();
        assert_eq!(h.doc.project().wires().count(), 3);
        let wires: Vec<AnyId> = h.doc.project().wires().map(|w| AnyId::Wire(w.id)).collect();
        h.view.select(&wires);
        h.click(48.0, 88.0, egui::PointerButton::Secondary);
        let menu = h.view.menu.as_ref().expect("context menu");
        assert_eq!(
            menu.potentials.declare[0].label,
            "Declare source: 3~ 400 V (L1, L2, L3)"
        );
        assert!(!menu.empty);
    }

    /// Right-click a feed placed at screen height `y_from_bottom` above the
    /// canvas bottom, click the chip `name`, and report the feed's potential.
    fn pick_chip_at(y_from_bottom: f32, name: &str) -> String {
        let mut h = Harness::new();
        h.view
            .editor
            .begin_place("iec/connectivity/potential_feed", None);
        let bottom = h.view.rect.height() - y_from_bottom;
        // Feeds stay on the sheet: pan so that a point on it lies where the
        // test wants the feed on the screen.
        let on_sheet = h
            .view
            .canvas
            .viewport
            .world_to_screen(Vec2::new(100.0, 100.0));
        h.view
            .canvas
            .viewport
            .pan_by_screen(Vec2::new(200.0, bottom) - on_sheet);
        let world = h
            .view
            .canvas
            .viewport
            .screen_to_world(Vec2::new(200.0, bottom));
        let (x, y) = (f64::from(world.x), f64::from(world.y));
        h.click(x, y, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let feed = h.doc.project().symbols().next().expect("feed").id;
        h.view.select(&[AnyId::Symbol(feed)]);
        h.click(x, y, egui::PointerButton::Secondary);
        h.frame(Vec::new());
        let menu = h.view.menu.as_ref().expect("context menu");
        let at = menu
            .feed
            .as_ref()
            .and_then(|f| f.chips.iter().position(|c| c.name == name))
            .expect("chip");
        let rect = menu.chip_rects[at];
        assert!(
            h.ctx.content_rect().contains_rect(rect),
            "chip {rect:?} is off screen"
        );
        let pos = rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![egui::Event::PointerMoved(pos)]);
        h.frame(vec![button(true)]);
        h.frame(vec![button(false)]);
        h.frame(Vec::new());
        let SymbolRole::PotentialFeed { potential } =
            h.doc.project().symbol(feed).unwrap().role.clone()
        else {
            panic!("not a feed");
        };
        h.doc.project().potential(potential).unwrap().name.clone()
    }

    #[test]
    fn the_feed_menu_keeps_its_place_and_size_from_frame_to_frame() {
        let mut h = Harness::new();
        h.view
            .editor
            .begin_place("iec/connectivity/potential_feed", None);
        let low = Vec2::new(200.0, h.view.rect.height() - 30.0);
        let on_sheet = h
            .view
            .canvas
            .viewport
            .world_to_screen(Vec2::new(100.0, 100.0));
        h.view.canvas.viewport.pan_by_screen(low - on_sheet);
        let world = h.view.canvas.viewport.screen_to_world(low);
        let (x, y) = (f64::from(world.x), f64::from(world.y));
        h.click(x, y, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let feed = h.doc.project().symbols().next().unwrap().id;
        h.view.select(&[AnyId::Symbol(feed)]);
        h.click(x, y, egui::PointerButton::Secondary);
        let mut seen = Vec::new();
        for _ in 0..8 {
            h.frame(Vec::new());
            let menu = h.view.menu.as_ref().unwrap();
            seen.push((menu.size, menu.chip_rects.clone()));
        }
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "{seen:?}");
    }

    #[test]
    fn a_chip_of_the_feed_menu_works_near_the_top_of_the_canvas() {
        assert_eq!(pick_chip_at(700.0, "+24 V"), "+24 V");
    }

    #[test]
    fn a_chip_of_the_feed_menu_works_low_on_the_canvas() {
        assert_eq!(pick_chip_at(30.0, "+24 V"), "+24 V");
        assert_eq!(pick_chip_at(30.0, "L3"), "L3");
    }

    /// Places a fuse and a contactor facing it at `x`, which leaves
    /// proposals.
    fn with_proposals(h: &mut Harness, x: f64) {
        h.view
            .editor
            .set_connect_mode(crate::tool::ConnectMode::Ask);
        h.view.editor.begin_place("iec/protection/fuse_3p", None);
        h.click(x, 40.0, egui::PointerButton::Primary);
        h.view.editor.begin_place("iec/contactors/main_3p", None);
        h.click(x, 120.0, egui::PointerButton::Primary);
        assert_eq!(h.view.editor.proposals().len(), 3);
        assert_eq!(h.doc.project().wires().count(), 0);
    }

    #[test]
    fn select_where_it_goes_selects_while_show_only_lights() {
        let mut h = Harness::new();
        h.view.show_where(vec![ItemId(7), ItemId(8)], false);
        assert!(h.view.canvas.selection.is_empty());
        assert_eq!(h.view.where_lit(), vec![ItemId(7), ItemId(8)]);
        h.view.show_where(vec![ItemId(7), ItemId(8)], true);
        assert_eq!(h.view.canvas.selection.ids(), [ItemId(7), ItemId(8)]);
        assert!(h.view.where_lit().is_empty());
    }

    #[test]
    fn the_lit_potential_goes_out_when_the_selection_changes() {
        let mut h = Harness::new();
        let lit = vec![ItemId(7)];
        h.view.where_shown = Some((lit.clone(), Vec::new()));
        assert_eq!(h.view.where_lit(), lit);
        h.view
            .canvas
            .selection
            .apply([ItemId(3)], SelectOp::Replace);
        assert!(h.view.where_lit().is_empty());
        assert!(h.view.where_shown.is_none());
    }

    #[test]
    fn the_highlight_follows_the_pointer_tab_holds_it_and_delete_declines() {
        let mut h = Harness::new();
        with_proposals(&mut h, 40.0);
        let mid = |h: &Harness, i: usize| {
            let f = &h.view.editor.proposals()[i];
            ((f.a.x + f.b.x) / 2.0, (f.a.y + f.b.y) / 2.0)
        };
        let px = 1.0 / f64::from(h.view.canvas.viewport.zoom);
        // The pointer picks the nearest proposal.
        let (x, y) = mid(&h, 2);
        h.hover(x, y);
        assert_eq!(h.view.editor.highlighted(), Some(2));
        // Tab moves on and holds there while the pointer stays near...
        h.key(Key::Tab);
        assert_eq!(h.view.editor.highlighted(), Some(0));
        h.hover(x, y + 10.0 * px);
        assert_eq!(h.view.editor.highlighted(), Some(0));
        // ...and lets go once it travels more than 24 px.
        h.hover(x, y + 30.0 * px);
        assert_eq!(h.view.editor.highlighted(), Some(2));
        // Delete on the highlighted one declines it and draws nothing.
        h.key(Key::Delete);
        assert_eq!(h.view.editor.proposals().len(), 2);
        assert_eq!(h.doc.project().wires().count(), 0);
        assert!(h.doc.project().symbols().count() == 2);
        // Enter takes the highlighted one, the one under the pointer.
        let (x, y) = mid(&h, 1);
        h.hover(x, y);
        let target = h.view.editor.proposals()[1];
        h.key(Key::Enter);
        assert_eq!(h.doc.project().wires().count(), 1);
        let wire = h.doc.project().wires().next().unwrap();
        let ends = [wire.from, wire.to];
        assert!(ends.contains(&target.from) && ends.contains(&target.to));
        // Away from the highlighted proposal Delete is the usual delete: it
        // removes the selection (the contactor just placed), not a proposal.
        let selected = h.view.selection();
        assert!(!selected.is_empty());
        h.hover(x + 60.0 * px, y);
        let before = h.doc.project().symbols().count();
        h.key(Key::Delete);
        assert_eq!(h.doc.project().symbols().count(), before - 1);
    }

    #[test]
    fn a_page_change_drops_the_proposals() {
        let mut h = Harness::new();
        let first = h.page;
        let page = h.view.editor.new_page(&mut h.doc, first).unwrap();
        with_proposals(&mut h, 40.0);
        h.hover(150.0, 150.0);
        h.key(Key::PageDown);
        assert_eq!(h.view.take_page_request(), Some(page));
        assert!(h.view.editor.proposals().is_empty());
        h.page = page;
        h.frame(Vec::new());
        h.key(Key::Enter);
        assert_eq!(h.doc.project().wires().count(), 0);
        // A page the shell opens some other way (the page list) does too.
        h.page = first;
        h.frame(Vec::new());
        with_proposals(&mut h, 120.0);
        h.page = page;
        h.frame(Vec::new());
        assert!(h.view.editor.proposals().is_empty());
        h.key(Key::Enter);
        assert_eq!(h.doc.project().wires().count(), 0);
    }

    #[test]
    fn undo_drops_the_proposals() {
        let mut h = Harness::new();
        with_proposals(&mut h, 40.0);
        let changes = h.doc.undo().unwrap().unwrap();
        h.view.document_changed(&h.doc, &changes);
        assert!(h.view.editor.proposals().is_empty());
        let changes = h.doc.redo().unwrap().unwrap();
        h.view.document_changed(&h.doc, &changes);
        h.frame(Vec::new());
        h.key(Key::Enter);
        assert_eq!(h.doc.project().wires().count(), 0);
    }

    #[test]
    fn new_page_then_page_up_and_down() {
        let mut h = Harness::new();
        let first = h.page;
        h.click(100.0, 100.0, egui::PointerButton::Secondary);
        assert_eq!(h.view.menu.as_ref().map(|m| m.page), Some(first));
        h.view.menu = None;
        let page = h.view.editor.new_page(&mut h.doc, first).unwrap();
        assert_eq!(h.doc.project().page(page).unwrap().name, "2");
        h.hover(100.0, 100.0);
        h.key(Key::PageDown);
        assert_eq!(h.view.take_page_request(), Some(page));
        h.page = page;
        h.frame(Vec::new());
        h.hover(100.0, 100.0);
        h.key(Key::PageUp);
        assert_eq!(h.view.take_page_request(), Some(first));
        h.page = first;
        h.frame(Vec::new());
        h.key(Key::PageUp);
        assert_eq!(h.view.take_page_request(), None);
    }

    #[test]
    fn enter_does_not_repeat_and_empty_canvas_menu_offers_repeat() {
        let mut h = Harness::new();
        h.view.editor.begin_wire();
        h.hover(100.0, 100.0);
        h.key(Key::Escape);
        assert!(!h.view.editor.tool_active());
        // Enter is for proposals, not repeat-last-tool.
        h.key(Key::Enter);
        assert!(!h.view.editor.tool_active());
        h.click(100.0, 100.0, egui::PointerButton::Secondary);
        let menu = h.view.menu.as_ref().expect("context menu");
        assert!(menu.empty);
        assert!(h.view.editor.repeat_label().is_some());
    }

    fn pin_at(doc: &Document, origin: Point, name: &str) -> Point {
        let s = doc
            .project()
            .symbols()
            .find(|s| s.placement.origin == origin)
            .unwrap();
        s.pin_position(s.pin_index(name).unwrap()).unwrap()
    }

    /// A coil with one wire leaving its first pin up, along a bend, to an
    /// open end; returns the wire and the bend.
    fn wire_with_a_corner(h: &mut Harness) -> (novo_core::WireId, Point) {
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let sym = h.doc.project().symbols().next().unwrap().id;
        let origin = h.doc.project().symbol(sym).unwrap().placement.origin;
        let a1 = pin_at(&h.doc, origin, "A1");
        let corner = Point::new(a1.x, a1.y - 30.0);
        let page = h.page;
        let (wire, _) = h
            .doc
            .transact("Wire", |tx| {
                let wire = tx.connect_on(
                    page,
                    novo_core::Endpoint::pin(sym, 0),
                    novo_core::Endpoint::Free {
                        at: Point::new(a1.x + 40.0, a1.y - 30.0),
                    },
                )?;
                tx.update::<novo_core::Wire>(wire, |w| w.route = vec![corner])?;
                Ok(wire)
            })
            .unwrap();
        h.frame(Vec::new());
        h.frame(Vec::new());
        (wire, corner)
    }

    #[test]
    fn a_click_selects_a_corner_or_a_run_and_a_double_click_the_wire() {
        let mut h = Harness::new();
        let (wire, corner) = wire_with_a_corner(&mut h);
        // On the run beyond the bend: that run, not the wire.
        h.click(corner.x + 20.0, corner.y, egui::PointerButton::Primary);
        assert_eq!(
            h.view.wire_part,
            Some(WirePart {
                wire,
                kind: WirePartKind::Segment(1)
            })
        );
        assert!(h.view.canvas.selection.is_empty());
        // On the bend itself: the corner.
        h.click(corner.x, corner.y, egui::PointerButton::Primary);
        assert_eq!(
            h.view.wire_part,
            Some(WirePart {
                wire,
                kind: WirePartKind::Corner(0)
            })
        );
        // Esc drops the part before anything else.
        h.key(Key::Escape);
        assert_eq!(h.view.wire_part, None);
        // A double click selects the whole wire. Let the earlier clicks age
        // out, or egui counts these as a triple.
        for _ in 0..60 {
            h.frame(Vec::new());
        }
        let pos = h.screen(corner.x + 20.0, corner.y);
        h.frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            h.frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        h.frame(Vec::new());
        assert_eq!(h.view.canvas.selection.ids(), [item_id(wire)]);
        assert_eq!(h.view.wire_part, None);
    }

    #[test]
    fn dragging_a_corner_moves_it_and_dragging_an_end_run_slides_its_corner() {
        let mut h = Harness::new();
        let (wire, corner) = wire_with_a_corner(&mut h);
        let route = |h: &Harness| h.doc.project().wire(wire).unwrap().route.clone();
        // Every stretch of the wire runs horizontally or vertically.
        let orthogonal = |h: &Harness| {
            let p = h.doc.project();
            let w = p.wire(wire).unwrap();
            let mut pts = vec![p.endpoint_position(w.from).unwrap()];
            pts.extend(w.route.iter().copied());
            pts.push(p.endpoint_position(w.to).unwrap());
            pts.windows(2)
                .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6)
        };
        let near = |h: &Harness, at: Point, tol: f64| {
            route(h)
                .iter()
                .find(|c| (c.x - at.x).abs() <= tol && (c.y - at.y).abs() <= tol)
                .copied()
        };
        assert!(orthogonal(&h));
        let depth = h.doc.undo_depth();
        let step = h.view.editor.grid;
        // The run reaching the open end slides its corner along itself, and
        // the run to the pin stays vertical.
        h.drag(
            (corner.x + 20.0, corner.y),
            (corner.x + 30.0, corner.y + 10.0),
        );
        assert!(orthogonal(&h));
        let slid = near(&h, Point::new(corner.x + 10.0, corner.y), step).expect("the slid corner");
        assert!((slid.y - corner.y).abs() < 1e-6, "{slid:?}");
        assert_eq!(h.doc.undo_depth(), depth + 1);
        // The corner itself follows the pointer, in one undo step, and the
        // stretches at it stay straight.
        h.drag((slid.x, slid.y), (slid.x - 10.0, slid.y - 10.0));
        assert!(orthogonal(&h));
        let first = near(&h, Point::new(slid.x - 10.0, slid.y - 10.0), step).expect("the corner");
        assert_eq!(h.doc.undo_depth(), depth + 2);
        let after = first;
        // Esc mid-drag puts it back.
        let before = route(&h);
        let a = h.screen(after.x, after.y);
        let b = h.screen(after.x + 10.0, after.y + 10.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![egui::Event::PointerMoved(a)]);
        h.frame(vec![button(a, true)]);
        for i in 1..=4 {
            h.frame(vec![egui::Event::PointerMoved(
                a + (b - a) * (i as f32 / 4.0),
            )]);
        }
        assert!(h.view.part_drag.is_some());
        h.key(Key::Escape);
        h.frame(vec![button(b, false)]);
        assert_eq!(route(&h), before);
    }

    #[test]
    fn right_click_on_a_wire_selects_the_whole_wire() {
        let mut h = Harness::new();
        let (wire, corner) = wire_with_a_corner(&mut h);
        h.click(corner.x + 20.0, corner.y, egui::PointerButton::Secondary);
        assert_eq!(h.view.canvas.selection.ids(), [item_id(wire)]);
        assert!(h.view.menu.is_some());
    }

    #[test]
    fn delete_on_a_selected_run_deletes_the_wire() {
        let mut h = Harness::new();
        let (wire, corner) = wire_with_a_corner(&mut h);
        h.click(corner.x + 20.0, corner.y, egui::PointerButton::Primary);
        h.key(Key::Delete);
        assert!(h.doc.project().wire(wire).is_none());
        assert_eq!(h.view.wire_part, None);
    }

    #[test]
    fn a_double_click_on_a_wire_does_not_start_a_new_one() {
        let mut h = Harness::new();
        let (_, corner) = wire_with_a_corner(&mut h);
        for _ in 0..60 {
            h.frame(Vec::new());
        }
        let pos = h.screen(corner.x + 20.0, corner.y);
        h.frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false, true, false] {
            h.frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        h.frame(Vec::new());
        assert!(!h.view.editor.tool_active());
        assert_eq!(h.doc.project().wires().count(), 1);
    }

    #[test]
    fn delete_on_a_corner_the_wire_needs_is_refused_with_a_reason() {
        let mut h = Harness::new();
        let (wire, corner) = wire_with_a_corner(&mut h);
        let depth = h.doc.undo_depth();
        h.click(corner.x, corner.y, egui::PointerButton::Primary);
        h.key(Key::Delete);
        // The only bend of an L cannot go without a diagonal.
        assert_eq!(h.doc.project().wire(wire).unwrap().route.len(), 1);
        assert_eq!(h.doc.undo_depth(), depth, "no empty undo step");
        assert!(
            h.view
                .editor
                .notice()
                .is_some_and(|n| n.contains("right angles")),
            "{:?}",
            h.view.editor.notice()
        );
        assert_eq!(h.view.wire_part, None);
    }

    #[test]
    fn a_drag_from_a_pin_connects_without_w() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.click(140.0, 120.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
        let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
        // Hovering the pin shows it can be dragged from.
        h.hover(a.x, a.y);
        assert!(h.view.editor.pin_hovered());
        h.drag((a.x, a.y), (b.x, b.y));
        assert_eq!(h.doc.project().wires().count(), 1);
        assert!(!h.view.editor.tool_active());
    }

    #[test]
    fn a_press_just_off_a_pin_starts_a_wire_and_does_not_box_select() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.click(140.0, 120.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let a = pin_at(&h.doc, Point::new(60.0, 60.0), "A2");
        let b = pin_at(&h.doc, Point::new(140.0, 120.0), "A1");
        // Within the pin target but outside the old, smaller one.
        let off = f64::from(PIN_RADIUS - 1.0) / f64::from(h.view.canvas.viewport.zoom);
        h.drag((a.x - off, a.y), (b.x, b.y));
        assert_eq!(h.doc.project().wires().count(), 1);
        assert!(h.view.canvas.selection.is_empty());
    }

    #[test]
    fn dragging_an_object_moves_it_without_m() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let at = |h: &Harness| h.doc.project().symbols().next().unwrap().placement.origin;
        let before = at(&h);
        // Press on the body between the pins, drag 40 mm right, 20 down.
        let (a1, a2) = (pin_at(&h.doc, before, "A1"), pin_at(&h.doc, before, "A2"));
        // A point on the symbol's body that the canvas picks and no pin
        // target covers.
        let tol = h
            .view
            .canvas
            .viewport
            .screen_to_world_len(h.view.canvas.pick_tolerance);
        let zoom = h.view.canvas.viewport.zoom;
        let scene = h.view.scene.as_ref().unwrap().scene();
        let mid = (0..200)
            .map(|i| {
                (
                    a1.x - 20.0 + f64::from(i % 20) * 2.0,
                    a1.y + f64::from(i / 20) * 1.6,
                )
            })
            .find(|&(x, y)| {
                let far = |p: Point| (p.x - x).hypot(p.y - y) * f64::from(zoom) > 12.0;
                far(a1)
                    && far(a2)
                    && scene
                        .pick(Vec2::new(x as f32, y as f32), tol, zoom)
                        .is_some()
            })
            .expect("a pickable body point");
        h.drag(mid, (mid.0 + 40.0, mid.1 + 20.0));
        let after = at(&h);
        assert_eq!(after, Point::new(before.x + 40.0, before.y + 20.0));
        assert!(!h.view.editor.tool_active());
    }

    #[test]
    fn dragging_a_tag_moves_the_text_and_not_the_device() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let sym = h.doc.project().symbols().next().unwrap().id;
        let origin = h.doc.project().symbol(sym).unwrap().placement.origin;
        let depth = h.doc.undo_depth();
        let scene = h.view.scene.as_ref().unwrap().scene();
        let id = item_id(AnyId::Symbol(sym));
        let tag = scene.get(id).unwrap().labels[0].clone();
        let grab = tag.bounds().center();
        let grab = (f64::from(grab.x), f64::from(grab.y));
        h.drag(grab, (grab.0 + 20.0, grab.1 + 10.0));
        assert_eq!(
            h.doc.project().symbol(sym).unwrap().placement.origin,
            origin
        );
        assert_eq!(h.doc.undo_depth(), depth + 1);
        let record = h.doc.project().texts_of(sym).into_iter().next().unwrap();
        let at = h.doc.project().text_position(record).unwrap();
        // The move snaps to the grid, so it is within one step of the drag.
        let step = h.view.editor.grid;
        assert!(
            (at.x - (f64::from(tag.pos.x) + 20.0)).abs() <= step,
            "{at:?}"
        );
        assert!(
            (at.y - (f64::from(tag.pos.y) + 10.0)).abs() <= step,
            "{at:?}"
        );
        assert!(at.x > f64::from(tag.pos.x) && at.y > f64::from(tag.pos.y));
        assert!(h.view.label_drag.is_none());
    }

    #[test]
    fn dragging_a_note_stores_an_offset_and_leaves_the_device() {
        use novo_canvas::model::{NOTE_DX, NOTE_DY, NoteAnchor, NoteDensity, SymbolNote};
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let sym = h.doc.project().symbols().next().unwrap().id;
        h.view.set_notes(vec![SymbolNote {
            symbol: sym,
            lines: vec!["13-14 2.1".into()],
            warning: false,
            anchor: NoteAnchor::Right,
            rows: Vec::new(),
            density: NoteDensity::default(),
            fade: Default::default(),
        }]);
        h.frame(vec![]);
        let origin = h.doc.project().symbol(sym).unwrap().placement.origin;
        let depth = h.doc.undo_depth();
        let note_at = |h: &Harness| {
            let scene = h.view.scene.as_ref().unwrap().scene();
            let item = scene.get(item_id(AnyId::Symbol(sym))).unwrap();
            item.labels.last().unwrap().bounds()
        };
        let before = note_at(&h);
        let grab = before.center();
        let grab = (f64::from(grab.x), f64::from(grab.y));
        h.drag(grab, (grab.0 + 20.0, grab.1 + 10.0));
        h.frame(vec![]);
        let s = h.doc.project().symbol(sym).unwrap();
        assert_eq!(s.placement.origin, origin, "the device stays");
        assert_eq!(h.doc.undo_depth(), depth + 1);
        assert!(s.properties.contains_key(NOTE_DX) && s.properties.contains_key(NOTE_DY));
        // The note now sits where it was dragged to (within a grid step).
        let after = note_at(&h);
        let step = h.view.editor.grid as f32;
        assert!(
            (after.min.x - before.min.x - 20.0).abs() <= step
                && (after.min.y - before.min.y - 10.0).abs() <= step,
            "{before:?} -> {after:?}"
        );
        assert!(h.view.label_drag.is_none());
    }

    /// A point the canvas picks as `sym` that no pin target covers.
    fn body_point(h: &Harness, sym: novo_core::SymbolId) -> (f64, f64) {
        let tol = h
            .view
            .canvas
            .viewport
            .screen_to_world_len(h.view.canvas.pick_tolerance);
        let zoom = h.view.canvas.viewport.zoom;
        let scene = h.view.scene.as_ref().unwrap();
        let s = h.doc.project().symbol(sym).unwrap();
        let pins: Vec<Point> = (0..s.pins.len() as u16)
            .filter_map(|i| s.pin_position(i))
            .collect();
        let o = s.placement.origin;
        (0..1600)
            .map(|i| {
                (
                    o.x - 20.0 + f64::from(i % 40),
                    o.y - 20.0 + f64::from(i / 40),
                )
            })
            .find(|&(x, y)| {
                let far = |p: &Point| (p.x - x).hypot(p.y - y) * f64::from(zoom) > 12.0;
                pins.iter().all(far)
                    && scene
                        .scene()
                        .pick(Vec2::new(x as f32, y as f32), tol, zoom)
                        .and_then(|hit| scene.model_id(hit.id))
                        == Some(AnyId::Symbol(sym))
            })
            .expect("a pickable body point")
    }

    #[test]
    fn dragging_a_contact_onto_a_coil_links_it_in_one_step() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.begin_place("iec/contacts/no", None);
        h.click(160.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let mut syms: Vec<_> = h
            .doc
            .project()
            .symbols()
            .map(|s| (s.id, s.placement.origin))
            .collect();
        syms.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        let (coil, contact) = (syms[0].0, syms[1].0);
        let before = h.doc.project().devices().count();
        let depth = h.doc.undo_depth();
        h.drag(body_point(&h, contact), body_point(&h, coil));
        let device = h.doc.project().symbol(coil).unwrap().device();
        assert_eq!(h.doc.project().symbol(contact).unwrap().device(), device);
        assert_eq!(h.doc.project().devices().count(), before - 1);
        assert_eq!(h.doc.undo_depth(), depth + 1);
        assert!(
            h.view
                .editor
                .notice()
                .is_some_and(|n| n.starts_with("Linked to"))
        );
        assert!(
            !h.view.editor.notice_is_refusal(),
            "a link that worked is not drawn as an error"
        );
    }

    #[test]
    fn refusal_mark_fades_only_at_the_end_and_never_with_reduced_motion() {
        let ms = Duration::from_millis;
        assert_eq!(refusal_alpha(ms(0), false), 1.0);
        assert_eq!(refusal_alpha(ms(2000), false), 1.0);
        let end = refusal_alpha(ms(2425), false);
        assert!(end > 0.3 && end < 0.7, "{end}");
        assert_eq!(refusal_alpha(ms(2500), false), 0.0);
        assert_eq!(refusal_alpha(ms(2490), true), 1.0);
        assert_eq!(refusal_alpha(ms(2500), true), 0.0);
    }

    #[test]
    fn a_refused_wire_start_leaves_a_mark_with_the_reason_and_a_good_click_clears_it() {
        let mut h = Harness::new();
        h.view.editor.begin_wire();
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        let mark = h.view.refusal.as_ref().expect("a refused click is marked");
        assert!(!mark.reason.is_empty());
        assert_eq!(Some(mark.reason.as_str()), h.view.editor.notice());
        h.view.editor.leave_tool();
        h.view.editor.begin_place("iec/contacts/no", None);
        h.click(220.0, 60.0, egui::PointerButton::Primary);
        assert!(h.view.refusal.is_none());
    }

    #[test]
    fn the_wire_tool_labels_the_pin_it_would_connect_to_and_only_then() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(60.0, 60.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let origin = h.doc.project().symbols().next().unwrap().placement.origin;
        let pin = pin_at(&h.doc, origin, "A1");
        h.view.editor.begin_wire();
        h.hover(pin.x, pin.y);
        h.frame(vec![]);
        let (_, text) = h.view.snap_label.as_ref().expect("a label on the pin");
        assert!(text.ends_with("A1"), "{text}");
        // Away from every pin there is no label.
        h.hover(200.0, 150.0);
        h.frame(vec![]);
        assert!(h.view.snap_label.is_none());
        // And the Select tool never shows one.
        h.view.editor.leave_tool();
        h.hover(pin.x, pin.y);
        h.frame(vec![]);
        assert!(h.view.snap_label.is_none());
    }

    #[test]
    fn dragging_with_a_symbol_on_the_pointer_places_a_row() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/contacts/no", None);
        let depth = h.doc.undo_depth();
        h.drag((60.0, 60.0), (220.0, 62.0));
        let n = h.doc.project().symbols().count();
        assert!(n >= 3, "{n} symbols");
        assert_eq!(h.doc.undo_depth(), depth + 1);
        assert!(h.view.canvas.selection.is_empty());
        // The symbol stays on the pointer for the next one.
        assert!(matches!(h.view.editor.tool(), Tool::Place(_)));
    }

    #[test]
    fn the_wheel_during_a_row_drag_changes_the_pitch_and_does_not_zoom() {
        let mut h = Harness::new();
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/contacts/no", None);
        let a = h.screen(60.0, 60.0);
        let b = h.screen(220.0, 62.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![egui::Event::PointerMoved(a)]);
        h.frame(vec![button(a, true)]);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            h.frame(vec![egui::Event::PointerMoved(a + (b - a) * t)]);
        }
        assert!(h.view.editor.row_active(), "a row is in progress");
        let zoom = h.view.canvas.viewport.zoom;
        let wheel = |dy: f32| egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![wheel(1.0)]);
        h.frame(vec![wheel(1.0)]);
        assert_eq!(h.view.canvas.viewport.zoom, zoom, "the wheel did not zoom");
        let wide = h.view.editor.status(&h.doc, h.page);
        h.frame(vec![wheel(-1.0)]);
        h.frame(vec![wheel(-1.0)]);
        h.frame(vec![wheel(-1.0)]);
        assert_eq!(h.view.canvas.viewport.zoom, zoom);
        let narrow = h.view.editor.status(&h.doc, h.page);
        assert_ne!(
            wide, narrow,
            "the hint shows another pitch: {wide:?} {narrow:?}"
        );
    }

    #[test]
    fn the_click_that_closes_a_menu_does_not_place() {
        let mut h = Harness::new();
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(100.0, 100.0, egui::PointerButton::Secondary);
        assert!(h.view.menu.is_some());
        // Outside the menu, whatever rows it has.
        h.click(400.0, 400.0, egui::PointerButton::Primary);
        assert!(h.view.menu.is_none());
        assert_eq!(h.doc.project().symbols().count(), 0);
        // The next click places as usual.
        h.click(160.0, 160.0, egui::PointerButton::Primary);
        assert_eq!(h.doc.project().symbols().count(), 1);
    }

    #[test]
    fn shift_r_is_not_r() {
        let mut h = Harness::new();
        h.view.editor.begin_place("iec/coils/relay", None);
        h.hover(100.0, 100.0);
        h.frame(vec![egui::Event::Key {
            key: Key::R,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        }]);
        assert!(
            matches!(h.view.editor.tool(), Tool::Place(p) if p.rotation == novo_core::Rotation::R0)
        );
        h.key(Key::R);
        assert!(
            matches!(h.view.editor.tool(), Tool::Place(p) if p.rotation == novo_core::Rotation::R90)
        );
    }

    /// A second page added the way the shell does it (not through the
    /// editor, which would leave the tool itself), with a relay on the
    /// first page at (100, 100). Returns the new page and the relay.
    fn two_pages(h: &mut Harness) -> (PageId, novo_core::SymbolId) {
        h.view.editor.auto_connect = false;
        h.view.editor.begin_place("iec/coils/relay", None);
        h.click(100.0, 100.0, egui::PointerButton::Primary);
        h.view.editor.leave_tool();
        let sym = h.doc.project().symbols().next().unwrap().id;
        let (page, _) = h.doc.transact("Add page", |tx| tx.add_page("2")).unwrap();
        (page, sym)
    }

    fn placement(h: &Harness, sym: novo_core::SymbolId) -> novo_core::Placement {
        h.doc.project().symbol(sym).unwrap().placement
    }

    #[test]
    fn a_move_in_hand_does_not_survive_a_page_change() {
        let mut h = Harness::new();
        let (page, sym) = two_pages(&mut h);
        let before = placement(&h, sym);
        h.view.select(&[AnyId::Symbol(sym)]);
        h.hover(100.0, 100.0);
        h.key(Key::M);
        assert!(matches!(h.view.editor.tool(), Tool::Move(_)));
        let depth = h.doc.undo_depth();
        // The shell opens the other page (the page list).
        h.page = page;
        h.frame(Vec::new());
        assert!(!h.view.editor.tool_active());
        assert!(!h.view.editor.in_progress());
        h.click(160.0, 160.0, egui::PointerButton::Primary);
        assert_eq!(placement(&h, sym), before);
        assert_eq!(h.doc.undo_depth(), depth);
    }

    #[test]
    fn a_wire_in_progress_does_not_survive_a_page_change() {
        let mut h = Harness::new();
        let (page, _) = two_pages(&mut h);
        let a2 = pin_at(&h.doc, Point::new(100.0, 100.0), "A2");
        h.view.editor.begin_wire();
        h.click(a2.x, a2.y, egui::PointerButton::Primary);
        assert!(h.view.editor.in_progress());
        let depth = h.doc.undo_depth();
        h.page = page;
        h.frame(Vec::new());
        assert!(!h.view.editor.tool_active());
        assert!(h.view.editor.preview(&h.doc, page).wire.is_empty());
        h.click(160.0, 160.0, egui::PointerButton::Primary);
        h.click(160.0, 200.0, egui::PointerButton::Primary);
        assert_eq!(h.doc.project().wires().count(), 0);
        assert_eq!(h.doc.undo_depth(), depth);
    }

    #[test]
    fn the_selection_does_not_survive_a_page_change() {
        let mut h = Harness::new();
        let (page, sym) = two_pages(&mut h);
        let before = placement(&h, sym);
        h.view.select(&[AnyId::Symbol(sym)]);
        assert_eq!(h.view.selection(), [AnyId::Symbol(sym)]);
        h.click(100.0, 100.0, egui::PointerButton::Secondary);
        assert!(h.view.menu.is_some());
        let depth = h.doc.undo_depth();
        h.page = page;
        h.frame(Vec::new());
        assert!(h.view.selection().is_empty());
        assert!(h.view.menu.is_none());
        // Keys on the new page have nothing of the old page to act on.
        h.hover(100.0, 100.0);
        for key in [Key::R, Key::X, Key::M, Key::Delete] {
            h.key(key);
        }
        h.click(160.0, 160.0, egui::PointerButton::Primary);
        assert_eq!(placement(&h, sym), before);
        assert!(h.doc.project().symbol(sym).is_some());
        assert_eq!(h.doc.undo_depth(), depth);
    }

    #[test]
    fn a_single_click_on_a_symbol_selects_it() {
        let mut h = Harness::new();
        h.view.editor.begin_place("iec/contactors/main_3p", None);
        h.click(60.0, 80.0, egui::PointerButton::Primary);
        h.key(Key::Escape);
        let sym = h.doc.project().symbols().next().unwrap().id;
        let body = h
            .view
            .editor
            .body(h.doc.project().symbol(sym).unwrap())
            .unwrap();
        let (x, y) = ((body.0.x + body.1.x) / 2.0, (body.0.y + body.1.y) / 2.0);
        h.click(x, y, egui::PointerButton::Primary);
        h.frame(Vec::new());
        assert_eq!(h.view.selection(), [AnyId::Symbol(sym)]);
    }
}
