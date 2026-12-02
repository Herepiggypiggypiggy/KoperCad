//! Moved out of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Tallest the rail strip may be on a card, all windows together.
pub(super) const RAIL_STRIP_MAX_MM: f64 = 62.0;
/// Scales a rail strip may be drawn at, largest first.
pub(super) const RAIL_SCALES: [f64; 6] = [1.0, 0.5, 0.4, 0.2, 0.1, 0.05];
/// Room above a window for the hole positions and below it for the pitch.
pub(super) const RAIL_LABEL_ABOVE_MM: f64 = 8.0;
pub(super) const RAIL_LABEL_BELOW_MM: f64 = 9.0;
pub(super) const RAIL_WINDOW_GAP_MM: f64 = 4.0;

/// How a rail strip is laid out on a card: the scale, the window length in
/// rail millimetres, and how many windows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailStripPlan {
    pub scale: f64,
    pub window_mm: f64,
    pub windows: usize,
    /// Height of all windows with their labels.
    pub height_mm: f64,
}

/// The largest scale at which a `length` x `band` mm rail fits `width` x
/// `max_h` mm of card, cut into windows of whole 10 mm when it is longer
/// than one line.
pub fn rail_strip_plan(length: f64, band: f64, width: f64, max_h: f64) -> RailStripPlan {
    let each = |s: f64| band * s + RAIL_LABEL_ABOVE_MM + RAIL_LABEL_BELOW_MM;
    let make = |s: f64| {
        let window = ((width / s / 10.0).floor() * 10.0).max(10.0);
        let windows = ((length / window).ceil() as usize).max(1);
        RailStripPlan {
            scale: s,
            window_mm: window,
            windows,
            height_mm: windows as f64 * each(s) + (windows - 1) as f64 * RAIL_WINDOW_GAP_MM,
        }
    };
    RAIL_SCALES
        .iter()
        .map(|&s| make(s))
        .find(|p| p.height_mm <= max_h)
        .unwrap_or_else(|| make(RAIL_SCALES[RAIL_SCALES.len() - 1]))
}

pub(super) struct RailStrip {
    /// Bottom of the last window with its labels.
    pub(super) bottom: f64,
}

/// Draws the rail of `t` with its left at `x` and its top at `y`: windows of
/// the rail at one scale, each with the hole positions from the rail start
/// above it, the devices clipped on it, and the pitch between holes under it.
pub(super) fn rail_strip(m: &mut Marks, t: &Template, x: f64, y: f64, aw: f64) -> RailStrip {
    let plan = rail_strip_plan(t.width, t.height, aw, RAIL_STRIP_MAX_MM);
    let s = plan.scale;
    let h = t.height * s;
    text(
        m,
        (x - 8.0, y),
        2.8,
        HAlign::Left,
        true,
        if s >= 0.9999 {
            format!("Rail strip, {}", scale_text(s))
        } else {
            format!("Rail strip, {}. {SCALE_HINT}", scale_text(s))
        },
    );
    let mut top = y + 4.0;
    let mut holes: Vec<&novo_layout::workpack::TemplateHole> = t.holes.iter().collect();
    holes.sort_by(|a, b| a.x.total_cmp(&b.x));
    for k in 0..plan.windows {
        let a = k as f64 * plan.window_mm;
        let b = (a + plan.window_mm).min(t.width);
        let oy = top + RAIL_LABEL_ABOVE_MM;
        let px = |along: f64| x + (along - a) * s;
        rect(m, Layer::Rails, (px(a), oy), (px(b), oy + h));
        line(
            m,
            Layer::Rails,
            (px(a), oy + h / 2.0),
            (px(b), oy + h / 2.0),
        );
        if plan.windows > 1 {
            text(
                m,
                (px(a), oy + h + 0.8),
                2.2,
                HAlign::Left,
                false,
                format!("rail {} to {} mm", mm(a), mm(b)),
            );
        }
        // Devices clipped here, cut at the window edges.
        for c in &t.clips {
            let (c0, c1) = (c.at.max(a), (c.at + c.len).min(b));
            if c1 <= c0 {
                continue;
            }
            rect(
                m,
                Layer::Devices,
                (px(c0), oy + h * 0.15),
                (px(c1), oy + h * 0.85),
            );
            let label = c.short();
            if (c1 - c0) * s >= label.chars().count() as f64 * 1.3 + 1.0 {
                text(
                    m,
                    (px((c0 + c1) / 2.0), oy + h * 0.85 - 3.0),
                    2.4,
                    HAlign::Center,
                    false,
                    label.to_owned(),
                );
            }
        }
        // Holes of this window: cross, circle, number, position above.
        let mut last_label = f64::NEG_INFINITY;
        let mut prev: Option<f64> = None;
        for hole in &holes {
            if hole.x < a - 1e-9 || hole.x > b + 1e-9 || (hole.x >= b - 1e-9 && b < t.width) {
                continue;
            }
            let (cx, cy) = (px(hole.x), oy + hole.y * s);
            let r = hole.dia / 2.0 * s;
            m.shapes.push((
                Layer::Holes,
                MarkShape::Circle {
                    centre: (cx, cy),
                    radius: r,
                },
            ));
            line(m, Layer::Holes, (cx - r - 3.0, cy), (cx + r + 3.0, cy));
            line(m, Layer::Holes, (cx, cy - r - 3.0), (cx, cy + r + 3.0));
            line(m, Layer::Dimensions, (cx, oy - 1.5), (cx, oy));
            if cx - last_label >= 9.0 {
                text(m, (cx, oy - 5.0), 2.4, HAlign::Center, false, mm(hole.x));
                last_label = cx;
            }
            if hole.no > 0 && s >= 0.3 {
                text(
                    m,
                    (cx + r + 1.5, cy - r - 3.6),
                    2.6,
                    HAlign::Left,
                    true,
                    format!("{}", hole.no),
                );
            }
            // Pitch chain under the strip: a dimension line from the hole
            // before it, its value between them when it fits.
            let dim_y = oy + h + 5.0;
            if let Some(p) = prev {
                let (xa, xb) = (px(p), cx);
                line(m, Layer::Dimensions, (xa, dim_y), (xb, dim_y));
                line(m, Layer::Dimensions, (xa, dim_y - 1.2), (xa, dim_y + 1.2));
                line(m, Layer::Dimensions, (xb, dim_y - 1.2), (xb, dim_y + 1.2));
                let value = mm(hole.x - p);
                if xb - xa >= value.chars().count() as f64 * 1.3 + 2.0 {
                    text(
                        m,
                        ((xa + xb) / 2.0, dim_y + 1.4),
                        2.4,
                        HAlign::Center,
                        false,
                        value,
                    );
                }
            }
            prev = Some(hole.x);
        }
        top = oy + h + RAIL_LABEL_BELOW_MM + RAIL_WINDOW_GAP_MM;
    }
    RailStrip {
        bottom: top - RAIL_WINDOW_GAP_MM,
    }
}
