//! Part of the former single-file `mod.rs`; no behaviour change.

use super::*;

/// Smallest on-screen pitch of finger plus slot, in pixels, at which a duct is
/// drawn with its slots; further out the solid section stands in.
pub(super) const SLOT_MIN_PITCH_PX: f32 = 8.0;
/// From this pitch on, in pixels, every finger gets its outline; between this
/// and the minimum the slots are drawn without outlines, which would shimmer.
pub(super) const SLOT_OUTLINE_PITCH_PX: f32 = 14.0;
/// Slotted duct meshes kept beyond the ones the frame draws.
pub(super) const SLOTTED_MESHES_KEPT: usize = 64;
/// Strength of the key light's shadow on the surfaces it falls on, 0 to 1.
pub(super) const SHADOW_STRENGTH: f32 = 0.85;
/// Size on screen the shadow casters are drawn at (picks a coarse mesh).
pub(super) const SHADOW_LOD_PX: f32 = 64.0;
/// Depth bias of the shadow test, in the map's 0..1 depth.
pub(super) const SHADOW_BIAS: f32 = 0.0015;

/// World to the key light's clip space: an orthographic box over the scene,
/// looking along the light.
pub(super) fn shadow_matrix(bounds: &crate::math::Aabb, toward_light: Vec3) -> Mat4 {
    let c = bounds.center();
    let r = (bounds.size().length() * 0.5).max(1.0);
    let up = if toward_light.y.abs() > 0.95 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let view = Mat4::look_at_rh(c + toward_light * r * 2.0, c, up);
    Mat4::orthographic_rh(-r, r, -r, r, r * 0.5, r * 3.5) * view
}

/// What the shadow map depends on: the scene, which layers are on and the
/// light. Not the camera.
pub(super) fn shadow_key(scene: &Scene, state: &ViewState, light_vp: &Mat4) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (scene.revision, scene.pose_revision).hash(&mut h);
    for g in &scene.groups {
        g.angle.to_bits().hash(&mut h);
    }
    for k in &state.hidden {
        k.hash(&mut h);
    }
    for v in light_vp.to_cols_array() {
        v.to_bits().hash(&mut h);
    }
    h.finish()
}

/// The highlight strength as a byte; translucent shells have none.
/// Surface finish of a kind (shader: 1 plate grain, 2 rail streaks), 0 when
/// the switch is off or the kind has none.
pub(super) fn finish_of(kind: ItemKind, on: bool) -> u8 {
    match (on, kind) {
        (true, ItemKind::Plate) => 1,
        (true, ItemKind::Rail) => 2,
        _ => 0,
    }
}

pub(super) fn spec_byte(strength: f32, translucent: bool, finish: u8) -> [u8; 4] {
    let v = if translucent {
        0.0
    } else {
        strength.clamp(0.0, 1.0)
    };
    // The finish id rides in a normalised byte; the shader scales it back.
    let finish = if translucent { 0 } else { finish };
    [(v * 255.0).round() as u8, finish, 0, 0]
}

pub(super) fn apply(base: Rgb, h: &Highlight) -> (Rgb, Rgb) {
    (mix(base, h.tint, h.tint_amount), h.edge)
}

/// Face and edge colour of an item: kind, maker colour, mark, then the
/// related, hover and selection highlights on top.
pub(super) fn colors(
    id: ItemId,
    tint: Option<Rgb>,
    mark: Mark,
    translucent: bool,
    look: &Look,
    state: &ViewState,
) -> ([u8; 4], [u8; 4]) {
    let style = look.surface(id.kind);
    let mut face = tint.unwrap_or(style.color);
    let mut edge = style.edge;
    let mark = look.mark(mark);
    if let Some(t) = mark.tint {
        face = mix(face, t, mark.tint_amount);
    }
    if let Some(e) = mark.edge {
        edge = e;
    }
    if state.related.contains(&id) {
        (face, edge) = apply(face, &look.related);
    }
    if state.hover == Some(id) {
        (face, edge) = apply(face, &look.hover);
    }
    if state.selection.contains(&id) {
        (face, edge) = apply(face, &look.selection);
    }
    let (alpha, edge_alpha) = if translucent {
        ((style.alpha * 255.0) as u8, 150)
    } else {
        (255, 255)
    };
    (
        [face[0], face[1], face[2], alpha],
        [edge[0], edge[1], edge[2], edge_alpha],
    )
}

/// Copies the image of a target into CPU memory: tightly packed RGBA8 rows,
/// top row first. Blocks until the GPU is done; for tests, examples and
/// screenshots, not for frames.
pub fn read_rgba(device: &wgpu::Device, queue: &wgpu::Queue, target: &ViewTarget) -> Vec<u8> {
    let (w, h) = target.size();
    let padded = (w * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("novo_view3d_readback"),
        size: (padded * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target.color().expect("rendered"),
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let mapped = slice.get_mapped_range().expect("mapped range");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h {
        let start = (row * padded) as usize;
        out.extend_from_slice(&mapped[start..start + (w * 4) as usize]);
    }
    out
}

/// A matrix helper for tests that need the same view-projection as a frame.
pub fn frame_matrix(frame: &Frame<'_>) -> Mat4 {
    let aspect = frame.size_px.0 as f32 / frame.size_px.1.max(1) as f32;
    frame.camera.view_proj(aspect, &frame.scene.bounds())
}
