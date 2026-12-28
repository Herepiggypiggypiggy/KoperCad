//! What the loading screen shows: the mark and name coming in, a cabinet with
//! air flowing through it (after the heat and airflow clip on kopercad.com),
//! and the loading bar. An illustration, drawn every frame; no simulation.

use eframe::egui::{
    Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use novo_theme::{brand, fonts, tokens};

pub(super) const BACKGROUND: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x10);
const MUTED: Color32 = Color32::from_rgb(0xa0, 0x9e, 0x99);
const LINE: Color32 = Color32::from_rgb(0x2d, 0x2d, 0x32);
const AIR_IN: Color32 = Color32::from_rgb(0x34, 0xd3, 0x9c);
const AIR: Color32 = Color32::from_rgb(0x2f, 0x9b, 0xf0);
const HOT: Color32 = Color32::from_rgb(0xff, 0x8a, 0x2a);
const WARM: Color32 = Color32::from_rgb(0xa8, 0x3c, 0x7a);

/// Half the cabinet's width, height and depth in its own units.
const HALF: [f32; 3] = [1.0, 1.45, 0.42];
/// The cabinet is drawn this much wider than the paths and devices are laid out.
const WIDE: f32 = 1.22;

/// Air paths from the fan (low left) to the grille (high right), as x, y
/// (up is positive) and z (towards the viewer).
const PATHS: [&[[f32; 3]]; 7] = [
    &[
        [-0.35, -1.15, 0.38],
        [-0.9, -0.8, 0.2],
        [-0.82, 0.2, 0.25],
        [-0.55, 1.15, 0.3],
        [0.25, 1.3, 0.2],
        [0.98, 1.1, 0.0],
    ],
    &[
        [-0.3, -1.1, 0.38],
        [-0.05, -0.7, 0.3],
        [-0.3, -0.05, 0.35],
        [0.0, 0.45, 0.3],
        [0.3, 0.95, 0.2],
        [0.98, 0.95, -0.05],
    ],
    &[
        [-0.28, -1.15, 0.38],
        [0.2, -0.95, 0.25],
        [0.12, -0.35, 0.3],
        [0.55, 0.15, 0.3],
        [0.2, 0.6, 0.3],
        [0.98, 0.82, 0.05],
    ],
    &[
        [-0.33, -1.2, 0.38],
        [0.05, -1.35, 0.2],
        [0.7, -1.2, 0.2],
        [0.85, -0.5, 0.25],
        [0.6, 0.3, 0.2],
        [0.98, 0.7, 0.1],
    ],
    &[
        [-0.4, -1.18, 0.38],
        [-0.75, -1.25, 0.25],
        [-0.6, -0.55, 0.35],
        [-0.2, -0.6, 0.3],
        [-0.55, -0.9, 0.25],
        [-0.75, -0.3, 0.3],
        [-0.4, 0.3, 0.3],
        [0.45, 0.55, 0.25],
        [0.98, 0.9, 0.15],
    ],
    &[
        [-0.32, -1.12, 0.38],
        [0.45, -0.85, 0.3],
        [0.45, -0.2, 0.35],
        [0.85, 0.2, 0.2],
        [0.98, 0.62, 0.0],
    ],
    &[
        [-0.38, -1.12, 0.38],
        [-0.55, -0.6, 0.15],
        [-0.95, 0.5, 0.1],
        [-0.7, 1.33, 0.1],
        [0.2, 1.18, 0.25],
        [0.98, 1.18, 0.1],
    ],
];

/// Devices on the plate: left, bottom, width, height, and how warm (0 to 1).
const DEVICES: [[f32; 5]; 46] = [
    [-0.880, 0.92, 0.085, 0.24, 0.0],
    [-0.783, 0.92, 0.085, 0.24, 0.0],
    [-0.686, 0.92, 0.085, 0.24, 0.0],
    [-0.589, 0.92, 0.085, 0.24, 0.0],
    [-0.492, 0.92, 0.085, 0.24, 0.0],
    [-0.395, 0.92, 0.085, 0.24, 0.0],
    [-0.298, 0.92, 0.085, 0.24, 0.0],
    [-0.201, 0.92, 0.085, 0.24, 0.0],
    [0.000, 0.92, 0.140, 0.22, 0.0],
    [0.160, 0.92, 0.140, 0.22, 0.0],
    [0.320, 0.92, 0.140, 0.22, 0.0],
    [0.480, 0.92, 0.140, 0.22, 0.0],
    [0.640, 0.92, 0.140, 0.22, 0.0],
    [-0.860, 0.20, 0.340, 0.40, 0.7],
    [-0.460, 0.18, 0.440, 0.48, 1.0],
    [0.040, 0.18, 0.440, 0.48, 0.8],
    [0.560, 0.26, 0.280, 0.34, 0.5],
    [-0.860, -0.44, 0.190, 0.27, 0.0],
    [-0.640, -0.44, 0.190, 0.27, 0.0],
    [-0.420, -0.44, 0.190, 0.27, 0.0],
    [-0.200, -0.44, 0.190, 0.27, 0.0],
    [0.020, -0.44, 0.190, 0.27, 0.0],
    [0.280, -0.44, 0.130, 0.25, 0.3],
    [0.440, -0.44, 0.130, 0.25, 0.0],
    [0.590, -0.44, 0.130, 0.25, 0.0],
    [0.740, -0.44, 0.130, 0.25, 0.0],
    [-0.200, -1.02, 0.042, 0.19, 0.0],
    [-0.148, -1.02, 0.042, 0.19, 0.0],
    [-0.096, -1.02, 0.042, 0.19, 0.0],
    [-0.044, -1.02, 0.042, 0.19, 0.0],
    [0.008, -1.02, 0.042, 0.19, 0.0],
    [0.060, -1.02, 0.042, 0.19, 0.0],
    [0.112, -1.02, 0.042, 0.19, 0.0],
    [0.164, -1.02, 0.042, 0.19, 0.0],
    [0.216, -1.02, 0.042, 0.19, 0.0],
    [0.268, -1.02, 0.042, 0.19, 0.0],
    [0.320, -1.02, 0.042, 0.19, 0.0],
    [0.372, -1.02, 0.042, 0.19, 0.0],
    [0.424, -1.02, 0.042, 0.19, 0.0],
    [0.476, -1.02, 0.042, 0.19, 0.0],
    [0.528, -1.02, 0.042, 0.19, 0.0],
    [0.580, -1.02, 0.042, 0.19, 0.0],
    [0.632, -1.02, 0.042, 0.19, 0.0],
    [0.684, -1.02, 0.042, 0.19, 0.0],
    [0.736, -1.02, 0.042, 0.19, 0.0],
    [0.788, -1.02, 0.042, 0.19, 0.0],
];

const RAILS: [f32; 4] = [1.04, 0.41, -0.31, -0.93];

/// The cabinet seen from a little to the side, swaying slowly.
struct Camera {
    centre: Pos2,
    scale: f32,
    sin: f32,
    cos: f32,
}

impl Camera {
    fn project(&self, p: [f32; 3]) -> Pos2 {
        let px = p[0] * WIDE;
        let x = px * self.cos + p[2] * self.sin;
        let z = p[2] * self.cos - px * self.sin;
        let near = 5.0 / (5.0 - z);
        // Looked at from a little above.
        let y = p[1] - z * 0.10;
        self.centre + vec2(x, -y) * self.scale * near
    }

    fn face(&self, x0: f32, y0: f32, x1: f32, y1: f32, z: f32) -> Vec<Pos2> {
        [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]]
            .map(|p| self.project(p))
            .to_vec()
    }
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn fade(colour: Color32, alpha: f32) -> Color32 {
    colour.gamma_multiply(alpha.clamp(0.0, 1.0))
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// A soft round glow.
fn glow(painter: &Painter, centre: Pos2, radius: Vec2, colour: Color32) {
    const SIDES: u32 = 32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(centre, colour);
    for i in 0..SIDES {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            centre + vec2(a.cos(), a.sin()) * radius,
            Color32::TRANSPARENT,
        );
    }
    for i in 0..SIDES {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % SIDES);
    }
    painter.add(Shape::mesh(mesh));
}

/// A smooth curve through the points (Catmull-Rom), projected.
fn curve(camera: &Camera, points: &[[f32; 3]]) -> Vec<Pos2> {
    const PIECES: usize = 18;
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = Vec::with_capacity((points.len() - 1) * PIECES + 1);
    for seg in 0..points.len() as isize - 1 {
        let (a, b, c, d) = (at(seg - 1), at(seg), at(seg + 1), at(seg + 2));
        for i in 0..PIECES {
            let t = i as f32 / PIECES as f32;
            let p = std::array::from_fn(|k| {
                0.5 * (2.0 * b[k]
                    + (c[k] - a[k]) * t
                    + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t
                    + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)
            });
            out.push(camera.project(p));
        }
    }
    out.push(camera.project(points[points.len() - 1]));
    out
}

/// The part of a line between two distances along it.
fn between(line: &[Pos2], from: f32, to: f32) -> Vec<Pos2> {
    let mut out = Vec::new();
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let len = pair[0].distance(pair[1]);
        if len > 0.0 && walked + len >= from && walked <= to {
            let a = ((from - walked) / len).clamp(0.0, 1.0);
            let b = ((to - walked) / len).clamp(0.0, 1.0);
            if out.is_empty() {
                out.push(pair[0].lerp(pair[1], a));
            }
            out.push(pair[0].lerp(pair[1], b));
        }
        walked += len;
    }
    out
}

fn air(painter: &Painter, camera: &Camera, time: f32) {
    for (n, path) in PATHS.iter().enumerate() {
        let line = curve(camera, path);
        let length: f32 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
        // The paths draw themselves in one after another.
        let drawn = length * ease_out((time - 0.25 - n as f32 * 0.09) / 1.3);
        if drawn <= 1.0 {
            continue;
        }
        const BANDS: usize = 24;
        for band in 0..BANDS {
            let (a, b) = (band as f32 / BANDS as f32, (band + 1) as f32 / BANDS as f32);
            let part = between(&line, a * length, (b * length).min(drawn));
            if part.len() < 2 {
                continue;
            }
            let colour = mix(AIR_IN, AIR, a * 2.6);
            painter.add(Shape::line(
                part.clone(),
                Stroke::new(6.0, fade(colour, 0.12)),
            ));
            painter.add(Shape::line(part, Stroke::new(1.6, fade(colour, 0.9))));
        }
        // Bright pieces travelling with the air.
        const GAP: f32 = 150.0;
        let offset = (time * 95.0 + n as f32 * 57.0) % GAP;
        let mut head = offset;
        while head < drawn {
            let tail = between(&line, head - 20.0, head);
            for (i, pair) in tail.windows(2).enumerate() {
                let t = (i + 1) as f32 / tail.len() as f32;
                painter.line_segment(
                    [pair[0], pair[1]],
                    Stroke::new(1.2 + t, fade(Color32::WHITE, t * 0.9)),
                );
            }
            head += GAP;
        }
    }
}

fn cabinet(painter: &Painter, area: Rect, time: f32) {
    let yaw = -0.52 + (time * 0.55).sin() * 0.08;
    let camera = Camera {
        centre: area.center(),
        scale: area.height() / (2.0 * HALF[1] + 0.40),
        sin: yaw.sin(),
        cos: yaw.cos(),
    };
    let [w, h, d] = HALF;
    let come = ease_out(time / 0.7);

    // The walls behind: back plate, floor and the far side.
    painter.add(Shape::convex_polygon(
        camera.face(-w, -h, w, h, -d),
        fade(Color32::from_rgb(0x1c, 0x16, 0x2b), come),
        Stroke::new(1.0, fade(LINE, come)),
    ));
    for rail in RAILS {
        painter.add(Shape::convex_polygon(
            camera.face(-0.92, rail - 0.025, 0.92, rail + 0.025, -d + 0.05),
            fade(Color32::from_rgb(0x55, 0x52, 0x66), come),
            Stroke::NONE,
        ));
    }
    let heat = ease_out((time - 0.5) / 1.6) * (0.9 + 0.1 * (time * 2.1).sin());
    for (i, [x, y, dw, dh, warm]) in DEVICES.into_iter().enumerate() {
        let shown = ease_out((time - 0.12 - i as f32 * 0.014) / 0.4);
        let lift = (1.0 - shown) * 0.12;
        let (x1, y1) = (x + dw, y + dh);
        let z = -d + 0.2 + lift;
        if warm > 0.0 {
            glow(
                painter,
                camera.project([x + dw / 2.0, y + dh / 2.0, z]),
                vec2(dw, dh) * camera.scale * 1.25,
                fade(mix(WARM, HOT, warm), heat * warm * 0.75),
            );
        }
        let body = mix(Color32::from_rgb(0x3a, 0x37, 0x48), HOT, warm * heat * 0.55);
        let edge = Stroke::new(1.0, fade(Color32::from_white_alpha(38), shown));
        // Top and right side give the block its depth.
        let back = -d + 0.06;
        let top = [[x, y1, back], [x1, y1, back], [x1, y1, z], [x, y1, z]];
        let side = [[x1, y, z], [x1, y, back], [x1, y1, back], [x1, y1, z]];
        for (face, light) in [(top, 0.16), (side, -0.3)] {
            let tone = if light > 0.0 {
                mix(body, Color32::WHITE, light)
            } else {
                mix(body, Color32::BLACK, -light)
            };
            painter.add(Shape::convex_polygon(
                face.map(|p| camera.project(p)).to_vec(),
                fade(tone, shown),
                edge,
            ));
        }
        painter.add(Shape::convex_polygon(
            camera.face(x, y, x1, y1, z),
            fade(body, shown),
            edge,
        ));
    }

    air(painter, &camera, time);

    // Fan in the front low down, grille in the right wall high up.
    let fan = camera.project([-0.34, -1.14, d]);
    let r = 0.2 * camera.scale;
    glow(painter, fan, Vec2::splat(r * 2.0), fade(AIR, 0.25 * come));
    painter.circle_stroke(fan, r, Stroke::new(2.0, fade(AIR, come)));
    for blade in 0..5 {
        let a = time * 7.0 + blade as f32 * std::f32::consts::TAU / 5.0;
        let mid = fan + vec2((a + 0.5).cos(), (a + 0.5).sin()) * r * 0.55;
        let tip = fan + vec2(a.cos(), a.sin()) * r * 0.88;
        painter.add(Shape::line(
            vec![fan, mid, tip],
            Stroke::new(2.0, fade(AIR, come * 0.8)),
        ));
    }
    let grille = |z: f32, y: f32| camera.project([w, y, z]);
    let outline = vec![
        grille(d * 0.8, 0.55),
        grille(-d * 0.8, 0.55),
        grille(-d * 0.8, 1.3),
        grille(d * 0.8, 1.3),
    ];
    painter.add(Shape::convex_polygon(
        outline,
        fade(HOT, 0.22 * come),
        Stroke::new(2.0, fade(HOT, come)),
    ));
    for i in 1..8 {
        let z = d * 0.8 * (1.0 - i as f32 / 4.0);
        painter.line_segment(
            [grille(z, 0.57), grille(z, 1.28)],
            Stroke::new(1.0, fade(HOT, 0.7 * come)),
        );
    }

    // The front edges of the enclosure.
    let edge = Stroke::new(1.0, fade(Color32::from_white_alpha(46), come));
    let mut front = camera.face(-w, -h, w, h, d);
    front.push(front[0]);
    painter.add(Shape::line(front, edge));
    for (x, y) in [(-w, -h), (w, -h), (w, h), (-w, h)] {
        painter.line_segment(
            [camera.project([x, y, -d]), camera.project([x, y, d])],
            edge,
        );
    }
}

fn name(painter: &Painter, at: Pos2, time: f32) {
    let come = ease_out(time / 0.6);
    let mark = 88.0 * (0.75 + 0.25 * come);
    let middle = at + vec2(44.0, 44.0);
    glow(
        painter,
        middle,
        Vec2::splat(96.0),
        fade(tokens::BRAND, 0.16 * come),
    );
    brand::paint_mark(
        painter,
        Rect::from_center_size(middle, Vec2::splat(mark)),
        true,
    );
    // A ring leaves the junction dot, again and again.
    let ring = (time * 0.6).fract();
    painter.circle_stroke(
        middle,
        mark * (0.05 + 0.4 * ring),
        Stroke::new(1.2, fade(tokens::BRAND, (1.0 - ring) * 0.8 * come)),
    );

    let slide = |delay: f32| {
        let t = ease_out((time - delay) / 0.5);
        (vec2((1.0 - t) * -14.0, 0.0), t)
    };
    let strong = |size: f32| FontId::new(size, fonts::strong_family());
    let (shift, a) = slide(0.15);
    let koper = painter.text(
        at + vec2(0.0, 118.0) + shift,
        Align2::LEFT_TOP,
        "Koper",
        strong(46.0),
        fade(brand::MARK_LIGHT, a),
    );
    painter.text(
        koper.right_top(),
        Align2::LEFT_TOP,
        "CAD",
        strong(46.0),
        fade(tokens::BRAND, a),
    );
    let (shift, a) = slide(0.3);
    painter.text(
        at + vec2(2.0, 180.0) + shift,
        Align2::LEFT_TOP,
        format!("BY {}", brand::MAKER.to_uppercase()),
        strong(13.0),
        fade(MUTED, a),
    );
    let (shift, a) = slide(0.45);
    painter.text(
        at + vec2(2.0, 216.0) + shift,
        Align2::LEFT_TOP,
        brand::TAGLINE,
        FontId::proportional(14.0),
        fade(MUTED, a),
    );
}

fn bar(painter: &Painter, rect: Rect, time: f32, progress: f32, text: &str) {
    let track = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 4.0), rect.max);
    painter.rect_filled(track, 2.0, LINE);
    let filled = track.with_max_x(track.left() + track.width() * progress.clamp(0.0, 1.0));
    painter.rect_filled(filled, 2.0, tokens::BRAND);
    // A highlight runs along the filled part, so a long step still moves.
    let sweep = filled.left() + ((time * 0.8).fract() * 1.3) * filled.width();
    let shine = Rect::from_min_max(pos2(sweep - 40.0, track.top()), pos2(sweep, track.bottom()))
        .intersect(filled);
    if shine.is_positive() {
        painter.rect_filled(shine, 2.0, Color32::from_white_alpha(60));
    }
    glow(
        painter,
        filled.right_center(),
        vec2(16.0, 9.0),
        fade(tokens::BRAND, 0.8),
    );
    painter.text(
        track.left_top() - vec2(0.0, 8.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(13.0),
        MUTED,
    );
    painter.text(
        track.right_top() - vec2(0.0, 8.0),
        Align2::RIGHT_BOTTOM,
        format!("{:.0} %", progress.clamp(0.0, 1.0) * 100.0),
        FontId::monospace(12.0),
        MUTED,
    );
}

/// One frame, `time` seconds after the screen came up.
pub(super) fn paint(painter: &Painter, rect: Rect, time: f32, progress: f32, text: &str) {
    painter.rect_filled(rect, 0.0, BACKGROUND);
    let right = Rect::from_min_max(
        pos2(rect.left() + rect.width() * 0.45, rect.top() + 8.0),
        pos2(rect.right() - 16.0, rect.bottom() - 74.0),
    );
    glow(
        painter,
        right.center(),
        right.size() * 0.62,
        fade(WARM, 0.14),
    );
    cabinet(painter, right, time);
    name(painter, rect.min + vec2(52.0, 68.0), time);
    bar(
        painter,
        Rect::from_min_max(
            pos2(rect.left() + 52.0, rect.bottom() - 58.0),
            pos2(rect.right() - 52.0, rect.bottom() - 30.0),
        ),
        time,
        progress,
        text,
    );
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, LINE), StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    #[test]
    fn a_piece_of_a_line_is_cut_at_the_asked_distances() {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(20.0, 0.0)];
        let part = between(&line, 5.0, 15.0);
        assert_eq!(part, vec![pos2(5.0, 0.0), pos2(10.0, 0.0), pos2(15.0, 0.0)]);
        assert!(between(&line, 30.0, 40.0).is_empty());
    }

    #[test]
    fn every_frame_draws_something_finite() {
        let ctx = egui::Context::default();
        novo_theme::apply_with(
            &ctx,
            novo_theme::ThemeChoice::Dark,
            novo_theme::Density::Standard,
        );
        // The first pass builds the fonts.
        for time in [0.0, 0.0, 0.4, 2.0, 60.0] {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(780.0, 440.0));
                paint(ui.painter(), rect, time, 0.5, "Starting");
            });
            out.textures_delta.clear();
            assert!(out.shapes.len() > 20);
        }
    }
}
