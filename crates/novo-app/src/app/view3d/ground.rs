//! The ground grid of the 3D view: a square grid on the floor the cabinet
//! stands on, fading out with the distance, with the footprint outlined.
//! Overlay data only: the scene, picking and the camera fit ignore it.
//! Shown with 3D view > Layers > Ground grid.
//!
//! The scene has X across the plate, Y up and Z out of the plate towards the
//! door, so the floor is the plane `y = bounds.min.y`. The line spacing is a
//! round number picked from the footprint (the cabinet edges lie on lines),
//! with a stronger line every fifth.

use glam::Vec3;
use novo_view3d::{Aabb, Overlay, OverlayLines};

/// The spacings tried, mm, smallest first.
const STEPS_MM: [f32; 8] = [10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0];
/// About this many cells across the longer side of the footprint.
const CELLS_ACROSS: f32 = 8.0;
/// How far the grid reaches past the footprint, as a share of its longer side.
const REACH: f32 = 1.4;
/// A stronger line every this many cells.
const MAJOR_EVERY: i32 = 5;
/// The floor sits this far below the lowest point, mm, so the cabinet's own
/// underside is not fighting the lines for the depth.
const DROP_MM: f32 = 0.6;
/// Points per line: the fade follows the distance, so a line is cut up.
const PIECES: usize = 24;
/// Drawn before the other overlays, which sit on top.
const ORDER: i32 = -10;

/// The grid spacing for a footprint, mm: the round step that gives about
/// [`CELLS_ACROSS`] cells over its longer side.
pub(in crate::app) fn step_for(longer_side_mm: f32) -> f32 {
    let want = (longer_side_mm / CELLS_ACROSS).max(1.0);
    STEPS_MM
        .iter()
        .copied()
        .find(|s| *s >= want * 0.75)
        .unwrap_or(STEPS_MM[STEPS_MM.len() - 1])
}

/// The ground grid for a scene with these `bounds`: minor and major lines in
/// the theme's ground colour, and the footprint outlined. Empty for an empty
/// or flat scene (nothing to stand on yet).
pub(in crate::app) fn overlays(bounds: &Aabb, colour: [u8; 3]) -> Vec<Overlay> {
    if bounds.is_empty() {
        return Vec::new();
    }
    let (w, d) = (bounds.max.x - bounds.min.x, bounds.max.z - bounds.min.z);
    // A plate alone has no depth: give the floor the width to be seen at.
    let d = if d < 1.0 { w * 0.5 } else { d };
    let longer = w.max(d);
    if !longer.is_finite() || longer < 1.0 {
        return Vec::new();
    }
    let step = step_for(longer);
    let y = bounds.min.y - DROP_MM;
    let (cx, cz) = (
        (bounds.min.x + bounds.max.x) * 0.5,
        (bounds.min.z + bounds.max.z) * 0.5,
    );
    // The cabinet's low-x, low-z corner is on a line; lines count from it.
    let (ox, oz) = (cx - w * 0.5, cz - d * 0.5);
    let cells = ((longer * (0.5 + REACH)) / step).ceil() as i32;
    let reach = cells as f32 * step;
    let centre = Vec3::new(cx, y, cz);
    let fade = |p: Vec3| {
        let t = ((p - centre).length() / (reach * 1.05)).clamp(0.0, 1.0);
        (1.0 - t).powf(1.4)
    };
    let mut minor = Builder::new(colour, 70, 1.0);
    let mut major = Builder::new(colour, 160, 1.4);
    // Lines along Z at x = ox + k * step, and along X at z = oz + k * step,
    // counted so line 0 is the cabinet's edge.
    let first = ((cx - reach - ox) / step).ceil() as i32;
    let last = ((cx + reach - ox) / step).floor() as i32;
    for k in first..=last {
        let x = ox + k as f32 * step;
        let b = if k.rem_euclid(MAJOR_EVERY) == 0 {
            &mut major
        } else {
            &mut minor
        };
        b.line(
            Vec3::new(x, y, cz - reach),
            Vec3::new(x, y, cz + reach),
            &fade,
        );
    }
    let first = ((cz - reach - oz) / step).ceil() as i32;
    let last = ((cz + reach - oz) / step).floor() as i32;
    for k in first..=last {
        let z = oz + k as f32 * step;
        let b = if k.rem_euclid(MAJOR_EVERY) == 0 {
            &mut major
        } else {
            &mut minor
        };
        b.line(
            Vec3::new(cx - reach, y, z),
            Vec3::new(cx + reach, y, z),
            &fade,
        );
    }
    // The footprint, a little stronger than the lines.
    let corners = [
        Vec3::new(ox, y, oz),
        Vec3::new(ox + w, y, oz),
        Vec3::new(ox + w, y, oz + d),
        Vec3::new(ox, y, oz + d),
        Vec3::new(ox, y, oz),
    ];
    let mut outline = Builder::new(colour, 255, 2.0);
    outline.polyline(&corners);
    [minor, major, outline]
        .into_iter()
        .filter_map(Builder::finish)
        .collect()
}

/// Collects polylines of one weight.
struct Builder {
    colour: [u8; 3],
    alpha: u8,
    width_px: f32,
    positions: Vec<Vec3>,
    colors: Vec<[u8; 4]>,
    starts: Vec<u32>,
}

impl Builder {
    fn new(colour: [u8; 3], alpha: u8, width_px: f32) -> Self {
        Builder {
            colour,
            alpha,
            width_px,
            positions: Vec::new(),
            colors: Vec::new(),
            starts: Vec::new(),
        }
    }

    /// A straight line cut into pieces, each point as strong as `fade` says.
    fn line(&mut self, a: Vec3, b: Vec3, fade: &dyn Fn(Vec3) -> f32) {
        self.starts.push(self.positions.len() as u32);
        for i in 0..=PIECES {
            let p = a.lerp(b, i as f32 / PIECES as f32);
            let alpha = (f32::from(self.alpha) * fade(p)).round() as u8;
            self.positions.push(p);
            self.colors
                .push([self.colour[0], self.colour[1], self.colour[2], alpha]);
        }
    }

    /// One polyline at full strength.
    fn polyline(&mut self, points: &[Vec3]) {
        self.starts.push(self.positions.len() as u32);
        for p in points {
            self.positions.push(*p);
            self.colors
                .push([self.colour[0], self.colour[1], self.colour[2], self.alpha]);
        }
    }

    fn finish(self) -> Option<Overlay> {
        (!self.positions.is_empty()).then_some(Overlay::Lines(OverlayLines {
            positions: self.positions,
            colors: self.colors,
            starts: self.starts,
            width_px: self.width_px,
            order: ORDER,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cabinet() -> Aabb {
        Aabb {
            min: Vec3::new(0.0, 0.0, -250.0),
            max: Vec3::new(800.0, 1000.0, 0.0),
        }
    }

    fn lines(o: &[Overlay]) -> Vec<&OverlayLines> {
        o.iter()
            .filter_map(|o| match o {
                Overlay::Lines(l) => Some(l),
                Overlay::Mesh(_) => None,
            })
            .collect()
    }

    #[test]
    fn the_spacing_is_a_round_number_that_fits_the_footprint() {
        assert_eq!(step_for(800.0), 100.0);
        assert_eq!(step_for(400.0), 50.0);
        assert_eq!(step_for(2000.0), 200.0);
        assert_eq!(step_for(300.0), 50.0);
        assert_eq!(step_for(1e9), 2000.0);
        assert_eq!(step_for(0.0), 10.0);
        // Never a spacing that is not on the list.
        for side in [1.0, 37.0, 123.0, 640.0, 1500.0, 4000.0] {
            assert!(STEPS_MM.contains(&step_for(side)));
        }
    }

    #[test]
    fn the_grid_lies_on_the_floor_under_the_cabinet() {
        let o = overlays(&cabinet(), [35, 35, 39]);
        assert!(!o.is_empty());
        for l in lines(&o) {
            assert!(l.is_valid());
            assert_eq!(l.order, ORDER);
            for p in &l.positions {
                assert!((p.y - (0.0 - DROP_MM)).abs() < 1e-4, "{p:?}");
            }
        }
    }

    #[test]
    fn the_cabinet_edges_lie_on_grid_lines_and_the_footprint_is_outlined() {
        let b = cabinet();
        let o = overlays(&b, [35, 35, 39]);
        let ls = lines(&o);
        // The strongest set is the outline: width 2, a closed loop.
        let outline = ls.iter().find(|l| l.width_px == 2.0).expect("outline");
        assert_eq!(outline.positions.len(), 5);
        assert_eq!(outline.positions[0], outline.positions[4]);
        let xs: Vec<f32> = outline.positions.iter().map(|p| p.x).collect();
        assert!(xs.contains(&0.0) && xs.contains(&800.0));
        // Some line runs along z at the cabinet's left edge x = 0.
        let step = step_for(800.0);
        let on_edge = ls.iter().filter(|l| l.width_px < 2.0).any(|l| {
            l.starts.iter().any(|s| {
                let a = l.positions[*s as usize];
                (a.x - 0.0).abs() < 1e-3 && (a.x / step).fract().abs() < 1e-3
            })
        });
        assert!(on_edge);
    }

    #[test]
    fn it_fades_out_with_the_distance_and_a_fifth_line_is_stronger() {
        let o = overlays(&cabinet(), [35, 35, 39]);
        let ls = lines(&o);
        let minor = ls.iter().find(|l| l.width_px == 1.0).unwrap();
        let major = ls.iter().find(|l| l.width_px == 1.4).unwrap();
        let strongest = |l: &OverlayLines| l.colors.iter().map(|c| c[3]).max().unwrap();
        assert!(strongest(major) > strongest(minor));
        // The ends of every line are fainter than its middle.
        for l in [minor, major] {
            for s in &l.starts {
                let i = *s as usize;
                assert!(l.colors[i][3] <= l.colors[i + PIECES / 2][3]);
            }
        }
        // Rgb stays the theme's.
        assert!(minor.colors.iter().all(|c| c[..3] == [35, 35, 39]));
    }

    #[test]
    fn a_bare_plate_without_depth_and_an_empty_scene_are_handled() {
        assert!(overlays(&Aabb::EMPTY, [0; 3]).is_empty());
        let plate = Aabb {
            min: Vec3::new(0.0, 0.0, 0.0),
            max: Vec3::new(600.0, 800.0, 0.0),
        };
        let o = overlays(&plate, [35, 35, 39]);
        assert!(!o.is_empty());
        assert!(lines(&o).iter().all(|l| l.is_valid()));
        let flat = Aabb {
            min: Vec3::ZERO,
            max: Vec3::new(0.2, 0.2, 0.2),
        };
        assert!(overlays(&flat, [0; 3]).is_empty());
    }

    #[test]
    fn the_vertex_count_stays_small_for_any_size() {
        for w in [100.0, 800.0, 5000.0, 60000.0] {
            let b = Aabb {
                min: Vec3::ZERO,
                max: Vec3::new(w, w, w * 0.3),
            };
            let n: usize = lines(&overlays(&b, [1, 2, 3]))
                .iter()
                .map(|l| l.positions.len())
                .sum();
            assert!(n < 12_000, "{w}: {n}");
        }
    }
}
