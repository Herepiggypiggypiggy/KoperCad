//! Part of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// The distance of a point from the nearest edges of a `width` x `height`
/// surface, as a bench sentence: `12.5 mm from the left edge, 40 mm from the
/// top edge`. The nearest edge is the one a tape measure reaches first.
pub fn from_edges(x: f64, y: f64, (width, height): (f64, f64)) -> String {
    let (h_name, h) = if x <= width - x {
        ("left", x)
    } else {
        ("right", width - x)
    };
    let (v_name, v) = if y <= height - y {
        ("top", y)
    } else {
        ("bottom", height - y)
    };
    format!(
        "{} mm from the {h_name} edge, {} mm from the {v_name} edge",
        mm(h),
        mm(v)
    )
}

/// A saw or punch size at the bench: up to the next 0.5 mm, so the cut-out
/// is never smaller than the part it must clear. A model value like 146.99
/// is float noise from the part data and prints as 147; a size already on a
/// half millimetre (within 0.0005 mm) stays.
pub fn half_mm(v: f64) -> f64 {
    ((v * 2.0 - 1e-3).ceil() / 2.0).max(0.0)
}

pub(super) fn half_shape(s: CutoutShape) -> CutoutShape {
    match s {
        CutoutShape::Round { dia } => CutoutShape::Round { dia: half_mm(dia) },
        CutoutShape::Rect { w, h } => CutoutShape::Rect {
            w: half_mm(w),
            h: half_mm(h),
        },
    }
}

pub(super) fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Turns an offset inside the unrotated footprint into one inside the placed
/// footprint, relative to its top left (rotation is 90 degrees clockwise on
/// the y-down plate, as `drill_table` does).
pub(super) fn local(dx: f64, dy: f64, p: &Placement) -> (f64, f64) {
    if p.rotated {
        (p.size.height - dy, dx)
    } else {
        (dx, dy)
    }
}

/// The number the tiled drilling template gives the hole at `(x, y)` of
/// `source` on `surface`, 0 when the table has no such hole.
pub(super) fn hole_no(
    table: &DrillTable,
    surface: &Surface,
    source: &str,
    x: f64,
    y: f64,
) -> usize {
    table
        .holes
        .iter()
        .find(|h| {
            h.surface == *surface
                && h.source == source
                && (h.x - round2(x)).abs() < 0.011
                && (h.y - round2(y)).abs() < 0.011
        })
        .map_or(0, |h| h.no)
}

/// The rail card's drill lines: where each hole sits along the rail from its
/// start, and the pitch between neighbours with equal steps folded
/// (`164 x 2`), so one rule is walked along the rail once.
pub(super) fn rail_pitch_lines(xs: &[f64], length: f64) -> Vec<String> {
    let mut xs = xs.to_vec();
    xs.sort_by(f64::total_cmp);
    if xs.is_empty() {
        return Vec::new();
    }
    let at: Vec<String> = xs.iter().map(|x| mm(*x)).collect();
    let mut lines = vec![format!(
        "Holes, mm from the rail start: {} (all on the centre line)",
        at.join(", ")
    )];
    let mut steps: Vec<(f64, usize)> = Vec::new();
    for w in xs.windows(2) {
        let d = w[1] - w[0];
        match steps.last_mut() {
            Some((p, n)) if (*p - d).abs() < 0.005 => *n += 1,
            _ => steps.push((d, 1)),
        }
    }
    if !steps.is_empty() {
        let parts: Vec<String> = steps
            .iter()
            .map(|(d, n)| {
                if *n > 1 {
                    format!("{} x {n}", mm(*d))
                } else {
                    mm(*d)
                }
            })
            .collect();
        lines.push(format!("Pitch between holes, mm: {}", parts.join(", ")));
    }
    let last = xs[xs.len() - 1];
    lines.push(format!(
        "Last hole to the rail end: {} mm",
        mm((length - last).max(0.0))
    ));
    lines
}

pub(super) fn hole_line(no: usize, dia: f64, x: f64, y: f64, size: (f64, f64)) -> String {
    let tag = if no > 0 {
        format!("No. {no}  ")
    } else {
        String::new()
    };
    format!("{tag}dia {}: {}", mm(dia), from_edges(x, y, size))
}

pub(super) fn ticks(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|s| (*s).to_owned()).collect()
}

/// What the bench does with a wire row: a core is run with its cable, never
/// cut from hookup wire.
pub fn run_or_cut(w: &WireCut) -> String {
    match w.cable() {
        Some(cable) => format!("run cable {cable}, {} mm", mm(w.cut_mm)),
        None => format!(
            "cut {}{} mm",
            if w.estimated { "about " } else { "" },
            mm(w.cut_mm)
        ),
    }
}

pub(super) fn wire_text(w: &WireCut) -> String {
    if w.cable().is_some() {
        return format!("Run core {} to {}: {}", w.from, w.to, run_or_cut(w));
    }
    format!(
        "Run {} to {}, cut {}{} mm",
        w.from,
        w.to,
        if w.estimated { "about " } else { "" },
        mm(w.cut_mm)
    )
}
