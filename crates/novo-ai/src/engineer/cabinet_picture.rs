//! A picture of a mounting plate for Claude: plate, rails, ducts, devices (shaded by their power
//! loss, tags on them), and the routed wires. A map for checking, drawn in software: a device
//! that overlaps another, a duct across a rail, hot parts packed together or a plate nearly
//! empty are visible. The wires and shading are planning models, and the answer says so.

use super::render::Canvas;
use image::{Rgb, RgbImage};
use novo_core::{Point, Project, StructureId};
use novo_layout::model;

const LONG_SIDE: f64 = 1400.0;
const PLATE: Rgb<u8> = Rgb([245, 245, 240]);
const EDGE: Rgb<u8> = Rgb([90, 90, 90]);
const MARGIN: Rgb<u8> = Rgb([200, 200, 200]);
const RAIL: Rgb<u8> = Rgb([150, 150, 160]);
const DUCT: Rgb<u8> = Rgb([225, 205, 150]);
const WIRE: Rgb<u8> = Rgb([30, 90, 220]);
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
    for route in routed.routes.values() {
        let pts: Vec<Point> = route.points.iter().map(|p| Point::new(p.x, p.y)).collect();
        c.poly(&pts, false, WIRE);
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(c.img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some((png, s))
}
