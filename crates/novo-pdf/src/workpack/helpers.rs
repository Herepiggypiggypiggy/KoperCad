//! Moved out of the former single-file `workpack.rs`; no behaviour change.

use super::*;

/// Scales a template is drawn at when it does not fit at 1:1.
pub(super) const SCALES: [f64; 6] = [2.0, 2.5, 5.0, 10.0, 20.0, 50.0];

/// The scale a `width` x `height` template is drawn at inside an area: `1.0`
/// when it fits, else the next 1:n of [`SCALES`] that does (the last one if
/// none does).
pub fn template_scale(width: f64, height: f64, area_w: f64, area_h: f64) -> f64 {
    if width <= area_w && height <= area_h {
        return 1.0;
    }
    SCALES
        .iter()
        .map(|n| 1.0 / n)
        .find(|s| width * s <= area_w && height * s <= area_h)
        .unwrap_or(1.0 / SCALES[SCALES.len() - 1])
}

pub(super) fn scale_text(s: f64) -> String {
    if s >= 0.9999 {
        "1:1 true size, if printed at 100 %".to_owned()
    } else {
        format!("scale 1:{}, NOT true size", mm(1.0 / s))
    }
}

/// The second line under a scaled template's heading.
pub(super) const SCALE_HINT: &str = "Measure from the list; the ruler below is true size";

/// Wraps `s` to `width` mm at text `height` (Helvetica averages about half
/// its height per character).
pub(super) fn wrap(s: &str, width: f64, height: f64) -> Vec<String> {
    let per_line = (width / (height * 0.5)).floor().max(10.0) as usize;
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > per_line {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(crate) fn clip(s: &str, width: f64, height: f64) -> String {
    let per_line = (width / (height * 0.5)).floor().max(4.0) as usize;
    if s.chars().count() <= per_line {
        s.to_owned()
    } else {
        let mut t: String = s.chars().take(per_line - 3).collect();
        t.push_str("...");
        t
    }
}

pub(crate) fn rect(m: &mut Marks, layer: Layer, min: (f64, f64), max: (f64, f64)) {
    m.shapes.push((layer, MarkShape::Rect { min, max }));
}

pub(crate) fn dashed(m: &mut Marks, layer: Layer, a: (f64, f64), b: (f64, f64)) {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let n = (len / 4.0).floor().max(1.0) as usize;
    for i in 0..n {
        let (t0, t1) = (i as f64 / n as f64, (i as f64 + 0.55) / n as f64);
        let p = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        line(m, layer, p(t0), p(t1));
    }
}

/// Wrapped lines from `y` down to `bottom`; returns the next y and how many
/// lines did not fit.
pub(super) fn lines_down(
    m: &mut Marks,
    x: f64,
    mut y: f64,
    width: f64,
    bottom: f64,
    h: f64,
    items: &[String],
) -> (f64, usize) {
    let mut left = 0;
    for item in items {
        for l in wrap(item, width, h) {
            if y + h > bottom {
                left += 1;
            } else {
                text(m, (x, y), h, HAlign::Left, false, l);
                y += h * 1.4;
            }
        }
    }
    (y, left)
}

pub(super) fn tick_row(m: &mut Marks, x: f64, y: f64, labels: &[String]) {
    let mut x = x;
    for l in labels {
        rect(m, Layer::Table, (x, y), (x + BOX_MM, y + BOX_MM));
        text(
            m,
            (x + BOX_MM + 2.0, y + 1.2),
            3.6,
            HAlign::Left,
            false,
            l.clone(),
        );
        x += BOX_MM + 2.0 + l.chars().count() as f64 * 1.9 + 8.0;
    }
    text(
        m,
        (CARD_X + CARD_W - 4.0, y + 1.2),
        3.0,
        HAlign::Right,
        false,
        "Checked by ________  Date ________",
    );
}
