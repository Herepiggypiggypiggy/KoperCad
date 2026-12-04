//! A picture of a mounting plate for Claude: plate, rails, ducts, devices (shaded by their power
//! loss, tags on them), and the routed wires. A map for checking, drawn in software: a device
//! that overlaps another, a duct across a rail, hot parts packed together or a plate nearly
//! empty are visible. The wires and shading are planning models, and the answer says so.

use super::render::Canvas;
use image::{Rgb, RgbImage};
use novo_core::{Point, Project, StructureId};
use novo_emc::EmcClass;
use novo_layout::model;
use std::collections::{BTreeSet, HashMap};

const LONG_SIDE: f64 = 1400.0;
const PLATE: Rgb<u8> = Rgb([245, 245, 240]);
const EDGE: Rgb<u8> = Rgb([90, 90, 90]);
const MARGIN: Rgb<u8> = Rgb([200, 200, 200]);
const RAIL: Rgb<u8> = Rgb([150, 150, 160]);
const DUCT: Rgb<u8> = Rgb([225, 205, 150]);
/// Gap between wires that share a path, in mm on the plate.
const LANE_MM: f64 = 1.6;

/// The colour of a wire by its function (the EMC class, which comes from its potential).
fn class_color(class: EmcClass) -> Rgb<u8> {
    match class {
        EmcClass::Power => Rgb([20, 20, 20]),
        EmcClass::Motor => Rgb([190, 0, 170]),
        EmcClass::Control => Rgb([30, 90, 220]),
        EmcClass::Analog => Rgb([0, 160, 200]),
        EmcClass::Fieldbus => Rgb([120, 60, 200]),
        EmcClass::Safety => Rgb([230, 170, 0]),
        EmcClass::Earth => Rgb([0, 150, 60]),
    }
}

/// One straight piece of a route, for finding the wires that lie on top of each other.
struct Piece {
    wire: u64,
    index: usize,
    horizontal: bool,
    at: f64,
    lo: f64,
    hi: f64,
}

/// A sideways shift per (wire, segment): wires that share a stretch of path fan out
/// side by side instead of drawing over each other.
fn lane_shifts(routes: &[(u64, Vec<Point>)]) -> HashMap<(u64, usize), f64> {
    let mut pieces: Vec<Piece> = Vec::new();
    for (wire, pts) in routes {
        for (index, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            if (a.y - b.y).abs() < 1e-6 && (a.x - b.x).abs() > 1e-6 {
                pieces.push(Piece {
                    wire: *wire,
                    index,
                    horizontal: true,
                    at: a.y,
                    lo: a.x.min(b.x),
                    hi: a.x.max(b.x),
                });
            } else if (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() > 1e-6 {
                pieces.push(Piece {
                    wire: *wire,
                    index,
                    horizontal: false,
                    at: a.x,
                    lo: a.y.min(b.y),
                    hi: a.y.max(b.y),
                });
            }
        }
    }
    let mut out = HashMap::new();
    for p in &pieces {
        let mut mates: Vec<&Piece> = pieces
            .iter()
            .filter(|q| {
                q.horizontal == p.horizontal
                    && (q.at - p.at).abs() < LANE_MM * 0.5
                    && q.lo < p.hi - 0.5
                    && p.lo < q.hi - 0.5
            })
            .collect();
        if mates.len() < 2 {
            continue;
        }
        mates.sort_by_key(|q| (q.wire, q.index));
        let rank = mates
            .iter()
            .position(|q| q.wire == p.wire && q.index == p.index)
            .unwrap_or(0);
        out.insert(
            (p.wire, p.index),
            (rank as f64 - (mates.len() as f64 - 1.0) / 2.0) * LANE_MM,
        );
    }
    out
}

/// The wire drawn with its shared stretches moved aside; the pieces stay joined.
fn shifted(pts: &[Point], wire: u64, shifts: &HashMap<(u64, usize), f64>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for (i, w) in pts.windows(2).enumerate() {
        let d = shifts.get(&(wire, i)).copied().unwrap_or(0.0);
        let (a, b) = (w[0], w[1]);
        let (a, b) = if (a.y - b.y).abs() < 1e-6 {
            (Point::new(a.x, a.y + d), Point::new(b.x, b.y + d))
        } else {
            (Point::new(a.x + d, a.y), Point::new(b.x + d, b.y))
        };
        out.push(a);
        out.push(b);
    }
    out
}
const GUESS: Rgb<u8> = Rgb([230, 120, 0]);
const BAD: Rgb<u8> = Rgb([210, 0, 0]);
const LABEL: Rgb<u8> = Rgb([20, 20, 20]);

fn fill(c: &mut Canvas, x: f64, y: f64, w: f64, h: f64, color: Rgb<u8>) {
    let (x0, y0) = c.px(Point::new(x, y));
    let (x1, y1) = c.px(Point::new(x + w, y + h));
    for py in y0.min(y1)..=y0.max(y1) {
        for px in x0.min(x1)..=x0.max(x1) {
            c.dot(px, py, color);
        }
    }
}

fn outline(c: &mut Canvas, x: f64, y: f64, w: f64, h: f64, color: Rgb<u8>) {
    c.poly(
        &[
            Point::new(x, y),
            Point::new(x + w, y),
            Point::new(x + w, y + h),
            Point::new(x, y + h),
        ],
        true,
        color,
    );
}

/// White to red by loss: 0 W plain, 40 W and above full.
fn heat(loss_w: f64) -> Rgb<u8> {
    let t = (loss_w / 40.0).clamp(0.0, 1.0);
    let f = |from: f64, to: f64| (from + (to - from) * t) as u8;
    Rgb([f(235.0, 235.0), f(235.0, 90.0), f(235.0, 80.0)])
}

/// The plate as a PNG and the scale (pixels per mm); `None` when it has no plate.
pub fn cabinet_png(project: &Project, id: StructureId) -> Option<(Vec<u8>, f64)> {
    let layout = model::load(project, id)?;
    let (pw, ph) = (layout.plate.width, layout.plate.height);
    let s = LONG_SIDE / pw.max(ph);
    let mut c = Canvas {
        img: RgbImage::from_pixel(
            (pw * s) as u32 + 1,
            (ph * s) as u32 + 1,
            Rgb([255, 255, 255]),
        ),
        s,
    };
    fill(&mut c, 0.0, 0.0, pw, ph, PLATE);
    let mut x = 100.0;
    while x < pw {
        c.text(Point::new(x, 1.0), &format!("{x:.0}"), 1, MARGIN);
        x += 100.0;
    }
    let mut y = 100.0;
    while y < ph {
        c.text(Point::new(1.0, y), &format!("{y:.0}"), 1, MARGIN);
        y += 100.0;
    }
    let u = layout.plate.usable();
    outline(&mut c, u.x, u.y, u.w, u.h, MARGIN);
    outline(&mut c, 0.0, 0.0, pw, ph, EDGE);
    for d in &layout.ducts {
        let f = d.footprint();
        fill(&mut c, f.x, f.y, f.w, f.h, DUCT);
        outline(&mut c, f.x, f.y, f.w, f.h, EDGE);
    }
    for r in &layout.rails {
        let (a, b) = if r.vertical {
            (Point::new(r.x, r.y), Point::new(r.x, r.y + r.length))
        } else {
            (Point::new(r.x, r.y), Point::new(r.x + r.length, r.y))
        };
        c.line(a, b, RAIL);
    }
    let specs = novo_layout::rules::model::specs(project, id);
    let report = layout.report();
    for p in &layout.placements {
        if layout.off_plate.contains_key(&p.id) {
            continue;
        }
        let f = p.footprint();
        let loss = specs
            .iter()
            .find(|sp| sp.id == p.id)
            .and_then(|sp| sp.loss_w)
            .unwrap_or(0.0);
        fill(&mut c, f.x, f.y, f.w, f.h, heat(loss));
        let bad = report
            .collisions
            .iter()
            .any(|(a, b)| *a == p.id || *b == p.id)
            || report.outside.contains(&p.id);
        outline(
            &mut c,
            f.x,
            f.y,
            f.w,
            f.h,
            if bad {
                BAD
            } else if p.size.guessed {
                GUESS
            } else {
                EDGE
            },
        );
        let tag = project
            .device(novo_core::DeviceId::from(p.id))
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        c.text(Point::new(f.x + 1.5, f.y + 1.5), &tag, 1, LABEL);
    }
    let routed = novo_routing::model::route_project(project);
    let netlist = project.netlist();
    let class_of: HashMap<u64, EmcClass> = novo_emc::project::input_of(project, &netlist)
        .runs
        .iter()
        .map(|r| (r.id, r.class))
        .collect();
    let paths: Vec<(u64, Vec<Point>)> = routed
        .routes
        .iter()
        .map(|(id, r)| (*id, r.points.iter().map(|p| Point::new(p.x, p.y)).collect()))
        .collect();
    let shifts = lane_shifts(&paths);
    let mut seen: BTreeSet<EmcClass> = BTreeSet::new();
    for (id, pts) in &paths {
        let class = class_of.get(id).copied().unwrap_or(EmcClass::Control);
        seen.insert(class);
        c.poly(&shifted(pts, *id, &shifts), false, class_color(class));
    }
    // Legend: one swatch and name per wire function drawn.
    let mut ly = ph - 5.0 * seen.len() as f64 - 3.0;
    fill(&mut c, 1.0, ly - 2.0, 34.0, ph - ly + 1.0, PLATE);
    for class in &seen {
        fill(&mut c, 3.0, ly, 4.0, 2.5, class_color(*class));
        c.text(Point::new(9.0, ly - 0.5), class.label(), 1, LABEL);
        ly += 5.0;
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(c.img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some((png, s))
}
