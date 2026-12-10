//! A picture of a mounting plate for Claude: plate, rails, ducts, devices (shaded by their power
//! loss, tags on them), and the routed wires. A map for checking, drawn in software: a device
//! that overlaps another, a duct across a rail, hot parts packed together or a plate nearly
//! empty are visible. The wires and shading are planning models, and the answer says so.

use super::render::Canvas;
use image::{Rgb, RgbImage};
use novo_core::{Point, Project, StructureId};
use novo_layout::model;
use novo_routing::look::{lane_shifts_in, shifted};
use std::collections::{BTreeMap, HashMap};

const LONG_SIDE: f64 = 1400.0;
const PLATE: Rgb<u8> = Rgb([245, 245, 240]);
const EDGE: Rgb<u8> = Rgb([90, 90, 90]);
const MARGIN: Rgb<u8> = Rgb([200, 200, 200]);
const RAIL: Rgb<u8> = Rgb([150, 150, 160]);
const DUCT: Rgb<u8> = Rgb([225, 205, 150]);
/// The width of a wire without a size, as the Cabinet window draws it.
const DEFAULT_WIDTH_MM: f64 = 3.0;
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

/// A line a few pixels wide (parallel lines side by side).
fn thick(c: &mut Canvas, a: Point, b: Point, px: i64, color: Rgb<u8>) {
    let step = 1.0 / c.s;
    for k in 0..px {
        let d = (k as f64 - (px - 1) as f64 / 2.0) * step;
        if (a.y - b.y).abs() < 1e-6 {
            c.line(Point::new(a.x, a.y + d), Point::new(b.x, b.y + d), color);
        } else {
            c.line(Point::new(a.x + d, a.y), Point::new(b.x + d, b.y), color);
        }
    }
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
    let by_id: HashMap<u64, &novo_core::Wire> = project.wires().map(|w| (w.id.raw(), w)).collect();
    // One rule with the Cabinet window: colour from the wire's potential (novo_routing::look),
    // width from its cross-section, shared stretches fanned into lanes.
    let px_of = |id: u64| -> i64 {
        let dia = by_id
            .get(&id)
            .and_then(|w| novo_routing::model::wire_section_mm2(project, w))
            .and_then(|sec| novo_routing::model::wire_diameter_mm(Some(sec)))
            .unwrap_or(DEFAULT_WIDTH_MM);
        (dia * s * 0.45).round().clamp(1.0, 5.0) as i64
    };
    let paths: Vec<(u64, Vec<(f64, f64)>)> = routed
        .routes
        .iter()
        .map(|(id, r)| (*id, r.points.iter().map(|p| (p.x, p.y)).collect()))
        .collect();
    let shifts = lane_shifts_in(
        &paths,
        &|id| px_of(id) as f64 / s,
        &novo_routing::model::duct_bands(project, id),
    );
    let mut seen: BTreeMap<&'static str, Rgb<u8>> = BTreeMap::new();
    for (id, pts) in &paths {
        let conductor = by_id
            .get(id)
            .map(|w| novo_checks::potential_look::wire_look(project, &netlist, w).conductor)
            .unwrap_or(novo_routing::look::Conductor::Signal);
        let color = Rgb(conductor.rgb());
        seen.insert(conductor.label(), color);
        let px = px_of(*id);
        let drawn: Vec<Point> = shifted(pts, *id, &shifts)
            .iter()
            .map(|p| Point::new(p.0, p.1))
            .collect();
        for w in drawn.windows(2) {
            thick(&mut c, w[0], w[1], px, color);
        }
    }
    // Duct fill as a percent in each duct's corner (red from 100 %).
    for d in &layout.ducts {
        let Some(df) = routed
            .plans
            .iter()
            .flat_map(|(_, plan)| plan.fill.iter())
            .find(|f| f.duct == d.id)
        else {
            continue;
        };
        let f = d.footprint();
        let color = if df.ratio >= 1.0 { BAD } else { LABEL };
        c.text(
            Point::new(f.x + 0.8, f.y + 0.8),
            &format!("{:.0}%", df.ratio * 100.0),
            1,
            color,
        );
    }
    // Legend: one swatch and name per conductor drawn.
    let mut ly = ph - 5.0 * seen.len() as f64 - 3.0;
    fill(&mut c, 1.0, ly - 2.0, 34.0, ph - ly + 1.0, PLATE);
    for (name, color) in &seen {
        fill(&mut c, 3.0, ly, 4.0, 2.5, *color);
        c.text(Point::new(9.0, ly - 0.5), name, 1, LABEL);
        ly += 5.0;
    }
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(c.img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some((png, s))
}
