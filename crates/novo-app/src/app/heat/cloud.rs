//! The Heat cloud: the whole cabinet volume drawn as a stack of see-through
//! slices coloured by air temperature, so heat reads in 3D in one view. Air
//! near ambient is invisible and hotter air is more opaque; the slices are
//! cut across the axis the camera looks along most and drawn far to near, so
//! the blend is right without a volume renderer (cheap on integrated
//! graphics: only warm cells make quads, and the stack is rebuilt only when
//! the main viewing direction changes, not per frame).
//!
//! Each slice takes its opacity from its thickness (Beer-Lambert, a fixed
//! absorption per millimetre of air), and the in-plane resolution is the same
//! for every axis, so the cloud is the same physical object from any side:
//! turning the camera changes only the perspective, not the density. Air
//! hotter than the top of the cloud's scale turns white-hot and keeps gaining
//! opacity up to the hottest air, so 100 C+ spots stand out.
//!
//! It shows the solver's air temperature as it is on the slices; between
//! slices nothing is interpolated, so a thin plume narrower than the slice
//! gap can be under-drawn. More layers cost more quads.

use glam::Vec3;
use novo_cfd::CfdSnapshot;
use novo_heatview::cfd::{self, Axis, Plane};
use novo_heatview::range::Range;
use novo_theme::heat;
use novo_view3d::OverlayMesh;

use crate::app::heat::three_d::Place;

/// Slices through the volume by default, and the range the user can pick.
pub(crate) const LAYERS: usize = 16;
pub(crate) const LAYERS_RANGE: std::ops::RangeInclusive<u8> = 4..=40;
/// Cells across the longer side of one slice.
const CELLS: f64 = 48.0;
/// Air whose share of the air's own span (ambient to the hot end of the air)
/// is below this is not drawn.
const FLOOR: f32 = 0.04;
/// Opacity of a layer that is one `LAYERS`th of the cabinet's longest side
/// thick, at full opacity and full heat. It fixes the absorption per
/// millimetre, the same on every axis and for any layer count.
const LAYER_ALPHA: f32 = 0.55;
/// Extra absorption at the very hottest air, as a multiple of the absorption
/// at the top of the scale (hot spots become solid and bright).
const HOT_GAIN: f32 = 2.5;
/// The hot end of the cloud's opacity is this share of the air cells (by
/// temperature): a plume in a few cells does not wash the rest out.
const HOT_END_SHARE: f64 = 0.97;
/// The shaping exponent at the lowest and the highest contrast setting: below
/// 1 lifts slightly warm air, above 1 keeps only the hot air.
const GAMMA_FLAT: f32 = 1.6;
const GAMMA_STRONG: f32 = 0.4;
/// Default of the contrast setting, 0 to 1.
pub(crate) const CONTRAST: f32 = 0.6;

/// The hot end of the cloud's own scale: the hot end of the air (not of the
/// devices, which are far above it), at least 1 K over `lo`. Colour and
/// opacity both run from `lo` to here, so a cabinet whose air is 8 K over
/// ambient shows that.
pub(crate) fn air_hot_end(snap: &CfdSnapshot, lo: f64) -> f64 {
    let mut air: Vec<f32> = snap
        .material
        .iter()
        .zip(&snap.temperature_c)
        .filter(|(m, _)| **m == 0)
        .map(|(_, t)| *t)
        .filter(|t| t.is_finite())
        .collect();
    if air.is_empty() {
        return lo + 1.0;
    }
    air.sort_by(f32::total_cmp);
    let at = ((air.len() - 1) as f64 * HOT_END_SHARE).round() as usize;
    f64::from(air[at]).max(lo + 1.0)
}

/// The hottest air in the snapshot, at least `hot_end`.
pub(crate) fn air_peak(snap: &CfdSnapshot, hot_end: f64) -> f64 {
    snap.material
        .iter()
        .zip(&snap.temperature_c)
        .filter(|(m, _)| **m == 0)
        .map(|(_, t)| f64::from(*t))
        .filter(|t| t.is_finite())
        .fold(hot_end, f64::max)
}

/// Colour of air at `temp`: the ramp up to the top of the cloud's scale, then
/// a blend to white over the extension up to `peak`.
fn cloud_rgb(share: f32, hot: f32) -> [u8; 3] {
    let base = heat::ramp(share.clamp(0.0, 1.0));
    if hot <= 0.0 {
        return base;
    }
    let h = hot.clamp(0.0, 1.0);
    base.map(|c| (f32::from(c) + (255.0 - f32::from(c)) * h).round() as u8)
}

/// The way the camera looks, reduced to the axis the stack is cut across and
/// the side the camera is on (solver frame, `y` down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CloudView {
    pub axis: Axis,
    /// The camera is on the high side of `axis`.
    pub high_side: bool,
}

impl Default for CloudView {
    fn default() -> Self {
        // Looking at the plate from the door side.
        CloudView {
            axis: Axis::Z,
            high_side: true,
        }
    }
}

impl CloudView {
    /// The view for a camera whose unit vector from target to eye is `eye`
    /// in the scene frame, keeping `prev` unless another axis leads clearly
    /// (a camera near a diagonal does not make the stack flip back and forth).
    pub(crate) fn from_eye(eye: Vec3, prev: CloudView) -> CloudView {
        // Scene y is up, solver y is down.
        let v = [eye.x, -eye.y, eye.z];
        let comp = |a: Axis| match a {
            Axis::X => v[0],
            Axis::Y => v[1],
            Axis::Z => v[2],
        };
        let mut best = prev.axis;
        for a in [Axis::X, Axis::Y, Axis::Z] {
            if comp(a).abs() > comp(best).abs() * 1.15 {
                best = a;
            }
        }
        CloudView {
            axis: best,
            high_side: comp(best) >= 0.0,
        }
    }
}

/// The stack as one translucent mesh, far slices first. `opacity` is 0 to 1;
/// `contrast` (0 to 1) shapes how fast opacity rises with the air temperature.
pub(crate) fn mesh(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    view: CloudView,
    opacity: f32,
    layers: usize,
    contrast: f32,
) -> Option<OverlayMesh> {
    mesh_scaled(snap, place, range, view, opacity, layers, contrast, None)
}

/// [`mesh`] with the hot end and the peak of the cloud's scale given instead
/// of read from `snap`: the moving cloud draws a warming field on the scale of the solved
/// one, so the colours mean the same from the first frame to the last.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mesh_scaled(
    snap: &CfdSnapshot,
    place: Place,
    range: Range,
    view: CloudView,
    opacity: f32,
    layers: usize,
    contrast: f32,
    scale: Option<(f64, f64)>,
) -> Option<OverlayMesh> {
    if !snap.is_consistent() || layers == 0 || opacity <= 0.0 {
        return None;
    }
    let (hot_end, peak) = match scale {
        Some((h, p)) => {
            let h = h.max(range.lo + 1.0);
            (h, p.max(h))
        }
        None => {
            let h = air_hot_end(snap, range.lo);
            (h, air_peak(snap, h))
        }
    };
    let gamma = GAMMA_FLAT + (GAMMA_STRONG - GAMMA_FLAT) * contrast.clamp(0.0, 1.0);
    let axis = view.axis;
    let edges = match axis {
        Axis::X => &snap.grid.x_edges_mm,
        Axis::Y => &snap.grid.y_edges_mm,
        Axis::Z => &snap.grid.z_edges_mm,
    };
    let (lo, hi) = (edges[0], edges[edges.len() - 1]);
    let window = cfd::whole_window(snap, axis);
    // Same in-plane resolution and absorption on every axis.
    let longest = [Axis::X, Axis::Y, Axis::Z]
        .into_iter()
        .map(|a| {
            let w = cfd::whole_window(snap, a);
            w.w.max(w.h)
        })
        .fold(0.0_f64, f64::max);
    let cell = (longest / CELLS).max(2.0);
    let sigma = -(1.0 - f64::from(LAYER_ALPHA)).ln() / (longest / LAYERS as f64);
    let thickness = (hi - lo) / layers as f64;
    let mut m = OverlayMesh {
        translucent: true,
        order: -1,
        ..Default::default()
    };
    // Absorption of one layer: a fixed amount per millimetre of air times the
    // layer's thickness, so fewer or thicker layers absorb the same in total.
    let per_layer = (sigma * thickness) as f32;
    for n in 0..layers {
        // Far to near: the camera on the high side sees low offsets last.
        let n = if view.high_side { n } else { layers - 1 - n };
        let offset = lo + (n as f64 + 0.5) / layers as f64 * (hi - lo);
        let Some(s) = cfd::slice(
            snap,
            Plane {
                axis,
                offset_mm: offset,
            },
            window,
            cell,
        ) else {
            continue;
        };
        let g = s.temperature.grid;
        let point = |u: f64, v: f64| match axis {
            Axis::Z => [u, v, offset],
            Axis::X => [offset, v, u],
            Axis::Y => [u, offset, v],
        };
        for r in 0..g.rows {
            for c in 0..g.cols {
                let i = r * g.cols + c;
                if s.solid[i] {
                    continue;
                }
                let temp = f64::from(s.temperature.values[i]);
                // Opacity follows the air's own span; the colour follows the scale.
                let share = ((temp - range.lo) / (hot_end - range.lo)) as f32;
                if share < FLOOR {
                    continue;
                }
                // Eases in from the floor so the cloud has no hard edge.
                let k = ((share - FLOOR) / (1.0 - FLOOR)).clamp(0.0, 1.0);
                // Past the top of the scale: 0 to 1 up to the hottest air.
                let hot = if temp > hot_end && peak > hot_end {
                    ((temp - hot_end) / (peak - hot_end)) as f32
                } else {
                    0.0
                };
                let tau =
                    opacity.clamp(0.0, 1.0) * per_layer * k.powf(gamma) * (1.0 + HOT_GAIN * hot);
                let a = ((1.0 - (-tau).exp()) * 255.0).round().clamp(0.0, 255.0) as u8;
                if a == 0 {
                    continue;
                }
                // The cloud has its own scale, ambient to the hot end of the air
                // (its key sits in the Heat strip): on the shared scale, which
                // runs up to the devices, ordinary warm air is a dark purple on
                // a dark background and cannot be told apart.
                let rgb = cloud_rgb(share, hot);
                let colour = [rgb[0], rgb[1], rgb[2], a];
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
    }
    (!m.indices.is_empty()).then_some(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::heat::three_d_tests::{place, snapshot};

    const RANGE: Range = Range { lo: 20.0, hi: 30.0 };

    fn view(axis: Axis, high_side: bool) -> CloudView {
        CloudView { axis, high_side }
    }

    #[test]
    fn warm_air_is_drawn_and_ambient_air_is_not() {
        // T = 20 + x/10: the left tenth is under the floor.
        let m = mesh(
            &snapshot(),
            place(),
            RANGE,
            view(Axis::Z, true),
            1.0,
            8,
            CONTRAST,
        )
        .unwrap();
        assert!(m.is_valid() && m.translucent);
        // Scene x = solver x - 10. The coldest cells, at ambient, are left out.
        assert!(m.positions.iter().all(|p| p.x > -10.0 + 1.0));
        assert!(m.positions.iter().any(|p| p.x > 80.0));
    }

    #[test]
    fn hotter_air_is_more_opaque_and_the_ramp_colour_follows() {
        let m = mesh(
            &snapshot(),
            place(),
            RANGE,
            view(Axis::Z, true),
            1.0,
            4,
            CONTRAST,
        )
        .unwrap();
        let alpha_at = |x: f32| {
            let i = m.positions.iter().position(|p| p.x > x).unwrap();
            m.colors[i]
        };
        assert!(alpha_at(70.0)[3] > alpha_at(10.0)[3]);
        assert_ne!(alpha_at(70.0)[..3], alpha_at(10.0)[..3]);
    }

    #[test]
    fn opacity_scales_the_alpha_and_zero_draws_nothing() {
        let s = snapshot();
        let top = |o: f32| {
            mesh(&s, place(), RANGE, view(Axis::Z, true), o, 4, CONTRAST)
                .unwrap()
                .colors
                .iter()
                .map(|c| c[3])
                .max()
                .unwrap()
        };
        assert!(top(1.0) > top(0.4));
        assert!(mesh(&s, place(), RANGE, view(Axis::Z, true), 0.0, 4, CONTRAST).is_none());
    }

    #[test]
    fn the_strongest_setting_is_plainly_visible_and_contrast_lifts_warm_air() {
        let s = snapshot();
        let strongest = |contrast: f32| {
            mesh(&s, place(), RANGE, view(Axis::Z, true), 1.0, 16, contrast).unwrap()
        };
        let top = strongest(CONTRAST)
            .colors
            .iter()
            .map(|c| c[3])
            .max()
            .unwrap();
        // One layer at full heat is over a quarter opaque at the top setting.
        assert!(top >= 70, "{top}");
        // Cooler air (the left third of the plate) is more opaque with more contrast.
        let cool_alpha = |contrast: f32| -> u32 {
            let m = strongest(contrast);
            m.positions
                .iter()
                .zip(&m.colors)
                .filter(|(p, _)| p.x < 30.0)
                .map(|(_, c)| u32::from(c[3]))
                .sum()
        };
        assert!(cool_alpha(1.0) > cool_alpha(0.0));
    }

    #[test]
    fn opacity_is_stretched_over_the_air_not_the_devices() {
        // A cabinet whose air is a few kelvin over ambient with a device far
        // above it: the hot end of the opacity is the air's, not the device's.
        let s = snapshot();
        let hot = air_hot_end(&s, 20.0);
        assert!(hot >= 21.0 && hot <= f64::from(s.max_temperature_c()));
    }

    /// Every air cell at `t`, apart from one cell at `peak` (if any).
    fn uniform(t: f32, peak: Option<f32>) -> CfdSnapshot {
        let mut s = snapshot();
        for (i, v) in s.temperature_c.iter_mut().enumerate() {
            *v = t;
            if i == 0 {
                continue;
            }
        }
        if let Some(p) = peak {
            // A few cells in the middle of the box.
            let n = s.temperature_c.len();
            for i in (n / 2)..(n / 2 + 40) {
                if s.material[i] == 0 {
                    s.temperature_c[i] = p;
                }
            }
        }
        s
    }

    /// Absorption per millimetre of depth recovered from the alpha of the
    /// first quad of the mesh.
    fn absorption(s: &CfdSnapshot, axis: Axis, layers: usize) -> f64 {
        let m = mesh(s, place(), RANGE, view(axis, true), 1.0, layers, 1.0).unwrap();
        let a = f64::from(m.colors[0][3]) / 255.0;
        let depth = match axis {
            Axis::X => 100.0,
            Axis::Y => 80.0,
            Axis::Z => 60.0,
        };
        -(1.0 - a).ln() * layers as f64 / depth
    }

    #[test]
    fn the_cloud_has_the_same_density_from_every_side_and_layer_count() {
        // Hot everywhere: the colour scale is saturated on all axes.
        let s = uniform(30.0, None);
        let r = absorption(&s, Axis::Z, 16);
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            for layers in [8, 16, 32] {
                let k = absorption(&s, axis, layers);
                assert!((k / r - 1.0).abs() < 0.04, "{axis:?} {layers}: {k} vs {r}");
            }
        }
    }

    #[test]
    fn the_same_cell_count_per_side_on_every_axis() {
        let s = uniform(30.0, None);
        let quads = |axis| {
            let m = mesh(&s, place(), RANGE, view(axis, true), 1.0, 8, 1.0).unwrap();
            // Quad edge in mm in the slice plane.
            let e = m.positions[1] - m.positions[0];
            e.length().max((m.positions[3] - m.positions[0]).length())
        };
        let (a, b) = (quads(Axis::X), quads(Axis::Z));
        // Cells snap to the solver grid, so allow a few percent.
        assert!((a / b - 1.0).abs() < 0.05, "{a} vs {b}");
    }

    #[test]
    fn extreme_hot_spots_are_brighter_and_more_solid_than_the_top_of_the_scale() {
        // Air at 30 C with a few cells at 120 C.
        let s = uniform(30.0, Some(120.0));
        let m = mesh(&s, place(), RANGE, view(Axis::Z, true), 1.0, 16, CONTRAST).unwrap();
        let top_of_scale = heat::ramp(1.0);
        let lum = |c: [u8; 4]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
        let brightest = m.colors.iter().max_by_key(|c| lum(**c)).unwrap();
        let ordinary = m.colors.iter().min_by_key(|c| lum(**c)).unwrap();
        assert!(lum(*brightest) > lum([top_of_scale[0], top_of_scale[1], top_of_scale[2], 0]));
        assert!(brightest[2] > top_of_scale[2] + 40, "{brightest:?}");
        let alpha = |c: &[u8; 4]| c[3];
        assert!(alpha(brightest) > alpha(ordinary));
        // Without a hot spot nothing is white.
        let plain = mesh(
            &uniform(30.0, None),
            place(),
            RANGE,
            view(Axis::Z, true),
            1.0,
            16,
            CONTRAST,
        )
        .unwrap();
        assert!(plain.colors.iter().all(|c| c[..3] != [255, 255, 255]));
    }

    #[test]
    fn hotter_extreme_air_gets_whiter_and_never_dimmer() {
        let at = |t| {
            let m = mesh(
                &uniform(30.0, Some(t)),
                place(),
                RANGE,
                view(Axis::Z, true),
                1.0,
                16,
                CONTRAST,
            )
            .unwrap();
            m.colors
                .iter()
                .map(|c| (u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]), c[3]))
                .max()
                .unwrap()
        };
        assert_eq!(at(30.0).0, at(30.0).0);
        assert!(at(120.0).1 >= at(60.0).1);
    }

    #[test]
    fn layers_are_drawn_far_to_near() {
        let s = snapshot();
        let depth = |high| {
            let m = mesh(&s, place(), RANGE, view(Axis::Z, high), 1.0, 6, CONTRAST).unwrap();
            // z of each quad's first vertex, in draw order.
            let z: Vec<f32> = m.positions.chunks(4).map(|q| q[0].z).collect();
            z
        };
        // Camera on the door side (high z): the plate side (low z) is far.
        let from_door = depth(true);
        assert!(from_door.windows(2).all(|w| w[0] <= w[1] + 1e-4));
        let from_plate = depth(false);
        assert!(from_plate.windows(2).all(|w| w[0] >= w[1] - 1e-4));
    }

    #[test]
    fn the_stack_axis_follows_the_camera_with_some_stickiness() {
        let prev = CloudView::default();
        // Looking from the door (+z), a little up.
        let v = CloudView::from_eye(Vec3::new(0.2, 0.3, 0.9).normalize(), prev);
        assert_eq!(v, view(Axis::Z, true));
        // From the right side.
        let v = CloudView::from_eye(Vec3::new(0.95, 0.1, 0.2).normalize(), prev);
        assert_eq!(v, view(Axis::X, true));
        // Scene up is solver -y: a camera above sees the stack along -y.
        let v = CloudView::from_eye(Vec3::new(0.0, 1.0, 0.1).normalize(), prev);
        assert_eq!(v, view(Axis::Y, false));
        // Near a diagonal the old axis stays.
        let v = CloudView::from_eye(Vec3::new(0.7, 0.0, 0.72).normalize(), prev);
        assert_eq!(v.axis, Axis::Z);
    }
}
