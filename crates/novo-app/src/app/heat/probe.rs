//! The probe in the 3D view: click the air (on the slice, or through the
//! enclosure) and read the temperature and the air speed there. Pure
//! geometry on the solver result; `view3d.rs` feeds it the pointer ray.

use glam::Vec3;
use novo_cfd::CfdSnapshot;
use novo_heatview::cfd::{self, Axis};
use novo_heatview::flux;
use novo_view3d::{Overlay, OverlayLines, Ray};

use crate::app::heat::three_d::Place;

/// What the probe read at one point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Reading {
    /// The point in the solver frame, mm.
    pub at: [f64; 3],
    pub temperature_c: f64,
    /// Rise over the ambient air, K.
    pub rise_k: f64,
    /// Air speed, m/s.
    pub speed: f64,
    /// Vertical part of the air velocity, m/s, positive upward in the view.
    pub up: f64,
    /// Size of the heat the air carries here, `rho cp |T - ambient| |u|`,
    /// W/m2. Derived from the fields; no radiation, no conduction.
    pub heat_w_m2: f64,
    /// Vertical part of that heat flow, W/m2, positive upward in the view.
    pub heat_up: f64,
}

impl Reading {
    /// One line for the readout.
    pub(crate) fn text(&self) -> String {
        let word = crate::app::heat::flow::speed_word(self.speed as f32);
        let dir = if self.speed < 0.005 {
            String::from("still")
        } else if self.up.abs() > 0.5 * self.speed {
            format!(
                "{} {:.2} m/s ({word})",
                if self.up > 0.0 { "rising" } else { "falling" },
                self.speed
            )
        } else {
            format!("{:.2} m/s ({word})", self.speed)
        };
        let heat = if self.heat_w_m2 < 1.0 {
            String::from("air carries no heat")
        } else if self.heat_up.abs() > 0.5 * self.heat_w_m2 {
            format!(
                "air carries {:.0} W/m² {}",
                self.heat_w_m2,
                if self.heat_up > 0.0 { "up" } else { "down" }
            )
        } else {
            format!("air carries {:.0} W/m²", self.heat_w_m2)
        };
        format!(
            "{:.1} °C ({:+.1} K), air {dir}, {heat}  at x {:.0}, y {:.0}, z {:.0} mm",
            self.temperature_c, self.rise_k, self.at[0], self.at[1], self.at[2]
        )
    }
}

/// The probe's state in the 3D view.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct ProbeState {
    pub on: bool,
    /// The probed point in the solver frame, mm.
    pub at: Option<[f64; 3]>,
    /// What the overlays were last built with: result id and point.
    pub shown: Option<(u64, Option<[f64; 3]>)>,
    /// The result the point was read from; a new result drops the point.
    pub result: Option<u64>,
    /// The line the Heat strip shows for the probe.
    pub text: String,
    /// The line for the surface map under the pointer while the probe is off.
    pub surface_text: String,
    /// Points kept in the air, numbered in the order they were pinned.
    pub pins: Vec<[f64; 3]>,
    /// The plot-over-line tool: the next clicks set the two ends.
    pub line_on: bool,
    pub line: (Option<[f64; 3]>, Option<[f64; 3]>),
    /// The air volume figures count air hotter than this, degrees C. `None`
    /// until the user picks one: ambient plus 10 K.
    pub level_c: Option<f64>,
    /// Bumped on every change to pins or line, so the overlays are rebuilt.
    pub rev: u32,
    pub shown_rev: u32,
}

/// Most points that can be pinned at once.
pub(crate) const MAX_PINS: usize = 8;

impl ProbeState {
    /// A point belongs to the result it was read from: a new result drops it.
    pub(crate) fn bind(&mut self, result: u64) {
        if self.result != Some(result) {
            self.at = None;
            self.pins.clear();
            self.line = (None, None);
            self.rev = self.rev.wrapping_add(1);
            self.result = Some(result);
        }
    }

    /// Keep the probed point. False when there is none, it is pinned already
    /// or the list is full.
    pub(crate) fn pin(&mut self) -> bool {
        match self.at {
            Some(p) if self.pins.len() < MAX_PINS && !self.pins.contains(&p) => {
                self.pins.push(p);
                self.rev = self.rev.wrapping_add(1);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn unpin(&mut self, n: usize) {
        if n < self.pins.len() {
            self.pins.remove(n);
            self.rev = self.rev.wrapping_add(1);
        }
    }

    /// A click while the line tool is on: first the start, then the end; a
    /// third click starts a new line.
    pub(crate) fn line_click(&mut self, p: [f64; 3]) {
        self.line = match self.line {
            (Some(a), None) => (Some(a), Some(p)),
            _ => (Some(p), None),
        };
        self.rev = self.rev.wrapping_add(1);
    }

    pub(crate) fn clear_line(&mut self) {
        self.line = (None, None);
        self.rev = self.rev.wrapping_add(1);
    }

    /// Both ends of the line, when set.
    pub(crate) fn line_ends(&self) -> Option<([f64; 3], [f64; 3])> {
        self.line.0.zip(self.line.1)
    }

    /// Store the strip line; true only when it changed (so only then repaint).
    pub(crate) fn set_text(&mut self, text: String) -> bool {
        if text == self.text {
            return false;
        }
        self.text = text;
        true
    }
}

/// The probe's line in the Heat strip. A reading is a model result; the line
/// says so, since no enclosure run has been checked against measurements.
pub(crate) fn strip_text(reading: Option<Reading>, pointed: bool) -> String {
    match reading {
        Some(r) if pointed => format!("Pointer: {} (model, not validated)", r.text()),
        Some(r) => format!("Probe: {} (model, not validated)", r.text()),
        None => String::from("Click the air to read it, Esc clears"),
    }
}

/// The scene ray in the solver frame (origin, direction).
pub(in crate::app) fn to_solver(place: Place, ray: &Ray) -> ([f64; 3], [f64; 3]) {
    let o = ray.origin;
    let d = ray.dir;
    (
        [
            f64::from(o.x) + place.plate_x,
            place.plate_y + f64::from(place.frame.height - o.y),
            f64::from(o.z),
        ],
        [f64::from(d.x), -f64::from(d.y), f64::from(d.z)],
    )
}

fn axis_index(axis: Axis) -> usize {
    match axis {
        Axis::X => 0,
        Axis::Y => 1,
        Axis::Z => 2,
    }
}

fn bounds(snap: &CfdSnapshot) -> ([f64; 3], [f64; 3]) {
    let g = &snap.grid;
    let e = |v: &Vec<f64>| (v[0], v[v.len() - 1]);
    let (x, y, z) = (e(&g.x_edges_mm), e(&g.y_edges_mm), e(&g.z_edges_mm));
    ([x.0, y.0, z.0], [x.1, y.1, z.1])
}

/// Where the ray meets the air: on the slice plane when one is shown and the
/// ray crosses it in the air, otherwise the first air the ray reaches inside
/// the enclosure. `slice` is the plane's axis and offset in mm.
pub(crate) fn locate(
    snap: &CfdSnapshot,
    place: Place,
    ray: &Ray,
    slice: Option<(Axis, f64)>,
) -> Option<[f64; 3]> {
    if !snap.is_consistent() {
        return None;
    }
    let (o, d) = to_solver(place, ray);
    let at = |t: f64| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    if let Some((axis, offset)) = slice {
        let i = axis_index(axis);
        if d[i].abs() > 1e-9 {
            let t = (offset - o[i]) / d[i];
            let p = at(t);
            if t >= 0.0 && cfd::inside(snap, p) && !cfd::solid_at(snap, p) {
                return Some(p);
            }
        }
    }
    // March through the box the result covers.
    let (lo, hi) = bounds(snap);
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for i in 0..3 {
        if d[i].abs() < 1e-12 {
            if o[i] < lo[i] || o[i] > hi[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    if t0 > t1 {
        return None;
    }
    let step = 2.0;
    let mut t = t0;
    while t <= t1 {
        let p = at(t);
        if cfd::inside(snap, p) && !cfd::solid_at(snap, p) {
            return Some(p);
        }
        t += step;
    }
    None
}

/// The temperature and air speed at `at`.
pub(crate) fn read(snap: &CfdSnapshot, ambient: f64, at: [f64; 3]) -> Reading {
    let temperature_c = f64::from(cfd::temperature_at(snap, at));
    let v = cfd::velocity_at(snap, at);
    let speed = v.iter().map(|c| f64::from(*c).powi(2)).sum::<f64>().sqrt();
    let rise_k = temperature_c - ambient;
    // The heat the air carries away from ambient; no radiation, no conduction.
    let scale = flux::AIR_DENSITY * flux::AIR_CP * rise_k;
    Reading {
        at,
        temperature_c,
        rise_k,
        speed,
        // The solver's y runs down the plate.
        up: -f64::from(v[1]),
        heat_w_m2: (scale * speed).abs(),
        heat_up: -scale * f64::from(v[1]),
    }
}

/// The crosses of the pinned points and the plotted line, drawn with the
/// probe cross.
pub(crate) fn pin_overlays(place: Place, probe: &ProbeState) -> Vec<Overlay> {
    let mut out: Vec<Overlay> = probe
        .pins
        .iter()
        .map(|p| marker_in(place, *p, [255, 200, 60, 255]))
        .collect();
    let world = |p: [f64; 3]| -> Vec3 {
        place
            .frame
            .world(p[0] - place.plate_x, p[1] - place.plate_y, p[2])
    };
    let cyan = [80, 220, 255, 255];
    for end in [probe.line.0, probe.line.1].into_iter().flatten() {
        out.push(marker_in(place, end, cyan));
    }
    if let Some((a, b)) = probe.line_ends() {
        let mut l = OverlayLines {
            width_px: 2.0,
            order: 5,
            ..Default::default()
        };
        l.starts.push(0);
        for p in [a, b] {
            l.positions.push(world(p));
            l.colors.push(cyan);
        }
        out.push(Overlay::Lines(l));
    }
    out
}

/// A small white cross at the probed point.
pub(crate) fn marker(place: Place, at: [f64; 3]) -> Overlay {
    marker_in(place, at, [255, 255, 255, 255])
}

fn marker_in(place: Place, at: [f64; 3], color: [u8; 4]) -> Overlay {
    const ARM: f64 = 12.0;
    let mut l = OverlayLines {
        width_px: 2.0,
        order: 5,
        ..Default::default()
    };
    for axis in 0..3 {
        l.starts.push(l.positions.len() as u32);
        for s in [-ARM, ARM] {
            let mut p = at;
            p[axis] += s;
            let w: Vec3 = place
                .frame
                .world(p[0] - place.plate_x, p[1] - place.plate_y, p[2]);
            l.positions.push(w);
            l.colors.push(color);
        }
    }
    Overlay::Lines(l)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::heat::three_d_tests::{place, snapshot};

    fn down_at(x: f32, y: f32) -> Ray {
        Ray {
            origin: Vec3::new(x, y, 200.0),
            dir: Vec3::NEG_Z,
        }
    }

    #[test]
    fn a_click_on_the_slice_reads_the_field_there() {
        let (snap, place) = (snapshot(), place());
        // Scene (50, 40) is solver x 60, y 30.
        let p = locate(&snap, place, &down_at(50.0, 40.0), Some((Axis::Z, 40.0))).unwrap();
        assert!(
            (p[0] - 60.0).abs() < 1e-6 && (p[1] - 30.0).abs() < 1e-6 && (p[2] - 40.0).abs() < 1e-6
        );
        let r = read(&snap, 20.0, p);
        assert!((r.temperature_c - 26.0).abs() < 0.05, "{r:?}");
        assert!((r.rise_k - 6.0).abs() < 0.05);
        assert!((r.speed - 1.0).abs() < 1e-6 && r.up.abs() < 1e-6);
        assert!(r.text().contains("26.0 °C"));
        // 1.16 * 1007 * 6 K * 1 m/s, sideways.
        assert!((r.heat_w_m2 - 7008.9).abs() < 5.0, "{r:?}");
        assert!(r.text().contains("air carries 7009 W/m²"), "{}", r.text());
    }

    #[test]
    fn heat_going_up_is_named_and_still_air_carries_none() {
        let mut snap = snapshot();
        snap.velocity.iter_mut().for_each(|v| *v = [0.0, -0.2, 0.0]);
        let r = read(&snap, 20.0, [60.0, 30.0, 40.0]);
        assert!(
            r.heat_up > 0.0 && r.text().contains("W/m² up"),
            "{}",
            r.text()
        );
        snap.velocity.iter_mut().for_each(|v| *v = [0.0; 3]);
        let r = read(&snap, 20.0, [60.0, 30.0, 40.0]);
        assert!(r.text().contains("air carries no heat"));
    }

    #[test]
    fn without_a_slice_the_ray_stops_in_the_first_air() {
        let (snap, place) = (snapshot(), place());
        let p = locate(&snap, place, &down_at(50.0, 40.0), None).unwrap();
        assert!((p[2] - 60.0).abs() <= 2.0, "{p:?}");
    }

    #[test]
    fn a_slice_inside_a_device_falls_through_to_the_air_above_it() {
        let (snap, place) = (snapshot(), place());
        // Scene (5, 55) is solver (15, 15): inside the device up to z 20.
        let p = locate(&snap, place, &down_at(5.0, 55.0), Some((Axis::Z, 10.0))).unwrap();
        assert!(p[2] >= 20.0, "{p:?}");
    }

    #[test]
    fn a_ray_beside_the_enclosure_reads_nothing() {
        let (snap, place) = (snapshot(), place());
        assert!(locate(&snap, place, &down_at(500.0, 40.0), None).is_none());
    }

    #[test]
    fn the_strip_line_says_it_is_a_model_and_what_it_reads() {
        let (snap, place) = (snapshot(), place());
        let p = locate(&snap, place, &down_at(50.0, 40.0), Some((Axis::Z, 40.0))).unwrap();
        let r = read(&snap, 20.0, p);
        assert!(strip_text(Some(r), false).starts_with("Probe: 26.0 °C"));
        assert!(strip_text(Some(r), true).starts_with("Pointer: "));
        assert!(strip_text(Some(r), false).contains("model, not validated"));
        assert!(strip_text(None, true).contains("Esc clears"));
    }

    #[test]
    fn a_new_simulation_drops_the_probed_point() {
        let mut p = ProbeState::default();
        p.bind(1);
        p.at = Some([1.0, 2.0, 3.0]);
        p.bind(1);
        assert!(p.at.is_some(), "same result keeps the point");
        p.bind(2);
        assert!(p.at.is_none(), "a new result drops it");
        assert_eq!(p.result, Some(2));
    }

    #[test]
    fn the_strip_line_asks_for_a_repaint_only_when_it_changes() {
        let mut p = ProbeState::default();
        assert!(p.set_text("Probe: 26.0 °C".into()));
        assert!(!p.set_text("Probe: 26.0 °C".into()));
        assert!(p.set_text("Probe: 27.0 °C".into()));
    }

    #[test]
    fn pins_keep_points_until_the_result_changes() {
        let mut p = ProbeState::default();
        p.bind(1);
        assert!(!p.pin(), "nothing probed yet");
        p.at = Some([1.0, 2.0, 3.0]);
        assert!(p.pin() && !p.pin(), "the same point is pinned once");
        for n in 0..MAX_PINS + 2 {
            p.at = Some([n as f64 + 10.0, 0.0, 0.0]);
            p.pin();
        }
        assert_eq!(p.pins.len(), MAX_PINS);
        p.unpin(0);
        assert_eq!(p.pins.len(), MAX_PINS - 1);
        p.unpin(99);
        p.bind(2);
        assert!(p.pins.is_empty());
    }

    #[test]
    fn line_clicks_set_start_then_end_then_start_again() {
        let mut p = ProbeState::default();
        p.line_click([1.0, 0.0, 0.0]);
        assert!(p.line_ends().is_none());
        p.line_click([2.0, 0.0, 0.0]);
        assert_eq!(p.line_ends(), Some(([1.0, 0.0, 0.0], [2.0, 0.0, 0.0])));
        p.line_click([3.0, 0.0, 0.0]);
        assert_eq!(p.line, (Some([3.0, 0.0, 0.0]), None));
        p.clear_line();
        assert_eq!(p.line, (None, None));
    }

    #[test]
    fn pins_and_the_line_are_drawn() {
        let mut p = ProbeState::default();
        assert!(pin_overlays(place(), &p).is_empty());
        p.pins.push([60.0, 30.0, 40.0]);
        p.line = (Some([10.0, 30.0, 40.0]), Some([90.0, 30.0, 40.0]));
        // One cross per pin, one per end, and the segment.
        assert_eq!(pin_overlays(place(), &p).len(), 4);
    }

    #[test]
    fn the_marker_is_three_crossed_lines() {
        let Overlay::Lines(l) = marker(place(), [60.0, 30.0, 40.0]) else {
            panic!("lines")
        };
        assert_eq!(l.starts.len(), 3);
        assert_eq!(l.positions.len(), 6);
    }
}
