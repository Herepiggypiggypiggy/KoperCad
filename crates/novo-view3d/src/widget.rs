//! The egui widget: a 3D view with orbit, pan, zoom, picking and a marquee.
//!
//! The host calls [`install`] once at start-up, keeps one [`View3d`] per
//! visible 3D face, and calls [`View3d::show`] every frame. Nothing is
//! rendered unless the scene, camera, selection or size changed, and after the
//! camera stops the image is refined once (4x MSAA, full scale).

use crate::camera::{Camera, Projection, ViewPreset};
use crate::cube::{self, CubeHit};
use crate::dimension::{self, Role};
use crate::door::DoorAnim;
use crate::feel::{self, Inertia, Transition};
use crate::governor::FrameGovernor;
use crate::labels::{self, Fade, LabelCandidate};
use crate::look::{self, Glyph, Look, MARK_ERROR, MARK_OK};
use crate::math::Ray;
use crate::mesh::MeshLibrary;
use crate::overlay::Overlay;
use crate::pick::{self, Hit};
use crate::render::{BlitBind, Blitter, Frame, Mode, Quality, Renderer, Tier, ViewTarget};
use crate::scene::{GroupId, ItemId, ItemKind, Mark, Scene};
use crate::view_state::ViewState;
use egui::{
    Align2, Color32, FontId, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, Vec2,
};
use glam::Vec3;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// GPU state of a view not painted for this long is freed.
const IDLE_VIEW_TTL: Duration = Duration::from_secs(30);
/// A dimension line shorter than this on screen is not drawn, points.
const MIN_DIMENSION_PX: f32 = 28.0;
/// Seconds without input before the settled (sharp) frame is drawn.
const SETTLE_AFTER: f64 = 0.25;
static INSTALLED: AtomicBool = AtomicBool::new(false);
static STATS: Mutex<Option<Recorder>> = Mutex::new(None);
/// Renders kept for the percentiles.
const STATS_WINDOW: usize = 120;

/// What the renderer reports about itself, for the app's frame statistics.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderStats {
    /// The graphics adapter, for example `NVIDIA GeForce RTX 3060`.
    pub adapter: String,
    /// The graphics API the adapter is used through, for example `Dx12`.
    pub backend: String,
    /// The quality tier in use: the adapter's, or lower once the frame
    /// governor has stepped down after sustained slow frames.
    pub tier: Tier,
    /// The tier the adapter type gives.
    pub adapter_tier: Tier,
    /// Frames rendered since start (an unchanged view is not rendered again).
    pub renders: u64,
    /// Items drawn, draw calls and triangles of the last render.
    pub visible_items: usize,
    pub draw_calls: u32,
    pub triangles: u64,
    /// Size of the last image, and its MSAA samples.
    pub rendered_px: (u32, u32),
    pub msaa: u32,
    /// CPU time the renderer took (cull, instances, encoding), milliseconds,
    /// median and 95th percentile of the last renders. GPU time is not in it.
    pub cpu_p50_ms: f32,
    pub cpu_p95_ms: f32,
    /// Whether the last render ran the screen-space occlusion passes.
    pub ssao: bool,
}

struct Recorder {
    adapter: String,
    backend: String,
    tier: Tier,
    adapter_tier: Tier,
    renders: u64,
    cpu_ms: VecDeque<f32>,
    last: crate::render::FrameStats,
    msaa: u32,
}

/// The percentile `p` (0 to 1) of unsorted samples; 0 for none.
pub fn percentile(samples: &[f32], p: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut v = samples.to_vec();
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * p).round() as usize]
}

/// The renderer's statistics; `None` before [`install`].
pub fn render_stats() -> Option<RenderStats> {
    let guard = STATS.lock().ok()?;
    let r = guard.as_ref()?;
    let cpu: Vec<f32> = r.cpu_ms.iter().copied().collect();
    Some(RenderStats {
        adapter: r.adapter.clone(),
        backend: r.backend.clone(),
        tier: r.tier,
        adapter_tier: r.adapter_tier,
        renders: r.renders,
        visible_items: r.last.visible_items,
        draw_calls: r.last.draw_calls,
        triangles: r.last.triangles,
        rendered_px: r.last.rendered_px,
        msaa: r.msaa,
        cpu_p50_ms: percentile(&cpu, 0.5),
        cpu_p95_ms: percentile(&cpu, 0.95),
        ssao: r.last.ssao,
    })
}

/// The tier the adapter type gives; `None` before [`install`].
fn adapter_tier() -> Option<Tier> {
    STATS.lock().ok()?.as_ref().map(|r| r.adapter_tier)
}

fn record(stats: crate::render::FrameStats, msaa: u32, tier: Tier) {
    if let Ok(mut guard) = STATS.lock()
        && let Some(r) = guard.as_mut()
    {
        if r.cpu_ms.len() == STATS_WINDOW {
            r.cpu_ms.pop_front();
        }
        r.cpu_ms.push_back(stats.cpu_ms);
        r.renders += 1;
        r.last = stats;
        r.msaa = msaa;
        r.tier = tier;
    }
}

/// Registers the renderer with egui's wgpu renderer. Call once at start-up.
/// `msaa_samples` is eframe's `NativeOptions::multisampling` (0 or 1 = off).
pub fn install(render_state: &egui_wgpu::RenderState, msaa_samples: u32) {
    let renderer = Renderer::new(&render_state.device);
    let blitter = Blitter::new(
        &render_state.device,
        render_state.target_format,
        msaa_samples.max(1),
    );
    let info = render_state.adapter.get_info();
    let tier = Tier::of(&info);
    register_adapter(&info.name, &format!("{:?}", info.backend), tier);
    crate::render::picture::use_device(&render_state.device, &render_state.queue, tier);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(Resources {
            renderer,
            blitter,
            tier,
            views: HashMap::new(),
        });
    INSTALLED.store(true, Ordering::Relaxed);
}

/// Tells the statistics and the frame governor which adapter draws. [`install`]
/// does it; a host without a window (tests, headless tools) calls it itself.
/// It replaces the process-wide recorder the Stats panel reads, so a test that
/// calls it, or reads that panel's height, takes `STATS_GUARD` (in the app's
/// `view3d_move_tests`) to keep parallel tests apart.
pub fn register_adapter(name: &str, backend: &str, tier: Tier) {
    if let Ok(mut guard) = STATS.lock() {
        *guard = Some(Recorder {
            adapter: name.to_owned(),
            backend: backend.to_owned(),
            tier,
            adapter_tier: tier,
            renders: 0,
            cpu_ms: VecDeque::with_capacity(STATS_WINDOW),
            last: Default::default(),
            msaa: 1,
        });
    }
}

/// Marks the widget as installed without a window, so [`View3d::show`] runs
/// all its CPU work (input, culling, picking, labels). Nothing is drawn by the
/// GPU: for benchmarks and tests of the widget's own cost.
pub fn install_headless() {
    INSTALLED.store(true, Ordering::Relaxed);
}

/// Whether [`install`] ran. Without it (no wgpu adapter) [`View3d::show`] paints a notice.
pub fn is_installed() -> bool {
    INSTALLED.load(Ordering::Relaxed)
}

/// What the one frame governor steps through: screen-space occlusion first
/// (the costliest optional pass), then the adapter's tier (resolution while
/// moving, MSAA, shadow map). Never up by itself; `View3d::reset_quality`
/// starts again from the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    pub tier: Tier,
    /// Occlusion may be drawn (when the user's switch is on too).
    pub ssao: bool,
}

impl Level {
    /// Where an adapter of this tier starts: discrete GPUs with occlusion
    /// (it steps down by itself if the view is slow), the others without.
    pub fn start(tier: Tier) -> Self {
        Self {
            tier,
            ssao: tier == Tier::Discrete,
        }
    }
}

impl crate::governor::Step for Level {
    fn step_down(self) -> Option<Self> {
        if self.ssao {
            return Some(Self {
                ssao: false,
                ..self
            });
        }
        self.tier.step_down().map(|tier| Self { tier, ssao: false })
    }
}

struct Resources {
    renderer: Renderer,
    blitter: Blitter,
    tier: Tier,
    views: HashMap<u64, Slot>,
}

struct Slot {
    target: ViewTarget,
    key: Option<u64>,
    bind: Option<BlitBind>,
    used: Instant,
}

struct Callback {
    id: u64,
    scene: Arc<Scene>,
    library: Arc<MeshLibrary>,
    camera: Camera,
    state: ViewState,
    look: Look,
    size_px: (u32, u32),
    mode: Mode,
    /// The tier the frame governor stepped down to, if it did.
    governed: Option<Tier>,
    /// Screen-space occlusion for this picture: the switch, the adapter and
    /// the frame governor all agree.
    ssao: bool,
    overlays: Arc<Vec<Overlay>>,
    overlay_revision: u64,
    key: u64,
}

impl egui_wgpu::CallbackTrait for Callback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = resources.get_mut::<Resources>() else {
            return Vec::new();
        };
        let Resources {
            renderer,
            blitter,
            tier,
            views,
        } = res;
        let now = Instant::now();
        views.retain(|&id, s| id == self.id || now - s.used < IDLE_VIEW_TTL);
        let slot = views.entry(self.id).or_insert_with(|| Slot {
            target: ViewTarget::new(renderer, device),
            key: None,
            bind: None,
            used: now,
        });
        slot.used = now;
        let ssao = self.ssao;
        if slot.key != Some(self.key) {
            let used = self.governed.unwrap_or(*tier);
            let quality = Quality::new(self.mode, used).with_ssao(ssao);
            let stats = renderer.render(
                device,
                queue,
                encoder,
                &mut slot.target,
                &Frame {
                    scene: &self.scene,
                    state: &self.state,
                    camera: &self.camera,
                    library: &self.library,
                    look: &self.look,
                    size_px: self.size_px,
                    quality,
                    overlays: &self.overlays,
                    overlay_revision: self.overlay_revision,
                },
            );
            record(stats, quality.msaa, used);
            slot.key = Some(self.key);
        }
        if slot
            .bind
            .as_ref()
            .is_none_or(|b| !b.is_current(&slot.target))
        {
            slot.bind = blitter.bind(device, &slot.target);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if let Some(res) = resources.get::<Resources>()
            && let Some(slot) = res.views.get(&self.id)
            && let Some(bind) = &slot.bind
        {
            res.blitter.paint(pass, bind);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ViewOptions {
    /// Camera moves jump instead of easing (the app's reduced-motion setting).
    pub reduced_motion: bool,
}

/// A click on the view. `id` is `None` on empty space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    pub id: Option<ItemId>,
    pub modifiers: Modifiers,
    /// Alt + click: the deepest item (repeated clicks step back up).
    pub deepest: bool,
    /// The world point on the picked surface, mm; `None` on empty space.
    pub point: Option<glam::Vec3>,
    /// The pointer ray through the click, in the world.
    pub ray: Ray,
}

impl View3dOutput {
    fn new(rect: Rect) -> Self {
        Self {
            rect,
            hover: None,
            clicked: None,
            marquee: None,
            context: None,
            double_clicked: None,
            plate_point: None,
            hover_ray: None,
            item_drag: None,
            camera_changed: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct View3dOutput {
    pub rect: Rect,
    pub hover: Option<ItemId>,
    pub clicked: Option<Click>,
    /// Items inside a finished marquee.
    pub marquee: Option<Vec<ItemId>>,
    /// A short right press: where, and the item under it. The host opens its
    /// context menu.
    pub context: Option<(Pos2, Option<ItemId>)>,
    /// A double click on an item (the view has already fitted it).
    pub double_clicked: Option<ItemId>,
    /// The 2D plate point (x, y down, mm) under the pointer.
    pub plate_point: Option<(f64, f64)>,
    /// The ray through the pointer while it is over the view, in the world.
    pub hover_ray: Option<Ray>,
    /// A drag that started on a device, rail or duct while
    /// [`View3d::drag_items`] is on: how far the pointer has moved on the
    /// plate since the press, and whether the button is still down.
    pub item_drag: Option<ItemDrag>,
    pub camera_changed: bool,
}

/// A device, rail or duct being dragged across the plate in the view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemDrag {
    pub id: ItemId,
    /// The pointer's move since the press, on the plate plane (x right, y
    /// down, mm) or, for an item with a `drag_plane`, on that surface.
    pub delta: (f64, f64),
    /// The button was released this frame.
    pub done: bool,
}

/// View cube: size and distance from the top-right corner of the view, in points.
const CUBE_SIZE: f32 = 88.0;
const CUBE_MARGIN: f32 = 12.0;
/// The cube is left out of views smaller than this on either side.
const CUBE_MIN_VIEW: f32 = 200.0;
/// One mouse wheel notch in egui's scroll points.
const POINTS_PER_NOTCH: f32 = 50.0;
/// Time constant of the wheel zoom easing, in seconds.
const WHEEL_SETTLE_S: f32 = 0.06;

fn color(c: [u8; 4], alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c[0],
        c[1],
        c[2],
        (c[3] as f32 * alpha.clamp(0.0, 1.0)) as u8,
    )
}

/// Whether a "?" (no part data) badge is drawn on `id`: on every device with
/// the Missing data layer, else only under the pointer or in the selection.
pub(crate) fn badge_shown(state: &ViewState, id: ItemId) -> bool {
    state.display.missing_marks || state.hover == Some(id) || state.selection.contains(&id)
}

/// A chip's 1 px line: copper when selected, steel blue when hovered, the
/// quiet border otherwise.
fn chip_border(selected: bool, hovered: bool, look: &Look, alpha: f32) -> Color32 {
    let edge = if selected {
        look.selection.edge
    } else if hovered {
        look.hover.edge
    } else {
        return color(look.overlay.chip_border, alpha);
    };
    color3(edge, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn color3(c: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], alpha)
}

#[cfg(test)]
thread_local! {
    /// Label chips laid out so far on this thread (tests only).
    static LAID_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How much further back a fly-to stands than a fit of the same part.
const FLY_TO_CONTEXT: f32 = 2.6;
/// How far a framed box is backed off, so its surroundings stay in view.
const FRAME_CONTEXT: f32 = 1.5;

/// One 3D view: camera, user state and input handling.
pub struct View3d {
    id: u64,
    pub camera: Camera,
    pub state: ViewState,
    transition: Option<Transition>,
    inertia: Inertia,
    /// Set by a drag that orbited, so release hands its speed to `inertia`.
    orbited: bool,
    /// Distance travelled by the current right drag, for the click threshold.
    orbit_travel: f32,
    /// The current left drag started on the view cube.
    cube_drag: bool,
    /// The camera is in an axis view entered from the cube: the first orbit
    /// returns to perspective.
    auto_ortho: bool,
    needs_fit: bool,
    /// Mouse-wheel zoom points not yet applied (spread over frames).
    wheel_pending: f32,
    last_activity: f64,
    marquee_from: Option<Pos2>,
    /// Dragging a device, rail or duct moves it instead of drawing a marquee.
    pub drag_items: bool,
    /// The item under the press of the current left drag, and the plate point
    /// of the press.
    item_grab: Option<(ItemId, (f64, f64), Option<crate::drag_plane::DragPlane>)>,
    /// Where the last Alt + click landed and how many times in a row.
    alt_cycle: Option<(Pos2, usize)>,
    last_aspect: f32,
    /// The top of the view, as a fraction of its height, that a floating
    /// toolbar covers: a fit frames the model below it.
    pub top_inset: f32,
    /// The bottom of the view a floating strip covers, as a fraction of its
    /// height: a fit frames the model above it.
    pub bottom_inset: f32,
    label_fades: HashMap<ItemId, Fade>,
    overlays: Arc<Vec<Overlay>>,
    overlay_revision: u64,
    door: Option<DoorAnim>,
    /// Steps the render quality down when moving frames stay slow.
    governor: Option<FrameGovernor<Level>>,
    /// The source scene and its copy with the animated door angle.
    door_scene: Option<(Arc<Scene>, Arc<Scene>)>,
}

impl View3d {
    /// `id` must be unique among the views of the app.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            camera: Camera::default(),
            state: ViewState::default(),
            transition: None,
            inertia: Inertia::default(),
            orbited: false,
            orbit_travel: 0.0,
            cube_drag: false,
            auto_ortho: false,
            needs_fit: true,
            wheel_pending: 0.0,
            last_activity: f64::NEG_INFINITY,
            marquee_from: None,
            drag_items: false,
            item_grab: None,
            alt_cycle: None,
            last_aspect: 1.0,
            top_inset: 0.0,
            bottom_inset: 0.0,
            label_fades: HashMap::new(),
            overlays: Arc::new(Vec::new()),
            overlay_revision: 0,
            door: None,
            governor: None,
            door_scene: None,
        }
    }

    /// Turns the camera round the cabinet at `rad_per_s` for this frame and
    /// asks for the next one: a steady load for measuring frame times without
    /// a hand on the mouse. Call it before [`View3d::show`] every frame.
    pub fn spin(&mut self, ctx: &egui::Context, rad_per_s: f32) {
        let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.1);
        self.camera.yaw += rad_per_s * dt;
        self.last_activity = ctx.input(|i| i.time);
        self.transition = None;
        ctx.request_repaint();
    }

    /// Replaces the overlays drawn over the cabinet (see `overlay`); an empty
    /// list clears them. Overlays are not part of the scene: picking, marquee,
    /// labels and the camera fit ignore them. Invalid overlays (mismatched
    /// arrays, out of range indices, non-finite coordinates) are skipped.
    pub fn set_overlays(&mut self, overlays: Vec<Overlay>) {
        if *self.overlays != overlays {
            self.overlays = Arc::new(overlays);
            self.overlay_revision += 1;
        }
    }

    /// Feeds one frame interval to the frame governor while the view moves and
    /// returns the tier it stepped down to, if it did. Never steps up by
    /// itself; `reset_quality` starts again from the adapter's tier. [`show`]
    /// calls it every frame; a host without a window can drive it itself.
    ///
    /// [`show`]: View3d::show
    pub fn govern(&mut self, ctx: &egui::Context, moving: bool) -> Option<Tier> {
        if self.governor.is_none() {
            self.governor = adapter_tier().map(|t| FrameGovernor::new(Level::start(t), false));
        }
        let gov = self.governor.as_mut()?;
        if moving {
            let ms = (ctx.input(|i| i.unstable_dt) * 1000.0).clamp(0.0, 100.0);
            if gov.frame(ms).is_some() {
                ctx.request_repaint();
            }
        }
        (Some(gov.tier.tier) != adapter_tier()).then_some(gov.tier.tier)
    }

    /// The tier the frame governor stepped down to, if it did.
    pub fn stepped_down(&self) -> Option<Tier> {
        let gov = self.governor.as_ref()?;
        (Some(gov.tier.tier) != adapter_tier()).then_some(gov.tier.tier)
    }

    /// Whether the frame governor has paused screen-space occlusion (the first
    /// thing it gives up) on an adapter that would start with it.
    pub fn occlusion_paused(&self) -> bool {
        let Some(gov) = self.governor.as_ref() else {
            return false;
        };
        !gov.tier.ssao && adapter_tier().is_some_and(|t| Level::start(t).ssao)
    }

    /// Whether this adapter draws screen-space occlusion at all (discrete
    /// GPUs; the others start without it and never get it).
    pub fn occlusion_available(&self) -> bool {
        adapter_tier().is_some_and(|t| Level::start(t).ssao)
    }

    /// Whether occlusion is drawn now: the switch is on and the governor
    /// still allows it.
    fn occlusion_now(&self) -> bool {
        self.state.display.ssao && self.governor.as_ref().is_some_and(|g| g.tier.ssao)
    }

    /// Forgets the governor's step-downs: the next moving frames start again
    /// from the adapter's own tier.
    pub fn reset_quality(&mut self) {
        self.governor = None;
    }

    /// Swings the hinge group (the door) to `angle` radians, easing unless
    /// reduced motion is on. This is view state: the project is not touched
    /// and the angle outlives scene rebuilds. `open_angle` gives the signed
    /// angle for "open by N degrees".
    pub fn set_door(&mut self, group: GroupId, angle: f32, now: f64, reduced: bool) {
        match &mut self.door {
            Some(d) if d.group == group => d.set_target(angle, now, reduced),
            _ => {
                // First use: start from the angle the scene has (closed).
                let mut d = DoorAnim::at(group, 0.0);
                d.set_target(angle, now, reduced);
                self.door = Some(d);
            }
        }
    }

    /// Eases to a view that frames the cabinet with the hinge `group` turned
    /// to `angle` (radians, as `open_angle` gives it): for the moment the
    /// door is first opened, so the open leaf is not cut off by the view; a
    /// view that already shows it all stays as it is.
    pub fn fit_with_door(
        &mut self,
        scene: &Scene,
        group: GroupId,
        angle: f32,
        now: f64,
        reduced: bool,
    ) {
        let open = scene.bounds_with_group_angle(group, angle);
        // Left alone while the open door is already in view, below the toolbar.
        let bounds = scene.bounds();
        let inside = open.corners().iter().all(|c| {
            self.camera
                .project(*c, self.last_aspect, &bounds)
                .is_some_and(|(ndc, _)| {
                    ndc.x.abs() <= 1.0 && ndc.y >= -1.0 && ndc.y <= 1.0 - 2.0 * self.top_inset
                })
        });
        if inside {
            return;
        }
        let mut to = self.camera;
        to.fit_below(&open, self.last_aspect, self.top_inset);
        self.animate_to(to, now, reduced);
    }

    /// The door angle being shown (radians), if the view drives one.
    pub fn door_angle(&self, now: f64) -> Option<f32> {
        self.door.as_ref().map(|d| d.angle(now))
    }

    /// Hands the door back to the scene's own angle.
    pub fn release_door(&mut self) {
        self.door = None;
        self.door_scene = None;
    }

    /// The scene to draw: the given one, or a copy with the door at its
    /// animated angle.
    fn with_door(&mut self, scene: &Arc<Scene>, now: f64, ctx: &egui::Context) -> Arc<Scene> {
        let Some(door) = self.door else {
            return scene.clone();
        };
        let angle = door.angle(now);
        if door.animating(now) {
            ctx.request_repaint();
        }
        if scene.group(door.group).is_none_or(|g| g.angle == angle) {
            return scene.clone();
        }
        let same_source = matches!(&self.door_scene, Some((src, _)) if Arc::ptr_eq(src, scene));
        if !same_source {
            self.door_scene = Some((scene.clone(), Arc::new((**scene).clone())));
        }
        let (_, adjusted) = self.door_scene.as_mut().expect("just set");
        Arc::make_mut(adjusted).set_group_angle(door.group, angle);
        adjusted.clone()
    }

    /// Whether the camera has been put somewhere on purpose (fitted when the
    /// view was first shown, or moved by a fit or a saved view) rather than
    /// still being the default.
    pub fn is_fitted(&self) -> bool {
        !self.needs_fit
    }

    /// Frames the whole scene on the next frame.
    pub fn request_fit(&mut self) {
        self.needs_fit = true;
    }

    /// Eases to a view cube face from where the camera is (`view.iso` and the cube).
    ///
    /// With something selected the view frames the selection, so "front" and
    /// "top" look at what you picked; with nothing selected it frames the
    /// whole scene.
    pub fn go_to(&mut self, preset: ViewPreset, scene: &Scene, now: f64, reduced: bool) {
        let mut to = self.camera;
        feel::enter_standard(&mut to, preset);
        to.fit_below(
            &self.framing_bounds(scene),
            self.last_aspect,
            self.top_inset,
        );
        self.auto_ortho = to.projection == Projection::Orthographic;
        self.animate_to(to, now, reduced);
    }

    /// A standard view framing `bounds` instead of the whole scene (a crane without its floor).
    pub fn go_to_bounds(
        &mut self,
        preset: ViewPreset,
        bounds: &crate::math::Aabb,
        now: f64,
        reduced: bool,
    ) {
        let mut to = self.camera;
        feel::enter_standard(&mut to, preset);
        to.fit_between(bounds, self.last_aspect, self.top_inset, self.bottom_inset);
        self.auto_ortho = to.projection == Projection::Orthographic;
        self.animate_to(to, now, reduced);
    }

    /// Eases the camera to `to` (a saved view).
    pub fn go_to_camera(&mut self, to: Camera, now: f64, reduced: bool) {
        self.auto_ortho = to.projection == Projection::Orthographic;
        self.animate_to(to, now, reduced);
    }

    /// `view.fit`: the selection, or everything when nothing is selected.
    pub fn fit(&mut self, scene: &Scene, now: f64, reduced: bool) {
        let b = self.framing_bounds(scene);
        let mut to = self.camera;
        to.fit_between(&b, self.last_aspect, self.top_inset, self.bottom_inset);
        self.animate_to(to, now, reduced);
    }

    /// The whole scene, whatever is selected: the view got another size (a panel docked
    /// beside it), so it is fitted again; picking a device must not zoom onto it.
    pub fn fit_scene(&mut self, scene: &Scene, now: f64, reduced: bool) {
        let mut to = self.camera;
        to.fit_between(
            &scene.bounds(),
            self.last_aspect,
            self.top_inset,
            self.bottom_inset,
        );
        self.animate_to(to, now, reduced);
    }

    /// Frames the selection with its surroundings: a fit, then backed off so
    /// the neighbouring parts stay in view (a part picked elsewhere is flown
    /// to, not zoomed onto). With nothing selected it is a plain fit.
    pub fn fly_to(&mut self, scene: &Scene, now: f64, reduced: bool) {
        let b = self.framing_bounds(scene);
        let mut to = self.camera;
        to.fit_below(&b, self.last_aspect, self.top_inset);
        if !self.state.selection.is_empty() {
            to.distance *= FLY_TO_CONTEXT;
        }
        self.animate_to(to, now, reduced);
    }

    /// Frames `bounds` (a wire's path, say) with some of what lies around it,
    /// keeping the top and the bottom strip's room clear.
    pub fn frame_bounds(&mut self, bounds: &crate::math::Aabb, now: f64, reduced: bool) {
        if bounds.is_empty() {
            return;
        }
        let mut to = self.camera;
        to.fit_between(bounds, self.last_aspect, self.top_inset, self.bottom_inset);
        to.distance *= FRAME_CONTEXT;
        self.animate_to(to, now, reduced);
    }

    /// What a fit or a standard view frames: the selection, or the scene.
    fn framing_bounds(&self, scene: &Scene) -> crate::math::Aabb {
        let mut b = crate::math::Aabb::EMPTY;
        for id in &self.state.selection {
            if let Some(item) = scene.get(*id) {
                b = b.union(&scene.world_bounds(item));
            }
        }
        if b.is_empty() { scene.bounds() } else { b }
    }

    fn animate_to(&mut self, to: Camera, now: f64, reduced: bool) {
        // Moving the camera on purpose replaces the first-show fit.
        self.needs_fit = false;
        self.inertia.stop();
        let mut tr = Transition::new(self.camera, to, reduced);
        if tr.done() {
            self.camera = tr.step(0.0);
            self.transition = None;
        } else {
            self.transition = Some(tr);
        }
        self.last_activity = now;
    }

    /// A click on a view cube region: a face goes to its standard view, an
    /// edge or corner turns to that direction in perspective.
    fn cube_go(&mut self, hit: CubeHit, scene: &Scene, now: f64, reduced: bool) {
        if let Some(preset) = cube::preset_of(&hit) {
            self.go_to(preset, scene, now, reduced);
        } else {
            let mut to = self.camera;
            feel::look_from(&mut to, hit.eye_dir());
            feel::leave_auto_ortho(&mut to);
            self.auto_ortho = false;
            self.animate_to(to, now, reduced);
        }
    }

    fn cube_at(&self, cube_rect: Option<Rect>, p: Pos2) -> Option<CubeHit> {
        let r = cube_rect.filter(|r| r.contains(p))?;
        let half = CUBE_SIZE * 0.5;
        let c = r.center();
        cube::view_cube_hit(&self.camera, [(p.x - c.x) / half, -(p.y - c.y) / half])
    }

    /// Screen position of a world point inside `rect`.
    pub fn project(&self, rect: Rect, scene: &Scene, p: Vec3) -> Option<Pos2> {
        self.project_in(rect, &scene.bounds(), p)
    }

    /// [`project`](Self::project) with the scene bounds at hand: the bounds
    /// walk every item, so code that projects many points takes them once.
    fn project_in(&self, rect: Rect, bounds: &crate::math::Aabb, p: Vec3) -> Option<Pos2> {
        let aspect = rect.width() / rect.height().max(1.0);
        let (ndc, _) = self.camera.project(p, aspect, bounds)?;
        Some(Pos2::new(
            rect.min.x + (ndc.x * 0.5 + 0.5) * rect.width(),
            rect.min.y + (0.5 - ndc.y * 0.5) * rect.height(),
        ))
    }

    /// Whether something opaque lies between the camera and the world point
    /// `p` (so a marker drawn there is behind a part). `own` is the item the
    /// point belongs to; it never hides its own point.
    pub fn hidden_behind(&self, rect: Rect, scene: &Scene, p: Vec3, own: Option<ItemId>) -> bool {
        let Some(at) = self.project(rect, scene, p) else {
            return true;
        };
        let aspect = rect.width() / rect.height().max(1.0);
        let ray = self.camera.ray(Self::ndc(rect, at), aspect);
        let reach = (p - ray.origin).dot(ray.dir);
        pick::pick_all(scene, &self.state, &ray)
            .iter()
            .any(|h| !h.translucent && Some(h.id) != own && h.t < reach - 3.0)
    }

    fn ndc(rect: Rect, p: Pos2) -> glam::Vec2 {
        glam::Vec2::new(
            (p.x - rect.min.x) / rect.width() * 2.0 - 1.0,
            1.0 - (p.y - rect.min.y) / rect.height() * 2.0,
        )
    }

    fn pick_at(&self, rect: Rect, scene: &Scene, p: Pos2) -> Option<Hit> {
        let aspect = rect.width() / rect.height().max(1.0);
        let ray = self.camera.ray(Self::ndc(rect, p), aspect);
        pick::pick(scene, &self.state, &ray, 0)
    }

    /// Draws the view in the space `ui` has left and handles its input.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Arc<Scene>,
        library: &Arc<MeshLibrary>,
        look: &Look,
        options: ViewOptions,
    ) -> View3dOutput {
        let size = ui.available_size().max(Vec2::splat(32.0));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let mut out = View3dOutput::new(rect);
        if !is_installed() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "3D view needs a graphics adapter",
                FontId::proportional(14.0),
                ui.visuals().weak_text_color(),
            );
            return out;
        }
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let shown = self.with_door(scene, now, &ctx);
        let scene = &shown;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        let reduced = options.reduced_motion;
        let aspect = rect.width() / rect.height().max(1.0);
        self.last_aspect = aspect;
        let before = self.camera;
        let bounds = scene.bounds();

        if self.needs_fit && !bounds.is_empty() {
            self.camera
                .fit_between(&bounds, aspect, self.top_inset, self.bottom_inset);
            self.needs_fit = false;
            self.transition = None;
            self.last_activity = now;
        }

        // Camera transition and orbit momentum.
        if let Some(tr) = &mut self.transition {
            self.camera = tr.step(dt);
            if tr.done() {
                self.transition = None;
            } else {
                ctx.request_repaint();
            }
            self.last_activity = now;
        }
        if response.is_pointer_button_down_on() {
            self.inertia.stop();
        } else if self.inertia.active() {
            self.inertia.step(&mut self.camera, dt);
            ctx.request_repaint();
            self.last_activity = now;
        }

        let lines_pan = self.state.display.trackpad_pans;
        let (space, alt, (scroll, touch_pan), zoom, hover_pos) = ctx.input(|i| {
            (
                i.key_down(Key::Space),
                i.modifiers.alt,
                split_wheel(
                    i.events.iter().filter_map(|e| match e {
                        egui::Event::MouseWheel {
                            unit,
                            delta,
                            modifiers,
                            ..
                        } => Some((*unit, *delta, modifiers.command)),
                        _ => None,
                    }),
                    lines_pan,
                ),
                i.zoom_delta(),
                i.pointer.hover_pos(),
            )
        });

        let cube_rect =
            (rect.width() >= CUBE_MIN_VIEW && rect.height() >= CUBE_MIN_VIEW).then(|| {
                Rect::from_min_size(
                    Pos2::new(
                        rect.max.x - CUBE_MARGIN - CUBE_SIZE,
                        rect.min.y + CUBE_MARGIN,
                    ),
                    Vec2::splat(CUBE_SIZE),
                )
            });
        let cube_hover = hover_pos.and_then(|p| self.cube_at(cube_rect, p));
        let pointer_on_cube = response
            .interact_pointer_pos()
            .is_some_and(|p| self.cube_at(cube_rect, p).is_some());

        if response.drag_started_by(PointerButton::Primary) {
            let origin = ctx.input(|i| i.pointer.press_origin());
            self.cube_drag = origin.is_some_and(|p| self.cube_at(cube_rect, p).is_some());
        }
        if response.drag_started_by(PointerButton::Secondary) {
            self.orbit_travel = 0.0;
        }

        // Orbit and pan.
        let drag = response.drag_delta();
        if drag != Vec2::ZERO {
            let secondary = response.dragged_by(PointerButton::Secondary);
            let orbit = secondary
                || self.cube_drag
                || (response.dragged_by(PointerButton::Primary) && alt && !space);
            let pan = response.dragged_by(PointerButton::Middle)
                || (response.dragged_by(PointerButton::Primary) && space && !self.cube_drag);
            if orbit {
                self.transition = None;
                // A short right drag is a click for the context menu.
                self.orbit_travel += drag.length();
                if !secondary || self.orbit_travel >= feel::DRAG_THRESHOLD_PX {
                    if self.auto_ortho {
                        feel::leave_auto_ortho(&mut self.camera);
                        self.auto_ortho = false;
                    }
                    let (dyaw, dpitch) = feel::orbit_delta(drag.x, drag.y);
                    self.camera.orbit(dyaw, dpitch);
                    self.orbited = true;
                }
            } else if pan {
                self.transition = None;
                self.camera.pan(drag.x, drag.y, rect.height());
            }
        }
        if response.drag_stopped() {
            if self.orbited {
                let v = ctx.input(|i| i.pointer.velocity());
                self.inertia = Inertia::release(v.x, v.y, reduced);
            }
            self.orbited = false;
            self.cube_drag = false;
        }

        // Two fingers on a trackpad pan (a pinch zooms, below); a mouse wheel
        // zooms.
        if response.hovered() && touch_pan != Vec2::ZERO {
            self.transition = None;
            self.inertia.stop();
            self.camera.pan(touch_pan.x, touch_pan.y, rect.height());
            // A pan never carries the whole scene out of the view.
            let bounds = scene.bounds();
            if !bounds.is_empty() {
                self.camera.target = self.camera.target.clamp(bounds.min, bounds.max);
            }
        }

        // A notch is spread over a few frames, as egui does for scrolling.
        let scroll = if response.hovered() {
            smooth_wheel(&mut self.wheel_pending, scroll, dt)
        } else {
            self.wheel_pending = 0.0;
            0.0
        };
        if self.wheel_pending != 0.0 {
            ctx.request_repaint();
        }

        // Zoom towards the pointer.
        if response.hovered() && (scroll != 0.0 || zoom != 1.0) {
            let factor = feel::zoom_factor(scroll / POINTS_PER_NOTCH) / zoom;
            let pointer = hover_pos.unwrap_or(rect.center());
            let anchor = self.pick_at(rect, scene, pointer).map(|h| h.point);
            self.transition = None;
            self.inertia.stop();
            // The scene stays within ten times its diagonal, and zooming out
            // never slides its middle off the view.
            let bounds = scene.bounds();
            let farthest = if bounds.is_empty() {
                crate::camera::MAX_DISTANCE
            } else {
                (bounds.max - bounds.min).length() * 10.0
            };
            self.camera
                .zoom_at_within(factor, Self::ndc(rect, pointer), aspect, anchor, farthest);
            if !bounds.is_empty() && factor > 1.0 {
                self.camera.target = self.camera.target.clamp(bounds.min, bounds.max);
            }
        }

        // Marquee: a plain left drag.
        let plain_left =
            response.dragged_by(PointerButton::Primary) && !alt && !space && !self.cube_drag;
        if response.drag_started_by(PointerButton::Primary) && !alt && !space && !self.cube_drag {
            let press = ctx.input(|i| i.pointer.press_origin());
            let grabbed = press
                .filter(|_| self.drag_items)
                .and_then(|p| self.pick_at(rect, scene, p).map(|h| (p, h)))
                .filter(|(_, h)| {
                    matches!(
                        h.id.kind,
                        ItemKind::Device | ItemKind::Rail | ItemKind::Duct
                    )
                });
            match grabbed {
                Some((p, hit)) => {
                    let ray = self.camera.ray(Self::ndc(rect, p), aspect);
                    let plane = scene.get(hit.id).and_then(|i| i.drag_plane);
                    let start = crate::drag_plane::drag_point(&ray, plane.as_ref(), &scene.frame);
                    self.item_grab = start.map(|s| (hit.id, s, plane));
                }
                None => self.marquee_from = press,
            }
        }
        // Escape drops the item: nothing moves, and the rest of the drag does
        // nothing (it does not turn into a marquee).
        if self.item_grab.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.item_grab = None;
        }
        if let Some((id, start, plane)) = self.item_grab {
            let released = response.drag_stopped_by(PointerButton::Primary);
            let now = hover_pos
                .or_else(|| ctx.input(|i| i.pointer.latest_pos()))
                .and_then(|p| {
                    let ray = self.camera.ray(Self::ndc(rect, p), aspect);
                    crate::drag_plane::drag_point(&ray, plane.as_ref(), &scene.frame)
                });
            if let Some(now) = now {
                out.item_drag = Some(ItemDrag {
                    id,
                    delta: (now.0 - start.0, now.1 - start.1),
                    done: released,
                });
            }
            if released || !response.dragged() {
                self.item_grab = None;
            }
        }
        if let (true, Some(from), Some(to)) = (
            plain_left && self.item_grab.is_none(),
            self.marquee_from,
            hover_pos,
        ) {
            let band = Rect::from_two_pos(from, to);
            let edge = look.selection.edge;
            ui.painter().rect(
                band,
                0.0,
                color3(edge, 28),
                Stroke::new(1.0, color3(edge, 255)),
                egui::StrokeKind::Inside,
            );
        }
        if response.drag_stopped_by(PointerButton::Primary)
            && let (Some(from), Some(to)) = (self.marquee_from.take(), hover_pos)
            && (to - from).length() > feel::DRAG_THRESHOLD_PX
        {
            out.marquee = Some(pick::marquee(
                scene,
                &self.state,
                &self.camera,
                aspect,
                Self::ndc(rect, from),
                Self::ndc(rect, to),
            ));
        }

        // Hover, plate point.
        let hovering = response.hovered() && !response.dragged() && cube_hover.is_none();
        let hit = hover_pos
            .filter(|p| rect.contains(*p))
            .and_then(|p| self.pick_at(rect, scene, p));
        let new_hover = if hovering { hit.map(|h| h.id) } else { None };
        if self.state.hover != new_hover {
            self.state.hover = new_hover;
        }
        out.hover = new_hover;
        if let Some(p) = hover_pos.filter(|p| rect.contains(*p)) {
            let ray = self.camera.ray(Self::ndc(rect, p), aspect);
            out.hover_ray = Some(ray);
            out.plate_point = ray
                .plane_hit(Vec3::ZERO, Vec3::Z)
                .map(|t| scene.frame.plate(ray.at(t)));
        }

        // Clicks.
        let modifiers = ctx.input(|i| i.modifiers);
        if response.clicked_by(PointerButton::Primary)
            && let Some(p) = response.interact_pointer_pos()
        {
            if let Some(h) = self.cube_at(cube_rect, p) {
                self.cube_go(h, scene, now, reduced);
            } else {
                let ray = self.camera.ray(Self::ndc(rect, p), aspect);
                if alt {
                    let k = match self.alt_cycle {
                        Some((at, k)) if (at - p).length() < 4.0 => k + 1,
                        _ => 0,
                    };
                    self.alt_cycle = Some((p, k));
                    let hit = pick::pick_from_back(scene, &self.state, &ray, k);
                    out.clicked = Some(Click {
                        id: hit.map(|h| h.id),
                        modifiers,
                        deepest: true,
                        point: hit.map(|h| h.point),
                        ray,
                    });
                } else {
                    self.alt_cycle = None;
                    let hit = self.pick_at(rect, scene, p);
                    out.clicked = Some(Click {
                        id: hit.map(|h| h.id),
                        modifiers,
                        deepest: false,
                        point: hit.map(|h| h.point),
                        ray,
                    });
                }
            }
        }
        if response.double_clicked_by(PointerButton::Primary)
            && !pointer_on_cube
            && let Some(p) = response.interact_pointer_pos()
            && let Some(hit) = self.pick_at(rect, scene, p)
        {
            out.double_clicked = Some(hit.id);
            if let Some(item) = scene.get(hit.id) {
                let mut to = self.camera;
                to.fit(&scene.world_bounds(item), aspect);
                self.animate_to(to, now, reduced);
            }
        }
        if response.secondary_clicked()
            && !pointer_on_cube
            && let Some(p) = response.interact_pointer_pos()
        {
            out.context = Some((p, self.pick_at(rect, scene, p).map(|h| h.id)));
        }

        // Keys: only while the pointer is over the view and no text field has the keyboard.
        if response.hovered() && !ctx.egui_wants_keyboard_input() {
            let (fit, esc) = ctx.input(|i| {
                (
                    i.key_pressed(Key::F) || i.key_pressed(Key::Home),
                    i.key_pressed(Key::Escape),
                )
            });
            if fit {
                self.fit(scene, now, reduced);
            }
            if esc {
                // The ladder: a gesture in progress, then the selection. The
                // host closes its own popups before this view sees the key.
                if self.marquee_from.take().is_some() {
                    // nothing else
                } else if !self.state.selection.is_empty() {
                    self.state.selection.clear();
                }
            }
        }

        let moved = self.camera != before;
        out.camera_changed = moved;
        if moved || response.dragged() || scroll != 0.0 {
            self.last_activity = now;
        }

        // Quality: sharp once the camera has been still for a moment.
        let idle = now - self.last_activity;
        let mode = if idle < SETTLE_AFTER {
            ctx.request_repaint_after(Duration::from_secs_f64(SETTLE_AFTER - idle + 0.01));
            Mode::Interactive
        } else {
            Mode::Settled
        };

        // Frame governor: only frames of a moving view count (an idle view
        // repaints rarely, which is not slowness).
        let governed = self.govern(&ctx, idle <= f64::EPSILON);
        let ssao = self.occlusion_now();

        let ppp = ctx.pixels_per_point();
        let size_px = (
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        );
        let key = frame_key(
            scene,
            library,
            &self.camera,
            &self.state,
            size_px,
            (mode, governed, ssao),
            self.overlay_revision,
        );
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Callback {
                id: self.id,
                scene: scene.clone(),
                library: library.clone(),
                camera: self.camera,
                state: self.state.clone(),
                look: *look,
                size_px,
                mode,
                governed,
                ssao,
                overlays: self.overlays.clone(),
                overlay_revision: self.overlay_revision,
                key,
            },
        ));

        self.paint_overlay(ui, rect, scene, &bounds, look, (dt, reduced));
        if let Some(cr) = cube_rect {
            self.paint_cube(&ui.painter_at(rect), cr, cube_hover, look);
        }
        out
    }

    /// Tag label chips and mark glyphs over the image.
    fn paint_overlay(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        scene: &Scene,
        bounds: &crate::math::Aabb,
        look: &Look,
        (dt, reduced): (f32, bool),
    ) {
        let painter = ui.painter_at(rect);
        let ppp = ui.ctx().pixels_per_point();
        let aspect = rect.width() / rect.height().max(1.0);
        let vp = self.camera.view_proj(aspect, bounds);
        let eye = self.camera.eye();
        let mut frustum_ok = Vec::new();
        crate::cull::visible(scene, &self.state, &vp, &mut frustum_ok);

        struct Chip {
            id: ItemId,
            text: Arc<str>,
            centre: Pos2,
            size: Vec2,
            selected: bool,
            hovered: bool,
        }
        let mut chips: Vec<Chip> = Vec::new();
        let mut candidates: Vec<LabelCandidate> = Vec::new();
        // Tags are monospace 12 pt (3d-look.md section 5).
        let font = FontId::monospace(12.0);
        for i in frustum_ok {
            let item = &scene.items[i];
            let world = scene.world_matrix(item);
            let front = world.transform_point3(Vec3::new(0.0, 0.0, item.size.z));
            let dist = (front - eye).length();
            // Size of the item's narrower face edge on screen, in points.
            let size_pt = crate::cull::screen_size_px(
                &self.camera,
                item.size.x.min(item.size.y) * 0.5,
                dist,
                rect.height() * ppp,
            ) / ppp;
            let selected = self.state.selection.contains(&item.id);
            let hovered = self.state.hover == Some(item.id);
            // A chip that cannot show (too small on screen, neither selected
            // nor hovered) is not laid out, unless it is still fading out.
            let could_show = selected
                || hovered
                || size_pt >= labels::MIN_DEVICE_PX
                || self.label_fades.contains_key(&item.id);
            if let (true, true, Some(label)) = (self.state.display.labels, could_show, &item.label)
                && let Some(p) = self.project_in(rect, bounds, front)
            {
                let galley =
                    painter.layout_no_wrap(label.to_string(), font.clone(), Color32::PLACEHOLDER);
                #[cfg(test)]
                LAID_OUT.with(|c| c.set(c.get() + 1));
                let size = galley.size() + Vec2::new(8.0, 4.0);
                candidates.push(LabelCandidate {
                    id: chips.len() as u64,
                    rect: [p.x - size.x * 0.5, p.y - size.y * 0.5, size.x, size.y],
                    device_px: size_pt,
                    selected,
                    hovered,
                });
                chips.push(Chip {
                    id: item.id,
                    text: label.clone(),
                    centre: p,
                    size,
                    selected,
                    hovered,
                });
            }
            if item.mark != Mark::None && size_pt >= 12.0 {
                let style = look.mark(item.mark);
                if style.glyph == Glyph::DashedEdge && !badge_shown(&self.state, item.id) {
                    continue;
                }
                let text = match style.glyph {
                    Glyph::Cross => "\u{00d7}",
                    Glyph::Bang => "!",
                    Glyph::DashedEdge => "?",
                    Glyph::None => continue,
                };
                let top = world.transform_point3(Vec3::new(0.0, item.size.y * 0.5, item.size.z));
                if let Some(p) = self.project_in(rect, bounds, top) {
                    let c = style
                        .edge
                        .unwrap_or(look.overlay.chip_text[..3].try_into().unwrap());
                    let col = color3(c, 255);
                    painter.circle(p, 7.0, color(look.overlay.chip, 1.0), Stroke::new(1.5, col));
                    painter.text(
                        p,
                        Align2::CENTER_CENTER,
                        text,
                        FontId::proportional(11.0),
                        col,
                    );
                }
            }
        }

        // Label chips: which ones show, then fade them in and out.
        let shown: std::collections::HashSet<u64> =
            labels::visible_labels(&candidates).into_iter().collect();
        let mut touched: HashMap<ItemId, Fade> = HashMap::new();
        for (n, chip) in chips.iter().enumerate() {
            let on = shown.contains(&(n as u64));
            let mut fade = self
                .label_fades
                .get(&chip.id)
                .copied()
                .unwrap_or_else(Fade::label);
            fade.step(on, dt, reduced);
            if fade.value > 0.0 {
                let a = fade.value;
                let r = Rect::from_center_size(chip.centre, chip.size);
                painter.rect(
                    r,
                    3.0,
                    color(look.overlay.chip, a),
                    Stroke::new(1.0, chip_border(chip.selected, chip.hovered, look, a)),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    chip.centre,
                    Align2::CENTER_CENTER,
                    chip.text.as_ref(),
                    font.clone(),
                    color(look.overlay.chip_text, a),
                );
                if (fade.value < 1.0 && on) || (fade.value > 0.0 && !on) {
                    ui.ctx().request_repaint();
                }
                touched.insert(chip.id, fade);
            } else if on {
                ui.ctx().request_repaint();
                touched.insert(chip.id, fade);
            }
        }
        self.label_fades = touched;
        if self.state.display.dimensions {
            self.paint_dimensions(&painter, rect, scene, bounds, look);
        }
    }

    /// The space a selected device asks for around it, as a dashed outline on
    /// the surface it stands on: anything inside it is too close.
    fn paint_clearance_zones(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        scene: &Scene,
        bounds: &crate::math::Aabb,
        look: &Look,
    ) {
        let stroke = Stroke::new(1.5, color3(look.selection.edge, 230));
        for zone in dimension::clearance_zones(scene, &self.state.selection) {
            let pts: Option<Vec<Pos2>> = zone
                .iter()
                .map(|c| self.project_in(rect, bounds, *c))
                .collect();
            let Some(mut pts) = pts else { continue };
            pts.push(pts[0]);
            painter.extend(egui::Shape::dashed_line(&pts, stroke, 5.0, 4.0));
        }
    }

    /// Measuring lines with end ticks and the length on a chip (see
    /// `dimension`). Lines too short on screen to carry their text are left
    /// out; zoom in and they appear. Gaps with a clearance verdict are the
    /// exception: they are always drawn.
    fn paint_dimensions(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        scene: &Scene,
        bounds: &crate::math::Aabb,
        look: &Look,
    ) {
        self.paint_clearance_zones(painter, rect, scene, bounds, look);
        let font = FontId::monospace(11.0);
        for d in dimension::dimensions_in(scene, &self.state.selection, self.state.display.unit) {
            let (Some(a), Some(b)) = (
                self.project_in(rect, bounds, d.a),
                self.project_in(rect, bounds, d.b),
            ) else {
                continue;
            };
            let galley = painter.layout_no_wrap(d.text.clone(), font.clone(), Color32::PLACEHOLDER);
            let chip = galley.size() + Vec2::new(8.0, 4.0);
            let along = b - a;
            let len = along.length();
            // A gap with a clearance verdict is drawn however short: a part
            // that is too close is exactly the one whose line is short.
            if len <= f32::EPSILON || (d.required.is_none() && len < chip.x.max(MIN_DIMENSION_PX)) {
                continue;
            }
            let col = match d.role {
                Role::Overall => color(look.overlay.chip_text, 0.7),
                Role::Size => color(look.overlay.chip_text, 1.0),
                Role::Gap | Role::Edge => match d.clearance_ok() {
                    Some(false) => color3(MARK_ERROR, 255),
                    Some(true) => color3(MARK_OK, 255),
                    None => color3(look.selection.edge, 255),
                },
            };
            let stroke = Stroke::new(1.0, col);
            painter.line_segment([a, b], stroke);
            let n = Vec2::new(-along.y, along.x) / len * 4.0;
            for p in [a, b] {
                painter.line_segment([p - n, p + n], stroke);
            }
            let mid = a + along * 0.5;
            painter.rect(
                Rect::from_center_size(mid, chip),
                3.0,
                color(look.overlay.chip, 1.0),
                Stroke::new(1.0, col),
                egui::StrokeKind::Inside,
            );
            painter.text(mid, Align2::CENTER_CENTER, &d.text, font.clone(), col);
        }
    }

    /// The view cube (3d-look.md section 6): nine regions per visible face,
    /// the one under the pointer in steel blue.
    fn paint_cube(
        &self,
        painter: &egui::Painter,
        cube_rect: Rect,
        hover: Option<CubeHit>,
        look: &Look,
    ) {
        let half = CUBE_SIZE * 0.5;
        let c = cube_rect.center();
        let to_screen = |q: [f32; 2]| Pos2::new(c.x + q[0] * half, c.y - q[1] * half);
        let chip: [u8; 3] = [
            look.overlay.chip[0],
            look.overlay.chip[1],
            look.overlay.chip[2],
        ];
        let text: [u8; 3] = [
            look.overlay.chip_text[0],
            look.overlay.chip_text[1],
            look.overlay.chip_text[2],
        ];
        let border = Stroke::new(1.0, color(look.overlay.chip_border, 1.0));
        for cell in cube::visible_cells(&self.camera) {
            let mut pts: Vec<Pos2> = cell.quad.iter().map(|q| to_screen(*q)).collect();
            // Screen y points down, so a counter clockwise quad can come out
            // clockwise; the tessellator wants one winding.
            let area: f32 = (0..4)
                .map(|i| {
                    let (a, b) = (pts[i], pts[(i + 1) % 4]);
                    a.x * b.y - b.x * a.y
                })
                .sum();
            if area < 0.0 {
                pts.reverse();
            }
            let base = look::mix(chip, text, 0.06 + 0.14 * cell.facing);
            let fill = if hover.is_some_and(|h| h.dir == cell.dir) {
                look::mix(base, look.hover.edge, 0.65)
            } else {
                base
            };
            painter.add(egui::Shape::convex_polygon(pts, color3(fill, 235), border));
        }
        // Names go on after every cell, so no neighbouring cell paints over
        // them, and are laid on the face so they turn with it.
        for label in cube::visible_labels(&self.camera) {
            let Some(name) = cube::face_name(label.dir) else {
                continue;
            };
            let fade = ((label.facing - 0.15) / 0.45).clamp(0.0, 1.0);
            if fade <= 0.0 {
                continue;
            }
            paint_face_label(
                painter,
                name,
                label,
                c,
                half,
                color3(text, (255.0 * fade) as u8),
            );
        }
    }
}

/// Writes `name` on a cube face: the glyph mesh of the text is mapped onto the
/// face's right and up vectors, so it is foreshortened and turned with it.
fn paint_face_label(
    painter: &egui::Painter,
    name: &str,
    label: cube::FaceLabel,
    c: Pos2,
    half: f32,
    tint: Color32,
) {
    let galley = painter.layout_no_wrap(name.to_owned(), FontId::proportional(14.0), tint);
    let size = galley.size();
    if size.x <= 0.0 {
        return;
    }
    let tex = painter.ctx().fonts(|f| f.font_image_size());
    let norm = Vec2::new(1.0 / tex[0] as f32, 1.0 / tex[1] as f32);
    // The text fills about 70 % of the face width.
    let k = 0.7 / size.x;
    let map = |p: Pos2| {
        let (a, b) = ((p.x - size.x * 0.5) * k, -(p.y - size.y * 0.5) * k);
        let x = label.center[0] + label.right[0] * a + label.up[0] * b;
        let y = label.center[1] + label.right[1] * a + label.up[1] * b;
        Pos2::new(c.x + x * half, c.y - y * half)
    };
    let mut mesh = egui::Mesh::default();
    for row in &galley.rows {
        let base = mesh.vertices.len() as u32;
        mesh.indices
            .extend(row.visuals.mesh.indices.iter().map(|i| i + base));
        mesh.vertices.extend(
            row.visuals
                .mesh
                .vertices
                .iter()
                .map(|v| egui::epaint::Vertex {
                    pos: map(row.pos + v.pos.to_vec2()),
                    uv: (v.uv.to_vec2() * norm).to_pos2(),
                    color: if v.color == Color32::PLACEHOLDER {
                        tint
                    } else {
                        v.color
                    },
                }),
        );
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Splits this frame's wheel events: points of mouse-wheel zoom (a line is
/// 50 points, a page three times that) and the pan of a trackpad, which
/// reports in pixels (macOS and Linux; Windows reports lines for both wheel
/// and precision touchpad, so there a swipe still zooms: not verified on
/// Windows hardware). Events with Ctrl or Cmd held are the pinch gesture's
/// (egui turns them into a zoom delta) and count for neither.
fn split_wheel(
    events: impl Iterator<Item = (egui::MouseWheelUnit, Vec2, bool)>,
    lines_pan: bool,
) -> (f32, Vec2) {
    let mut zoom = 0.0;
    let mut pan = Vec2::ZERO;
    for (unit, delta, command) in events {
        if command {
            continue;
        }
        match unit {
            egui::MouseWheelUnit::Line if lines_pan => pan += delta * POINTS_PER_NOTCH,
            egui::MouseWheelUnit::Line => zoom += delta.y * POINTS_PER_NOTCH,
            egui::MouseWheelUnit::Page => zoom += delta.y * POINTS_PER_NOTCH * 3.0,
            egui::MouseWheelUnit::Point => pan += delta,
        }
    }
    (zoom, pan)
}

/// Adds this frame's wheel points to what is pending and returns the share to
/// apply now: a notch eases in over a handful of frames instead of jumping.
fn smooth_wheel(pending: &mut f32, add: f32, dt: f32) -> f32 {
    *pending += add;
    let take = if pending.abs() < 1.0 {
        *pending
    } else {
        *pending * (1.0 - (-dt / WHEEL_SETTLE_S).exp())
    };
    *pending -= take;
    take
}

/// Everything that changes the picture, hashed: when it is the same as the
/// last frame the renderer does nothing.
fn frame_key(
    scene: &Scene,
    library: &MeshLibrary,
    camera: &Camera,
    state: &ViewState,
    size_px: (u32, u32),
    (mode, governed, ssao): (Mode, Option<Tier>, bool),
    overlay_revision: u64,
) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (
        scene.revision,
        scene.pose_revision,
        library.revision(),
        overlay_revision,
        // Hiding or showing items changes the scene without a revision.
        scene.items.len(),
        scene.wires.len(),
    )
        .hash(&mut h);
    for v in [
        camera.target.x,
        camera.target.y,
        camera.target.z,
        camera.yaw,
        camera.pitch,
        camera.distance,
        camera.fov_y,
    ] {
        v.to_bits().hash(&mut h);
    }
    (camera.projection as u8, size_px, mode as u8).hash(&mut h);
    governed.map(|t| t as u8 + 1).hash(&mut h);
    ssao.hash(&mut h);
    (&state.selection, state.hover, &state.hidden, &state.related).hash(&mut h);
    (
        state.display.edges,
        state.display.labels,
        state.display.shadows,
        state.display.finish,
    )
        .hash(&mut h);
    state
        .section
        .map(|s| (s.axis as u8, s.at.to_bits(), s.flip))
        .hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod frame_key_tests {
    use super::*;
    use crate::view_state::Section;

    fn key(state: &ViewState) -> u64 {
        let scene = Scene::new(crate::scene::PlateFrame {
            width: 1.0,
            height: 1.0,
        });
        frame_key(
            &scene,
            &MeshLibrary::new(),
            &Camera::default(),
            state,
            (10, 10),
            (Mode::Interactive, None, false),
            0,
        )
    }

    #[test]
    fn the_section_changes_the_frame_key() {
        let none = ViewState::default();
        let mut s = ViewState {
            section: Some(Section::default()),
            ..ViewState::default()
        };
        let on = key(&s);
        assert_ne!(key(&none), on);
        s.section.as_mut().unwrap().at = 0.6;
        let moved = key(&s);
        assert_ne!(on, moved);
        s.section.as_mut().unwrap().flip = true;
        assert_ne!(moved, key(&s));
        s.section.as_mut().unwrap().axis = crate::view_state::SectionAxis::X;
        assert_ne!(on, key(&s));
    }
}

#[cfg(test)]
mod chip_tests {
    use super::*;

    #[test]
    fn the_missing_data_badge_shows_on_hover_selection_or_the_layer() {
        let id = ItemId::new(ItemKind::Device, 1);
        let mut state = ViewState::default();
        assert!(!badge_shown(&state, id));
        state.hover = Some(id);
        assert!(badge_shown(&state, id));
        state.hover = None;
        state.selection.insert(id);
        assert!(badge_shown(&state, id));
        state.selection.clear();
        state.display.missing_marks = true;
        assert!(badge_shown(&state, id));
    }

    #[test]
    fn a_chip_border_follows_selection_then_hover() {
        let look = crate::look::Look::default();
        let quiet = chip_border(false, false, &look, 1.0);
        let hover = chip_border(false, true, &look, 1.0);
        let selected = chip_border(true, true, &look, 1.0);
        assert_eq!(selected, color3(look.selection.edge, 255), "copper wins");
        assert_eq!(hover, color3(look.hover.edge, 255));
        assert_ne!(quiet, hover);
        assert_ne!(selected, hover);
    }
}

#[cfg(test)]
mod stats_tests {
    use super::*;

    /// The recorder is process-wide: tests that set it run one at a time.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    fn recorder(tier: Tier) -> Recorder {
        Recorder {
            adapter: "Test".into(),
            backend: "Vulkan".into(),
            tier,
            adapter_tier: tier,
            renders: 0,
            cpu_ms: VecDeque::new(),
            last: Default::default(),
            msaa: 1,
        }
    }

    #[test]
    fn percentiles_pick_the_sample_at_the_rank() {
        assert_eq!(percentile(&[], 0.5), 0.0);
        assert_eq!(percentile(&[5.0], 0.95), 5.0);
        let v: Vec<f32> = (1..=100).map(|i| i as f32).collect();
        assert_eq!(percentile(&v, 0.0), 1.0);
        assert_eq!(percentile(&v, 1.0), 100.0);
        assert_eq!(percentile(&v, 0.5), 51.0);
    }

    #[test]
    fn recording_fills_the_statistics_and_keeps_a_window() {
        let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        *STATS.lock().unwrap() = Some(recorder(Tier::Software));
        for i in 0..(STATS_WINDOW + 30) {
            record(
                crate::render::FrameStats {
                    cpu_ms: i as f32,
                    draw_calls: 11,
                    ..Default::default()
                },
                4,
                Tier::Integrated,
            );
        }
        let s = render_stats().unwrap();
        assert_eq!((s.tier, s.adapter_tier), (Tier::Integrated, Tier::Software));
        assert_eq!(s.renders as usize, STATS_WINDOW + 30);
        assert_eq!((s.draw_calls, s.msaa), (11, 4));
        // Only the last window counts: samples 30 to 149.
        assert!(s.cpu_p50_ms > 80.0 && s.cpu_p95_ms > 140.0, "{s:?}");
        *STATS.lock().unwrap() = None;
    }

    /// Runs `frames` egui frames `dt` seconds apart, calling the governor
    /// with `moving` each time; returns the tiers it reported.
    fn drive(
        view: &mut View3d,
        ctx: &egui::Context,
        frames: usize,
        dt: f64,
        moving: bool,
    ) -> Vec<Option<Tier>> {
        let mut out = Vec::new();
        for i in 0..frames {
            let input = egui::RawInput {
                time: Some(100.0 + i as f64 * dt),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |_| out.push(view.govern(ctx, moving)));
            output.textures_delta.clear();
        }
        out
    }

    #[test]
    fn slow_moving_frames_step_the_quality_down_and_a_still_view_does_not() {
        let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        *STATS.lock().unwrap() = Some(recorder(Tier::Discrete));
        let ctx = egui::Context::default();
        let mut view = View3d::new(7);
        // A view that is not moving repaints rarely: not slowness.
        let still = drive(&mut view, &ctx, 200, 0.2, false);
        assert!(still.iter().all(Option::is_none), "{still:?}");
        // 40 ms frames while moving: down to Integrated after two seconds,
        // and that is the floor: the interval is the whole app's, so a
        // hardware adapter never steps itself down to Software.
        let slow = drive(&mut view, &ctx, 400, 0.04, true);
        assert_eq!(slow.first(), Some(&None), "starts on the adapter's tier");
        let seen: Vec<Tier> = slow.iter().flatten().copied().fold(Vec::new(), |mut v, t| {
            if v.last() != Some(&t) {
                v.push(t);
            }
            v
        });
        assert_eq!(seen, vec![Tier::Integrated]);
        assert_eq!(slow.last(), Some(&Some(Tier::Integrated)));
        // It never steps up by itself, however fast the frames get.
        let fast = drive(&mut view, &ctx, 400, 0.008, true);
        assert_eq!(fast.last(), Some(&Some(Tier::Integrated)));
        // Resetting starts again from the adapter's tier.
        view.reset_quality();
        let again = drive(&mut view, &ctx, 3, 0.008, true);
        assert!(again.iter().all(Option::is_none), "{again:?}");
        *STATS.lock().unwrap() = None;
    }

    #[test]
    fn only_a_discrete_adapter_offers_occlusion_and_slowness_pauses_it_first() {
        let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let ctx = egui::Context::default();
        *STATS.lock().unwrap() = Some(recorder(Tier::Integrated));
        let mut view = View3d::new(11);
        view.govern(&ctx, false);
        assert!(!view.occlusion_available());
        assert!(!view.occlusion_paused(), "never had it, so not paused");
        *STATS.lock().unwrap() = Some(recorder(Tier::Discrete));
        let mut view = View3d::new(12);
        view.govern(&ctx, false);
        assert!(view.occlusion_available() && view.occlusion_now());
        // Slow frames take occlusion away before the tier changes.
        let slow = drive(&mut view, &ctx, 90, 0.04, true);
        assert!(slow.iter().all(Option::is_none), "tier unchanged: {slow:?}");
        assert!(view.occlusion_paused() && !view.occlusion_now());
        view.reset_quality();
        view.govern(&ctx, false);
        assert!(view.occlusion_now(), "reset brings it back");
        *STATS.lock().unwrap() = None;
    }
}

#[cfg(test)]
mod framing_tests {
    use super::*;
    use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Shape};

    fn scene() -> Scene {
        let mut s = Scene::new(PlateFrame {
            width: 1000.0,
            height: 1000.0,
        });
        for (raw, x) in [(1, 100.0), (2, 900.0)] {
            s.push(Item::new(
                ItemId::new(ItemKind::Device, raw),
                Shape::Box,
                Pose::at(Vec3::new(x, 500.0, 0.0)),
                Vec3::splat(50.0),
            ));
        }
        s
    }

    #[test]
    fn a_standard_view_frames_the_selection_when_there_is_one() {
        let s = scene();
        let mut v = View3d::new(1);
        v.go_to(ViewPreset::Front, &s, 0.0, true);
        let whole = v.camera.target;
        v.state.selection.insert(ItemId::new(ItemKind::Device, 1));
        v.go_to(ViewPreset::Front, &s, 0.0, true);
        assert!(
            v.camera.target.x < whole.x - 100.0,
            "{:?} {whole:?}",
            v.camera.target
        );
        assert!(v.camera.distance > 0.0);
    }
}

#[cfg(test)]
mod wheel_tests {
    use super::*;
    use egui::MouseWheelUnit::{Line, Page, Point};

    #[test]
    fn a_mouse_wheel_zooms_and_a_trackpad_pans() {
        let (zoom, pan) = split_wheel([(Line, Vec2::new(0.0, 1.0), false)].into_iter(), false);
        assert_eq!((zoom, pan), (POINTS_PER_NOTCH, Vec2::ZERO));
        let (zoom, pan) = split_wheel([(Point, Vec2::new(4.0, -7.0), false)].into_iter(), false);
        assert_eq!((zoom, pan), (0.0, Vec2::new(4.0, -7.0)));
        let (zoom, _) = split_wheel([(Page, Vec2::new(0.0, 1.0), false)].into_iter(), false);
        assert_eq!(zoom, POINTS_PER_NOTCH * 3.0);
    }

    #[test]
    fn with_the_trackpad_choice_a_swipe_in_lines_pans_both_ways() {
        let (zoom, pan) = split_wheel([(Line, Vec2::new(0.5, -1.0), false)].into_iter(), true);
        assert_eq!(zoom, 0.0);
        assert_eq!(pan, Vec2::new(0.5, -1.0) * POINTS_PER_NOTCH);
        // Pages still zoom.
        let (zoom, _) = split_wheel([(Page, Vec2::new(0.0, 1.0), false)].into_iter(), true);
        assert_eq!(zoom, POINTS_PER_NOTCH * 3.0);
    }

    #[test]
    fn a_notch_eases_in_over_several_frames_and_all_of_it_lands() {
        let mut pending = 0.0;
        let mut taken = vec![smooth_wheel(&mut pending, POINTS_PER_NOTCH, 1.0 / 60.0)];
        assert!(
            taken[0] > 0.0 && taken[0] < POINTS_PER_NOTCH * 0.5,
            "not in one jump"
        );
        for _ in 0..120 {
            taken.push(smooth_wheel(&mut pending, 0.0, 1.0 / 60.0));
        }
        assert!(taken.iter().filter(|t| **t > 0.0).count() > 4);
        let total: f32 = taken.iter().sum();
        assert!((total - POINTS_PER_NOTCH).abs() < 1e-3, "{total}");
        assert_eq!(pending, 0.0);
    }

    #[test]
    fn events_with_the_command_key_are_the_pinch_and_count_for_nothing() {
        let (zoom, pan) = split_wheel([(Point, Vec2::new(3.0, 3.0), true)].into_iter(), false);
        assert_eq!((zoom, pan), (0.0, Vec2::ZERO));
    }
}

#[cfg(test)]
mod cost_tests {
    use super::*;
    use crate::demo::{self, DemoOptions};
    use crate::scene::BOUNDS_CALLS;

    /// One headless frame of the widget over `scene`.
    fn frame(view: &mut View3d, ctx: &egui::Context, scene: &Arc<Scene>, t: f64) {
        let lib = Arc::new(MeshLibrary::new());
        let input = egui::RawInput {
            time: Some(t),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1366.0, 768.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            view.show(ui, scene, &lib, &Look::dark(), ViewOptions::default());
        });
        out.textures_delta.clear();
    }

    /// A swipe reported in wheel lines zooms by default and pans with the
    /// Trackpad choice (the Windows case), through a whole frame.
    #[test]
    fn a_line_swipe_zooms_or_pans_by_the_trackpad_choice() {
        install_headless();
        let (scene, _) = demo::cabinet(&DemoOptions::default());
        let scene = Arc::new(scene);
        let lib = Arc::new(MeshLibrary::new());
        let run = |pans: bool| {
            let ctx = egui::Context::default();
            let mut view = View3d::new(13);
            view.state.display.trackpad_pans = pans;
            let mut t = 0.0;
            let mut step = |view: &mut View3d, events: Vec<egui::Event>| {
                t += 0.02;
                let input = egui::RawInput {
                    time: Some(t),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1366.0, 768.0))),
                    events,
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    view.show(ui, &scene, &lib, &Look::dark(), ViewOptions::default());
                });
                out.textures_delta.clear();
            };
            step(&mut view, vec![]);
            let (target, distance) = (view.camera.target, view.camera.distance);
            let swipe = vec![
                egui::Event::PointerMoved(Pos2::new(600.0, 400.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(0.0, 1.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                },
            ];
            step(&mut view, swipe);
            for _ in 0..30 {
                step(&mut view, vec![]);
            }
            (
                (view.camera.target - target).length(),
                (view.camera.distance - distance).abs(),
            )
        };
        let (moved, zoomed) = run(false);
        // A wheel zoom goes towards the pointer, so the target may shift too.
        assert!(zoomed > 1.0, "zooms: {moved} {zoomed}");
        let (moved, zoomed) = run(true);
        assert!(moved > 0.0 && zoomed < 1e-3, "pans: {moved} {zoomed}");
    }

    /// The scene bounds walk every item, so a frame takes them once, not once
    /// per label: the label pass once cost 50 ms at 1000 devices.
    #[test]
    fn a_frame_walks_the_scene_bounds_once_however_many_labels_show() {
        install_headless();
        let calls = |devices: usize| {
            let (scene, _) = demo::cabinet(&DemoOptions {
                devices,
                ..DemoOptions::default()
            });
            let scene = Arc::new(scene);
            let ctx = egui::Context::default();
            let mut view = View3d::new(9);
            // Two frames: the first fits the camera.
            frame(&mut view, &ctx, &scene, 0.0);
            let before = BOUNDS_CALLS.with(|c| c.get());
            frame(&mut view, &ctx, &scene, 0.02);
            BOUNDS_CALLS.with(|c| c.get()) - before
        };
        let (small, large) = (calls(20), calls(600));
        assert_eq!(small, large, "independent of the item count");
        assert!(large <= 1, "{large} walks of the scene per frame");
    }

    /// Chips for devices too small on screen to ever carry a label are not
    /// laid out (a galley each): 3000 devices cost 1.5 ms per frame with them,
    /// 0.5 ms without.
    #[test]
    fn labels_are_only_laid_out_for_devices_that_could_show_one() {
        install_headless();
        let (scene, _) = demo::cabinet(&DemoOptions {
            devices: 600,
            ..DemoOptions::default()
        });
        let labelled = scene.items.iter().filter(|i| i.label.is_some()).count();
        let scene = Arc::new(scene);
        let ctx = egui::Context::default();
        let mut view = View3d::new(11);
        frame(&mut view, &ctx, &scene, 0.0);
        let before = LAID_OUT.with(|c| c.get());
        frame(&mut view, &ctx, &scene, 0.5);
        let chips = LAID_OUT.with(|c| c.get()) - before;
        assert!(chips < labelled / 2, "{chips} chips for {labelled} labels");
        // A selected device still gets its chip, however small.
        let id = scene.items.iter().find(|i| i.label.is_some()).unwrap().id;
        view.state.selection.insert(id);
        let before = LAID_OUT.with(|c| c.get());
        frame(&mut view, &ctx, &scene, 1.0);
        assert!(LAID_OUT.with(|c| c.get()) > before, "the selected chip");
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn every_display_switch_changes_the_frame_key() {
        let scene = Scene::new(crate::scene::PlateFrame {
            width: 100.0,
            height: 100.0,
        });
        let library = MeshLibrary::new();
        let camera = Camera::default();
        let key = |state: &ViewState| {
            frame_key(
                &scene,
                &library,
                &camera,
                state,
                (64, 64),
                (Mode::Settled, None, true),
                0,
            )
        };
        let base = ViewState::default();
        let mut seen = vec![key(&base)];
        for flip in [
            |s: &mut ViewState| s.display.edges = !s.display.edges,
            |s: &mut ViewState| s.display.labels = !s.display.labels,
            |s: &mut ViewState| s.display.shadows = !s.display.shadows,
            |s: &mut ViewState| s.display.finish = !s.display.finish,
        ] {
            let mut s = base.clone();
            flip(&mut s);
            let k = key(&s);
            assert!(!seen.contains(&k), "a switch left the picture key alone");
            seen.push(k);
        }
        // Occlusion is part of the key by what is drawn (switch and governor).
        let without = frame_key(
            &scene,
            &library,
            &camera,
            &base,
            (64, 64),
            (Mode::Settled, None, false),
            0,
        );
        assert!(
            !seen.contains(&without),
            "occlusion left the picture key alone"
        );
    }
}

#[cfg(test)]
mod level_tests {
    use super::*;
    use crate::governor::{FrameGovernor, Step};

    fn run(g: &mut FrameGovernor<Level>, ms: f32, secs: f32) -> Vec<Level> {
        let mut seen = Vec::new();
        for _ in 0..((secs * 1000.0 / ms) as usize) {
            seen.extend(g.frame(ms));
        }
        seen
    }

    #[test]
    fn a_discrete_gpu_starts_with_occlusion_the_others_without() {
        assert!(Level::start(Tier::Discrete).ssao);
        assert!(!Level::start(Tier::Integrated).ssao);
        assert!(!Level::start(Tier::Software).ssao);
    }

    #[test]
    fn slow_frames_pause_occlusion_first_then_lower_the_tier_and_stop_there() {
        let mut g = FrameGovernor::new(Level::start(Tier::Discrete), false);
        let seen = run(&mut g, 40.0, 12.0);
        assert_eq!(
            seen,
            vec![
                Level {
                    tier: Tier::Discrete,
                    ssao: false
                },
                Level {
                    tier: Tier::Integrated,
                    ssao: false
                },
            ],
            "one rung at a time, and a hardware adapter never reaches Software"
        );
    }

    #[test]
    fn fit_scene_frames_the_whole_scene_even_with_a_device_selected() {
        use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Shape};
        let mut scene = crate::scene::Scene::new(PlateFrame {
            width: 600.0,
            height: 800.0,
        });
        scene.push(Item::new(
            ItemId::new(ItemKind::Plate, 1),
            Shape::Box,
            Pose::at(glam::Vec3::new(300.0, 400.0, -3.0)),
            glam::Vec3::new(600.0, 800.0, 3.0),
        ));
        scene.push(Item::new(
            ItemId::new(ItemKind::Device, 2),
            Shape::Box,
            Pose::at(glam::Vec3::new(100.0, 100.0, 7.5)),
            glam::Vec3::new(45.0, 90.0, 60.0),
        ));
        let mut view = View3d::new(1);
        view.last_aspect = 1.5;
        let mut all = view.camera;
        all.fit_between(&scene.bounds(), 1.5, 0.0, 0.0);
        // A pick (it opens the docked Position panel, which refits the view) must not zoom.
        view.state.selection = [ItemId::new(ItemKind::Device, 2)].into_iter().collect();
        view.fit_scene(&scene, 0.0, true);
        assert!(
            (view.camera.distance - all.distance).abs() < 1e-3,
            "{} vs {}",
            view.camera.distance,
            all.distance
        );
        let mut zoomed = View3d::new(2);
        zoomed.last_aspect = 1.5;
        zoomed.state.selection = [ItemId::new(ItemKind::Device, 2)].into_iter().collect();
        zoomed.fit(&scene, 0.0, true);
        assert!(
            zoomed.camera.distance < all.distance,
            "fit still frames the selection"
        );
    }

    #[test]
    fn fast_frames_keep_everything_and_nothing_steps_up() {
        let mut g = FrameGovernor::new(Level::start(Tier::Discrete), false);
        assert!(run(&mut g, 8.0, 10.0).is_empty());
        let mut low = FrameGovernor::new(Level::start(Tier::Integrated), false);
        assert!(run(&mut low, 4.0, 10.0).is_empty());
        assert_eq!(low.tier, Level::start(Tier::Integrated));
        assert_eq!(Level::start(Tier::Integrated).step_down(), None);
    }
}
