//! The surface maps of the 3D Heat layer: which walls, which side (inner or outer), their own
//! colour scale, the Faces menu and the temperature under the pointer. Pure helpers on the solver
//! result; `three_d.rs` draws the meshes and `view3d.rs` hosts the menu.
//!
//! Every wall value is an estimate: the solver's air next to the wall pushed through the wall's
//! shell stack (inner film, layers, outer film). The walls are not solved as solids.

use eframe::egui;
use novo_cfd::CfdSnapshot;
use novo_heatview::range::Range;
use novo_view3d::Ray;

use crate::app::heat::three_d::{Heat3d, Place};

/// Names of the nine switchable surfaces, in the order of [`Heat3d::faces`]: the solver's six
/// walls (x min, x max, y min, y max, z min, z max), the plate's two faces, then the cabinet's
/// rear wall behind the plate.
pub(crate) const FACE_NAMES: [&str; 9] = [
    "Left wall",
    "Right wall",
    "Top",
    "Bottom",
    "Rear wall",
    "Door",
    "Plate front",
    "Plate rear",
    "Wall behind plate",
];

/// Narrowest span of the walls' own scale, K: a cabinet whose walls differ by a tenth of a
/// kelvin would otherwise paint noise in full colour.
const MIN_SPAN_K: f64 = 3.0;

/// The six wall fields of the side in use, when the result carries them.
pub(crate) fn wall_fields(snap: &CfdSnapshot, outside: bool) -> Option<&[Vec<f32>; 6]> {
    if outside {
        snap.wall_outer_field_c.as_ref()
    } else {
        snap.wall_field_c.as_ref()
    }
}

/// Whether wall `face` (index into [`FACE_NAMES`], 0 to 5) is drawn.
pub(crate) fn wall_on(h: &Heat3d, face: usize) -> bool {
    h.faces[face] && if face == 5 { h.door } else { h.walls } && !(h.peel && h.peeled[face])
}

/// The rear wall behind the plate with the surface temperatures of the side in use, when the
/// result carries them (one value per plate column, `i + nx * j`).
pub(crate) fn plate_wall_field(
    snap: &CfdSnapshot,
    outside: bool,
) -> Option<(&novo_thermal::cfd_result::PlateWall, &[f32])> {
    let w = snap.plate_wall.as_ref()?;
    let f = if outside { &w.outer_c } else { &w.inner_c };
    (f.len() == snap.grid.nx * snap.grid.ny).then_some((w, f.as_slice()))
}

/// Whether the rear wall behind the plate (face 8) is drawn: its group is the walls, and Peel
/// leaves it out with the rear wall when the camera is behind the cabinet.
pub(crate) fn plate_wall_on(h: &Heat3d) -> bool {
    h.faces[8] && h.walls && !(h.peel && h.peeled[4])
}

/// Whether any wall or door map is on screen.
pub(crate) fn walls_shown(h: &Heat3d) -> bool {
    (0..6).any(|f| wall_on(h, f)) || plate_wall_on(h)
}

/// The walls' own scale: lowest to highest temperature over the wall maps that are shown, at
/// least [`MIN_SPAN_K`] wide. `None` when the fitted scale is off or no wall map is shown.
pub(crate) fn wall_range(snap: &CfdSnapshot, h: &Heat3d) -> Option<Range> {
    if !h.wall_scale_fit || !walls_shown(h) {
        return None;
    }
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (face, field) in wall_fields(snap, h.outside)
        .into_iter()
        .flatten()
        .enumerate()
    {
        if !wall_on(h, face) {
            continue;
        }
        for t in field.iter().filter(|t| t.is_finite()) {
            lo = lo.min(f64::from(*t));
            hi = hi.max(f64::from(*t));
        }
    }
    if plate_wall_on(h)
        && let Some((_, field)) = plate_wall_field(snap, h.outside)
    {
        for t in field.iter().filter(|t| t.is_finite()) {
            lo = lo.min(f64::from(*t));
            hi = hi.max(f64::from(*t));
        }
    }
    if lo > hi {
        return None;
    }
    let mid = 0.5 * (lo + hi);
    let half = (0.5 * (hi - lo)).max(0.5 * MIN_SPAN_K);
    Some(Range {
        lo: mid - half,
        hi: mid + half,
    })
}

/// The Faces menu of the Heat strip: one switch per surface, inner or outer side, own scale.
pub(crate) fn menu(ui: &mut egui::Ui, h: &mut Heat3d) {
    ui.menu_button("Faces", |ui| {
        for (i, name) in FACE_NAMES.iter().enumerate() {
            ui.checkbox(&mut h.faces[i], *name);
        }
        ui.horizontal(|ui| {
            if ui.small_button("Look at rear").clicked() {
                h.look = Some(novo_view3d::ViewPreset::Back);
                h.plate = true;
                h.faces[7] = true;
                ui.close();
            }
            if ui.small_button("Look at front").clicked() {
                h.look = Some(novo_view3d::ViewPreset::Front);
                ui.close();
            }
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut h.outside, false, "Inside");
            ui.selectable_value(&mut h.outside, true, "Outside");
        });
        ui.checkbox(&mut h.peel, "Peel")
            .on_hover_text("Hides the walls in front");
        ui.checkbox(&mut h.section_on, "Section")
            .on_hover_text("Cuts the picture with a plane");
        ui.checkbox(&mut h.wall_scale_fit, "Own wall scale")
            .on_hover_text(
                "Walls and door use a scale fitted to their own temperatures (estimate)",
            );
    });
}

/// What the pointer is over: a surface map and its temperature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hit {
    /// Index into [`FACE_NAMES`].
    pub face: usize,
    pub temperature_c: f64,
    /// A wall read on its outer side.
    pub outside: bool,
}

impl Hit {
    /// The line for the Heat strip.
    pub(crate) fn text(&self) -> String {
        let side = match (self.face, self.outside) {
            (6 | 7, _) => "",
            (_, true) => " outside",
            (_, false) => " inside",
        };
        format!(
            "{}{side} {:.1} °C (estimate)",
            FACE_NAMES[self.face], self.temperature_c
        )
    }
}

fn cell_of(edges: &[f64], v: f64) -> Option<usize> {
    if edges.len() < 2 || v < edges[0] || v > edges[edges.len() - 1] {
        return None;
    }
    Some((edges.partition_point(|e| *e <= v).saturating_sub(1)).min(edges.len() - 2))
}

/// The nearest drawn surface map the ray meets, with its temperature. Only the maps the
/// settings show count, and only where the map has a value.
pub(crate) fn hit(snap: &CfdSnapshot, place: Place, ray: &Ray, h: &Heat3d) -> Option<Hit> {
    if !snap.is_consistent() {
        return None;
    }
    let (o, d) = crate::app::heat::probe::to_solver(place, ray);
    let g = &snap.grid;
    let edges = [&g.x_edges_mm, &g.y_edges_mm, &g.z_edges_mm];
    let mut best: Option<(f64, Hit)> = None;
    let mut consider = |t: f64, hit: Hit| {
        if t >= 0.0 && best.as_ref().is_none_or(|(bt, _)| t < *bt) {
            best = Some((t, hit));
        }
    };
    let at = |t: f64| [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    if let Some(fields) = wall_fields(snap, h.outside) {
        for (face, field) in fields.iter().enumerate() {
            let a = face / 2;
            if !wall_on(h, face) || d[a].abs() < 1e-9 {
                continue;
            }
            let (b, c) = match a {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            let t = (crate::app::heat::three_d::wall_plane(snap, face, h.outside) - o[a]) / d[a];
            let p = at(t);
            let (Some(jb), Some(kc)) = (cell_of(edges[b], p[b]), cell_of(edges[c], p[c])) else {
                continue;
            };
            let v = field
                .get(jb + (edges[b].len() - 1) * kc)
                .copied()
                .unwrap_or(f32::NAN);
            if v.is_finite() {
                consider(
                    t,
                    Hit {
                        face,
                        temperature_c: f64::from(v),
                        outside: h.outside,
                    },
                );
            }
        }
    }
    if h.plate
        && let Some(plate) = &snap.plate_field_c
        && plate.len() == g.nx * g.ny
        && d[2].abs() > 1e-9
    {
        let front = edges[2][0] + crate::app::heat::three_d::SURFACE_LIFT_MM;
        let rear =
            -novo_view3d::build::PLATE_THICKNESS_MM - crate::app::heat::three_d::SURFACE_LIFT_MM;
        for (face, z) in [(6, front), (7, rear)] {
            if !h.faces[face] {
                continue;
            }
            let t = (z - o[2]) / d[2];
            let p = at(t);
            let (Some(i), Some(j)) = (cell_of(edges[0], p[0]), cell_of(edges[1], p[1])) else {
                continue;
            };
            let v = plate[i + g.nx * j];
            if v.is_finite() {
                consider(
                    t,
                    Hit {
                        face,
                        temperature_c: f64::from(v),
                        outside: false,
                    },
                );
            }
        }
    }
    if plate_wall_on(h)
        && let Some((wall, field)) = plate_wall_field(snap, h.outside)
        && d[2].abs() > 1e-9
    {
        let t = (crate::app::heat::three_d::plate_wall_plane(snap, wall, h.outside) - o[2]) / d[2];
        let p = at(t);
        if let (Some(i), Some(j)) = (cell_of(edges[0], p[0]), cell_of(edges[1], p[1])) {
            let v = field[i + g.nx * j];
            if v.is_finite() {
                consider(
                    t,
                    Hit {
                        face: 8,
                        temperature_c: f64::from(v),
                        outside: h.outside,
                    },
                );
            }
        }
    }
    best.map(|(_, h)| h)
}
