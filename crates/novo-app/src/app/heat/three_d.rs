//! The Heat layer in the 3D view: a slice plane coloured by temperature, an
//! iso-temperature shell and streamlines, built from the solver result as
//! overlays in the scene frame (see `novo_view3d::overlay`). Pure geometry;
//! `view3d.rs` hands the result to the view when something changed.

use glam::Vec3;
use novo_cfd::CfdSnapshot;
use novo_heatview::cfd::{self, Axis, Plane, Trace};
use novo_heatview::range::Range;
use novo_theme::heat;
use novo_view3d::{Overlay, OverlayLines, OverlayMesh, PlateFrame};

/// What the 3D view shows of the result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Heat3d {
    /// The colour map in use (mirrors `novo_theme::heat::map`, set before each
    /// draw so a change repaints what is cached).
    pub palette: heat::HeatMap,
    pub slice: bool,
    pub axis: Axis,
    /// Position of the slice plane along its axis, 0 to 1.
    pub slice_at: f32,
    pub iso: bool,
    /// Temperature of the shell between ambient (0) and the hottest cell (1).
    pub iso_at: f32,
    pub lines: bool,
    /// Arrows on the slice plane instead of (or besides) streamlines.
    pub arrows: bool,
    /// The mounting plate coloured by the solver's plate sheet temperature.
    pub plate: bool,
    /// The side, top, bottom and rear walls coloured by their inner surface temperature.
    pub walls: bool,
    /// The door coloured by its inner surface temperature.
    pub door: bool,
    /// Opacity of the plate, wall and door maps, 0 to 1.
    pub surface_opacity: f32,
    /// Which surface is drawn, one switch each (see `crate::app::heat::surfaces::FACE_NAMES`): the six walls in
    /// the solver's order (left, right, top, bottom, rear, door), the plate's front, the plate's
    /// rear, the cabinet's rear wall behind the plate (off until asked). Each also needs its
    /// group switch (`plate`, `walls`, `door`).
    pub faces: [bool; 9],
    /// A view the Faces menu asked the camera to go to (taken by the 3D view on the next frame).
    pub look: Option<novo_view3d::ViewPreset>,
    /// Wall and door maps show the outer surface instead of the inner one.
    pub outside: bool,
    /// Wall and door maps use their own scale, fitted to the wall temperatures, so a wall a few
    /// kelvin above the room is not lost on the scale of the hottest device.
    pub wall_scale_fit: bool,
    /// Peel: the wall and door maps between the camera and the inside are left out, so the far
    /// walls and the plate show from any side.
    pub peel: bool,
    /// The walls the camera stands outside of, set from the camera before each draw (not a user
    /// choice): solver face order, left, right, top, bottom, rear, door.
    pub peeled: [bool; 6],
    /// The section plane of the 3D view is on (mirrors the view; the Section switch edits it).
    pub section_on: bool,
    /// The last section plane, kept while Section is off so switching it on again restores it.
    pub last_section: Option<novo_view3d::view_state::Section>,
    /// Colour the device bodies by the air temperature in front of them.
    pub devices: bool,
    /// Pinned labels (tag, temperature, margin) on the hottest devices.
    pub labels: bool,
    /// The whole volume as see-through slices coloured by temperature.
    pub cloud: bool,
    /// Opacity of the cloud, 0 to 1.
    pub cloud_opacity: f32,
    /// How fast the cloud's opacity rises with the air temperature, 0 to 1.
    pub cloud_contrast: f32,
    /// Slices in the cloud: more is smoother and costs more to draw.
    pub cloud_layers: u8,
    /// Which way the cloud is cut, following the camera (not a user choice).
    pub cloud_view: crate::app::heat::cloud::CloudView,
    /// The heat flow data is wanted (any Heat flow mode but Off; set with
    /// [`Heat3d::set_heat_flow`], see `heat_carry`).
    pub carry: bool,
    /// What the Heat flow control draws (see `heat_modes`).
    pub heat_flow: crate::app::heat::modes::HeatFlowMode,
    /// Each device's split of heat into air, plate and radiation, pinned on
    /// the devices.
    pub paths: bool,
    /// The cloud plays with the solved air flow instead of standing still.
    pub cloud_moves: bool,
    /// The temperature scale the person set, °C (from, to); `None` is the
    /// automatic scale, ambient to the hottest cell.
    pub scale: Option<(f64, f64)>,
    /// The Flow control: how the airflow is drawn and how much of it. `lines`
    /// and `arrows` follow it (see [`Heat3d::set_flow`]).
    pub flow: crate::app::heat::flow::FlowView,
    /// The Heat flow lines: how many and how bright (own settings, not the
    /// airflow's).
    pub carry_lines: crate::app::heat::carry::LineView,
}

impl Heat3d {
    /// Sets the Heat flow mode and the switch that asks for its data.
    pub(crate) fn set_heat_flow(&mut self, mode: crate::app::heat::modes::HeatFlowMode) {
        self.heat_flow = mode;
        self.carry = mode.needs_flux();
    }

    /// Sets the Flow mode and the switches that draw it.
    pub(crate) fn set_flow(&mut self, mode: crate::app::heat::flow::FlowMode) {
        use crate::app::heat::flow::FlowMode;
        self.flow.mode = mode;
        self.lines = mode == FlowMode::Streamlines;
        self.arrows = mode == FlowMode::Arrows;
    }
}

impl Default for Heat3d {
    fn default() -> Self {
        Heat3d {
            palette: heat::HeatMap::default(),
            slice: true,
            axis: Axis::Z,
            slice_at: 0.25,
            iso: false,
            iso_at: 0.6,
            lines: false,
            arrows: false,
            plate: true,
            walls: true,
            door: false,
            surface_opacity: SURFACE_OPACITY,
            faces: [true, true, true, true, true, true, true, true, false],
            look: None,
            outside: false,
            wall_scale_fit: true,
            peel: false,
            peeled: [false; 6],
            section_on: false,
            last_section: None,
            devices: false,
            labels: true,
            cloud: false,
            cloud_opacity: 0.7,
            cloud_contrast: crate::app::heat::cloud::CONTRAST,
            cloud_layers: crate::app::heat::cloud::LAYERS as u8,
            cloud_view: crate::app::heat::cloud::CloudView::default(),
            carry: false,
            heat_flow: crate::app::heat::modes::HeatFlowMode::Off,
            paths: false,
            cloud_moves: false,
            scale: None,
            flow: crate::app::heat::flow::FlowView::default(),
            carry_lines: crate::app::heat::carry::LineView::default(),
        }
    }
}

/// Where the solver frame sits in the scene: the plate corner in the solver
/// frame (mm) and the plate height for the y flip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    pub plate_x: f64,
    pub plate_y: f64,
    pub frame: PlateFrame,
}

impl Place {
    pub(in crate::app) fn world(&self, p: [f64; 3]) -> Vec3 {
        self.frame
            .world(p[0] - self.plate_x, p[1] - self.plate_y, p[2])
    }
}

/// Opacity of the slice and of the shell.
const SLICE_ALPHA: u8 = 190;
/// The slice's opacity while the airflow lines are on.
const SLICE_ALPHA_WITH_LINES: u8 = 105;
const SHELL_ALPHA: u8 = 110;
/// A slice cell inside a device body: its colour is the air's ramp colour
/// times this, and its opacity is the air's plus the extra, capped.
const SOLID_DARKEN: f32 = 0.65;
const SOLID_EXTRA_ALPHA: u8 = 90;
const SOLID_MAX_ALPHA: u8 = 235;
/// Most cells across a slice.
const SLICE_CELLS: f64 = 120.0;

/// How far in front of a device face the air is sampled, mm.
const DEVICE_SAMPLE_MM: f32 = 4.0;

/// [`tint_devices`] for the scene on screen. Pulled apart, a device is drawn away from where
/// it sits, so its colour is read on the put-together scene `home`, which has the same items.
pub(crate) fn tint_shown(
    home: Option<&novo_view3d::Scene>,
    shown: &novo_view3d::Scene,
    snap: &CfdSnapshot,
    ambient: f64,
    place: Place,
    scale: Option<(f64, f64)>,
    salt: u64,
) -> novo_view3d::Scene {
    let mut out = tint_devices(shown, snap, ambient, place, scale, salt);
    if let Some(home) = home {
        let there = tint_devices(home, snap, ambient, place, scale, salt);
        for (item, at_home) in out.items.iter_mut().zip(&there.items) {
            item.tint = at_home.tint;
        }
    }
    out
}

/// The scene with every device body coloured by the air temperature at the
/// middle of its front face, on the same scale as the slice. A device the
/// solver frame does not contain keeps its own colour. The revision changes
/// with `salt` (the result id) so the view redraws.
pub(crate) fn tint_devices(
    scene: &novo_view3d::Scene,
    snap: &CfdSnapshot,
    ambient: f64,
    place: Place,
    scale: Option<(f64, f64)>,
    salt: u64,
) -> novo_view3d::Scene {
    let range = range_for(snap, ambient, scale);
    let mut out = scene.clone();
    out.revision = scene
        .revision
        .wrapping_add(salt.wrapping_mul(0x9E37_79B9) | 1);
    if !snap.is_consistent() {
        return out;
    }
    for item in &mut out.items {
        if item.id.kind != novo_view3d::ItemKind::Device {
            continue;
        }
        let front = glam::Vec3::new(0.0, 0.0, item.size.z + DEVICE_SAMPLE_MM);
        let w = scene.world_matrix(item).transform_point3(front);
        // The inverse of `Place::world`.
        let p = [
            f64::from(w.x) + place.plate_x,
            place.plate_y + f64::from(place.frame.height - w.y),
            f64::from(w.z),
        ];
        if !cfd::inside(snap, p) {
            continue;
        }
        let rgb = heat::ramp(range.t(f64::from(cfd::temperature_at(snap, p))));
        item.tint = Some(rgb);
    }
    out
}

/// Temperature scale of a result: ambient to the hottest cell.
pub(crate) fn range(snap: &CfdSnapshot, ambient: f64) -> Range {
    let hi = f64::from(snap.max_temperature_c()).max(ambient + 1.0);
    Range { lo: ambient, hi }
}

/// The scale in use: the person's when it is a usable span (finite, at least
/// 1 K wide), else the automatic one.
pub(crate) fn range_for(snap: &CfdSnapshot, ambient: f64, scale: Option<(f64, f64)>) -> Range {
    match scale {
        Some((lo, hi)) if lo.is_finite() && hi.is_finite() && hi >= lo + 1.0 => Range { lo, hi },
        _ => range(snap, ambient),
    }
}

/// The walls the eye stands outside of, solver face order (left, right, top, bottom, rear, door):
/// their maps would sit between the eye and the inside. `eye` is the camera position in the scene
/// frame. A wall counts only when the eye is clearly beyond it, so a view straight along a wall
/// keeps it.
pub(crate) fn peeled_faces(snap: &CfdSnapshot, place: Place, eye: Vec3) -> [bool; 6] {
    let g = &snap.grid;
    let at = [
        f64::from(eye.x) + place.plate_x,
        place.plate_y + f64::from(place.frame.height - eye.y),
        f64::from(eye.z),
    ];
    let edges = [&g.x_edges_mm, &g.y_edges_mm, &g.z_edges_mm];
    std::array::from_fn(|face| {
        let a = face / 2;
        let (lo, hi) = (edges[a][0], edges[a][edges[a].len() - 1]);
        if face % 2 == 0 {
            at[a] < lo - PEEL_MARGIN_MM
        } else {
            at[a] > hi + PEEL_MARGIN_MM
        }
    })
}

/// How far past a wall the eye must be before its map is peeled, mm.
const PEEL_MARGIN_MM: f64 = 1.0;

/// All overlays for `settings`; empty when the result cannot be sliced.
pub(crate) fn overlays(
    snap: &CfdSnapshot,
    ambient: f64,
    place: Place,
    settings: &Heat3d,
    flow: &Flow,
    scale_top: f32,
) -> Vec<Overlay> {
    if !snap.is_consistent() {
        return Vec::new();
    }
    let range = range_for(snap, ambient, settings.scale);
    let mut out = Vec::new();
    if settings.cloud
        && let Some(m) = crate::app::heat::cloud::mesh(
            snap,
            place,
            range,
            settings.cloud_view,
            settings.cloud_opacity,
            usize::from(settings.cloud_layers),
            settings.cloud_contrast,
        )
    {
        out.push(Overlay::Mesh(m));
    }
    out.extend(
        surface_meshes(snap, place, range, settings)
            .into_iter()
            .map(Overlay::Mesh),
    );
    let speed_map = settings.flow.mode == crate::app::heat::flow::FlowMode::SpeedMap;
    if speed_map
        && let Some(m) = crate::app::heat::flow::speed_map(
            snap,
            place,
            settings.axis,
            settings.slice_at,
            scale_top,
            SLICE_ALPHA,
        )
    {
        out.push(Overlay::Mesh(m));
    }
    if settings.slice
        && !speed_map
        && !settings.heat_flow.draws_map()
        && let Some(m) = slice_mesh_with(
            snap,
            place,
            range,
            settings.axis,
            settings.slice_at,
            if settings.lines {
                SLICE_ALPHA_WITH_LINES
            } else {
                SLICE_ALPHA
            },
        )
    {
        out.push(Overlay::Mesh(m));
    }
    if settings.iso {
        let level = range.lo + f64::from(settings.iso_at.clamp(0.0, 1.0)) * (range.hi - range.lo);
        let m = shell_mesh(snap, place, range, level as f32);
        if !m.indices.is_empty() {
            out.push(Overlay::Mesh(m));
        }
    }
    if settings.lines {
        out.extend(crate::app::heat::flow::stream_overlays(
            flow,
            &settings.flow,
            scale_top,
            2,
        ));
    }
    if settings.arrows {
        let l = crate::app::heat::arrows::arrows(
            snap,
            place,
            settings.axis,
            settings.slice_at,
            &settings.flow,
            scale_top,
        );
        if !l.positions.is_empty() {
            out.push(Overlay::Lines(l));
        }
    }
    out
}

/// Default opacity of the plate, wall and door maps: light enough that the cloud and the devices
/// behind a map still show.
pub(crate) const SURFACE_OPACITY: f32 = 0.45;
/// Range of the opacity slider of those maps.
pub(crate) const SURFACE_OPACITY_RANGE: std::ops::RangeInclusive<f32> = 0.1..=1.0;
/// Draw order of the surface maps: before the cloud (order -1), so the cloud is blended over them
/// and stays visible in front of a map.
const SURFACE_ORDER: i32 = -2;
/// Offset of a surface map from the surface it colours, mm, so the surface's own face does not hide it.
pub(crate) const SURFACE_LIFT_MM: f64 = 0.5;

fn surface_alpha(opacity: f32) -> u8 {
    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The surface maps `settings` asks for: the mounting plate, the walls and the door, each
/// coloured by a temperature the solver result carries (the plate sheet of the solver; the wall
/// and door inner surfaces derived from the solver's air next to them and the wall stack).
/// Surfaces the result has no temperature for draw nothing.
pub(crate) fn surface_meshes(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    settings: &Heat3d,
) -> Vec<OverlayMesh> {
    let alpha = surface_alpha(settings.surface_opacity);
    let mut out = Vec::new();
    if settings.plate && (settings.faces[6] || settings.faces[7]) {
        out.extend(plate_mesh(
            snap,
            place,
            range,
            alpha,
            [settings.faces[6], settings.faces[7]],
        ));
    }
    let wall_range = crate::app::heat::surfaces::wall_range(snap, settings).unwrap_or(range);
    if let Some(walls) = crate::app::heat::surfaces::wall_fields(snap, settings.outside) {
        for (face, field) in walls.iter().enumerate() {
            let wanted = settings.faces[face]
                && if face == 5 {
                    settings.door
                } else {
                    settings.walls
                };
            if wanted && !(settings.peel && settings.peeled[face]) {
                out.extend(wall_mesh(
                    snap,
                    place,
                    if settings.wall_scale_fit {
                        wall_range
                    } else {
                        range
                    },
                    face,
                    field,
                    alpha,
                    settings.outside,
                ));
            }
        }
    }
    if crate::app::heat::surfaces::plate_wall_on(settings)
        && let Some((wall, field)) =
            crate::app::heat::surfaces::plate_wall_field(snap, settings.outside)
    {
        let r = if settings.wall_scale_fit {
            wall_range
        } else {
            range
        };
        out.extend(plate_wall_mesh(
            snap,
            place,
            r,
            alpha,
            plate_wall_plane(snap, wall, settings.outside),
            field,
        ));
    }
    out
}

/// Where the cabinet's rear wall lies along z behind the plate, mm in the solver frame: its inner
/// surface at the plate's setback (never in front of the plate's rear face), the outer surface
/// a hair behind it.
pub(crate) fn plate_wall_plane(
    snap: &CfdSnapshot,
    wall: &novo_thermal::cfd_result::PlateWall,
    outside: bool,
) -> f64 {
    let z0 = snap.grid.z_edges_mm.first().copied().unwrap_or(0.0);
    let inner =
        (z0 - wall.setback_mm).min(-novo_view3d::build::PLATE_THICKNESS_MM) - 2.0 * SURFACE_LIFT_MM;
    if outside {
        inner - OUTSIDE_LIFT_MM
    } else {
        inner
    }
}

/// The rear wall behind the plate as a colour map over the plate's columns (`i + nx * j`).
pub(crate) fn plate_wall_mesh(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    alpha: u8,
    z: f64,
    field: &[f32],
) -> Option<OverlayMesh> {
    let g = &snap.grid;
    if field.len() != g.nx * g.ny {
        return None;
    }
    let mut m = OverlayMesh {
        translucent: true,
        order: SURFACE_ORDER,
        ..Default::default()
    };
    for j in 0..g.ny {
        for i in 0..g.nx {
            let t = field[i + g.nx * j];
            if !t.is_finite() {
                continue;
            }
            let rgb = heat::ramp(range.t(f64::from(t)));
            let (x0, x1) = (g.x_edges_mm[i], g.x_edges_mm[i + 1]);
            let (y0, y1) = (g.y_edges_mm[j], g.y_edges_mm[j + 1]);
            quad(
                &mut m,
                [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]].map(|p| place.world(p)),
                [rgb[0], rgb[1], rgb[2], alpha],
            );
        }
    }
    (!m.indices.is_empty()).then_some(m)
}

/// The mounting plate as a colour map: the solver's own plate sheet temperature of every rear
/// column (`i + nx * j`). Drawn on both faces of the plate, so it shows from the front and from
/// behind. Columns without a plate and results without a plate sheet draw nothing.
pub(crate) fn plate_mesh(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    alpha: u8,
    sides: [bool; 2],
) -> Option<OverlayMesh> {
    let field = snap.plate_field_c.as_ref()?;
    let g = &snap.grid;
    if field.len() != g.nx * g.ny {
        return None;
    }
    let front = g.z_edges_mm.first().copied()? + SURFACE_LIFT_MM;
    // The plate's rear face, behind the plate body of the scene.
    let rear = -novo_view3d::build::PLATE_THICKNESS_MM - SURFACE_LIFT_MM;
    let mut m = OverlayMesh {
        translucent: true,
        order: SURFACE_ORDER,
        ..Default::default()
    };
    for j in 0..g.ny {
        for i in 0..g.nx {
            let t = field[i + g.nx * j];
            if !t.is_finite() {
                continue;
            }
            let rgb = heat::ramp(range.t(f64::from(t)));
            let (x0, x1) = (g.x_edges_mm[i], g.x_edges_mm[i + 1]);
            let (y0, y1) = (g.y_edges_mm[j], g.y_edges_mm[j + 1]);
            for z in [front, rear]
                .into_iter()
                .zip(sides)
                .filter_map(|(z, on)| on.then_some(z))
            {
                quad(
                    &mut m,
                    [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]].map(|p| place.world(p)),
                    [rgb[0], rgb[1], rgb[2], alpha],
                );
            }
        }
    }
    (!m.indices.is_empty()).then_some(m)
}

/// One wall (`face` in the solver's order) as a colour map of its inner surface temperature,
/// drawn a hair inside the cabinet. Double sided like every overlay.
pub(crate) fn wall_mesh(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    face: usize,
    field: &[f32],
    alpha: u8,
    outside: bool,
) -> Option<OverlayMesh> {
    let g = &snap.grid;
    let edges = [&g.x_edges_mm, &g.y_edges_mm, &g.z_edges_mm];
    let a = face / 2;
    let (b, c) = match a {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let (nb, nc) = (edges[b].len() - 1, edges[c].len() - 1);
    if field.len() != nb * nc {
        return None;
    }
    let at = wall_plane(snap, face, outside);
    let mut m = OverlayMesh {
        translucent: true,
        order: SURFACE_ORDER,
        ..Default::default()
    };
    for kc in 0..nc {
        for jb in 0..nb {
            let t = field[jb + nb * kc];
            if !t.is_finite() {
                continue;
            }
            let rgb = heat::ramp(range.t(f64::from(t)));
            let (b0, b1) = (edges[b][jb], edges[b][jb + 1]);
            let (c0, c1) = (edges[c][kc], edges[c][kc + 1]);
            let corner = |pb: f64, pc: f64| {
                let mut p = [0.0; 3];
                p[a] = at;
                p[b] = pb;
                p[c] = pc;
                place.world(p)
            };
            quad(
                &mut m,
                [
                    corner(b0, c0),
                    corner(b1, c0),
                    corner(b1, c1),
                    corner(b0, c1),
                ],
                [rgb[0], rgb[1], rgb[2], alpha],
            );
        }
    }
    (!m.indices.is_empty()).then_some(m)
}

/// Where the map of wall `face` lies along its axis, mm in the solver frame: a hair inside the
/// cabinet for the inner surface, a hair outside the interior box for the outer one.
pub(crate) fn wall_plane(snap: &CfdSnapshot, face: usize, outside: bool) -> f64 {
    let g = &snap.grid;
    let edges = [&g.x_edges_mm, &g.y_edges_mm, &g.z_edges_mm];
    let (a, upper) = (face / 2, face % 2 == 1);
    let lift = if outside {
        -OUTSIDE_LIFT_MM
    } else {
        SURFACE_LIFT_MM
    };
    if upper {
        edges[a][edges[a].len() - 1] - lift
    } else {
        edges[a][0] + lift
    }
}

/// How far outside the interior box the outer surface maps are drawn, mm: about a wall thickness.
const OUTSIDE_LIFT_MM: f64 = 2.0;

fn quad(m: &mut OverlayMesh, corners: [Vec3; 4], color: [u8; 4]) {
    let base = m.positions.len() as u32;
    for p in corners {
        m.positions.push(p);
        m.colors.push(color);
    }
    m.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// The cell edges of the result along `axis`, mm.
pub(crate) fn slice_edges(snap: &CfdSnapshot, axis: Axis) -> &[f64] {
    match axis {
        Axis::X => &snap.grid.x_edges_mm,
        Axis::Y => &snap.grid.y_edges_mm,
        Axis::Z => &snap.grid.z_edges_mm,
    }
}

/// The centre of the cell next to the one holding `mm` (`dir` is 1 or -1),
/// on a grid that may be graded; at either end it stays on the last cell.
pub(crate) fn step_cell(edges: &[f64], mm: f64, dir: i32) -> f64 {
    let n = edges.len().saturating_sub(1).max(1);
    let here = edges.windows(2).position(|w| mm < w[1]).unwrap_or(n - 1);
    let to = (here as i64 + i64::from(dir.signum())).clamp(0, n as i64 - 1) as usize;
    0.5 * (edges[to] + edges[to + 1])
}

fn extent(snap: &CfdSnapshot, axis: Axis) -> (f64, f64) {
    let e = match axis {
        Axis::X => &snap.grid.x_edges_mm,
        Axis::Y => &snap.grid.y_edges_mm,
        Axis::Z => &snap.grid.z_edges_mm,
    };
    (e[0], e[e.len() - 1])
}

/// Where the plane at `at` (0 to 1 along `axis`) sits in the solver frame, mm.
pub(crate) fn slice_offset(snap: &CfdSnapshot, axis: Axis, at: f32) -> f64 {
    let (lo, hi) = extent(snap, axis);
    lo + f64::from(at.clamp(0.0, 1.0)) * (hi - lo)
}

/// The plane at `at` (0 to 1 along `axis`) as coloured quads. Cells inside a
/// solid (a device the plane cuts through) are drawn too, at the solid's own
/// temperature, darker and more opaque than the air, so no hole is left where
/// a device stands and the cut face reads as a body, not as air.
#[cfg(test)]
pub(crate) fn slice_mesh(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    axis: Axis,
    at: f32,
) -> Option<OverlayMesh> {
    slice_mesh_with(snap, place, range, axis, at, SLICE_ALPHA)
}

/// [`slice_mesh`] with its own opacity: lighter while the airflow lines are
/// on, so the devices and the lines show through it.
pub(crate) fn slice_mesh_with(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    axis: Axis,
    at: f32,
    alpha: u8,
) -> Option<OverlayMesh> {
    let offset = slice_offset(snap, axis, at);
    let window = cfd::whole_window(snap, axis);
    let cell = (window.w.max(window.h) / SLICE_CELLS).max(4.0);
    let s = cfd::slice(
        snap,
        Plane {
            axis,
            offset_mm: offset,
        },
        window,
        cell,
    )?;
    let g = s.temperature.grid;
    let point = |u: f64, v: f64| match axis {
        Axis::Z => [u, v, offset],
        Axis::X => [offset, v, u],
        Axis::Y => [u, offset, v],
    };
    let mut m = OverlayMesh {
        translucent: true,
        order: 0,
        ..Default::default()
    };
    for r in 0..g.rows {
        for c in 0..g.cols {
            let rgb = heat::ramp(range.t(f64::from(s.temperature.values[r * g.cols + c])));
            let colour = if s.solid[r * g.cols + c] {
                let dark = |v: u8| (f32::from(v) * SOLID_DARKEN) as u8;
                [
                    dark(rgb[0]),
                    dark(rgb[1]),
                    dark(rgb[2]),
                    alpha.saturating_add(SOLID_EXTRA_ALPHA).min(SOLID_MAX_ALPHA),
                ]
            } else {
                [rgb[0], rgb[1], rgb[2], alpha]
            };
            let (u0, v0) = (
                window.u0 + c as f64 * g.cell_w,
                window.v0 + r as f64 * g.cell_h,
            );
            let (u1, v1) = (u0 + g.cell_w, v0 + g.cell_h);
            let base = m.positions.len() as u32;
            for (u, v) in [(u0, v0), (u1, v0), (u1, v1), (u0, v1)] {
                m.positions.push(place.world(point(u, v)));
                m.colors.push(colour);
            }
            m.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    (!m.indices.is_empty()).then_some(m)
}

/// The surface at `level` degrees as a translucent shell in the ramp colour
/// of that temperature.
pub(crate) fn shell_mesh(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    level: f32,
) -> OverlayMesh {
    let rgb = heat::ramp(range.t(f64::from(level)));
    let mut m = OverlayMesh {
        translucent: true,
        order: 1,
        ..Default::default()
    };
    for tri in cfd::iso_surface(snap, level) {
        for p in tri {
            m.indices.push(m.positions.len() as u32);
            m.positions
                .push(place.world([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]));
            m.colors.push([rgb[0], rgb[1], rgb[2], SHELL_ALPHA]);
        }
    }
    m
}

/// One traced line in the scene frame with the air speed at each point.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FlowLine {
    pub points: Vec<Vec3>,
    pub speed: Vec<f32>,
    /// Distance from the start to each point, mm.
    pub along: Vec<f32>,
}

/// The streamlines of a result, traced once and drawn as lines and tracers.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Flow {
    pub lines: Vec<FlowLine>,
    /// Fastest air on any line, m/s.
    pub top: f32,
}

/// Traces streamlines from a lattice of seeds in front of the devices.
#[cfg(test)]
pub(crate) fn flow(snap: &CfdSnapshot, place: Place) -> Flow {
    flow_from(snap, place, &[])
}

/// As [`flow`], with more seeds in the solver frame, mm: the air coming in at
/// the openings, so it can be followed from the vent through the cabinet.
pub(crate) fn flow_from(snap: &CfdSnapshot, place: Place, extra: &[[f64; 3]]) -> Flow {
    const SEEDS: usize = 5;
    if !snap.is_consistent() {
        return Flow::default();
    }
    let (x0, x1) = extent(snap, Axis::X);
    let (y0, y1) = extent(snap, Axis::Y);
    let z = cfd::front_plane_z(snap);
    let mut seeds = Vec::new();
    for j in 0..SEEDS {
        for i in 0..SEEDS {
            let f = |k: usize| (k as f64 + 0.5) / SEEDS as f64;
            seeds.push([x0 + f(i) * (x1 - x0), y0 + f(j) * (y1 - y0), z]);
        }
    }
    seeds.extend(extra.iter().copied().filter(|p| cfd::inside(snap, *p)));
    let mut out = Flow::default();
    for line in cfd::streamlines(snap, &seeds, Trace::default()) {
        if line.len() < 2 {
            continue;
        }
        let points: Vec<Vec3> = line.iter().map(|p| place.world(*p)).collect();
        let speed: Vec<f32> = line
            .iter()
            .map(|p| {
                let v = cfd::velocity_at(snap, *p);
                v[0].hypot(v[1]).hypot(v[2])
            })
            .collect();
        let mut along = vec![0.0_f32];
        for w in points.windows(2) {
            along.push(along[along.len() - 1] + w[0].distance(w[1]));
        }
        out.top = out.top.max(speed.iter().copied().fold(0.0, f32::max));
        out.lines.push(FlowLine {
            points,
            speed,
            along,
        });
    }
    out
}

/// The colour of air at `t` (0 to 1) of the fastest air, on the map in use
/// (`novo_theme::heat::HeatMap::speed`): always clear of the temperature scale
/// so the two never read as one scale.
pub(crate) fn speed_rgb(t: f32) -> [u8; 3] {
    heat::speed(t)
}

/// Distance between arrowheads on a line, mm, and the size of one.
#[cfg(test)]
const ARROW_EVERY_MM: f32 = 130.0;
#[cfg(test)]
const ARROW_LEN_MM: f32 = 15.0;
/// Air slower than this share of the fastest gets no arrowheads.
#[cfg(test)]
const ARROW_MIN_SHARE: f32 = 0.04;

/// The streamlines as polylines coloured by air speed, with an arrowhead
/// every so often showing the way the air goes.
#[cfg(test)]
pub(crate) fn stream_lines(flow: &Flow) -> OverlayLines {
    let top = flow.top.max(1e-9);
    let mut out = OverlayLines {
        width_px: 2.3,
        order: 2,
        ..Default::default()
    };
    let colour = |v: f32| {
        let c = speed_rgb(v / top);
        [
            c[0],
            c[1],
            c[2],
            (150.0 + 105.0 * v / top).clamp(150.0, 255.0) as u8,
        ]
    };
    // The lines first, then the arrowheads: one polyline each.
    let mut heads: Vec<([Vec3; 3], [u8; 4])> = Vec::new();
    for line in &flow.lines {
        out.starts.push(out.positions.len() as u32);
        for (p, v) in line.points.iter().zip(&line.speed) {
            out.positions.push(*p);
            out.colors.push(colour(*v));
        }
        let len = line.along.last().copied().unwrap_or(0.0);
        let mut s = 0.5 * ARROW_EVERY_MM;
        while s < len {
            let (a, b) = (at(line, (s - 3.0).max(0.0)), at(line, (s + 3.0).min(len)));
            let v = line.speed[line
                .along
                .partition_point(|x| *x <= s)
                .min(line.speed.len() - 1)];
            let dir = (b - a).normalize_or_zero();
            if dir != Vec3::ZERO && v >= ARROW_MIN_SHARE * top {
                let tip = at(line, s);
                let up = if dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
                let side = dir.cross(up).normalize_or_zero() * (0.45 * ARROW_LEN_MM);
                let back = -dir * ARROW_LEN_MM;
                heads.push(([tip + back + side, tip, tip + back - side], colour(v)));
            }
            s += ARROW_EVERY_MM;
        }
    }
    for (points, c) in heads {
        out.starts.push(out.positions.len() as u32);
        for p in points {
            out.positions.push(p);
            out.colors.push(c);
        }
    }
    out
}

/// Streamlines coloured `rgb` with the line width in pixels and the opacity of
/// the weakest part of a line (0 to 255; the strongest is always 255).
pub(crate) fn stream_lines_styled(
    flow: &Flow,
    rgb: [u8; 3],
    order: i32,
    width_px: f32,
    floor: f32,
) -> OverlayLines {
    let top = flow.top.max(1e-9);
    let floor = floor.clamp(0.0, 255.0);
    let mut out = OverlayLines {
        width_px,
        order,
        ..Default::default()
    };
    for line in &flow.lines {
        out.starts.push(out.positions.len() as u32);
        for (p, v) in line.points.iter().zip(&line.speed) {
            let a = (floor + (255.0 - floor) * v / top).clamp(floor, 255.0) as u8;
            out.positions.push(*p);
            out.colors.push([rgb[0], rgb[1], rgb[2], a]);
        }
    }
    out
}

/// Particles per line and the share of a line a tracer's tail covers.
const TRACERS_PER_LINE: usize = 3;
const TAIL_SHARE: f32 = 0.12;
/// Longest tail, mm.
const TAIL_MAX_MM: f32 = 40.0;

/// Where on a line (0 to 1) a particle is at `time` seconds: faster lines
/// cycle faster, particles of one line are spread evenly.
fn tracer_phase(line: &FlowLine, top: f32, time: f64, k: usize) -> f32 {
    let mean = line.speed.iter().sum::<f32>() / line.speed.len() as f32;
    let rate = 0.12 + 0.4 * (mean / top.max(1e-9));
    ((time * f64::from(rate)) as f32 + k as f32 / TRACERS_PER_LINE as f32).rem_euclid(1.0)
}

/// The point at distance `s` along the line.
fn at(line: &FlowLine, s: f32) -> Vec3 {
    let i = line
        .along
        .partition_point(|a| *a <= s)
        .clamp(1, line.points.len() - 1);
    let (a, b) = (line.along[i - 1], line.along[i]);
    let t = if b > a {
        ((s - a) / (b - a)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    line.points[i - 1].lerp(line.points[i], t)
}

/// Bright dashes moving downwind along the streamlines at `time` seconds.
pub(crate) fn tracers(flow: &Flow, time: f64) -> OverlayLines {
    tracers_in(flow, time, [235, 250, 255], 3)
}

/// Dashes in `rgb` moving along the lines of `flow`.
pub(crate) fn tracers_in(flow: &Flow, time: f64, rgb: [u8; 3], order: i32) -> OverlayLines {
    tracers_styled(flow, time, rgb, order, 3.6)
}

/// As [`tracers_in`], with the dash width in pixels.
pub(crate) fn tracers_styled(
    flow: &Flow,
    time: f64,
    rgb: [u8; 3],
    order: i32,
    width_px: f32,
) -> OverlayLines {
    let mut out = OverlayLines {
        width_px,
        order,
        ..Default::default()
    };
    for line in &flow.lines {
        let len = line.along.last().copied().unwrap_or(0.0);
        if len <= 0.0 {
            continue;
        }
        let tail = (len * TAIL_SHARE).min(TAIL_MAX_MM);
        for k in 0..TRACERS_PER_LINE {
            let head = tracer_phase(line, flow.top, time, k) * len;
            let from = (head - tail).max(0.0);
            out.starts.push(out.positions.len() as u32);
            let mut pts = vec![at(line, from)];
            pts.extend(
                line.points
                    .iter()
                    .zip(&line.along)
                    .filter(|(_, a)| **a > from && **a < head)
                    .map(|(p, _)| *p),
            );
            pts.push(at(line, head));
            let n = pts.len();
            for (i, p) in pts.into_iter().enumerate() {
                // Fades towards the tail.
                let a = (255.0 * (i + 1) as f32 / n as f32) as u8;
                out.positions.push(p);
                out.colors.push([rgb[0], rgb[1], rgb[2], a]);
            }
        }
    }
    out
}
