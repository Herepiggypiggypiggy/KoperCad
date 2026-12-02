//! Moved out of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Draws `t` with its top left at `(ox, oy)` on the page at scale `s`.
pub(super) fn draw_template(m: &mut Marks, t: &Template, ox: f64, oy: f64, s: f64) {
    let map = |x: f64, y: f64| (ox + x * s, oy + y * s);
    let (w, h) = (t.width * s, t.height * s);
    rect(
        m,
        if t.rail { Layer::Rails } else { Layer::Devices },
        (ox, oy),
        (ox + w, oy + h),
    );
    if t.rail {
        line(m, Layer::Rails, (ox, oy + h / 2.0), (ox + w, oy + h / 2.0));
        // Each clipped device as a box on the strip with its designation,
        // as wide as the device is along the rail.
        for c in &t.clips {
            // A device that starts before the rail or runs past its end is cut
            // at the strip's ends here; the note lists the raw distances.
            let (x0, x1) = (ox + c.at.max(0.0) * s, ox + (c.at + c.len).min(t.width) * s);
            if x1 <= x0 {
                continue;
            }
            rect(m, Layer::Devices, (x0, oy + h * 0.15), (x1, oy + h * 0.85));
            let label = c.short();
            // Text in the lower half of the box, clear of the hole numbers above the holes. Text the box can hold; a narrow box keeps its outline only.
            if x1 - x0 >= label.chars().count() as f64 * 1.3 + 1.0 {
                text(
                    m,
                    ((x0 + x1) / 2.0, oy + h * 0.85 - 3.0),
                    2.4,
                    HAlign::Center,
                    false,
                    label.to_owned(),
                );
            }
        }
    }
    let tick = |m: &mut Marks, a: (f64, f64), b: (f64, f64)| line(m, Layer::Dimensions, a, b);
    let mut xs: Vec<f64> = t.holes.iter().map(|h| h.x).collect();
    if let Some(c) = &t.cutout {
        xs.push(c.x);
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    // A cut-out template has no holes: its two axis numbers are the cross
    // hair's distances from the frame's corner, so they carry the unit.
    let unit = if t.holes.is_empty() && t.cutout.is_some() && !t.rail {
        " mm"
    } else {
        ""
    };
    let mut last_x = f64::NEG_INFINITY;
    for x in xs {
        let (px, _) = map(x, 0.0);
        tick(m, (px, oy - 1.5), (px, oy));
        if px - last_x >= 9.0 {
            text(
                m,
                (px, oy - 5.0),
                2.4,
                HAlign::Center,
                false,
                format!("{}{unit}", mm(x)),
            );
            last_x = px;
        }
    }
    if !t.rail {
        let mut ys: Vec<f64> = t.holes.iter().map(|h| h.y).collect();
        if let Some(c) = &t.cutout {
            ys.push(c.y);
        }
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let mut last_y = f64::NEG_INFINITY;
        for y in ys {
            let (_, py) = map(0.0, y);
            tick(m, (ox - 1.5, py), (ox, py));
            if py - last_y >= 4.0 {
                text(
                    m,
                    (ox - 2.2, py - 1.0),
                    2.4,
                    HAlign::Right,
                    false,
                    format!("{}{unit}", mm(y)),
                );
                last_y = py;
            }
        }
    }
    let cross = |m: &mut Marks, p: (f64, f64), (ax, ay): (f64, f64)| {
        line(m, Layer::Holes, (p.0 - ax, p.1), (p.0 + ax, p.1));
        line(m, Layer::Holes, (p.0, p.1 - ay), (p.0, p.1 + ay));
    };
    for hole in &t.holes {
        let p = map(hole.x, hole.y);
        let r = hole.dia / 2.0 * s;
        m.shapes.push((
            Layer::Holes,
            MarkShape::Circle {
                centre: p,
                radius: r,
            },
        ));
        cross(m, p, (r + 3.0, r + 3.0));
        if hole.no > 0 {
            text(
                m,
                (p.0 + r + 1.5, p.1 - r - 3.6),
                2.6,
                HAlign::Left,
                true,
                format!("{}", hole.no),
            );
        }
    }
    if let Some(c) = &t.cutout {
        let p = map(c.x, c.y);
        match c.shape {
            CutoutShape::Rect { w, h } => rect(
                m,
                Layer::Cutouts,
                (p.0 - w * s / 2.0, p.1 - h * s / 2.0),
                (p.0 + w * s / 2.0, p.1 + h * s / 2.0),
            ),
            CutoutShape::Round { dia } => m.shapes.push((
                Layer::Cutouts,
                MarkShape::Circle {
                    centre: p,
                    radius: dia * s / 2.0,
                },
            )),
        }
        // Each arm reaches 3 mm past the outline on its own axis, so a wide
        // slot does not throw a vertical line far out of its frame.
        let arm = match c.shape {
            CutoutShape::Rect { w, h } => (w * s / 2.0 + 3.0, h * s / 2.0 + 3.0),
            CutoutShape::Round { dia } => (dia * s / 2.0 + 3.0, dia * s / 2.0 + 3.0),
        };
        cross(m, p, arm);
    }
    text(
        m,
        (ox, oy + h + 1.5),
        2.6,
        HAlign::Left,
        false,
        t.caption.clone(),
    );
}
