//! One still picture of a scene, for export (the PDF's 3D page): rendered
//! offscreen at the size asked for, with the same renderer and lighting the
//! view uses, settled quality (4x MSAA, shadows, occlusion on a discrete GPU).
//! No selection, hover or editing marks: the picture shows the cabinet.
//!
//! The device comes from the running app ([`use_device`], called by the
//! widget's install) or, in a tool without a window, from a headless adapter
//! asked for the first time a picture is made.

use super::{Frame, Mode, Quality, Renderer, Tier, ViewTarget, read_rgba};
use crate::camera::Camera;
use crate::look::Look;
use crate::mesh::MeshLibrary;
use crate::scene::{GroupId, Scene};
use crate::view_state::ViewState;
use std::sync::{Mutex, OnceLock};

/// A finished picture: tightly packed RGBA8 rows, top row first, over an
/// opaque background (every alpha is 255).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureError {
    /// No graphics adapter could be opened.
    NoGpu,
    /// The scene has nothing to draw.
    EmptyScene,
}

impl std::fmt::Display for PictureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PictureError::NoGpu => "no graphics adapter is available",
            PictureError::EmptyScene => "there is nothing in the cabinet to draw",
        })
    }
}

impl std::error::Error for PictureError {}

type Shared = (wgpu::Device, wgpu::Queue, Tier);

static APP_DEVICE: Mutex<Option<Shared>> = Mutex::new(None);
static HEADLESS: OnceLock<Option<Shared>> = OnceLock::new();

/// Hands the picture maker the device the app draws with.
pub fn use_device(device: &wgpu::Device, queue: &wgpu::Queue, tier: Tier) {
    if let Ok(mut guard) = APP_DEVICE.lock() {
        *guard = Some((device.clone(), queue.clone(), tier));
    }
}

fn headless() -> Option<Shared> {
    HEADLESS
        .get_or_init(|| {
            let instance = wgpu::Instance::new(
                wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
            );
            let adapter =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    ..Default::default()
                }))
                .ok()?;
            let tier = Tier::of(&adapter.get_info());
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                    .ok()?;
            Some((device, queue, tier))
        })
        .clone()
}

fn device() -> Option<Shared> {
    APP_DEVICE
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .or_else(headless)
}

/// Whether a graphics adapter can be opened, so a picture can be made.
pub fn available() -> bool {
    device().is_some()
}

/// Renders `scene` seen by `camera` (reframed to `size`'s aspect, keeping its
/// direction and lens) at `size` pixels, lit by `look`. The size is cut to the
/// adapter's largest texture, so read it from the result.
pub fn render(
    scene: &Scene,
    library: &MeshLibrary,
    camera: &Camera,
    look: &Look,
    size: (u32, u32),
) -> Result<Picture, PictureError> {
    render_with_door(scene, library, camera, look, size, None)
}

/// [`render`] with the hinge `door` turned to the angle (radians, see
/// `door::open_angle`) before the camera is fitted, so the open leaf is in
/// the picture whole.
pub fn render_with_door(
    scene: &Scene,
    library: &MeshLibrary,
    camera: &Camera,
    look: &Look,
    size: (u32, u32),
    door: Option<(GroupId, f32)>,
) -> Result<Picture, PictureError> {
    let turned;
    let scene = match door {
        Some((group, angle)) => {
            let mut s = scene.clone();
            s.set_group_angle(group, angle);
            turned = s;
            &turned
        }
        None => scene,
    };
    if scene.bounds().is_empty() {
        return Err(PictureError::EmptyScene);
    }
    let (device, queue, tier) = device().ok_or(PictureError::NoGpu)?;
    let size = (size.0.max(16), size.1.max(16));
    let mut camera = *camera;
    camera.fit(&scene.bounds(), size.0 as f32 / size.1 as f32);
    let mut renderer = Renderer::new(&device);
    let mut target = ViewTarget::new(&renderer, &device);
    let quality = Quality::new(Mode::Settled, tier).with_ssao(tier == Tier::Discrete);
    let state = ViewState::default();
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.render(
        &device,
        &queue,
        &mut encoder,
        &mut target,
        &Frame {
            scene,
            state: &state,
            camera: &camera,
            library,
            look,
            size_px: size,
            quality,
            overlays: &[],
            overlay_revision: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let (width, height) = target.size();
    let mut rgba = read_rgba(&device, &queue, &target);
    // The background is opaque in the view; make that certain for a document.
    for alpha in rgba.iter_mut().skip(3).step_by(4) {
        *alpha = 255;
    }
    Ok(Picture {
        width,
        height,
        rgba,
    })
}
