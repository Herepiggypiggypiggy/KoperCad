//! Part of the former single-file `widget.rs`; no behaviour change.

use super::*;

/// Writes `name` on a cube face: the glyph mesh of the text is mapped onto the
/// face's right and up vectors, so it is foreshortened and turned with it.
pub(super) fn paint_face_label(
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
pub(super) fn split_wheel(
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

/// What this frame pans, zooms and points at, given two fingers on the view
/// (`pinch`): their movement pans, their spread zooms about their centre.
/// Fingers elsewhere on the screen (`fingers` without a `pinch`) must not zoom
/// this view, though egui folds their pinch into the zoom delta.
pub(super) fn two_fingers(
    pinch: Option<&egui::MultiTouchInfo>,
    fingers: bool,
    (pan, zoom, pointer): (Vec2, f32, Option<Pos2>),
) -> (Vec2, f32, Option<Pos2>) {
    match pinch {
        Some(t) => (pan + t.translation_delta, t.zoom_delta, Some(t.center_pos)),
        None if fingers => (pan, 1.0, pointer),
        None => (pan, zoom, pointer),
    }
}

/// Adds this frame's wheel points to what is pending and returns the share to
/// apply now: a notch eases in over a handful of frames instead of jumping.
pub(super) fn smooth_wheel(pending: &mut f32, add: f32, dt: f32) -> f32 {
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
pub(super) fn frame_key(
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
