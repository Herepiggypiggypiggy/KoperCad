//! egui integration: a canvas widget that pans, zooms, hovers, selects and
//! snaps, and paints through wgpu inside the egui render pass.
//!
//! ```ignore
//! // Once, when the app starts (eframe::CreationContext):
//! novo_canvas::widget::install(cc.wgpu_render_state.as_ref().unwrap(), 1);
//! // Every frame:
//! let out = self.view.show(ui, &self.scene);
//! if let Some(c) = out.cursor { /* c.point is the snapped world cursor */ }
//! ```
//!
//! Default controls: wheel zooms at the cursor, middle drag (or trackpad
//! scroll) pans, right drag pans once it moves past 4 points (a right click
//! stays a click: see [`CanvasOutput::context_click`]), pinch or Ctrl+wheel
//! zooms, double middle click fits the scene. Left click selects (Shift
//! adds, Ctrl toggles), left drag on empty space box-selects (left to right:
//! window, right to left: crossing). Escape climbs one rung of the ladder in
//! [`CanvasView::escape_with`]: cancel the step, leave the tool, clear the
//! selection.

use crate::geom::Aabb;
use crate::grid::{Grid, GridStyle};
use crate::marks::{self, MarkKind, Marks, Placed};
use crate::render::{self, CanvasRenderer, FrameData, GpuCanvas, KeyedMesh, TargetConfig};
use crate::scene::{BoxMode, Hit, ItemId, Scene};
use crate::selection::click_modifiers;
use crate::selection::{SelectOp, Selection};
use crate::shape::{Primitive, Shape};
use crate::snap::{self, SnapKind, SnapSettings, Snapped};
use crate::style::{Color, Stroke};
use crate::tessellate::{self, Highlight, Mesh, SceneMesh, Tessellator};
use crate::viewport::Viewport;
use glam::Vec2;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Zoom to selection shows at least this many millimetres each way.
const FILL_MIN_EXTENT: f32 = 60.0;

/// Set once [`install_with`] has registered the pipeline.
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// GPU buffers of a canvas not painted for this long are freed (a closed or
/// long hidden page tab). They are rebuilt if the canvas shows again.
const IDLE_CANVAS_TTL: Duration = Duration::from_secs(30);

/// Registers the canvas pipeline with egui's wgpu renderer. Call once at
/// start-up. `msaa_samples` must be the sample count eframe renders with,
/// i.e. `NativeOptions::multisampling` (`0` and `1` both mean off), or
/// pipeline creation fails validation.
pub fn install(render_state: &egui_wgpu::RenderState, msaa_samples: u32) {
    let target = TargetConfig {
        format: render_state.target_format,
        msaa_samples: msaa_samples.max(1),
        depth_format: None,
    };
    install_with(render_state, target);
}

/// Like [`install`] with full control over the target description.
pub fn install_with(render_state: &egui_wgpu::RenderState, target: TargetConfig) {
    let renderer = CanvasRenderer::new(&render_state.device, target);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(CanvasResources {
            renderer,
            canvases: HashMap::new(),
        });
    INSTALLED.store(true, Ordering::Relaxed);
}

/// Whether the canvas renderer is installed. Without it (no wgpu adapter,
/// or `install` never called) [`CanvasView::show`] paints an error notice
/// instead of the drawing.
pub fn is_installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}

struct CanvasResources {
    renderer: CanvasRenderer,
    canvases: HashMap<u64, (GpuCanvas, Instant)>,
}

struct CanvasCallback {
    id: u64,
    frame: FrameData,
}

impl egui_wgpu::CallbackTrait for CanvasCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(res) = resources.get_mut::<CanvasResources>() {
            let CanvasResources { renderer, canvases } = res;
            let now = Instant::now();
            canvases.retain(|&id, (_, used)| id == self.id || now - *used < IDLE_CANVAS_TTL);
            let (canvas, used) = canvases
                .entry(self.id)
                .or_insert_with(|| (renderer.create_canvas(device), now));
            *used = now;
            canvas.prepare(device, queue, &self.frame);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(res) = resources.get::<CanvasResources>()
            && let Some((canvas, _)) = res.canvases.get(&self.id)
        {
            res.renderer.paint(pass, canvas);
        }
    }
}

/// Colours of everything the canvas draws itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasStyle {
    pub background: Color,
    pub grid_minor: Color,
    pub grid_major: Color,
    pub selection: Highlight,
    pub hover: Highlight,
    /// Items related to the selection (what a coil switches, a net).
    pub related: Highlight,
    pub band_window: Color,
    pub band_crossing: Color,
    pub snap_marker: Color,
    /// Mark colours (docs/DESIGN.md §5). Copper is never a mark colour.
    /// The defaults read on the canvas's default white sheet; the app's dark
    /// theme maps its own (agreed with the layout thread): proposal INFO at
    /// 55%, override #989691, added #7FB086, modified #D6A55C and removed
    /// #E0766C at 50%, mark text #C4C2BD.
    pub proposal: Color,
    pub warning: Color,
    pub error: Color,
    pub override_mark: Color,
    pub added: Color,
    pub modified: Color,
    pub removed: Color,
    /// Text of mark hints and hover notes.
    pub mark_text: Color,
    /// The speech bubble of a review note.
    pub note: Color,
}

impl Default for CanvasStyle {
    fn default() -> Self {
        Self {
            background: Color::WHITE,
            grid_minor: Color::rgb(200, 205, 212),
            grid_major: Color::rgb(160, 168, 180),
            selection: Highlight::selection(),
            hover: Highlight::hover(),
            related: Highlight {
                color: Color::rgb(0, 170, 160),
                extra_width: 2.5,
                fill_alpha: 40,
            },
            band_window: Color::rgb(40, 110, 230),
            band_crossing: Color::rgb(30, 160, 80),
            snap_marker: Color::rgb(230, 60, 160),
            proposal: Color::rgba(70, 110, 160, 140),
            warning: Color::rgb(214, 150, 40),
            error: Color::rgb(200, 50, 45),
            override_mark: Color::rgb(130, 130, 135),
            added: Color::rgb(40, 150, 70),
            modified: Color::rgb(214, 150, 40),
            removed: Color::rgba(200, 60, 60, 150),
            mark_text: Color::rgb(40, 40, 45),
            note: Color::rgb(60, 110, 190),
        }
    }
}

/// Which built-in interactions are on. Editors (wire drawing, moving
/// symbols) switch selection off while a tool is active and read the
/// returned [`CanvasOutput`] instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interaction {
    pub pan: bool,
    pub zoom: bool,
    pub select: bool,
    pub hover: bool,
    /// Show a marker where the cursor snaps.
    pub snap_marker: bool,
    /// Run [`CanvasView::escape`] when Escape is pressed while the pointer
    /// is over the canvas. Apps that route Escape themselves (whenever the
    /// drawing has keyboard focus) turn this off and call `escape` or
    /// `escape_with` directly, so one key press climbs one rung.
    pub escape_on_hover: bool,
}

impl Default for Interaction {
    fn default() -> Self {
        Self {
            pan: true,
            zoom: true,
            select: true,
            hover: true,
            snap_marker: true,
            escape_on_hover: true,
        }
    }
}

/// A right drag pans only after the pointer has moved this many points, so
/// a plain right click stays a click (for context menus).
pub const RIGHT_PAN_THRESHOLD: f32 = 4.0;

/// What one Escape press did, top rung first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeOutcome {
    /// A step in progress was cancelled: a selection band, or the tool's
    /// current step (the wire being drawn, a move in progress).
    CancelledStep,
    /// The active tool was left, back to selection.
    LeftTool,
    /// The selection was cleared.
    ClearedSelection,
    /// Nothing to undo; the app may pass Escape on.
    Nothing,
}

/// The tool side of the Escape ladder. Editing tools (WS-06) implement it;
/// [`CanvasView::escape_with`] asks them before clearing the selection.
pub trait EscapeTarget {
    /// Cancels the step in progress. Returns false when there is none.
    fn cancel_step(&mut self) -> bool;
    /// Leaves the tool. Returns false when no tool is active.
    fn leave_tool(&mut self) -> bool;
}

#[derive(Clone, Copy, Debug)]
struct RightDrag {
    origin: egui::Pos2,
    panning: bool,
}

static NEXT_CANVAS_ID: AtomicU64 = AtomicU64::new(1);

/// State of one canvas on screen (keep one per open page).
pub struct CanvasView {
    id: u64,
    /// What the last frame drew for grid dots, in device pixels: minor width,
    /// major width and the display scale (for tests and the scene dump).
    grid_dots_drawn: std::cell::Cell<Option<[f32; 3]>>,
    labels_drawn: Vec<crate::label_plan::DrawnLabel>,
    /// The pictures of the page on the graphics card, by [`crate::Photo::key`]; `None` for one
    /// that cannot be read.
    #[cfg(feature = "model")]
    photos: std::collections::HashMap<u64, Option<egui::TextureHandle>>,
    pub viewport: Viewport,
    pub grid: Grid,
    pub snap: SnapSettings,
    pub selection: Selection,
    pub style: CanvasStyle,
    pub interaction: Interaction,
    /// Clicks and boxes add to the selection, as with Shift held: the touch
    /// bar's "Select more", for a screen with no keys.
    pub additive: bool,
    /// Pick tolerance in screen points, before the touch factor
    /// ([`Self::pick_points`]).
    pub pick_tolerance: f32,
    /// [`TOUCH_TARGET_SCALE`] while the interface has touch-sized rows.
    touch_scale: f32,
    /// Zoom factor per wheel notch.
    pub wheel_zoom_step: f32,
    /// Labels smaller than this many screen points are not drawn.
    pub min_label_size: f32,
    /// Text on screen is never smaller than this many points: smaller
    /// labels are enlarged to it, or hidden by priority when that does not
    /// fit (see [`crate::declutter`]). 0 turns the floor off.
    pub min_text_px: f32,
    /// Screen points per world unit that [`Self::reveal`] zooms in to at
    /// least: 4 shows 2.5 mm text at 10 points.
    pub reveal_zoom: f32,
    /// Screen points a revealed target keeps from the canvas edges.
    pub reveal_margin: f32,
    /// Seconds a jump ([`Self::reveal`]) takes to glide to its target; 0
    /// (the default) moves at once. Any drag, wheel or pinch stops a glide
    /// where it is.
    pub glide_secs: f32,
    /// A font family with a bold face, for [`Label::bold`](crate::Label)
    /// text. When it is `None` or not registered with egui, bold is faked
    /// with a second pass shifted along the baseline.
    pub bold_family: Option<egui::FontFamily>,
    /// At most this many labels are drawn per frame, the largest first;
    /// text costs CPU time per glyph, and a page dense enough to exceed it
    /// is too small to read anyway.
    pub label_budget: usize,
    /// Keep the drawing on whole device pixels ([`Viewport::snap_to_pixels`]).
    pub pixel_snap: bool,
    /// Proposals, problems, overrides and changes drawn over the drawing.
    pub marks: Marks,
    /// Round badges that something else paints over the drawing: the place on the page and the
    /// radius in screen points. Enlarged text steps aside for them.
    pub badges: Vec<(Vec2, f32)>,
    tessellator: Tessellator,
    mesh_cache: tessellate::ItemMeshCache,
    scene_mesh: Option<Arc<SceneMesh>>,
    highlight: Option<Arc<KeyedMesh>>,
    highlight_source: (u64, u64, u64),
    related: Vec<ItemId>,
    related_revision: u64,
    hovered: Option<ItemId>,
    hovered_hit: Option<Hit>,
    band: Option<Vec2>,
    /// What the box being dragged would select now (see `CanvasOutput`).
    band_ids: Vec<ItemId>,
    right_drag: Option<RightDrag>,
    /// A second finger joined: nothing is clicked, boxed or dragged until
    /// every finger has lifted.
    two_fingers: bool,
    fit_pending: Option<Fit>,
    /// A remembered view to show on the next frame instead of a fit.
    view_pending: Option<(Vec2, f32)>,
    /// Screen points at the bottom of the canvas that something floats
    /// over (the tool dock); a fit leaves them clear.
    pub fit_reserve_bottom: f32,
    /// Screen points on the left and right of the canvas that a card
    /// (the Inspector) floats over. While the whole sheet is in view the
    /// view is panned so the sheet is not covered, and panned back when the
    /// card goes.
    pub card_room: [f32; 2],
    /// The pan made for the card: the view it left and the points moved.
    card_shift: Option<CardShift>,
    /// The last fit, until the person moves the view or a few frames pass:
    /// panels that open or resize after the first frame change the canvas
    /// size, and the fit is redone for the new size.
    fit_settle: Option<FitSettle>,
    /// The restored view (centre, zoom) and the frames left in which a pane
    /// docking does not pan it; see [`Self::set_view`].
    restore_settle: Option<(Vec2, f32, u32)>,
    /// The canvas size last frame, so a drawer or panel that opens keeps the
    /// drawing where it is instead of moving it by half the new size.
    last_size: Option<Vec2>,
    /// Where the canvas started last frame, in window points.
    last_min: egui::Pos2,
    /// When the person last clicked the drawing (egui time).
    last_click: Option<f64>,
    /// What the app points at on the drawing this frame; see [`Self::set_pointed`].
    pointed: Aabb,
    /// What to bring into view; see [`Self::reveal`].
    reveal_pending: Option<PendingReveal>,
    /// A jump gliding to its target: where it started, where it ends and
    /// when it began (egui time).
    glide: Option<Glide>,
    stats: FrameStats,
}

struct Glide {
    from: (Vec2, f32),
    to: (Vec2, f32),
    start: f64,
}

/// A pan that kept the sheet clear of a card, so it can be undone.
#[derive(Debug, Clone, Copy)]
struct CardShift {
    room: [f32; 2],
    /// The view (centre, zoom) the card found.
    before: (Vec2, f32),
    /// The view after: a different one means the person moved it.
    after: (Vec2, f32),
}

/// Numbers for a status bar or a performance overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    pub items: usize,
    pub scene_vertices: usize,
    pub scene_triangles: usize,
    /// Milliseconds spent tessellating the scene, when it changed this frame.
    pub tessellate_ms: Option<f32>,
}

/// What happened on the canvas this frame.
pub struct CanvasOutput {
    pub response: egui::Response,
    /// Cursor in world units after snapping, when the pointer is over the canvas.
    pub cursor: Option<Snapped>,
    /// Cursor in world units without snapping.
    pub cursor_raw: Option<Vec2>,
    pub hovered: Option<ItemId>,
    /// The pick under the cursor, including which label when text is nearest.
    pub hit: Option<Hit>,
    pub selection_changed: bool,
    /// World position of a primary click, after snapping.
    pub clicked: Option<Snapped>,
    /// What a primary click hit, with the label when it landed on text, so
    /// the editor can select just a component's text.
    pub clicked_hit: Option<Hit>,
    /// World position of a primary double click, after snapping: on empty
    /// canvas it starts a wire.
    pub double_clicked: Option<Snapped>,
    /// World position of a right click that did not turn into a pan (moved
    /// less than [`RIGHT_PAN_THRESHOLD`]), or of a long press on a touch
    /// screen, after snapping. Open context menus
    /// on this rather than `response.secondary_clicked()`, whose click
    /// distance differs from the pan threshold.
    pub context_click: Option<Snapped>,
    /// A two-finger gesture is on, or a finger of one is still down. Clicks
    /// and the box select are already left out; an editor drops the drags it
    /// has of its own and ignores the response until this clears.
    pub fingers: bool,
    /// What a built-in Escape press did (see [`Interaction::escape_on_hover`]).
    pub escape: Option<EscapeOutcome>,
    /// Marks (indices into `CanvasView::marks.list`) under the cursor's
    /// glyph; their text is shown as a hover note.
    pub hovered_marks: Vec<usize>,
    /// While a selection box is dragged: how many items it would select if
    /// released now, for an "N selected" hint.
    pub band_count: Option<usize>,
}

/// `a` to `b` cut into dashes of length `dash` with `gap` between them.
/// The corners of a problem triangle of half-size `h` centred on `c`.
fn triangle(c: egui::Pos2, h: f32) -> Vec<egui::Pos2> {
    vec![
        c + egui::vec2(0.0, -h),
        c + egui::vec2(h, h * 0.8),
        c + egui::vec2(-h, h * 0.8),
    ]
}

/// The "!" inside a problem triangle: a stem and a dot.
fn bang(painter: &egui::Painter, c: egui::Pos2, h: f32, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.4, color);
    painter.line_segment(
        [c + egui::vec2(0.0, -h * 0.35), c + egui::vec2(0.0, h * 0.2)],
        stroke,
    );
    painter.circle_filled(c + egui::vec2(0.0, h * 0.5), 0.8, color);
}

fn dashes(a: Vec2, b: Vec2, dash: f32, gap: f32) -> Vec<[Vec2; 2]> {
    let len = a.distance(b);
    if len <= 0.0 || dash <= 0.0 {
        return Vec::new();
    }
    let dir = (b - a) / len;
    let mut out = Vec::new();
    let mut t = 0.0;
    while t < len {
        let e = (t + dash).min(len);
        out.push([a + dir * t, a + dir * e]);
        t = e + gap.max(f32::EPSILON);
    }
    out
}

/// Rows at least this tall are a touch interface (the theme's Touch density
/// has 36, the others under 30).
pub const TOUCH_ROW_HEIGHT: f32 = 32.0;
/// How much larger hit targets are for a finger than for a mouse.
pub const TOUCH_TARGET_SCALE: f32 = 2.0;

/// Most items a selection box lights up while it is dragged.
const BAND_HIGHLIGHT_MAX: usize = 2000;

/// Frames a [`CanvasView::reveal`] waits for its target to appear in the
/// scene before it is dropped.
pub const REVEAL_WAIT_FRAMES: u8 = 30;

/// Screen points kept around the drawing when fitting to it.
const FIT_CONTENT_MARGIN: f32 = 40.0;
/// Within this much closer than the whole sheet, a fit shows the sheet, not
/// the drawing: a fit that cuts the sheet's foot hides the title block and
/// the revision row for a drawing at most twice as large.
const FIT_SHEET_ALWAYS: f32 = 1.3;
/// The most a fit to content zooms in, in screen points per mm: 2.5 mm
/// text is then 15 points.
const FIT_CONTENT_MAX_ZOOM: f32 = 6.0;

/// How many frames after a fit the view follows the canvas size.
const FIT_SETTLE_FRAMES: u32 = 120;

#[derive(Clone, Copy, Debug)]
struct FitSettle {
    kind: Fit,
    size: Vec2,
    /// The bottom reserve the fit was made with: the dock reports its height
    /// after the canvas is drawn, so the first fit often used a stale one.
    reserve: f32,
    /// The view the fit left; a different one means something else (a
    /// reveal, a jump) moved it and the fit must not be redone over it.
    center: Vec2,
    zoom: f32,
    frames: u32,
    /// What the scene held when the fit was made: a drawing that has grown
    /// since is not refitted when the canvas changes size (a panel opening
    /// must not zoom the person's work).
    content: Option<Aabb>,
}

impl FitSettle {
    fn of(kind: Fit, viewport: &Viewport, reserve: f32) -> FitSettle {
        FitSettle {
            kind,
            size: viewport.size,
            reserve,
            center: viewport.center,
            zoom: viewport.zoom,
            frames: FIT_SETTLE_FRAMES,
            content: None,
        }
    }
}

/// What a pending fit brings into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    /// The drawing (on a page), else the whole scene.
    Content,
    /// The whole sheet.
    Sheet,
}

/// A reveal waiting for a frame whose scene holds its target.
struct PendingReveal {
    ids: Vec<ItemId>,
    area: Aabb,
    /// Fill the view with the target (Zoom to selection), not only bring it into view.
    fill: bool,
    /// Frames left before it is dropped.
    frames: u8,
}

impl Default for CanvasView {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasView {
    pub fn new() -> Self {
        Self {
            id: NEXT_CANVAS_ID.fetch_add(1, Ordering::Relaxed),
            grid_dots_drawn: std::cell::Cell::new(None),
            labels_drawn: Vec::new(),
            #[cfg(feature = "model")]
            photos: std::collections::HashMap::new(),
            viewport: Viewport::default(),
            grid: Grid::default(),
            snap: SnapSettings::default(),
            selection: Selection::new(),
            style: CanvasStyle::default(),
            interaction: Interaction::default(),
            additive: false,
            pick_tolerance: 5.0,
            touch_scale: 1.0,
            wheel_zoom_step: 1.2,
            min_label_size: 4.0,
            min_text_px: crate::declutter::MIN_TEXT_PX,
            label_budget: 3000,
            pixel_snap: true,
            marks: Marks::default(),
            badges: Vec::new(),
            tessellator: Tessellator::default(),
            mesh_cache: tessellate::ItemMeshCache::default(),
            scene_mesh: None,
            highlight: None,
            highlight_source: (0, u64::MAX, 0),
            related: Vec::new(),
            related_revision: 0,
            hovered_hit: None,
            hovered: None,
            band: None,
            band_ids: Vec::new(),
            right_drag: None,
            two_fingers: false,
            fit_pending: Some(Fit::Content),
            view_pending: None,
            fit_reserve_bottom: 0.0,
            card_room: [0.0; 2],
            card_shift: None,
            fit_settle: None,
            restore_settle: None,
            last_size: None,
            last_min: egui::Pos2::ZERO,
            last_click: None,
            pointed: Aabb::EMPTY,
            reveal_pending: None,
            reveal_zoom: 4.0,
            reveal_margin: 48.0,
            glide_secs: 0.0,
            glide: None,
            bold_family: None,
            stats: FrameStats::default(),
        }
    }

    /// How far from a thing, in screen points, a press still picks it: a
    /// finger gets [`TOUCH_TARGET_SCALE`] times the mouse's tolerance.
    pub fn pick_points(&self) -> f32 {
        self.pick_tolerance * self.touch_scale
    }

    /// The factor for hit targets (pins, grips) as of the last frame: 1 for
    /// a mouse, [`TOUCH_TARGET_SCALE`] at touch density.
    pub fn touch_scale(&self) -> f32 {
        self.touch_scale
    }

    /// One Escape press without a tool: cancels a selection band in
    /// progress, else clears the selection.
    pub fn escape(&mut self) -> EscapeOutcome {
        self.escape_with(None)
    }

    /// One Escape press: cancels the step in progress (a selection band,
    /// then the tool's step), else leaves the tool, else clears the
    /// selection. Call it whenever the drawing has keyboard focus.
    pub fn escape_with(&mut self, tool: Option<&mut dyn EscapeTarget>) -> EscapeOutcome {
        if self.band.take().is_some() {
            return EscapeOutcome::CancelledStep;
        }
        if let Some(tool) = tool {
            if tool.cancel_step() {
                return EscapeOutcome::CancelledStep;
            }
            if tool.leave_tool() {
                return EscapeOutcome::LeftTool;
            }
        }
        if !self.selection.is_empty() {
            self.selection.clear();
            return EscapeOutcome::ClearedSelection;
        }
        EscapeOutcome::Nothing
    }

    /// Fits what was drawn into view on the next frame, with a margin (on a
    /// page: the drawing, not the empty sheet around it; elsewhere the whole
    /// scene).
    pub fn zoom_to_fit(&mut self) {
        self.fit_pending = Some(Fit::Content);
    }

    /// The view now: world point at the centre, screen points per unit.
    pub fn view(&self) -> (Vec2, f32) {
        self.view_pending
            .unwrap_or((self.viewport.center, self.viewport.zoom))
    }

    /// Shows this view on the next frame instead of fitting (a project
    /// reopened where it was left).
    pub fn set_view(&mut self, center: Vec2, zoom: f32) {
        self.fit_pending = None;
        self.view_pending = Some((center, zoom));
    }

    /// Fits the whole sheet into view on the next frame.
    pub fn zoom_to_sheet(&mut self) {
        self.fit_pending = Some(Fit::Sheet);
    }

    /// Brings `ids` into view for a jump, on the first frame whose scene
    /// holds any of them (a jump to another page waits for its scene,
    /// up to [`REVEAL_WAIT_FRAMES`]): the view stays put when they are
    /// already [`Self::reveal_margin`] inside it, else centres on them,
    /// zooming in to [`Self::reveal_zoom`] or out until they fit (see
    /// [`Viewport::reveal`]).
    pub fn reveal(&mut self, ids: impl IntoIterator<Item = ItemId>) {
        self.reveal_pending = Some(PendingReveal {
            ids: ids.into_iter().collect(),
            area: Aabb::EMPTY,
            fill: false,
            frames: REVEAL_WAIT_FRAMES,
        });
    }

    /// Fills the view with `ids`, with room around them.
    pub fn zoom_to(&mut self, ids: impl IntoIterator<Item = ItemId>) {
        self.reveal(ids);
        if let Some(pending) = &mut self.reveal_pending {
            pending.fill = true;
        }
    }

    /// The part of the drawing the app is pointing at (a lesson's ring), or
    /// [`Aabb::EMPTY`]. A canvas that gets smaller keeps it in view, as it
    /// does the selection.
    pub fn set_pointed(&mut self, area: Aabb) {
        self.pointed = area;
    }

    /// After the canvas shrank from `old`: what was wholly in view and is now
    /// cut off (the selection, what is pointed at) is panned back in, and no
    /// further. Nothing else moves the view.
    fn keep_visible(&mut self, scene: &Scene, old: Vec2, new: Vec2) {
        let zoom = self.viewport.zoom.max(f32::EPSILON);
        // The view before the resize: the same top-left, the old size.
        let min = self.viewport.center - new * (0.5 / zoom);
        let was = Aabb::new(min, min + old / zoom);
        let selected = self
            .selection
            .ids()
            .iter()
            .filter_map(|id| scene.item_bounds(*id))
            .fold(Aabb::EMPTY, |b, i| b.union(&i));
        // The pointed spot last: when both cannot fit, it wins.
        for area in [selected, self.pointed] {
            if area.is_empty() || !was.contains(&area) {
                continue;
            }
            let view = new / zoom;
            let top_left = self.viewport.center - view * 0.5;
            let margin = Vec2::splat(12.0 / zoom);
            let past = (area.max + margin - (top_left + view)).max(Vec2::ZERO);
            // Never so far that the area's own top or left leaves the view.
            let room = (area.min - top_left).max(Vec2::ZERO);
            self.viewport.center += past.min(room);
        }
    }

    /// Like [`Self::reveal`], for a world rectangle rather than items (a
    /// proposal, a problem's location).
    pub fn reveal_area(&mut self, area: Aabb) {
        self.reveal_pending = Some(PendingReveal {
            ids: Vec::new(),
            area,
            fill: false,
            frames: REVEAL_WAIT_FRAMES,
        });
    }

    pub fn hovered(&self) -> Option<ItemId> {
        self.hovered
    }

    /// Highlights items related to the selection, such as the contacts a
    /// selected coil switches. The app fills this from a model query each
    /// time the selection changes; it is drawn under the selection.
    pub fn set_related(&mut self, ids: impl IntoIterator<Item = ItemId>) {
        let ids: Vec<ItemId> = ids.into_iter().collect();
        if ids != self.related {
            self.related = ids;
            self.related_revision += 1;
        }
    }

    pub fn related(&self) -> &[ItemId] {
        &self.related
    }

    pub fn stats(&self) -> FrameStats {
        self.stats
    }

    /// Fills the available space with the canvas.
    pub fn show(&mut self, ui: &mut egui::Ui, scene: &Scene) -> CanvasOutput {
        let size = ui.available_size();
        let (_, rect) = ui.allocate_space(size);
        // The identity comes from this canvas, not from its place among the
        // widgets: a panel that closes during a drag (the Inspector, when the
        // drag clears the selection) would else make it a new widget, which
        // never hears that the drag ended.
        let id = egui::Id::new(("novo_canvas", self.id));
        let response = ui.interact(rect, id, egui::Sense::click_and_drag());
        self.show_in_rect(ui, rect, response, scene)
    }

    /// Keeps the drawing clear of the card over the canvas edge: when the whole
    /// sheet is in view and the card covers part of what is drawn on it, the
    /// view is fitted into the free part beside the card (never closer than
    /// before). A card over bare paper moves nothing. The
    /// earlier view comes back when the card goes, unless the person moved
    /// the view in between.
    fn make_room_for_card(&mut self, scene: &Scene) {
        const EDGE: f32 = 44.0;
        if let Some(shift) = self.card_shift {
            let untouched = (self.viewport.center - shift.after.0).abs().max_element()
                * self.viewport.zoom
                <= 1.0
                && self.viewport.zoom == shift.after.1;
            if untouched && shift.room != self.card_room {
                (self.viewport.center, self.viewport.zoom) = shift.before;
            }
            if !untouched || shift.room != self.card_room {
                self.card_shift = None;
            } else {
                return;
            }
        }
        let [left, right] = self.card_room;
        let Some(sheet) = scene.sheet().map(|s| s.rect) else {
            return;
        };
        if (left <= 0.0 && right <= 0.0) || sheet.is_empty() {
            return;
        }
        let size = self.viewport.size;
        let inside = |view: &Self, r: &crate::geom::Aabb| {
            let (lo, hi) = (
                view.viewport.world_to_screen(r.min),
                view.viewport.world_to_screen(r.max),
            );
            lo.x >= 0.0 && hi.x <= size.x && lo.y >= 0.0 && hi.y <= size.y
        };
        // Only drawn content that the card covers is worth moving the view
        // for: bare paper under the card is not, and the view jumping when a
        // click selects something (the card opens) moved the target of the
        // second click of a double click away from under the pointer.
        let content = scene.content_bounds();
        if content.is_empty() {
            return;
        }
        // A view that shows the whole sheet is arranged around the card by
        // the sheet; a view fitted to the drawing (the usual first view)
        // by the drawing. Any other view is the person's own and stays.
        let target = if inside(self, &sheet) {
            sheet
        } else if inside(self, &content) && self.shows_the_drawing_fit(scene) {
            content.expand(EDGE / self.viewport.zoom.max(f32::EPSILON))
        } else {
            return;
        };
        let (c_lo, c_hi) = (
            self.viewport.world_to_screen(content.min),
            self.viewport.world_to_screen(content.max),
        );
        let covered = if right > 0.0 {
            c_hi.x > size.x - right
        } else {
            c_lo.x < left
        };
        if !covered {
            return;
        }
        let before = (self.viewport.center, self.viewport.zoom);
        let free = (size.x - left - right - 2.0 * EDGE).max(1.0);
        let target_w = (target.max.x - target.min.x).max(f32::EPSILON);
        let zoom = self.viewport.zoom.min(free / target_w);
        // The target's centre goes to the middle of the free strip.
        let strip_mid = left + (size.x - left - right) * 0.5;
        let target_mid = (target.min + target.max) * 0.5;
        self.viewport.zoom = zoom;
        self.viewport.center.x = target_mid.x - (strip_mid - size.x * 0.5) / zoom;
        self.viewport.center.y = target_mid.y;
        self.card_shift = Some(CardShift {
            room: self.card_room,
            before,
            after: (self.viewport.center, zoom),
        });
    }

    /// True when the view is exactly the fit to the drawing (the usual first
    /// view), not a view of the whole sheet or one the person arranged.
    fn shows_the_drawing_fit(&mut self, scene: &Scene) -> bool {
        let now = (self.viewport.center, self.viewport.zoom);
        self.fit_scene(scene, Fit::Content);
        let fit = (self.viewport.center, self.viewport.zoom);
        (self.viewport.center, self.viewport.zoom) = now;
        (fit.0 - now.0).abs().max_element() * now.1 <= 1.0 && (fit.1 - now.1).abs() <= now.1 * 1e-4
    }

    /// Brings the scene into view: the whole of it, or on a page the
    /// drawing alone (never closer than [`FIT_CONTENT_MAX_ZOOM`], so a lone
    /// symbol is not blown up to fill the screen).
    fn fit_scene(&mut self, scene: &Scene, kind: Fit) {
        let reserve = self
            .fit_reserve_bottom
            .clamp(0.0, self.viewport.size.y * 0.3);
        self.viewport.size.y -= reserve;
        self.fit_clear(scene, kind);
        self.viewport.size.y += reserve;
        // The fit centred in the part above the reserve: the canvas centre
        // sits half the reserve lower.
        self.viewport.center.y += reserve * 0.5 / self.viewport.zoom;
    }

    /// Moves the view back inside the sheet when it shows paper beside it
    /// (after a reveal near the sheet's edge): see [`Self::keep_sheet_in_view`].
    pub fn keep_in_sheet(&mut self, sheet: &Aabb) {
        self.keep_sheet_in_view(sheet);
    }

    /// A close fit on the drawing must not leave a stretch of empty canvas
    /// beside the sheet while the sheet's far columns are cut off: on an
    /// axis where the whole sheet fits, the sheet is centred; where it does
    /// not, the view stays inside the sheet.
    fn keep_sheet_in_view(&mut self, sheet: &Aabb) {
        let zoom = self.viewport.zoom;
        let margin = 24.0 / zoom;
        let half = self.viewport.size / zoom * 0.5;
        let (lo, hi) = (
            sheet.min - Vec2::splat(margin),
            sheet.max + Vec2::splat(margin),
        );
        let pick = |c: f32, half: f32, lo: f32, hi: f32| {
            if hi - lo <= 2.0 * half {
                (lo + hi) * 0.5
            } else {
                c.clamp(lo + half, hi - half)
            }
        };
        self.viewport.center = Vec2::new(
            pick(self.viewport.center.x, half.x, lo.x, hi.x),
            pick(self.viewport.center.y, half.y, lo.y, hi.y),
        );
    }

    fn fit_clear(&mut self, scene: &Scene, kind: Fit) {
        let content = scene.content_bounds();
        if kind == Fit::Content && scene.sheet().is_some() && !content.is_empty() {
            self.viewport.fit(&content, FIT_CONTENT_MARGIN);
            let on_content = (self.viewport.center, self.viewport.zoom);
            self.viewport.fit(&scene.bounds(), 24.0);
            // A drawing at most [`FIT_SHEET_ALWAYS`] times closer than the
            // whole sheet shows the sheet, centred, rather than a corner of
            // it with the rest (and the title block) cut off; a smaller
            // drawing is shown close.
            let closer = on_content.1 / self.viewport.zoom.max(f32::EPSILON);
            if closer > FIT_SHEET_ALWAYS {
                (self.viewport.center, self.viewport.zoom) = on_content;
                if self.viewport.zoom > FIT_CONTENT_MAX_ZOOM {
                    self.viewport.zoom = FIT_CONTENT_MAX_ZOOM;
                    self.viewport.center = content.center();
                }
                self.keep_sheet_in_view(&scene.bounds());
            }
        } else {
            self.viewport.fit(&scene.bounds(), 24.0);
        }
    }

    /// Whether a restored view is still where it was put, shortly after: the
    /// saved centre was measured with the panes already docked. Once the person
    /// has `acted` (pressed a key or a button), a pane that opens is theirs.
    fn holds_restored_view(&mut self, acted: bool) -> bool {
        let Some((center, zoom, frames)) = self.restore_settle.take() else {
            return false;
        };
        if acted {
            return false;
        }
        let nudge = (self.viewport.center - center).abs().max_element() * zoom;
        if nudge > 1.0 || self.viewport.zoom != zoom || frames == 0 {
            return false;
        }
        self.restore_settle = Some((center, zoom, frames - 1));
        true
    }

    /// Redoes the last fit when the canvas changed size since, as long as
    /// the person has not moved the view (`moved`) and only for a while.
    fn settle_fit(&mut self, scene: &Scene, moved: bool) {
        let Some(mut settle) = self.fit_settle.take() else {
            return;
        };
        // Within a pixel is still the fit: the view is snapped to whole
        // pixels while drawing, which nudges the centre by a fraction.
        let nudge = (self.viewport.center - settle.center).abs().max_element() * settle.zoom;
        let displaced = nudge > 1.0 || self.viewport.zoom != settle.zoom;
        if moved || displaced || settle.frames == 0 || self.viewport.size.x <= 1.0 {
            return;
        }
        if settle.content.is_some_and(|c| c != scene.content_bounds()) {
            return;
        }
        settle.frames -= 1;
        if (self.viewport.size - settle.size).abs().max_element() > 0.5
            || (self.fit_reserve_bottom - settle.reserve).abs() > 0.5
        {
            self.fit_scene(scene, settle.kind);
            settle = FitSettle {
                frames: settle.frames,
                content: settle.content,
                ..FitSettle::of(settle.kind, &self.viewport, self.fit_reserve_bottom)
            };
        }
        self.fit_settle = Some(settle);
    }

    /// Moves a gliding jump along, or drops it when the person takes the
    /// view (drag, wheel, pinch) or the glide is off.
    fn step_glide(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let Some(g) = &self.glide else {
            return;
        };
        let taken = response.dragged()
            || ui.input(|i| {
                i.smooth_scroll_delta != egui::Vec2::ZERO
                    || i.zoom_delta() != 1.0
                    || i.multi_touch().is_some()
            });
        if taken || self.glide_secs <= 0.0 {
            self.glide = None;
            return;
        }
        let t = ((ui.input(|i| i.time) - g.start) / f64::from(self.glide_secs)) as f32;
        let eased = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        let (center, zoom) = Viewport::glide(g.from, g.to, eased);
        self.viewport.center = center;
        self.viewport.zoom = zoom;
        if t >= 1.0 {
            self.glide = None;
        } else {
            ui.ctx().request_repaint();
        }
    }

    fn show_in_rect(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        response: egui::Response,
        scene: &Scene,
    ) -> CanvasOutput {
        let new_size = Vec2::new(rect.width(), rect.height()).max(Vec2::ONE);
        // Just after a click, or with Shift or Ctrl down for the next one, the
        // drawing stays where it is on the screen: a panel the click opened must
        // not put something else under the pointer.
        let now = ui.input(|i| i.time);
        let held = ui.ctx().input(click_modifiers);
        let picking = held.shift
            || held.command
            || self.last_click.is_some_and(|t| now - t < CLICK_STILL_SECS);
        let shifted = rect.min - std::mem::replace(&mut self.last_min, rect.min);
        let acted = ui.input(|i| {
            i.pointer.any_pressed()
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
        });
        let restored = self.holds_restored_view(acted);
        if let Some(old) = self.last_size
            && !restored
            && old.x > 1.0
            && self.fit_pending.is_none()
            && self.fit_settle.is_none()
            && self.glide.is_none()
            && ((new_size - old).abs().max_element() > 0.5
                || picking && shifted != egui::Vec2::ZERO)
        {
            // Keep the top-left of the drawing fixed, not its centre.
            let zoom = self.viewport.zoom.max(f32::EPSILON);
            self.viewport.center += (new_size - old) * (0.5 / zoom);
            if picking {
                self.viewport.center += Vec2::new(shifted.x, shifted.y) / zoom;
            } else {
                self.keep_visible(scene, old, new_size);
            }
        }
        self.last_size = Some(new_size);
        self.viewport.size = new_size;
        if rect.width() > 1.0
            && let Some((center, zoom)) = self.view_pending.take()
        {
            self.card_shift = None;
            self.glide = None;
            self.fit_settle = None;
            // A fit asked for while the view waited (a panel opening) is moot.
            self.fit_pending = None;
            self.viewport.center = center;
            self.viewport.zoom = zoom.clamp(self.viewport.min_zoom, self.viewport.max_zoom);
            self.restore_settle = Some((center, self.viewport.zoom, FIT_SETTLE_FRAMES));
        } else if rect.width() > 1.0
            && let Some(kind) = self.fit_pending.take()
        {
            self.card_shift = None;
            self.glide = None;
            self.fit_scene(scene, kind);
            self.fit_settle = Some(FitSettle {
                content: Some(scene.content_bounds()),
                ..FitSettle::of(kind, &self.viewport, self.fit_reserve_bottom)
            });
        } else {
            let moved = response.dragged()
                || response.clicked()
                || ui.input(|i| {
                    i.smooth_scroll_delta != egui::Vec2::ZERO
                        || i.zoom_delta() != 1.0
                        || i.multi_touch().is_some()
                });
            self.settle_fit(scene, moved);
        }
        self.make_room_for_card(scene);
        if rect.width() > 1.0
            && let Some(mut pending) = self.reveal_pending.take()
        {
            let bounds = pending
                .ids
                .iter()
                .filter_map(|id| scene.item_bounds(*id))
                .fold(pending.area, |b, i| b.union(&i));
            if !bounds.is_empty() {
                let before = (self.viewport.center, self.viewport.zoom);
                if pending.fill {
                    // One small symbol must not fill the screen: show at least this
                    // much paper around it.
                    let size = bounds.size().max(Vec2::splat(FILL_MIN_EXTENT));
                    let around =
                        Aabb::new(bounds.center() - size * 0.5, bounds.center() + size * 0.5);
                    self.viewport.fit(&around, self.reveal_margin * 2.0);
                } else {
                    self.viewport
                        .reveal(&bounds, self.reveal_margin, self.reveal_zoom);
                }
                let after = (self.viewport.center, self.viewport.zoom);
                // A real move glides: back to where it was, then on by time.
                let far = (after.0 - before.0).length() * after.1 > 2.0
                    || (after.1 / before.1 - 1.0).abs() > 0.02;
                if self.glide_secs > 0.0 && far {
                    (self.viewport.center, self.viewport.zoom) = before;
                    self.glide = Some(Glide {
                        from: before,
                        to: after,
                        start: ui.input(|i| i.time),
                    });
                }
            } else if pending.frames > 1 {
                pending.frames -= 1;
                self.reveal_pending = Some(pending);
            }
        }
        self.step_glide(ui, &response);
        let to_local = |p: egui::Pos2| Vec2::new(p.x - rect.min.x, p.y - rect.min.y);
        // A lifting finger takes the pointer away in the same frame as its
        // release, so that frame has no hover position: use where it let go.
        // The same for a part dragged in from a list and let go here.
        let released = response.clicked() || response.drag_stopped();
        let hover_local = response
            .hover_pos()
            .or_else(|| released.then(|| response.interact_pointer_pos()).flatten())
            .or_else(|| {
                ui.input(|i| i.pointer.any_released().then(|| i.pointer.interact_pos()))
                    .flatten()
                    .filter(|_| response.contains_pointer())
            })
            .map(to_local);
        let context_click = self.handle_navigation(ui, &response, hover_local, scene);
        let fingers = self.two_finger_latch(ui, &response);
        if fingers {
            self.band = None;
            self.right_drag = None;
        }
        let context_click = context_click && !fingers;

        self.touch_scale = if ui.spacing().interact_size.y >= TOUCH_ROW_HEIGHT {
            TOUCH_TARGET_SCALE
        } else {
            1.0
        };
        let tol = self.viewport.screen_to_world_len(self.pick_points());
        let cursor_raw = hover_local.map(|p| self.viewport.screen_to_world(p));
        let cursor = cursor_raw
            .map(|w| snap::snap(scene, &self.viewport, Some(&self.grid), &self.snap, w, &[]));

        let hit = match cursor_raw {
            Some(w) if self.band.is_none() => scene.pick(w, tol, self.viewport.zoom),
            _ => None,
        };
        self.hovered_hit = hit.filter(|_| self.interaction.hover);
        self.hovered = self.hovered_hit.map(|h| h.id);

        let mut selection_changed = false;
        let mut clicked = None;
        let mut clicked_hit = None;
        let mut double_clicked = None;
        let held = ui.ctx().input(click_modifiers);
        let (shift, command) = (held.shift, held.command);
        let op = SelectOp::from_modifiers(shift || self.additive, command);

        if response.double_clicked_by(egui::PointerButton::Primary) && !fingers {
            double_clicked = cursor;
        }
        if response.clicked_by(egui::PointerButton::Primary) && !fingers {
            self.last_click = Some(ui.input(|i| i.time));
            clicked = cursor;
            clicked_hit = cursor_raw.and_then(|w| scene.pick(w, tol, self.viewport.zoom));
            if self.interaction.select
                && let Some(w) = cursor_raw
            {
                let rev = self.selection.revision();
                match scene.pick(w, tol, self.viewport.zoom) {
                    Some(hit) => {
                        let op = op.for_click(self.selection.contains(hit.id));
                        self.selection.apply([hit.id], op)
                    }
                    None if op == SelectOp::Replace => self.selection.clear(),
                    None => {}
                }
                selection_changed |= self.selection.revision() != rev;
            }
        }

        if self.interaction.select && !fingers {
            if response.drag_started_by(egui::PointerButton::Primary) {
                let origin = ui.ctx().input(|i| i.pointer.press_origin()).map(to_local);
                if let Some(o) = origin {
                    let w = self.viewport.screen_to_world(o);
                    if scene.pick(w, tol, self.viewport.zoom).is_none() {
                        self.band = Some(w);
                    }
                }
            }
            if response.drag_stopped_by(egui::PointerButton::Primary)
                && let (Some(start), Some(end)) = (self.band.take(), cursor_raw)
            {
                let mode = BoxMode::from_drag(start, end);
                let ids =
                    scene.box_select(&Aabb::from_corners(start, end), mode, self.viewport.zoom);
                let rev = self.selection.revision();
                self.selection.apply(ids, op);
                selection_changed |= self.selection.revision() != rev;
            }
        } else {
            self.band = None;
        }
        if !ui.ctx().input(|i| i.pointer.primary_down()) && !response.dragged() {
            self.band = None;
        }
        // What the box would select now, for the live highlight.
        self.band_ids = match (self.band, cursor_raw) {
            (Some(start), Some(end)) => scene.box_select(
                &Aabb::from_corners(start, end),
                BoxMode::from_drag(start, end),
                self.viewport.zoom,
            ),
            _ => Vec::new(),
        };
        let mut escape = None;
        if self.interaction.escape_on_hover
            && response.hovered()
            && ui.ctx().input(|i| i.key_pressed(egui::Key::Escape))
        {
            let rev = self.selection.revision();
            escape = Some(self.escape());
            selection_changed |= self.selection.revision() != rev;
        }

        let rev = self.selection.revision();
        self.selection.retain_existing(scene);
        selection_changed |= self.selection.revision() != rev;

        if self.pixel_snap {
            self.viewport.snap_to_pixels(ui.ctx().pixels_per_point());
        }
        self.labels_drawn = crate::label_plan::layout(
            scene,
            &self.viewport,
            &self.badges,
            crate::label_plan::Limits {
                min_text_px: self.min_text_px,
                min_label_size: self.min_label_size,
                budget: self.label_budget,
            },
        );
        if is_installed() {
            let frame = self.build_frame(ui.ctx().pixels_per_point(), scene, cursor, cursor_raw);
            ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                rect,
                CanvasCallback { id: self.id, frame },
            ));
            #[cfg(feature = "model")]
            self.paint_photos(ui, rect, scene);
            self.paint_labels(ui, rect, scene);
        } else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "The drawing cannot be shown: no graphics adapter was found.\n\
                 KoperCAD needs Direct3D 12, Vulkan or Metal \
                 (on Linux, install the Mesa Vulkan drivers).",
                egui::FontId::proportional(15.0),
                ui.visuals().error_fg_color,
            );
        }
        let hovered_marks = self.paint_marks(ui, rect, scene, hover_local);

        CanvasOutput {
            response,
            cursor,
            cursor_raw,
            hovered: self.hovered,
            hit,
            selection_changed,
            clicked,
            clicked_hit,
            double_clicked,
            fingers,
            context_click: context_click.then_some(cursor).flatten(),
            escape,
            hovered_marks,
            band_count: self.band.map(|_| self.band_ids.len()),
        }
    }

    /// Whether a two-finger gesture that began on the canvas is under way,
    /// true up to and including the frame its last finger lifts.
    fn two_finger_latch(&mut self, ui: &egui::Ui, response: &egui::Response) -> bool {
        let (fingers, any) = ui.input(|i| (i.multi_touch(), i.any_touches()));
        if fingers.is_some_and(|t| {
            response.rect.contains(t.start_pos)
                && ui.ctx().layer_id_at(t.start_pos) == Some(response.layer_id)
        }) {
            self.two_fingers = true;
        }
        let gesture = self.two_fingers;
        self.two_fingers &= any;
        gesture
    }

    fn handle_navigation(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        hover: Option<Vec2>,
        scene: &Scene,
    ) -> bool {
        if self.interaction.pan && response.dragged_by(egui::PointerButton::Middle) {
            let d = response.drag_delta();
            self.viewport.pan_by_screen(Vec2::new(d.x, d.y));
        }
        // A finger held still opens the same menu as a right click (egui
        // reports the long press once, while the finger is still down).
        let context_click = self.right_drag_pan(ui, response) || response.long_touched();
        // Two fingers pan and pinch about their own centre, wherever the
        // first finger (egui's pointer) is, also after it has lifted.
        let fingers = ui.ctx().input(|i| i.multi_touch());
        if let Some(touch) = fingers
            && response.rect.contains(touch.start_pos)
            && ui.ctx().layer_id_at(touch.start_pos) == Some(response.layer_id)
        {
            if self.interaction.pan {
                let d = touch.translation_delta;
                self.viewport.pan_by_screen(Vec2::new(d.x, d.y));
            }
            if self.interaction.zoom && touch.zoom_delta != 1.0 {
                let c = touch.center_pos - response.rect.min;
                self.viewport.zoom_at(Vec2::new(c.x, c.y), touch.zoom_delta);
            }
        }
        let Some(anchor) = hover else {
            return context_click;
        };
        let (events, zoom_delta) = ui.ctx().input(|i| (i.events.clone(), i.zoom_delta()));
        // With fingers down `zoom_delta` is the pinch, handled above.
        if self.interaction.zoom && zoom_delta != 1.0 && fingers.is_none() {
            self.viewport.zoom_at(anchor, zoom_delta);
        }
        for e in events {
            match e {
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if !modifiers.command => match unit {
                    egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                        if self.interaction.zoom {
                            let steps = if unit == egui::MouseWheelUnit::Page {
                                delta.y * 3.0
                            } else {
                                delta.y
                            };
                            self.viewport
                                .zoom_at(anchor, self.wheel_zoom_step.powf(steps));
                        }
                    }
                    egui::MouseWheelUnit::Point => {
                        if self.interaction.pan {
                            self.viewport.pan_by_screen(Vec2::new(delta.x, delta.y));
                        }
                    }
                },
                egui::Event::PointerButton {
                    button: egui::PointerButton::Middle,
                    pressed: true,
                    ..
                } => {
                    // Double middle click fits, as in most CAD programs.
                    let now = ui.ctx().input(|i| i.time);
                    let last = ui
                        .ctx()
                        .data(|d| d.get_temp::<f64>(egui::Id::new(("novo_mmb", self.id))));
                    if last.is_some_and(|t| now - t < 0.35) {
                        self.fit_scene(scene, Fit::Content);
                    }
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(egui::Id::new(("novo_mmb", self.id)), now));
                }
                _ => {}
            }
        }
        context_click
    }

    /// Right drag pans once the pointer has moved past the threshold;
    /// returns true for a right click that never did.
    fn right_drag_pan(&mut self, ui: &egui::Ui, response: &egui::Response) -> bool {
        let (pressed, down, pos) = ui.ctx().input(|i| {
            (
                i.pointer.button_pressed(egui::PointerButton::Secondary),
                i.pointer.secondary_down(),
                i.pointer.latest_pos(),
            )
        });
        if pressed
            && response.contains_pointer()
            && let Some(origin) = pos
        {
            self.right_drag = Some(RightDrag {
                origin,
                panning: false,
            });
        }
        let Some(mut drag) = self.right_drag else {
            return false;
        };
        if !down {
            self.right_drag = None;
            // A click released off the canvas is not a click on it.
            return !drag.panning && response.contains_pointer();
        }
        if let Some(pos) = pos {
            if drag.panning {
                let d = ui.ctx().input(|i| i.pointer.delta());
                if self.interaction.pan {
                    self.viewport.pan_by_screen(Vec2::new(d.x, d.y));
                }
            } else if pos.distance(drag.origin) > RIGHT_PAN_THRESHOLD {
                drag.panning = true;
                // Catch up with the movement below the threshold.
                let d = pos - drag.origin;
                if self.interaction.pan {
                    self.viewport.pan_by_screen(Vec2::new(d.x, d.y));
                }
            }
        }
        self.right_drag = Some(drag);
        false
    }

    fn build_frame(
        &mut self,
        pixels_per_point: f32,
        scene: &Scene,
        cursor: Option<Snapped>,
        cursor_raw: Option<Vec2>,
    ) -> FrameData {
        let mut tess_ms = None;
        if self
            .scene_mesh
            .as_ref()
            .is_none_or(|m| m.revision != scene.revision())
        {
            let t = std::time::Instant::now();
            self.scene_mesh = Some(Arc::new(
                self.tessellator.scene_cached(scene, &mut self.mesh_cache),
            ));
            tess_ms = Some(t.elapsed().as_secs_f32() * 1000.0);
        }
        let sm = self.scene_mesh.clone().unwrap_or_default();
        self.stats = FrameStats {
            items: scene.len(),
            scene_vertices: sm.mesh.vertices.len(),
            scene_triangles: sm.mesh.indices.len() / 3,
            tessellate_ms: tess_ms.or(self.stats.tessellate_ms),
        };

        // Selection and related highlights, cached on their revisions.
        let source = (
            scene.revision(),
            self.selection.revision(),
            self.related_revision,
        );
        if self.selection.is_empty() && self.related.is_empty() {
            self.highlight = None;
        } else if self.highlight.is_none() || self.highlight_source != source {
            let mut mesh = Mesh::default();
            for id in &self.related {
                if !self.selection.contains(*id)
                    && let Some(item) = scene.get(*id)
                {
                    self.tessellator
                        .item_highlighted(&mut mesh, item, &self.style.related);
                }
            }
            for id in self.selection.ids() {
                if let Some(item) = scene.get(*id) {
                    self.tessellator
                        .item_highlighted(&mut mesh, item, &self.style.selection);
                }
            }
            self.highlight = Some(Arc::new(KeyedMesh {
                key: (source.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ source.1)
                    .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ source.2,
                mesh,
            }));
        }
        self.highlight_source = source;

        let mut under = Mesh::default();
        render::background(&mut under, &self.viewport, self.style.background);
        self.grid_mesh(&mut under, scene, pixels_per_point);

        let mut over = Mesh::default();
        if let Some(hit) = self.hovered_hit
            && let Some(item) = scene.get(hit.id)
        {
            match hit.label.and_then(|i| item.labels.get(i)) {
                // Hovering text outlines just that text, so a tag reads as
                // its own object.
                Some(label) => {
                    // Round the text as it is drawn: larger than the page asks on a small screen.
                    let drawn = self
                        .labels_drawn
                        .iter()
                        .find(|d| d.item == hit.id && Some(d.label) == hit.label)
                        .map(|d| {
                            let to_world = |p| self.viewport.screen_to_world(p);
                            Shape::rect(to_world(d.bounds.min), to_world(d.bounds.max))
                        });
                    let own = || Shape::polyline(label.corners().to_vec(), true);
                    let outline = Primitive::stroked(
                        drawn.unwrap_or_else(own),
                        Stroke::screen(1.5, self.style.hover.color),
                    );
                    self.tessellator.primitive(&mut over, &outline);
                }
                None if !self.selection.contains(hit.id) => {
                    self.tessellator
                        .item_highlighted(&mut over, item, &self.style.hover);
                }
                None => {}
            }
        }
        // Handles keep their size on screen, so they are tessellated for
        // this zoom every frame (only those of items in view).
        for id in scene.query(&self.viewport.visible_world()) {
            let Some(item) = scene.get(id) else { continue };
            for h in &item.handles {
                let r = self.viewport.screen_to_world_len(h.half);
                if h.ring {
                    let ring =
                        Primitive::stroked(Shape::circle(h.at, r), Stroke::screen(1.2, h.color));
                    self.tessellator.primitive(&mut over, &ring);
                    continue;
                }
                let shape = if h.round {
                    Shape::circle(h.at, r)
                } else {
                    Shape::rect(h.at - Vec2::splat(r), h.at + Vec2::splat(r))
                };
                self.tessellator
                    .primitive(&mut over, &Primitive::filled(shape, h.color));
            }
        }
        if let (Some(start), Some(end)) = (self.band, cursor_raw) {
            let color = match BoxMode::from_drag(start, end) {
                BoxMode::Window => self.style.band_window,
                BoxMode::Crossing => self.style.band_crossing,
            };
            // Items the box would select light up as they do under the
            // hover, up to a cap that keeps the frame cheap.
            if self.band_ids.len() <= BAND_HIGHLIGHT_MAX {
                for id in &self.band_ids {
                    if let Some(item) = scene.get(*id) {
                        self.tessellator
                            .item_highlighted(&mut over, item, &self.style.hover);
                    }
                }
            }
            let fill = Primitive {
                shape: Shape::rect(start, end),
                stroke: None,
                fill: Some(color.with_alpha(40)),
            };
            self.tessellator.primitive(&mut over, &fill);
            let (lo, hi) = (start.min(end), start.max(end));
            let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
            let edge = Stroke::screen(1.0, color);
            for i in 0..4 {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                match BoxMode::from_drag(start, end) {
                    // Enclosing box: a solid outline.
                    BoxMode::Window => {
                        tessellate::stroke_run(&mut over, &[a, b], &edge);
                    }
                    // Crossing box: dashed.
                    BoxMode::Crossing => {
                        let dash = self.viewport.screen_to_world_len(6.0);
                        let gap = self.viewport.screen_to_world_len(4.0);
                        for [p, q] in dashes(a, b, dash, gap) {
                            tessellate::stroke_run(&mut over, &[p, q], &edge);
                        }
                    }
                }
            }
        }
        if self.interaction.snap_marker
            && let Some(c) = cursor
            && c.kind != SnapKind::Free
        {
            self.snap_marker(&mut over, c);
        }

        FrameData {
            viewport: self.viewport,
            pixels_per_point,
            scene_ranges: sm.visible_ranges(scene),
            scene: Some(sm),
            highlight: self.highlight.clone(),
            under,
            over,
        }
    }

    /// Draws item labels with egui's text renderer, on top of the geometry.
    /// Paints the marks over the drawing and its text, and returns the marks
    /// under the cursor's glyph (whose note is shown beside it).
    fn paint_marks(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        scene: &Scene,
        cursor: Option<Vec2>,
    ) -> Vec<usize> {
        let placed = marks::layout(&self.marks, scene, &self.viewport);
        if placed.is_empty() {
            return Vec::new();
        }
        let painter = ui.painter_at(rect);
        let c32 = |c: Color| {
            let [r, g, b, a] = c.0;
            egui::Color32::from_rgba_unmultiplied(r, g, b, a)
        };
        let at = |v: Vec2| rect.min + egui::vec2(v.x, v.y);
        let st = &self.style;
        let font = egui::FontId::proportional(11.0);
        for p in &placed {
            match p {
                Placed::Outline {
                    kind,
                    rect: r,
                    mark,
                } => {
                    // The proposal that carries the note is the one Enter takes: it is
                    // drawn solid and thicker, so Tab is seen to move it (CHW-55).
                    let picked = *kind == MarkKind::Proposal
                        && self
                            .marks
                            .list
                            .get(*mark)
                            .is_some_and(|m| !m.text.is_empty());
                    let color = c32(match kind {
                        MarkKind::Proposal if picked => st.proposal.with_alpha(255),
                        MarkKind::Proposal => st.proposal,
                        MarkKind::Added => st.added,
                        MarkKind::Modified => st.modified,
                        _ => st.removed,
                    });
                    let corners = [
                        at(r.min),
                        at(Vec2::new(r.max.x, r.min.y)),
                        at(r.max),
                        at(Vec2::new(r.min.x, r.max.y)),
                        at(r.min),
                    ];
                    let stroke = egui::Stroke::new(if picked { 3.0 } else { 1.5 }, color);
                    if *kind == MarkKind::LeftOut {
                        // A veil in the sheet's own colour: the object reads
                        // as present but not part of this machine.
                        painter.rect_filled(
                            egui::Rect::from_min_max(at(r.min), at(r.max)),
                            2.0,
                            c32(st.background.with_alpha(170)),
                        );
                    }
                    if kind.is_dashed() {
                        painter.extend(egui::Shape::dashed_line(&corners, stroke, 5.0, 3.0));
                    } else {
                        painter.add(egui::Shape::line(corners.to_vec(), stroke));
                    }
                }
                Placed::Path { segments, .. } => {
                    // The wire's own strokes: a wide veil in the sheet's
                    // colour with the dashes on top, as for an outline.
                    let veil = egui::Stroke::new(8.0, c32(st.background.with_alpha(170)));
                    let dash = egui::Stroke::new(1.5, c32(st.removed));
                    for (a, b) in segments {
                        let line = [at(*a), at(*b)];
                        painter.line_segment(line, veil);
                        painter.extend(egui::Shape::dashed_line(&line, dash, 5.0, 3.0));
                    }
                }
                Placed::Glyph { kind, pos, marks } => {
                    let c = at(*pos);
                    let h = marks::GLYPH_SIZE * 0.5;
                    match kind {
                        MarkKind::Warning | MarkKind::Unchecked => {
                            // Yellow: hollow, a thick outline round the
                            // sheet's own colour, the "!" in the outline
                            // colour. Dashed when it could not be judged.
                            let pts = triangle(c, h);
                            painter.add(egui::Shape::convex_polygon(
                                pts.clone(),
                                c32(st.background),
                                egui::Stroke::NONE,
                            ));
                            let stroke = egui::Stroke::new(2.0, c32(st.warning));
                            if *kind == MarkKind::Unchecked {
                                let mut ring = pts;
                                ring.push(ring[0]);
                                painter.extend(egui::Shape::dashed_line(&ring, stroke, 3.0, 2.0));
                            } else {
                                painter.add(egui::Shape::closed_line(pts, stroke));
                            }
                            bang(&painter, c, h, c32(st.warning));
                        }
                        MarkKind::Note => {
                            // A bubble with a tail at the bottom left.
                            let r = egui::Rect::from_center_size(
                                c + egui::vec2(0.0, -1.0),
                                egui::vec2(h * 2.0 + 2.0, h * 1.5 + 2.0),
                            );
                            painter.add(egui::Shape::convex_polygon(
                                vec![
                                    c + egui::vec2(-h * 0.9, h * 0.6),
                                    c + egui::vec2(-h * 0.9, h * 1.4),
                                    c + egui::vec2(-h * 0.2, h * 0.6),
                                ],
                                c32(st.note),
                                egui::Stroke::NONE,
                            ));
                            painter.rect_filled(r, 2.0, c32(st.note));
                        }
                        MarkKind::Error => {
                            // Red: solid, thick outline, white "!".
                            painter.add(egui::Shape::convex_polygon(
                                triangle(c, h),
                                c32(st.error),
                                egui::Stroke::new(2.0, c32(st.error)),
                            ));
                            bang(&painter, c, h, egui::Color32::WHITE);
                        }
                        _ => {
                            let pts = vec![
                                c + egui::vec2(0.0, -h),
                                c + egui::vec2(h, 0.0),
                                c + egui::vec2(0.0, h),
                                c + egui::vec2(-h, 0.0),
                            ];
                            painter.add(egui::Shape::closed_line(
                                pts,
                                egui::Stroke::new(1.5, c32(st.override_mark)),
                            ));
                        }
                    }
                    if marks.len() > 1 {
                        painter.text(
                            c + egui::vec2(h + 2.0, -h),
                            egui::Align2::LEFT_TOP,
                            marks.len().to_string(),
                            font.clone(),
                            c32(st.mark_text),
                        );
                    }
                }
            }
        }

        let note = |pos: egui::Pos2, text: &str| {
            let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), c32(st.mark_text));
            let r = egui::Rect::from_min_size(pos, galley.size()).expand(3.0);
            painter.rect_filled(r, 2.0, c32(st.background).gamma_multiply(0.92));
            painter.galley(pos, galley, c32(st.mark_text));
        };
        // The hint goes on the nearest proposal only.
        if let Some(Placed::Outline { rect: r, mark, .. }) =
            marks::nearest_proposal(&placed, cursor, &self.marks)
            && let Some(m) = self.marks.list.get(*mark)
        {
            note(at(Vec2::new(r.min.x, r.max.y + 4.0)), &m.text);
        }
        // What the option choice leaves out says why under the pointer.
        if let Some(c) = cursor
            && let Some(Placed::Outline { rect: r, mark, .. }) = placed.iter().find(|p| {
                matches!(p, Placed::Outline { kind: MarkKind::LeftOut, rect, .. } if rect.contains_point(c))
            })
            && let Some(m) = self.marks.list.get(*mark)
            && !m.text.is_empty()
        {
            note(at(Vec2::new(r.min.x, r.max.y + 4.0)), &m.text);
        }
        // The same for a wire, along its strokes.
        if let Some(c) = cursor
            && let Some(Placed::Path { segments, mark, .. }) = placed.iter().find(|p| {
                matches!(p, Placed::Path { segments, .. } if segments.iter().any(|(a, b)| marks::segment_distance(*a, *b, c) <= marks::PATH_HIT_PX))
            })
            && let Some(m) = self.marks.list.get(*mark)
            && !m.text.is_empty()
        {
            let from = segments
                .iter()
                .min_by(|(a, b), (c2, d)| {
                    marks::segment_distance(*a, *b, c)
                        .total_cmp(&marks::segment_distance(*c2, *d, c))
                })
                .map_or(c, |(a, _)| *a);
            note(at(from + Vec2::new(0.0, 8.0)), &m.text);
        }
        let under = cursor
            .map(|c| {
                let reach = marks::GLYPH_SIZE * 0.75 * self.touch_scale;
                marks::glyphs_within(&placed, c, reach)
            })
            .unwrap_or_default();
        let Some(Placed::Glyph { pos, .. }) = under.first().copied() else {
            return Vec::new();
        };
        let marks: Vec<usize> = under
            .iter()
            .flat_map(|p| match p {
                Placed::Glyph { marks, .. } => marks.clone(),
                _ => Vec::new(),
            })
            .collect();
        let text: Vec<&str> = marks
            .iter()
            .filter_map(|&i| self.marks.list.get(i))
            .map(|m| m.text.as_str())
            .filter(|t| !t.is_empty())
            .collect();
        if !text.is_empty() {
            note(at(*pos + Vec2::new(10.0, 6.0)), &text.join("\n"));
        }
        marks
    }

    /// The pictures on the page, and an outline around a selected one or one under the pointer.
    #[cfg(feature = "model")]
    fn paint_photos(&mut self, ui: &egui::Ui, rect: egui::Rect, scene: &Scene) {
        let shown: Vec<(ItemId, &crate::Photo)> = scene
            .iter()
            .filter(|(_, item)| scene.layer(item.layer).is_none_or(|l| l.visible))
            .filter_map(|(id, item)| Some((id, item.photo.as_ref()?)))
            .collect();
        self.photos
            .retain(|key, _| shown.iter().any(|(_, p)| p.key == *key));
        let painter = ui.painter_at(rect);
        let at = |w: Vec2| {
            let p = self.viewport.world_to_screen(w);
            rect.min + egui::vec2(p.x, p.y)
        };
        for (id, photo) in shown {
            let texture = self.photos.entry(photo.key).or_insert_with(|| {
                let pixels = photo.pixels()?;
                let size = [pixels.width as usize, pixels.height as usize];
                let picture = egui::ColorImage::from_rgba_unmultiplied(size, &pixels.rgba);
                let options = egui::TextureOptions::LINEAR
                    .with_mipmap_mode(Some(egui::TextureFilter::Linear));
                Some(ui.ctx().load_texture("page picture", picture, options))
            });
            let area = egui::Rect::from_min_max(at(photo.area.min), at(photo.area.max));
            match texture {
                Some(texture) => {
                    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                    painter.image(texture.id(), area, whole, egui::Color32::WHITE);
                }
                None => {
                    let color = ui.visuals().weak_text_color();
                    let stroke = egui::Stroke::new(1.0, color);
                    painter.rect_stroke(area, 0.0, stroke, egui::StrokeKind::Inside);
                    painter.text(
                        area.center(),
                        egui::Align2::CENTER_CENTER,
                        "Picture cannot be read",
                        egui::FontId::proportional(12.0),
                        color,
                    );
                }
            }
            let around = if self.selection.contains(id) {
                Some(self.style.selection.color)
            } else if self.hovered == Some(id) {
                Some(self.style.hover.color)
            } else {
                None
            };
            if let Some(color) = around {
                let [r, g, b, a] = color.0;
                let color = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
                let stroke = egui::Stroke::new(1.5, color);
                painter.rect_stroke(area, 0.0, stroke, egui::StrokeKind::Outside);
            }
        }
    }

    fn paint_labels(&self, ui: &egui::Ui, rect: egui::Rect, scene: &Scene) {
        if self.labels_drawn.is_empty() {
            return;
        }
        let painter = ui.painter_at(rect);
        let bold_family = painter.fonts(|fonts| self.bold_face(fonts.definitions()));
        for d in &self.labels_drawn {
            let id = d.item;
            let Some(item) = scene.get(id) else { continue };
            let l = &item.labels[d.label];
            let highlight = if self.selection.contains(id) {
                Some(self.style.selection.color)
            } else if self.hovered == Some(id) {
                Some(self.style.hover.color)
            } else {
                None
            };
            // Quantise sizes (12 steps per octave) so continuous zooming
            // does not rasterise a new font size every frame.
            let size = 2f32.powf((d.size.log2() * 12.0).round() / 12.0);
            let [r, g, b, a] = highlight.filter(|_| !l.keep_color).unwrap_or(l.color).0;
            let color = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
            let family = match (&bold_family, l.bold) {
                (Some(f), true) => f.clone(),
                _ => egui::FontFamily::Proportional,
            };
            let text = d.text.clone().unwrap_or_else(|| l.text.clone());
            let galley = painter.layout_no_wrap(text, egui::FontId::new(size, family), color);
            let f = l.anchor.fractions();
            let offset = egui::vec2(f.x * galley.size().x, f.y * galley.size().y);
            let s = self.viewport.world_to_screen(l.pos) + d.shift;
            let anchor = rect.min + egui::vec2(s.x, s.y);
            let rot = egui::emath::Rot2::from_angle(l.rotation);
            let at = anchor - rot * offset;
            if l.bold && bold_family.is_none() {
                // No bold face is loaded: a second pass shifted along the
                // baseline thickens the strokes.
                let shift = rot * egui::vec2((size * crate::text::BOLD_SHIFT).max(0.5), 0.0);
                painter.add(
                    egui::epaint::TextShape::new(at + shift, galley.clone(), color)
                        .with_angle(l.rotation),
                );
            }
            painter.add(egui::epaint::TextShape::new(at, galley, color).with_angle(l.rotation));
        }
    }

    /// [`Self::bold_family`] when egui knows it (laying out text in an
    /// unknown family panics).
    fn bold_face(&self, fonts: &egui::FontDefinitions) -> Option<egui::FontFamily> {
        self.bold_family
            .clone()
            .filter(|f| fonts.families.contains_key(f))
    }

    /// The texts of the drawing as the last frame drew them, in screen points from the canvas
    /// corner: what floats over the drawing can keep off them.
    pub fn labels_drawn(&self) -> &[crate::label_plan::DrawnLabel] {
        &self.labels_drawn
    }

    /// Width in device pixels of the minor and major grid dots the last frame
    /// drew, and the display scale it drew them at; `None` when it drew none.
    pub fn grid_dots_drawn(&self) -> Option<[f32; 3]> {
        self.grid_dots_drawn.get()
    }

    fn grid_mesh(&self, mesh: &mut Mesh, scene: &Scene, pixels_per_point: f32) {
        self.grid_dots_drawn.set(None);
        // A page is painted here, under everything: the sheet fill, then the
        // grid dots inside it, so strokes and text of the scene cover them.
        let sheet = scene.sheet();
        if let Some(sh) = sheet
            && let Some(fill) = sh.fill
        {
            let r = sh.rect;
            tessellate::fill_polygon(
                mesh,
                &[
                    r.min,
                    Vec2::new(r.max.x, r.min.y),
                    r.max,
                    Vec2::new(r.min.x, r.max.y),
                ],
                fill,
                true,
            );
        }
        let Some(g) = self.grid.visible_lines(&self.viewport) else {
            return;
        };
        let vis = self.viewport.visible_world();
        if let Some(sh) = sheet
            && self.grid.style == GridStyle::Dots
        {
            let zoom = self.viewport.zoom;
            let major_step = (self.grid.spacing * self.grid.major_every.max(1) as f32).max(g.step);
            // Quieter when zoomed out (DESIGN section 4): dots need 8 px
            // between them, so only the majors remain at first and then
            // none.
            let (minor, major) = (g.step * zoom >= 8.0, major_step * zoom >= 8.0);
            let boxes: Vec<Aabb> = scene
                .query(&vis)
                .into_iter()
                .filter_map(|id| scene.get(id))
                .flat_map(|item| item.labels.iter().map(crate::text::Label::bounds))
                .collect();
            self.grid_dots_drawn.set(Some([
                crate::grid::dot_width_pt(false, pixels_per_point) * pixels_per_point,
                crate::grid::dot_width_pt(true, pixels_per_point) * pixels_per_point,
                pixels_per_point,
            ]));
            for d in g.dots(&sh.rect, &sh.lines, &boxes, minor, major) {
                // Point size kept on high-DPI screens, whole device pixels.
                let w = crate::grid::dot_width_pt(d.major, pixels_per_point);
                let half = self.viewport.screen_to_world_len(w * 0.5);
                let c = if d.major {
                    self.style.grid_major
                } else {
                    self.style.grid_minor
                };
                // Whole device pixels: crisp and even at 125 % and 150 %.
                let w_px = (w * pixels_per_point).round();
                let px = self.viewport.world_to_screen(d.pos) * pixels_per_point;
                let at = self.viewport.screen_to_world(
                    Vec2::new(
                        crate::grid::snap_dot_centre(px.x, w_px),
                        crate::grid::snap_dot_centre(px.y, w_px),
                    ) / pixels_per_point,
                );
                tessellate::stroke_run(
                    mesh,
                    &[at - Vec2::new(half, 0.0), at + Vec2::new(half, 0.0)],
                    &Stroke::screen(w, c),
                );
            }
            return;
        }
        match self.grid.style {
            GridStyle::Lines => {
                // One point wide in whole device pixels, on pixel
                // boundaries, so lines are crisp and even at 125 %.
                let ppp = if pixels_per_point > 0.0 && pixels_per_point.is_finite() {
                    pixels_per_point
                } else {
                    1.0
                };
                let w = ppp.round().max(1.0) / ppp;
                let w_px = (w * ppp).round();
                let snap_x = |x: f32| {
                    let px = self.viewport.world_to_screen(Vec2::new(x, 0.0)).x * ppp;
                    self.viewport
                        .screen_to_world(Vec2::new(
                            crate::grid::snap_dot_centre(px, w_px) / ppp,
                            0.0,
                        ))
                        .x
                };
                let snap_y = |y: f32| {
                    let px = self.viewport.world_to_screen(Vec2::new(0.0, y)).y * ppp;
                    self.viewport
                        .screen_to_world(Vec2::new(
                            0.0,
                            crate::grid::snap_dot_centre(px, w_px) / ppp,
                        ))
                        .y
                };
                for &(x, major) in &g.xs {
                    let c = if major {
                        self.style.grid_major
                    } else {
                        self.style.grid_minor
                    };
                    let x = snap_x(x);
                    tessellate::stroke_run(
                        mesh,
                        &[Vec2::new(x, vis.min.y), Vec2::new(x, vis.max.y)],
                        &Stroke::screen(w, c.with_alpha(110)),
                    );
                }
                for &(y, major) in &g.ys {
                    let c = if major {
                        self.style.grid_major
                    } else {
                        self.style.grid_minor
                    };
                    let y = snap_y(y);
                    tessellate::stroke_run(
                        mesh,
                        &[Vec2::new(vis.min.x, y), Vec2::new(vis.max.x, y)],
                        &Stroke::screen(w, c.with_alpha(110)),
                    );
                }
            }
            GridStyle::Dots => {
                // Without a sheet: a dot is a stroke 1.5 points wide, on
                // whole device pixels.
                let ppp = if pixels_per_point > 0.0 && pixels_per_point.is_finite() {
                    pixels_per_point
                } else {
                    1.0
                };
                let half = self.viewport.screen_to_world_len(0.75);
                for &(y, my) in &g.ys {
                    for &(x, mx) in &g.xs {
                        let major = mx && my;
                        let c = if major {
                            self.style.grid_major
                        } else {
                            self.style.grid_minor
                        };
                        let w = if major { 2.0 } else { 1.5 };
                        let w_px = (w * ppp).round().max(1.0);
                        let w = w_px / ppp;
                        let px = self.viewport.world_to_screen(Vec2::new(x, y)) * ppp;
                        let at = self.viewport.screen_to_world(
                            Vec2::new(
                                crate::grid::snap_dot_centre(px.x, w_px),
                                crate::grid::snap_dot_centre(px.y, w_px),
                            ) / ppp,
                        );
                        let half = half.max(self.viewport.screen_to_world_len(w * 0.5));
                        tessellate::stroke_run(
                            mesh,
                            &[at - Vec2::new(half, 0.0), at + Vec2::new(half, 0.0)],
                            &Stroke::screen(w, c),
                        );
                    }
                }
            }
        }
    }

    fn snap_marker(&self, mesh: &mut Mesh, c: Snapped) {
        let r = self.viewport.screen_to_world_len(5.0);
        let p = c.point;
        let stroke = Stroke::screen(1.5, self.style.snap_marker);
        let shape = match c.kind {
            SnapKind::Connection => Shape::circle(p, r),
            SnapKind::Endpoint => Shape::rect(p - Vec2::splat(r), p + Vec2::splat(r)),
            SnapKind::Center => Shape::circle(p, r * 0.7),
            SnapKind::Midpoint => Shape::polyline(
                [
                    p + Vec2::new(0.0, -r),
                    p + Vec2::new(r, r * 0.8),
                    p + Vec2::new(-r, r * 0.8),
                ],
                true,
            ),
            SnapKind::OnLine => Shape::polyline(
                [
                    p + Vec2::new(0.0, -r),
                    p + Vec2::new(r, 0.0),
                    p + Vec2::new(0.0, r),
                    p + Vec2::new(-r, 0.0),
                ],
                true,
            ),
            SnapKind::Grid => {
                let h = r * 0.6;
                tessellate::stroke_run(mesh, &[p - Vec2::X * h, p + Vec2::X * h], &stroke);
                tessellate::stroke_run(mesh, &[p - Vec2::Y * h, p + Vec2::Y * h], &stroke);
                return;
            }
            SnapKind::Free => return,
        };
        self.tessellator
            .primitive(mesh, &Primitive::stroked(shape, stroke));
    }
}

/// How long after a click a resize still keeps the drawing still on screen.
const CLICK_STILL_SECS: f64 = 1.0;

#[cfg(test)]
mod tests {
    use super::dashes;

    #[test]
    fn a_dashed_edge_has_gaps_and_ends_on_the_corner() {
        let d = dashes(Vec2::ZERO, Vec2::new(20.0, 0.0), 6.0, 4.0);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0], [Vec2::ZERO, Vec2::new(6.0, 0.0)]);
        assert_eq!(d[1][0], Vec2::new(10.0, 0.0));
        assert_eq!(d[1][1], Vec2::new(16.0, 0.0));
        assert!(dashes(Vec2::ZERO, Vec2::ZERO, 6.0, 4.0).is_empty());
    }
    use super::*;
    use crate::scene::Item;
    use crate::shape::Shape;

    fn scene() -> Scene {
        let mut s = Scene::new();
        s.insert(
            ItemId(1),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::line(Vec2::ZERO, Vec2::new(100.0, 0.0)),
                Stroke::default(),
            )),
        );
        s
    }

    /// Runs one frame of a canvas filling an 800x600 window.
    fn frame(
        ctx: &egui::Context,
        view: &mut CanvasView,
        scene: &Scene,
        events: Vec<egui::Event>,
    ) -> (bool, Option<EscapeOutcome>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut out = (false, None);
        let mut output = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let o = view.show(ui, scene);
                    out = (o.context_click.is_some(), o.escape);
                });
        });
        output.textures_delta.clear();
        out
    }

    fn moved(x: f32, y: f32) -> egui::Event {
        egui::Event::PointerMoved(egui::pos2(x, y))
    }

    fn right(x: f32, y: f32, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: egui::pos2(x, y),
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn setup() -> (egui::Context, CanvasView, Scene) {
        let ctx = egui::Context::default();
        let mut view = CanvasView::new();
        let scene = scene();
        frame(&ctx, &mut view, &scene, vec![moved(400.0, 300.0)]);
        (ctx, view, scene)
    }

    fn left(x: f32, y: f32, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: egui::pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    /// A Shift+click whose key goes down and up in the same frame as the
    /// button (input tools send it so) still adds to the selection.
    #[test]
    fn a_shift_click_sent_in_one_frame_adds_to_the_selection() {
        let (ctx, mut view, mut scene) = setup();
        scene.insert(
            ItemId(2),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::line(Vec2::new(0.0, 30.0), Vec2::new(100.0, 30.0)),
                Stroke::default(),
            )),
        );
        let at = |v: &CanvasView, w: Vec2| {
            let p = v.viewport.world_to_screen(w);
            (p.x, p.y)
        };
        let (x, y) = at(&view, Vec2::new(50.0, 0.0));
        frame(
            &ctx,
            &mut view,
            &scene,
            vec![moved(x, y), left(x, y, true), left(x, y, false)],
        );
        let (x, y) = at(&view, Vec2::new(50.0, 30.0));
        assert!(x > 0.0 && x < 800.0 && y > 0.0 && y < 600.0, "{x} {y}");
        let shifted = |pressed| egui::Event::PointerButton {
            pos: egui::pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::SHIFT,
        };
        frame(
            &ctx,
            &mut view,
            &scene,
            vec![moved(x, y), shifted(true), shifted(false)],
        );
        assert!(view.selection.contains(ItemId(1)));
        assert!(view.selection.contains(ItemId(2)));
    }

    /// Selecting something can open a panel that takes room from the canvas,
    /// left or right. The drawing stays put on screen (walk row B7-65).
    #[test]
    fn a_panel_opened_by_a_click_does_not_move_the_drawing() {
        let (ctx, mut view, scene) = setup();
        let on_screen =
            |v: &CanvasView, min_x: f32| min_x + v.viewport.world_to_screen(Vec2::new(50.0, 0.0)).x;
        let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        frame(
            &ctx,
            &mut view,
            &scene,
            vec![moved(p.x, p.y), left(p.x, p.y, true), left(p.x, p.y, false)],
        );
        let before = on_screen(&view, 0.0);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            egui::Panel::left("opened")
                .exact_size(200.0)
                .show(ui, |_| {});
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    view.show(ui, &scene);
                });
        });
        output.textures_delta.clear();
        let min_x = view.last_min.x;
        assert!(min_x >= 200.0, "the panel took room on the left");
        assert!((on_screen(&view, min_x) - before).abs() < 0.5);
    }

    /// A project reopened where it was left: a pane that docks on the frames
    /// after the view is restored must not move it, or every reopen walks the
    /// drawing further (product walk PW-C-004).
    #[test]
    fn a_pane_docking_after_a_restored_view_leaves_its_centre() {
        let (ctx, mut view, scene) = setup();
        view.set_view(Vec2::new(40.0, 10.0), 2.0);
        frame(&ctx, &mut view, &scene, Vec::new());
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            egui::Panel::right("docked")
                .exact_size(300.0)
                .show(ui, |_| {});
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    view.show(ui, &scene);
                });
        });
        output.textures_delta.clear();
        assert_eq!(view.viewport.center, Vec2::new(40.0, 10.0));
    }

    /// A pane the person opens right after a reopen keeps the drawing where
    /// it is, like any other time (it used to slide half the pane's width).
    #[test]
    fn a_pane_opened_by_a_key_after_a_restored_view_keeps_the_drawing_still() {
        let (ctx, mut view, scene) = setup();
        view.set_view(Vec2::new(40.0, 10.0), 2.0);
        frame(&ctx, &mut view, &scene, Vec::new());
        let width = view.viewport.size.x;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events: vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            egui::Panel::right("docked")
                .exact_size(300.0)
                .show(ui, |_| {});
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    view.show(ui, &scene);
                });
        });
        output.textures_delta.clear();
        let left = view.viewport.center.x - view.viewport.size.x * 0.5 / view.viewport.zoom;
        assert_eq!(left, 40.0 - width * 0.5 / 2.0);
    }

    /// However the press and release are spread over frames, with or
    /// without a move first (X servers and test drivers differ), a click on
    /// an item selects it.
    #[test]
    fn a_click_selects_whatever_the_event_timing() {
        let seqs: Vec<(&str, Vec<Vec<egui::Event>>)> = vec![
            (
                "move, press, release frames",
                vec![
                    vec![moved(0.0, 0.0)],
                    vec![left(0.0, 0.0, true)],
                    vec![left(0.0, 0.0, false)],
                ],
            ),
            (
                "move then press+release same frame",
                vec![
                    vec![moved(0.0, 0.0)],
                    vec![left(0.0, 0.0, true), left(0.0, 0.0, false)],
                ],
            ),
            (
                "move+press+release same frame",
                vec![vec![
                    moved(0.0, 0.0),
                    left(0.0, 0.0, true),
                    left(0.0, 0.0, false),
                ]],
            ),
            (
                "press+release, no move",
                vec![vec![left(0.0, 0.0, true), left(0.0, 0.0, false)]],
            ),
            (
                "press, release, no move",
                vec![vec![left(0.0, 0.0, true)], vec![left(0.0, 0.0, false)]],
            ),
            (
                "focus, move, press, release",
                vec![
                    vec![egui::Event::WindowFocused(true), moved(0.0, 0.0)],
                    vec![left(0.0, 0.0, true)],
                    vec![left(0.0, 0.0, false)],
                ],
            ),
        ];
        for (name, frames) in seqs {
            let (ctx, mut view, scene) = setup();
            let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
            for evs in frames {
                let evs = evs
                    .into_iter()
                    .map(|e| match e {
                        egui::Event::PointerMoved(_) => moved(p.x, p.y),
                        egui::Event::PointerButton {
                            button,
                            pressed,
                            modifiers,
                            ..
                        } => egui::Event::PointerButton {
                            pos: egui::pos2(p.x, p.y),
                            button,
                            pressed,
                            modifiers,
                        },
                        e => e,
                    })
                    .collect();
                frame(&ctx, &mut view, &scene, evs);
            }
            frame(&ctx, &mut view, &scene, vec![]);
            assert_eq!(view.selection.ids(), &[ItemId(1)], "{name}");
        }
    }

    #[test]
    fn right_click_without_drag_is_a_context_click() {
        let (ctx, mut view, scene) = setup();
        let center = view.viewport.center;
        frame(&ctx, &mut view, &scene, vec![right(400.0, 300.0, true)]);
        frame(&ctx, &mut view, &scene, vec![moved(402.0, 301.0)]);
        let (context, _) = frame(&ctx, &mut view, &scene, vec![right(402.0, 301.0, false)]);
        assert!(context);
        assert_eq!(view.viewport.center, center);
    }

    fn touch(phase: egui::TouchPhase, x: f32, y: f32) -> egui::Event {
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(1),
            phase,
            pos: egui::pos2(x, y),
            force: None,
        }
    }

    /// One frame at time `t` seconds, returning (context click, clicked).
    fn frame_at(
        ctx: &egui::Context,
        view: &mut CanvasView,
        scene: &Scene,
        t: f64,
        events: Vec<egui::Event>,
    ) -> (bool, bool) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            time: Some(t),
            events,
            ..Default::default()
        };
        let mut out = (false, false);
        let mut output = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let o = view.show(ui, scene);
                    out = (o.context_click.is_some(), o.clicked.is_some());
                });
        });
        output.textures_delta.clear();
        out
    }

    #[test]
    fn a_long_press_is_a_context_click_once_and_no_click() {
        let (ctx, mut view, scene) = setup();
        let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        let (x, y) = (p.x, p.y);
        let down = vec![
            touch(egui::TouchPhase::Start, x, y),
            moved(x, y),
            left(x, y, true),
        ];
        assert_eq!(frame_at(&ctx, &mut view, &scene, 1.0, down), (false, false));
        assert_eq!(
            frame_at(&ctx, &mut view, &scene, 1.4, vec![]),
            (false, false)
        );
        assert_eq!(
            frame_at(&ctx, &mut view, &scene, 2.0, vec![]),
            (true, false)
        );
        assert_eq!(
            frame_at(&ctx, &mut view, &scene, 2.1, vec![]),
            (false, false)
        );
        let up = vec![
            touch(egui::TouchPhase::End, x, y),
            left(x, y, false),
            egui::Event::PointerGone,
        ];
        assert_eq!(frame_at(&ctx, &mut view, &scene, 2.2, up), (false, false));
    }

    fn finger(id: u64, phase: egui::TouchPhase, x: f32, y: f32) -> egui::Event {
        egui::Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos: egui::pos2(x, y),
            force: None,
        }
    }

    /// Both fingers down, the first one also being the pointer.
    fn two_down(ctx: &egui::Context, view: &mut CanvasView, scene: &Scene) {
        use egui::TouchPhase::Start;
        let first = vec![
            finger(1, Start, 300.0, 300.0),
            moved(300.0, 300.0),
            left(300.0, 300.0, true),
        ];
        frame_at(ctx, view, scene, 1.0, first);
        frame_at(ctx, view, scene, 1.05, vec![finger(2, Start, 500.0, 300.0)]);
    }

    #[test]
    fn a_pinch_zooms_about_the_point_between_the_fingers() {
        use egui::TouchPhase::Move;
        let (ctx, mut view, scene) = setup();
        two_down(&ctx, &mut view, &scene);
        let zoom = view.viewport.zoom;
        let mid = Vec2::new(400.0, 300.0);
        let under = view.viewport.screen_to_world(mid);
        let apart = vec![
            finger(1, Move, 200.0, 300.0),
            moved(200.0, 300.0),
            finger(2, Move, 600.0, 300.0),
        ];
        frame_at(&ctx, &mut view, &scene, 1.1, apart);
        assert!(
            (view.viewport.zoom / zoom - 2.0).abs() < 0.05,
            "{}",
            view.viewport.zoom / zoom
        );
        let after = view.viewport.world_to_screen(under);
        assert!((after - mid).length() < 2.0, "{after}");
    }

    #[test]
    fn two_fingers_moving_together_pan() {
        use egui::TouchPhase::Move;
        let (ctx, mut view, scene) = setup();
        two_down(&ctx, &mut view, &scene);
        let (zoom, center) = (view.viewport.zoom, view.viewport.center);
        let along = vec![
            finger(1, Move, 340.0, 320.0),
            moved(340.0, 320.0),
            finger(2, Move, 540.0, 320.0),
        ];
        frame_at(&ctx, &mut view, &scene, 1.1, along);
        assert!((view.viewport.zoom - zoom).abs() < 1e-3);
        let by = (center - view.viewport.center) * zoom;
        assert!((by - Vec2::new(40.0, 20.0)).length() < 1.0, "{by}");
    }

    #[test]
    fn a_second_finger_cancels_the_box_and_the_click_until_all_lift() {
        use egui::TouchPhase::{End, Move, Start};
        let (ctx, mut view, scene) = setup();
        let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        let (x, y) = (p.x, p.y);
        // A press on the item, then a second finger: the release is no click.
        let first = vec![finger(1, Start, x, y), moved(x, y), left(x, y, true)];
        frame_at(&ctx, &mut view, &scene, 1.0, first);
        frame_at(
            &ctx,
            &mut view,
            &scene,
            1.05,
            vec![finger(2, Start, x + 100.0, y)],
        );
        frame_at(
            &ctx,
            &mut view,
            &scene,
            1.1,
            vec![finger(2, End, x + 100.0, y)],
        );
        let up = vec![
            finger(1, End, x, y),
            left(x, y, false),
            egui::Event::PointerGone,
        ];
        assert_eq!(frame_at(&ctx, &mut view, &scene, 1.15, up), (false, false));
        assert!(view.selection.is_empty());
        // A box being dragged goes when the second finger lands.
        let first = vec![
            finger(3, Start, 100.0, 100.0),
            moved(100.0, 100.0),
            left(100.0, 100.0, true),
        ];
        frame_at(&ctx, &mut view, &scene, 2.0, first);
        frame_at(
            &ctx,
            &mut view,
            &scene,
            2.05,
            vec![finger(3, Move, 200.0, 180.0), moved(200.0, 180.0)],
        );
        assert!(view.band.is_some());
        frame_at(
            &ctx,
            &mut view,
            &scene,
            2.1,
            vec![finger(4, Start, 500.0, 300.0)],
        );
        assert!(view.band.is_none());
        frame_at(
            &ctx,
            &mut view,
            &scene,
            2.15,
            vec![finger(4, End, 500.0, 300.0)],
        );
        frame_at(
            &ctx,
            &mut view,
            &scene,
            2.2,
            vec![finger(3, Move, 600.0, 500.0), moved(600.0, 500.0)],
        );
        assert!(view.band.is_none(), "one finger left does not start again");
        let up = vec![
            finger(3, End, 600.0, 500.0),
            left(600.0, 500.0, false),
            egui::Event::PointerGone,
        ];
        frame_at(&ctx, &mut view, &scene, 2.25, up);
        // With all fingers gone, a tap selects again.
        let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        let tap = vec![moved(p.x, p.y), left(p.x, p.y, true)];
        frame_at(&ctx, &mut view, &scene, 3.0, tap);
        frame_at(&ctx, &mut view, &scene, 3.05, vec![left(p.x, p.y, false)]);
        assert_eq!(view.selection.ids(), &[ItemId(1)]);
    }

    #[test]
    fn a_finger_picks_from_further_away_than_a_mouse() {
        let (ctx, mut view, scene) = setup();
        assert_eq!(view.pick_points(), view.pick_tolerance);
        // 8 points above the line: past the mouse's reach, inside a finger's.
        let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        let tap = |view: &mut CanvasView, t: f64| {
            let down = vec![moved(p.x, p.y - 8.0), left(p.x, p.y - 8.0, true)];
            frame_at(&ctx, view, &scene, t, down);
            frame_at(
                &ctx,
                view,
                &scene,
                t + 0.05,
                vec![left(p.x, p.y - 8.0, false)],
            );
        };
        tap(&mut view, 1.0);
        assert!(view.selection.is_empty());
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            ctx.style_mut_of(theme, |s| s.spacing.interact_size.y = 36.0);
        }
        frame_at(&ctx, &mut view, &scene, 2.0, vec![]);
        tap(&mut view, 3.0);
        assert_eq!(view.selection.ids(), &[ItemId(1)]);
    }

    #[test]
    fn additive_taps_add_and_take_out_without_shift() {
        let (ctx, mut view, mut scene) = setup();
        scene.insert(
            ItemId(2),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::line(Vec2::new(0.0, 40.0), Vec2::new(100.0, 40.0)),
                Stroke::default(),
            )),
        );
        view.additive = true;
        let mut t = 1.0;
        let mut tap = |view: &mut CanvasView, world: Vec2| {
            let p = view.viewport.world_to_screen(world);
            t += 1.0;
            frame_at(
                &ctx,
                view,
                &scene,
                t,
                vec![moved(p.x, p.y), left(p.x, p.y, true)],
            );
            frame_at(&ctx, view, &scene, t + 0.05, vec![left(p.x, p.y, false)]);
        };
        frame(&ctx, &mut view, &scene, vec![]);
        tap(&mut view, Vec2::new(50.0, 0.0));
        tap(&mut view, Vec2::new(50.0, 40.0));
        assert_eq!(view.selection.len(), 2);
        tap(&mut view, Vec2::new(50.0, 0.0));
        assert_eq!(view.selection.ids(), &[ItemId(2)]);
        // A tap on bare paper keeps what is picked.
        tap(&mut view, Vec2::new(50.0, 20.0));
        assert_eq!(view.selection.ids(), &[ItemId(2)]);
    }

    #[test]
    fn a_finger_tap_selects_and_clicks() {
        use egui::TouchPhase::{End, Start};
        let (ctx, mut view, scene) = setup();
        let p = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        let (x, y) = (p.x, p.y);
        let down = vec![finger(1, Start, x, y), moved(x, y), left(x, y, true)];
        frame_at(&ctx, &mut view, &scene, 1.0, down);
        // What winit sends when the finger lifts: the pointer is gone in the
        // same frame as the release.
        let up = vec![
            finger(1, End, x, y),
            left(x, y, false),
            egui::Event::PointerGone,
        ];
        let (_, clicked) = frame_at(&ctx, &mut view, &scene, 1.05, up);
        assert!(clicked);
        assert_eq!(view.selection.ids(), &[ItemId(1)]);
    }

    /// A part dragged from a list beside the canvas and let go over it.
    #[test]
    fn a_finger_drop_from_outside_has_a_place() {
        use egui::TouchPhase::{End, Move, Start};
        let ctx = egui::Context::default();
        let mut view = CanvasView::new();
        let scene = scene();
        let mut t = 0.0;
        let mut run = |events: Vec<egui::Event>| {
            t += 0.05;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 600.0),
                )),
                time: Some(t),
                events,
                ..Default::default()
            };
            let mut got = None;
            let mut output = ctx.run_ui(input, |ui| {
                egui::Panel::left("list").exact_size(200.0).show(ui, |ui| {
                    ui.dnd_drag_source(egui::Id::new("part"), 7_u64, |ui| {
                        ui.allocate_exact_size(egui::vec2(190.0, 40.0), egui::Sense::hover());
                    });
                });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let o = view.show(ui, &scene);
                        got = o
                            .response
                            .dnd_release_payload::<u64>()
                            .map(|p| (*p, o.cursor_raw.is_some()));
                    });
            });
            output.textures_delta.clear();
            got
        };
        run(Vec::new());
        run(Vec::new());
        let (from, to) = ((60.0, 28.0), (500.0, 300.0));
        run(vec![
            finger(1, Start, from.0, from.1),
            moved(from.0, from.1),
            left(from.0, from.1, true),
        ]);
        run(vec![finger(1, Move, 300.0, 200.0), moved(300.0, 200.0)]);
        run(vec![finger(1, Move, to.0, to.1), moved(to.0, to.1)]);
        let dropped = run(vec![
            finger(1, End, to.0, to.1),
            left(to.0, to.1, false),
            egui::Event::PointerGone,
        ]);
        assert_eq!(dropped, Some((7, true)));
    }

    #[test]
    fn a_held_mouse_button_is_not_a_context_click() {
        let (ctx, mut view, scene) = setup();
        let down = vec![moved(400.0, 300.0), left(400.0, 300.0, true)];
        frame_at(&ctx, &mut view, &scene, 1.0, down);
        assert_eq!(
            frame_at(&ctx, &mut view, &scene, 2.5, vec![]),
            (false, false)
        );
    }

    #[test]
    fn right_drag_past_threshold_pans() {
        let (ctx, mut view, scene) = setup();
        let center = view.viewport.center;
        frame(&ctx, &mut view, &scene, vec![right(400.0, 300.0, true)]);
        frame(&ctx, &mut view, &scene, vec![moved(430.0, 300.0)]);
        frame(&ctx, &mut view, &scene, vec![moved(450.0, 300.0)]);
        let (context, _) = frame(&ctx, &mut view, &scene, vec![right(450.0, 300.0, false)]);
        assert!(!context);
        // The page followed the pointer by the full 50 points.
        let moved_world = (center - view.viewport.center).x * view.viewport.zoom;
        assert!((moved_world - 50.0).abs() < 1e-3, "{moved_world}");
    }

    #[test]
    fn related_items_are_highlighted() {
        let (_ctx, mut view, scene) = setup();
        let build = |view: &mut CanvasView| drop(view.build_frame(1.0, &scene, None, None));
        assert!(view.highlight.is_none());
        view.set_related([ItemId(1)]);
        let rev = view.related_revision;
        view.set_related([ItemId(1)]);
        assert_eq!(view.related_revision, rev, "unchanged sets keep the cache");
        build(&mut view);
        let key = view.highlight.as_ref().map(|h| h.key);
        assert!(
            view.highlight
                .as_ref()
                .is_some_and(|h| !h.mesh.indices.is_empty())
        );
        view.set_related([]);
        build(&mut view);
        assert!(view.highlight.is_none());
        view.set_related([ItemId(1)]);
        build(&mut view);
        assert_ne!(view.highlight.as_ref().map(|h| h.key), key);
    }

    #[test]
    fn escape_ladder() {
        struct Tool {
            step: bool,
            active: bool,
        }
        impl EscapeTarget for Tool {
            fn cancel_step(&mut self) -> bool {
                std::mem::take(&mut self.step)
            }
            fn leave_tool(&mut self) -> bool {
                std::mem::take(&mut self.active)
            }
        }
        let mut view = CanvasView::new();
        view.selection.apply([ItemId(1)], SelectOp::Replace);
        let mut tool = Tool {
            step: true,
            active: true,
        };
        let mut press = |view: &mut CanvasView| view.escape_with(Some(&mut tool));
        assert_eq!(press(&mut view), EscapeOutcome::CancelledStep);
        assert_eq!(press(&mut view), EscapeOutcome::LeftTool);
        assert_eq!(press(&mut view), EscapeOutcome::ClearedSelection);
        assert_eq!(press(&mut view), EscapeOutcome::Nothing);
        assert!(view.selection.is_empty());
    }

    #[test]
    fn escape_on_hover_climbs_one_rung() {
        let (ctx, mut view, scene) = setup();
        view.selection.apply([ItemId(1)], SelectOp::Replace);
        let key = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let (_, esc) = frame(&ctx, &mut view, &scene, vec![key.clone()]);
        assert_eq!(esc, Some(EscapeOutcome::ClearedSelection));
        view.interaction.escape_on_hover = false;
        view.selection.apply([ItemId(1)], SelectOp::Replace);
        let (_, esc) = frame(&ctx, &mut view, &scene, vec![key]);
        assert_eq!(esc, None);
        assert_eq!(view.selection.len(), 1);
    }

    /// With a glide time set, a jump starts where the view was and arrives
    /// when the time is up; with none it lands at once.
    #[test]
    fn a_jump_glides_when_asked_and_lands_when_the_time_is_up() {
        let (ctx, mut view, scene) = setup();
        view.glide_secs = 0.22;
        view.viewport.center = Vec2::new(5000.0, 5000.0);
        view.viewport.zoom = 4.0;
        view.reveal([ItemId(1)]);
        frame(&ctx, &mut view, &scene, vec![]);
        assert!(view.glide.is_some(), "the jump is gliding");
        assert!(
            (view.viewport.center - Vec2::new(5000.0, 5000.0)).length() < 50.0,
            "it starts where the view was: {}",
            view.viewport.center
        );
        view.glide.as_mut().unwrap().start -= 1.0;
        frame(&ctx, &mut view, &scene, vec![]);
        assert!(view.glide.is_none());
        let at = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        assert!((at - Vec2::new(400.0, 300.0)).length() < 1.0, "{at}");
        // Switched off mid-glide (Reduce motion): the view stops being moved.
        view.viewport.center = Vec2::new(5000.0, 5000.0);
        view.reveal([ItemId(1)]);
        frame(&ctx, &mut view, &scene, vec![]);
        assert!(view.glide.is_some());
        view.glide_secs = 0.0;
        frame(&ctx, &mut view, &scene, vec![]);
        assert!(view.glide.is_none());
    }

    /// A reveal waits for a frame whose scene holds its target (a jump to
    /// another page waits for that page's scene), is used up by it, and
    /// is dropped when the target never comes.
    #[test]
    fn reveal_centres_an_item_out_of_view_on_the_next_frame() {
        let (ctx, mut view, scene) = setup();
        view.viewport.center = Vec2::new(5000.0, 5000.0);
        view.viewport.zoom = 4.0;
        view.reveal([ItemId(99)]);
        for _ in 0..REVEAL_WAIT_FRAMES {
            frame(&ctx, &mut view, &scene, vec![]);
        }
        assert_eq!(view.viewport.center, Vec2::new(5000.0, 5000.0));
        assert!(view.reveal_pending.is_none());
        // The target arrives a frame late: the reveal waits for it.
        view.reveal([ItemId(2)]);
        frame(&ctx, &mut view, &scene, vec![]);
        assert_eq!(view.viewport.center, Vec2::new(5000.0, 5000.0));
        let mut later = self::scene();
        later.insert(
            ItemId(2),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::line(Vec2::new(300.0, 0.0), Vec2::new(320.0, 0.0)),
                Stroke::default(),
            )),
        );
        frame(&ctx, &mut view, &later, vec![]);
        let at = view.viewport.world_to_screen(Vec2::new(310.0, 0.0));
        assert!((at - Vec2::new(400.0, 300.0)).length() < 1.0, "{at}");
        // An area is revealed like an item.
        view.reveal_area(Aabb::new(Vec2::new(-505.0, -5.0), Vec2::new(-495.0, 5.0)));
        frame(&ctx, &mut view, &scene, vec![]);
        let at = view.viewport.world_to_screen(Vec2::new(-500.0, 0.0));
        assert!((at - Vec2::new(400.0, 300.0)).length() < 1.0, "{at}");
        view.viewport.center = Vec2::new(5000.0, 5000.0);
        view.reveal([ItemId(1)]);
        frame(&ctx, &mut view, &scene, vec![]);
        let at = view.viewport.world_to_screen(Vec2::new(50.0, 0.0));
        assert!((at - Vec2::new(400.0, 300.0)).length() < 1.0, "{at}");
        // Panning away afterwards is not undone.
        view.viewport.center = Vec2::new(-700.0, 0.0);
        frame(&ctx, &mut view, &scene, vec![]);
        assert!(view.viewport.center.x < -600.0);
    }

    /// The bold family is used only when egui has it registered; any
    /// other setting falls back to faux bold rather than panicking in
    /// layout.
    #[test]
    fn bold_face_only_when_registered() {
        let strong = egui::FontFamily::Name("strong".into());
        let mut fonts = egui::FontDefinitions::default();
        let regular = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts.families.insert(strong.clone(), regular);
        let mut view = CanvasView::new();
        assert_eq!(view.bold_face(&fonts), None);
        view.bold_family = Some(egui::FontFamily::Name("missing".into()));
        assert_eq!(view.bold_face(&fonts), None);
        view.bold_family = Some(strong.clone());
        assert_eq!(view.bold_face(&fonts), Some(strong));
    }

    /// A page: an unselectable sheet frame over 420 x 297 mm and one drawn
    /// item in its left corner.
    fn page_scene() -> Scene {
        let mut s = Scene::new();
        s.set_sheet(Some(crate::scene::Sheet {
            rect: Aabb::new(Vec2::ZERO, Vec2::new(420.0, 297.0)),
            fill: None,
            lines: Vec::new(),
        }));
        s.insert(
            ItemId(1),
            Item::new(crate::LayerId(0))
                .with(Primitive::stroked(
                    Shape::rect(Vec2::ZERO, Vec2::new(420.0, 297.0)),
                    Stroke::default(),
                ))
                .unselectable(),
        );
        s.insert(
            ItemId(2),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::rect(Vec2::new(20.0, 20.0), Vec2::new(80.0, 120.0)),
                Stroke::default(),
            )),
        );
        s
    }

    /// The reported bug: on a high-DPI screen the sheet's grid dots stayed one
    /// device pixel wide and were invisible. Every dot stroke must keep at
    /// least its point size in device pixels, at every scale and zoom, and
    /// the lines style must scale too.
    #[test]
    fn grid_dots_stay_visible_at_every_display_scale_and_zoom() {
        for ppp in [1.0f32, 1.25, 1.5, 2.0, 3.0] {
            for zoom in [1.5f32, 2.0, 4.0, 8.0] {
                for (light, minor, major) in [
                    (true, Color::rgb(200, 205, 212), Color::rgb(160, 168, 180)),
                    (
                        false,
                        Color::rgb(0x2E, 0x2E, 0x33),
                        Color::rgb(0x40, 0x40, 0x45),
                    ),
                ] {
                    let mut view = CanvasView::new();
                    view.viewport.size = Vec2::new(800.0, 600.0);
                    view.viewport.zoom = zoom;
                    view.viewport.center = Vec2::new(100.0, 80.0);
                    view.style.grid_minor = minor;
                    view.style.grid_major = major;
                    let scene = page_scene();
                    let mut mesh = Mesh::default();
                    view.grid_mesh(&mut mesh, &scene, ppp);
                    let widths: Vec<f32> = mesh
                        .vertices
                        .iter()
                        .filter(|v| v.width_screen >= 0.0)
                        .map(|v| v.width_screen)
                        .collect();
                    let ctx = format!("ppp {ppp} zoom {zoom} light {light}");
                    assert!(!widths.is_empty(), "no dots: {ctx}");
                    let thinnest = widths.iter().copied().fold(f32::MAX, f32::min);
                    let widest = widths.iter().copied().fold(0.0, f32::max);
                    // Minor dots: at least their nominal size, as in 100 %.
                    assert!(
                        thinnest * ppp >= (crate::grid::MINOR_DOT_PT * ppp).round().max(1.0) - 1e-3,
                        "{ctx}: thinnest {thinnest}"
                    );
                    assert!(thinnest * ppp >= 1.0 - 1e-3, "{ctx}");
                    if ppp >= 2.0 {
                        assert!(thinnest * ppp >= 2.0 - 1e-3, "{ctx}: {thinnest}");
                    }
                    if widest > thinnest {
                        assert!(widest * ppp >= 2.0 * ppp.min(2.0) - 1e-3, "{ctx}");
                    }
                    // Every dot covers whole device pixels (crisp at 125 %).
                    for v in mesh.vertices.iter().filter(|v| v.width_screen >= 0.0) {
                        let px = view.viewport.world_to_screen(Vec2::from(v.pos)) * ppp;
                        let w_px = (v.width_screen * ppp).round();
                        for edge in [px.x, px.y - w_px * 0.5] {
                            assert!(
                                (edge - edge.round()).abs() < 2e-2,
                                "{ctx}: dot edge at {edge}"
                            );
                        }
                    }
                    // Lines style: one point, which is ppp device pixels.
                    view.grid.style = GridStyle::Lines;
                    let mut lines = Mesh::default();
                    view.grid_mesh(&mut lines, &scene, ppp);
                    assert!(
                        lines
                            .vertices
                            .iter()
                            .filter(|v| v.width_screen >= 0.0)
                            .all(|v| v.width_screen * ppp >= ppp.round().max(1.0) - 1e-3),
                        "{ctx}: lines"
                    );
                    // And each line lies on whole device pixels.
                    for v in lines.vertices.iter().filter(|v| v.width_screen >= 0.0) {
                        let px = view.viewport.world_to_screen(Vec2::from(v.pos)) * ppp;
                        let half = (v.width_screen * ppp).round() * 0.5;
                        let whole = |e: f32| (e - e.round()).abs() < 2e-2;
                        assert!(
                            whole(px.x - half) || whole(px.y - half),
                            "{ctx}: line at {px:?}"
                        );
                    }
                }
            }
        }
    }

    /// [`page_scene`] with a second drawn item near the sheet's right edge.
    fn page_scene_with_drawing_at_the_right() -> Scene {
        let mut s = page_scene();
        s.insert(
            ItemId(3),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::rect(Vec2::new(340.0, 100.0), Vec2::new(400.0, 160.0)),
                Stroke::default(),
            )),
        );
        s
    }

    #[test]
    fn a_card_over_bare_paper_moves_nothing() {
        // The drawing sits at the left; the card covers the sheet's empty
        // right part. Selecting something opens the card, and the view must
        // stay where it is: a second click of a double click lands on the
        // same spot.
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1000.0, 700.0);
        view.viewport.zoom = 2.0;
        view.viewport.center = Vec2::new(210.0, 148.5);
        let before = (view.viewport.center, view.viewport.zoom);
        view.card_room = [0.0, 344.0];
        view.make_room_for_card(&scene);
        assert_eq!((view.viewport.center, view.viewport.zoom), before);
        assert!(view.card_shift.is_none());
    }

    #[test]
    fn fit_brings_the_drawing_into_view_and_fit_sheet_the_paper() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(800.0, 600.0);
        view.fit_scene(&scene, Fit::Sheet);
        let sheet_zoom = view.viewport.zoom;
        assert!(
            view.viewport
                .visible_world()
                .contains_point(Vec2::new(410.0, 290.0))
        );
        view.fit_scene(&scene, Fit::Content);
        assert!(
            view.viewport.zoom > sheet_zoom * 2.0,
            "closer than the sheet"
        );
        let seen = view.viewport.visible_world();
        assert!(seen.contains_point(Vec2::new(20.0, 20.0)));
        assert!(seen.contains_point(Vec2::new(80.0, 120.0)));
        assert!(!seen.contains_point(Vec2::new(410.0, 290.0)));
    }

    #[test]
    fn a_drawing_that_fills_most_of_the_sheet_fits_the_whole_sheet_centred() {
        let mut scene = page_scene();
        scene.insert(
            ItemId(3),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::rect(Vec2::new(10.0, 10.0), Vec2::new(300.0, 250.0)),
                Stroke::default(),
            )),
        );
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(800.0, 600.0);
        view.fit_scene(&scene, Fit::Content);
        let seen = view.viewport.visible_world();
        assert!(seen.contains_point(Vec2::new(5.0, 5.0)));
        assert!(seen.contains_point(Vec2::new(415.0, 292.0)));
    }

    fn column_scene(top: f32, bottom: f32) -> Scene {
        let mut scene = page_scene();
        scene.insert(
            ItemId(3),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::rect(Vec2::new(15.0, top), Vec2::new(78.0, bottom)),
                Stroke::default(),
            )),
        );
        scene
    }

    #[test]
    fn a_short_narrow_column_on_a_big_sheet_is_fitted_close() {
        // 62 x 100 on 420 x 297: a tenth of the sheet and more than twice as
        // large close up as the whole sheet is.
        let scene = column_scene(16.0, 116.0);
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1600.0, 836.0);
        view.fit_scene(&scene, Fit::Content);
        let seen = view.viewport.visible_world();
        assert!(
            !seen.contains_point(Vec2::new(410.0, 290.0)),
            "sheet corner out of view"
        );
        assert!(view.viewport.zoom > 3.0, "{}", view.viewport.zoom);
    }

    #[test]
    fn a_tall_narrow_column_shows_the_whole_sheet_with_its_title_block() {
        // 62 x 240: nearly the sheet's height, so a close fit is hardly closer
        // than the sheet, and it would cut off the foot with the title block.
        let scene = column_scene(16.0, 256.0);
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1600.0, 836.0);
        view.fit_scene(&scene, Fit::Content);
        let seen = view.viewport.visible_world();
        assert!(seen.contains_point(Vec2::new(410.0, 290.0)), "{seen:?}");
        assert!(seen.contains_point(Vec2::new(10.0, 10.0)), "{seen:?}");
    }

    #[test]
    fn a_fit_leaves_the_reserved_bottom_strip_clear() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(800.0, 600.0);
        view.fit_reserve_bottom = 80.0;
        view.fit_scene(&scene, Fit::Sheet);
        let bottom = view.viewport.world_to_screen(Vec2::new(210.0, 297.0)).y;
        assert!(bottom <= 600.0 - 80.0 + 0.5, "sheet bottom at {bottom}");
        let top = view.viewport.world_to_screen(Vec2::ZERO).y;
        assert!(top >= 0.0);
    }

    #[test]
    fn a_view_revealed_near_the_sheet_edge_is_kept_inside_the_sheet() {
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1000.0, 700.0);
        view.viewport.zoom = 4.0;
        let sheet = Aabb::new(Vec2::ZERO, Vec2::new(840.0, 594.0));
        // A step target near the top-left corner centres on empty paper.
        view.viewport.center = Vec2::new(20.0, 20.0);
        view.keep_in_sheet(&sheet);
        let left = view.viewport.world_to_screen(sheet.min).x;
        let top = view.viewport.world_to_screen(sheet.min).y;
        assert!(left <= 24.5 && top <= 24.5, "paper edge at {left},{top}");
        assert!(left >= 0.0 && top >= 0.0, "black band at {left},{top}");
    }

    #[test]
    fn a_card_over_the_edge_gets_the_sheet_panned_clear_and_back() {
        let scene = page_scene_with_drawing_at_the_right();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1000.0, 700.0);
        view.viewport.zoom = 2.0;
        // The whole sheet (840 x 594 points) in view, centred.
        view.viewport.center = Vec2::new(210.0, 148.5);
        let before = view.viewport.center;
        view.card_room = [0.0, 344.0];
        view.make_room_for_card(&scene);
        let right = view.viewport.world_to_screen(Vec2::new(420.0, 0.0)).x;
        let left = view.viewport.world_to_screen(Vec2::ZERO).x;
        assert!(right <= 1000.0 - 344.0 + 0.5, "sheet right edge at {right}");
        assert!(left >= 0.0, "sheet kept in view, left edge at {left}");
        assert!(view.viewport.zoom <= 2.0);
        view.card_room = [0.0, 0.0];
        view.make_room_for_card(&scene);
        assert!((view.viewport.center - before).length() < 0.01);
        assert!(view.card_shift.is_none());
    }

    #[test]
    fn a_card_leaves_a_view_that_is_not_the_drawing_fit_where_it_is() {
        // Closer than the sheet fit, so the sheet no longer fits, but not the
        // fit to the drawing either; the drawing sits where the card would
        // cover it. The view is the person's own and the card moves nothing.
        let scene = column_scene(16.0, 116.0);
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1366.0, 700.0);
        view.fit_scene(&scene, Fit::Sheet);
        view.viewport.zoom *= 1.25;
        let content = scene.content_bounds();
        let at = view.viewport.world_to_screen(content.max).x;
        view.viewport.center.x += (at - (1366.0 - 100.0)) / view.viewport.zoom;
        let mid = view.viewport.world_to_screen(content.center()).y;
        view.viewport.center.y += (mid - 350.0) / view.viewport.zoom;
        let sheet = scene.sheet().map(|s| s.rect).unwrap();
        let (lo, hi) = (
            view.viewport.world_to_screen(sheet.min),
            view.viewport.world_to_screen(sheet.max),
        );
        assert!(lo.x < 0.0 || hi.x > 1366.0, "the sheet must not fit");
        let before = (view.viewport.center, view.viewport.zoom);
        view.card_room = [0.0, 300.0];
        view.make_room_for_card(&scene);
        assert_eq!((view.viewport.center, view.viewport.zoom), before);
    }

    #[test]
    fn a_card_over_a_drawing_fitted_close_gets_the_drawing_moved_clear_of_it() {
        // 62 x 100 on 420 x 297: fitted to the drawing, not to the sheet. A
        // 300 point card on the left sits on it.
        let scene = column_scene(16.0, 116.0);
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1366.0, 700.0);
        view.fit_scene(&scene, Fit::Content);
        let fitted = (view.viewport.center, view.viewport.zoom);
        let content = scene.content_bounds();
        let covered = view.viewport.world_to_screen(content.min).x;
        assert!(
            covered < 300.0,
            "the card would cover the drawing: {covered}"
        );
        view.card_room = [300.0, 0.0];
        view.make_room_for_card(&scene);
        let lo = view.viewport.world_to_screen(content.min);
        let hi = view.viewport.world_to_screen(content.max);
        assert!(lo.x >= 300.0, "drawing starts at {}", lo.x);
        assert!(
            hi.x <= 1366.0 && lo.y >= 0.0 && hi.y <= 700.0,
            "{lo:?} {hi:?}"
        );
        // The card goes: the view comes back.
        view.card_room = [0.0, 0.0];
        view.make_room_for_card(&scene);
        assert!((view.viewport.center - fitted.0).length() < 0.01);
        assert_eq!(view.viewport.zoom, fitted.1);
    }

    #[test]
    fn a_view_the_person_moved_is_not_panned_back() {
        let scene = page_scene_with_drawing_at_the_right();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1000.0, 700.0);
        view.viewport.zoom = 2.0;
        view.viewport.center = Vec2::new(210.0, 148.5);
        view.card_room = [0.0, 344.0];
        view.make_room_for_card(&scene);
        view.viewport.center.x += 50.0;
        let moved = view.viewport.center;
        view.card_room = [0.0, 0.0];
        view.make_room_for_card(&scene);
        assert_eq!(view.viewport.center, moved);
    }

    #[test]
    fn a_dock_that_reports_its_height_after_the_fit_still_gets_its_strip() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(800.0, 600.0);
        view.fit_scene(&scene, Fit::Sheet);
        view.fit_settle = Some(FitSettle::of(
            Fit::Sheet,
            &view.viewport,
            view.fit_reserve_bottom,
        ));
        // The dock is drawn after the canvas and only now says how tall it is.
        view.fit_reserve_bottom = 80.0;
        view.settle_fit(&scene, false);
        let bottom = view.viewport.world_to_screen(Vec2::new(210.0, 297.0)).y;
        assert!(bottom <= 600.0 - 80.0 + 0.5, "sheet bottom at {bottom}");
    }

    #[test]
    fn a_fit_follows_the_canvas_when_a_panel_takes_width_after_it() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1280.0, 700.0);
        view.fit_scene(&scene, Fit::Content);
        view.fit_settle = Some(FitSettle::of(
            Fit::Content,
            &view.viewport,
            view.fit_reserve_bottom,
        ));
        // The outline opens and takes 300 points.
        view.viewport.size = Vec2::new(980.0, 700.0);
        view.settle_fit(&scene, false);
        let seen = view.viewport.visible_world();
        assert!(seen.contains_point(Vec2::new(20.0, 20.0)));
        assert!(seen.contains_point(Vec2::new(80.0, 120.0)));
    }

    #[test]
    fn a_drawing_that_grew_after_the_fit_is_not_refitted_when_a_panel_opens() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1280.0, 700.0);
        view.fit_scene(&scene, Fit::Content);
        view.fit_settle = Some(FitSettle {
            content: Some(scene.content_bounds()),
            ..FitSettle::of(Fit::Content, &view.viewport, view.fit_reserve_bottom)
        });
        let before = (view.viewport.center, view.viewport.zoom);
        let grown = page_scene_with_drawing_at_the_right();
        view.viewport.size = Vec2::new(980.0, 700.0);
        view.settle_fit(&grown, false);
        assert_eq!((view.viewport.center, view.viewport.zoom), before);
    }

    #[test]
    fn a_shrinking_canvas_pans_only_as_far_as_what_it_would_hide() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.zoom = 1.0;
        let (old, new) = (Vec2::new(400.0, 400.0), Vec2::new(400.0, 200.0));
        // Top-left stays at (0, 0) through the resize.
        view.viewport.size = new;
        view.viewport.center = new * 0.5;
        view.set_pointed(Aabb::new(Vec2::new(50.0, 250.0), Vec2::new(70.0, 270.0)));
        view.keep_visible(&scene, old, new);
        assert_eq!(view.viewport.center, Vec2::new(200.0, 182.0));
        // In view already, or never in view: nothing moves.
        for area in [
            Aabb::new(Vec2::new(50.0, 90.0), Vec2::new(70.0, 110.0)),
            Aabb::new(Vec2::new(50.0, 900.0), Vec2::new(70.0, 920.0)),
        ] {
            view.viewport.center = new * 0.5;
            view.set_pointed(area);
            view.keep_visible(&scene, old, new);
            assert_eq!(view.viewport.center, new * 0.5);
        }
    }

    #[test]
    fn a_view_the_person_moved_is_left_alone_when_the_canvas_changes() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1280.0, 700.0);
        view.fit_scene(&scene, Fit::Content);
        view.fit_settle = Some(FitSettle::of(
            Fit::Content,
            &view.viewport,
            view.fit_reserve_bottom,
        ));
        let before = view.viewport.center;
        view.viewport.size = Vec2::new(980.0, 700.0);
        view.settle_fit(&scene, true);
        assert_eq!(view.viewport.center, before);
        assert!(view.fit_settle.is_none());
    }

    #[test]
    fn a_reveal_after_the_fit_is_not_undone_by_a_later_resize() {
        let scene = page_scene();
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(1280.0, 700.0);
        view.fit_scene(&scene, Fit::Content);
        view.fit_settle = Some(FitSettle::of(
            Fit::Content,
            &view.viewport,
            view.fit_reserve_bottom,
        ));
        // Something outside the fit moves the view (a reveal or a jump).
        view.viewport.reveal(
            &Aabb::new(Vec2::new(300.0, 250.0), Vec2::new(320.0, 270.0)),
            48.0,
            4.0,
        );
        let revealed = view.viewport.center;
        view.viewport.size = Vec2::new(980.0, 700.0);
        view.settle_fit(&scene, false);
        assert_eq!(view.viewport.center, revealed);
        assert!(view.fit_settle.is_none());
    }

    #[test]
    fn a_lone_small_symbol_is_not_blown_up_to_fill_the_screen() {
        let mut scene = page_scene();
        scene.insert(
            ItemId(2),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::rect(Vec2::new(20.0, 20.0), Vec2::new(22.0, 22.0)),
                Stroke::default(),
            )),
        );
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(800.0, 600.0);
        view.fit_scene(&scene, Fit::Content);
        assert!(view.viewport.zoom <= FIT_CONTENT_MAX_ZOOM + 1e-4);
    }

    #[test]
    fn an_empty_page_fits_the_sheet() {
        let mut scene = page_scene();
        scene.remove(ItemId(2));
        let mut view = CanvasView::new();
        view.viewport.size = Vec2::new(800.0, 600.0);
        view.fit_scene(&scene, Fit::Content);
        assert!(
            view.viewport
                .visible_world()
                .contains_point(Vec2::new(410.0, 290.0))
        );
    }

    /// A quick Shift+click can arrive in one frame together with the key
    /// going up again (a slow frame, a tool that clicks for a person): the
    /// click itself still says Shift was down, so it adds to the selection.
    #[test]
    fn a_shift_click_that_lands_with_the_key_release_still_adds() {
        let (ctx, mut view, mut scene) = setup();
        scene.insert(
            ItemId(2),
            Item::new(crate::LayerId(0)).with(Primitive::stroked(
                Shape::line(Vec2::new(0.0, 20.0), Vec2::new(100.0, 20.0)),
                Stroke::default(),
            )),
        );
        frame(&ctx, &mut view, &scene, vec![]);
        let at = |v: &CanvasView, x: f32, y: f32| {
            let p = v.viewport.world_to_screen(Vec2::new(x, y));
            (p.x, p.y)
        };
        let (ax, ay) = at(&view, 50.0, 0.0);
        let (bx, by) = at(&view, 50.0, 20.0);
        frame(&ctx, &mut view, &scene, vec![moved(ax, ay)]);
        frame(
            &ctx,
            &mut view,
            &scene,
            vec![left(ax, ay, true), left(ax, ay, false)],
        );
        assert_eq!(view.selection.len(), 1);
        let shifted = |pressed| egui::Event::PointerButton {
            pos: egui::pos2(bx, by),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::SHIFT,
        };
        frame(&ctx, &mut view, &scene, vec![moved(bx, by)]);
        frame(&ctx, &mut view, &scene, vec![shifted(true), shifted(false)]);
        assert_eq!(view.selection.len(), 2);
    }
}
