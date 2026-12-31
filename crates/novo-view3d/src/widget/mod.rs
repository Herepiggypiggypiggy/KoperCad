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
    /// The current left drag is a finger's and turns the view.
    finger_orbit: bool,
    /// The camera is in an axis view entered from the cube: the first orbit
    /// returns to perspective.
    auto_ortho: bool,
    needs_fit: bool,
    /// Mouse-wheel zoom points not yet applied (spread over frames).
    wheel_pending: f32,
    last_activity: f64,
    marquee_from: Option<Pos2>,
    /// Two fingers touched the view and some finger is still down.
    two_fingers: bool,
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
            finger_orbit: false,
            auto_ortho: false,
            needs_fit: true,
            wheel_pending: 0.0,
            last_activity: f64::NEG_INFINITY,
            marquee_from: None,
            two_fingers: false,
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
}

pub use gpu::*;
pub use stats::*;
pub use types::*;

use helpers::*;

mod camera;
mod door;
mod gpu;
mod helpers;
mod paint;
mod quality;
mod show;
mod stats;
mod types;

#[cfg(test)]
mod chip_tests;
#[cfg(test)]
mod cost_tests;
#[cfg(test)]
mod frame_key_tests;
#[cfg(test)]
mod framing_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod level_tests;
#[cfg(test)]
mod stats_tests;
#[cfg(test)]
mod touch_tests;
#[cfg(test)]
mod wheel_tests;
