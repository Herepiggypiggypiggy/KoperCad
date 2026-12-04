//! A picture of a mounting plate for Claude: plate, rails, ducts, devices (shaded by their power
//! loss, tags on them), and the routed wires. A map for checking, drawn in software: a device
//! that overlaps another, a duct across a rail, hot parts packed together or a plate nearly
//! empty are visible. The wires and shading are planning models, and the answer says so.

use super::render::Canvas;
use image::{Rgb, RgbImage};
use novo_core::{Point, PotentialKind, Project, StructureId};
use novo_emc::EmcClass;
use novo_layout::model;
use std::collections::{BTreeMap, HashMap};

const LONG_SIDE: f64 = 1400.0;
const PLATE: Rgb<u8> = Rgb([245, 245, 240]);
const EDGE: Rgb<u8> = Rgb([90, 90, 90]);
const MARGIN: Rgb<u8> = Rgb([200, 200, 200]);
const RAIL: Rgb<u8> = Rgb([150, 150, 160]);
const DUCT: Rgb<u8> = Rgb([225, 205, 150]);
/// The colour of a wire by function (the EMC class, for wires without a potential).
fn class_color(class: EmcClass) -> Rgb<u8> {
    match class {
        EmcClass::Power => Rgb([100, 100, 105]),
        EmcClass::Motor => Rgb([190, 0, 170]),
        EmcClass::Control => Rgb([30, 90, 220]),
        EmcClass::Analog => Rgb([240, 120, 170]),
        EmcClass::Fieldbus => Rgb([120, 60, 200]),
        EmcClass::Safety => Rgb([230, 190, 0]),
        EmcClass::Earth => Rgb([0, 150, 60]),
    }
}

/// How one wire is drawn: the legend name and the colour. A wire on a potential is coloured
/// by the potential (L1 brown, L2 orange, L3 grey, N light blue, PE green, DC plus red, DC
/// minus / 0 V black); any other wire by its function.
fn look(
    project: &Project,
    netlist: &novo_core::Netlist,
    wire: &novo_core::Wire,
    class: EmcClass,
) -> (String, Rgb<u8>) {
    let pot = netlist
        .potential_of(wire.from)
        .or_else(|| netlist.potential_of(wire.to))
        .and_then(|p| project.potential(p));
    let name = pot.map(|p| p.name.to_uppercase()).unwrap_or_default();
    // The phase: from the potential's name, else the wire number, else the pin names at its
    // ends (L1/T1/U, L2/T2/V, L3/T3/W; and 1-2, 3-4, 5-6 on a three-pole power device).
    let pin_phase = |end: novo_core::Endpoint| -> Option<&'static str> {
        let pr = end.as_pin()?;
        let sym = project.symbol(pr.symbol)?;
        let pin = sym.pins.get(usize::from(pr.pin))?.name.to_uppercase();
        let by_name = match pin.as_str() {
            "L1" | "T1" | "U" | "U1" => Some("L1"),
            "L2" | "T2" | "V" | "V1" => Some("L2"),
            "L3" | "T3" | "W" | "W1" => Some("L3"),
            _ => None,
        };
        by_name.or(match (class, pin.as_str()) {
            (EmcClass::Power, "1" | "2") => Some("L1"),
            (EmcClass::Power, "3" | "4") => Some("L2"),
            (EmcClass::Power, "5" | "6") => Some("L3"),
            _ => None,
        })
    };
    let phase = |n: &str| {
        let n = if n.is_empty() {
            wire.number.clone().unwrap_or_default().to_uppercase()
        } else {
            n.to_owned()
        };
        ["L1", "L2", "L3"]
            .into_iter()
            .find(|p| n.contains(p))
            .or_else(|| {
                if matches!(class, EmcClass::Power | EmcClass::Motor) {
                    pin_phase(wire.from).or_else(|| pin_phase(wire.to))
                } else {
                    None
                }
            })
    };
    match pot.map(|p| p.kind) {
        Some(PotentialKind::Line) | None | Some(PotentialKind::Signal)
            if phase(&name).is_some() =>
        {
            match phase(&name) {
                Some("L1") => ("L1".into(), Rgb([140, 80, 30])),
                Some("L2") => ("L2".into(), Rgb([240, 140, 0])),
                _ => ("L3".into(), Rgb([95, 95, 105])),
            }
        }
        Some(PotentialKind::Neutral) => ("N".into(), Rgb([0, 190, 200])),
        Some(PotentialKind::ProtectiveEarth) | Some(PotentialKind::Pen) => {
            ("PE".into(), Rgb([0, 150, 60]))
        }
        Some(PotentialKind::DcPositive) => ("DC +".into(), Rgb([210, 40, 40])),
        Some(PotentialKind::DcNegative) => ("0 V".into(), Rgb([0, 0, 0])),
        _ => (class.label().to_owned(), class_color(class)),
    }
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

/// Gap between wires that share a path, in mm on the plate.
const LANE_MM: f64 = 2.2;

/// One straight piece of a route, for finding the wires that lie on top of each other.
struct Piece {
    wire: u64,
    index: usize,
    horizontal: bool,
    at: f64,
    lo: f64,
    hi: f64,
}

/// A sideways shift per (wire, segment): wires that share a stretch of path fan out side
/// by side instead of drawing over each other.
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

/// The wire with its shared stretches moved aside. Neighbouring pieces meet at the corner
/// of their moved lines, so every part stays horizontal or vertical; the two ends stay on
/// their terminals.
fn shifted(pts: &[Point], wire: u64, shifts: &HashMap<(u64, usize), f64>) -> Vec<Point> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let lines: Vec<(bool, f64, Point, Point)> = pts
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let d = shifts.get(&(wire, i)).copied().unwrap_or(0.0);
            let horizontal = (w[0].y - w[1].y).abs() < 1e-6;
            let across = if horizontal { w[0].y + d } else { w[0].x + d };
            (horizontal, across, w[0], w[1])
        })
        .collect();
    let mut out = vec![pts[0]];
    let first = &lines[0];
    out.push(if first.0 {
        Point::new(first.2.x, first.1)
    } else {
        Point::new(first.1, first.2.y)
    });
    for pair in lines.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.0 != b.0 {
            let (h, v) = if a.0 { (a, b) } else { (b, a) };
            out.push(Point::new(v.1, h.1));
        } else {
            let at = a.3;
            if a.0 {
                out.push(Point::new(at.x, a.1));
                out.push(Point::new(at.x, b.1));
            } else {
                out.push(Point::new(a.1, at.y));
                out.push(Point::new(b.1, at.y));
            }
        }
    }
    let last = &lines[lines.len() - 1];
    out.push(if last.0 {
        Point::new(last.3.x, last.1)
    } else {
        Point::new(last.1, last.3.y)
    });
    out.push(*pts.last().unwrap_or(&pts[0]));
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
    let class = |id: u64| class_of.get(&id).copied().unwrap_or(EmcClass::Control);
    // Per wire: legend name, colour, and a line width from its cross-section (more
    // current, thicker; a wire without a size is drawn at the default).
    let looks: HashMap<u64, (String, Rgb<u8>, i64)> = project
        .wires()
        .map(|w| {
            let (name, color) = look(project, &netlist, w, class(w.id.raw()));
            let dia = novo_routing::model::wire_diameter_mm(novo_routing::model::wire_section_mm2(
                project, w,
            ))
            .unwrap_or(3.0);
            let px = (dia * s * 0.45).round().clamp(1.0, 5.0) as i64;
            (w.id.raw(), (name, color, px))
        })
        .collect();
    let look_of = |id: u64| {
        looks
            .get(&id)
            .cloned()
            .unwrap_or_else(|| (class(id).label().to_owned(), class_color(class(id)), 2))
    };
    // Ducts: how full each is, as a percent in its corner (red from 100 %).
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
    // Wires, one by one: colour by potential or function, width by cross-section, shared
    // stretches fanned into lanes.
    let paths: Vec<(u64, Vec<Point>)> = routed
        .routes
        .iter()
        .map(|(id, r)| (*id, r.points.iter().map(|p| Point::new(p.x, p.y)).collect()))
        .collect();
    let shifts = lane_shifts(&paths);
    let mut seen: BTreeMap<String, Rgb<u8>> = BTreeMap::new();
    for (id, pts) in &paths {
        let (name, color, px) = look_of(*id);
        seen.insert(name, color);
        for w in shifted(pts, *id, &shifts).windows(2) {
            thick(&mut c, w[0], w[1], px, color);
        }
    }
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
