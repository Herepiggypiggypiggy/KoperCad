//! Findings and the cheap checks run on every screen: layout, text, blank and changed pictures.

use std::path::Path;

use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub(crate) struct Finding {
    pub severity: &'static str,
    pub kind: &'static str,
    pub area: String,
    pub title: String,
    pub scenario: String,
    pub size: String,
    pub steps: Vec<String>,
    pub expected: String,
    pub saw: String,
    pub screenshot: Option<String>,
}

impl Finding {
    pub(crate) fn json(&self, id: usize) -> Value {
        json!({
            "id": format!("F-{id:03}"),
            "severity": self.severity,
            "kind": self.kind,
            "area": self.area,
            "title": self.title,
            "scenario": self.scenario,
            "size": self.size,
            "steps": self.steps,
            "expected": self.expected,
            "saw": self.saw,
            "screenshot": self.screenshot,
        })
    }
}

// ---- cheap checks -------------------------------------------------------

pub(crate) fn rect(n: &Value) -> Option<[f64; 4]> {
    let r = n["rect"].as_array()?;
    Some([
        r[0].as_f64()?,
        r[1].as_f64()?,
        r[2].as_f64()?,
        r[3].as_f64()?,
    ])
}

/// A label for matching: icon glyphs (private-use characters) dropped, trimmed, lower case.
pub(crate) fn norm(label: &str) -> String {
    label
        .chars()
        .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
        .collect::<String>()
        .trim()
        .to_lowercase()
}

pub(crate) fn interactive(role: &str) -> bool {
    matches!(
        role.to_lowercase().as_str(),
        "button"
            | "menuitem"
            | "checkbox"
            | "radiobutton"
            | "textinput"
            | "combobox"
            | "slider"
            | "tab"
            | "link"
            | "switch"
    )
}

/// What the layout check found, as (severity, kind, title, detail).
pub(crate) type Hit = (&'static str, &'static str, String, String);

/// Longest plain label, in words, before it counts as explanation text. Explanations
/// belong behind a window's "?" (`window_help`); a label, a value or a result is shorter.
pub(crate) const TEXT_WORDS: usize = 8;

/// Longest neighbour, in words, that makes a long label a data table cell.
pub(crate) const CELL_NEIGHBOUR_WORDS: usize = 4;

/// Explanation text on screen: labels (not buttons, fields or menus) of more
/// than `max_words` words, from the widget tree. One finding lists them all.
///
/// With `skip_cells` (opt-in per scenario, `check_text N cells`) a label that
/// has SHORT labels (at most `CELL_NEIGHBOUR_WORDS` words each: maker, order
/// number, status) on both sides on its line, two or more in all, is a cell of a data table row, not
/// explanation text, and is not counted. A sentence next to other sentences, or
/// next to labels of any length that are not short, is still flagged. Without
/// `skip_cells` every long label counts.
pub(crate) fn text_hits(nodes: &[Value], max_words: usize, skip_cells: bool) -> Vec<Hit> {
    let is_label = |n: &Value| {
        n["role"]
            .as_str()
            .is_some_and(|r| r.eq_ignore_ascii_case("label"))
    };
    let label_rects: Vec<[f64; 4]> = nodes
        .iter()
        .filter(|n| is_label(n))
        .filter(|n| {
            n["label"].as_str().unwrap_or("").split_whitespace().count() <= CELL_NEIGHBOUR_WORDS
        })
        .filter_map(rect)
        .collect();
    let table_cell = |r: &[f64; 4]| {
        if !skip_cells {
            return false;
        }
        let mid = (r[1] + r[3]) / 2.0;
        let on_line = |o: &&[f64; 4]| o[1] <= mid && mid <= o[3];
        let left = label_rects.iter().filter(on_line).filter(|o| o[2] <= r[0]);
        let right = label_rects.iter().filter(on_line).filter(|o| o[0] >= r[2]);
        left.count() + right.count() >= 2
            && label_rects.iter().filter(on_line).any(|o| o[2] <= r[0])
            && label_rects.iter().filter(on_line).any(|o| o[0] >= r[2])
    };
    let mut long: Vec<(usize, String)> = Vec::new();
    for n in nodes {
        if !is_label(n) {
            continue;
        }
        let Some(r) = rect(n) else { continue };
        if r[2] <= r[0] || r[3] <= r[1] || table_cell(&r) {
            continue;
        }
        let label = n["label"].as_str().unwrap_or("");
        let words = label.split_whitespace().count();
        if words > max_words && !long.iter().any(|(_, l)| l == label) {
            long.push((words, label.to_owned()));
        }
    }
    if long.is_empty() {
        return Vec::new();
    }
    let total: usize = long.iter().map(|(w, _)| w).sum();
    let list = long
        .iter()
        .map(|(w, l)| format!("[{w} words] {}", short(l)))
        .collect::<Vec<_>>()
        .join("; ");
    vec![(
        "S3",
        "text",
        format!(
            "{} labels of more than {max_words} words on screen ({total} words)",
            long.len()
        ),
        format!("Explanation text goes behind the window's ? icon: {list}"),
    )]
}

/// Clipping, overlap, tiny targets and unlabelled buttons from the widget
/// tree. `window` is the window size in points. Cheap and heuristic: it flags
/// what a person should look at, it does not prove a layout wrong.
pub(crate) fn layout_hits(nodes: &[Value], window: (f64, f64)) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let (w, h) = window;
    // Scroll bars: content that runs past the window on a scrolled axis is
    // scrolling, not clipping. A bar as wide as the window is a finding itself.
    let bars: Vec<[f64; 4]> = nodes
        .iter()
        .filter(|n| {
            n["role"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case("scrollbar"))
        })
        .filter_map(rect)
        .collect();
    let windows: Vec<[f64; 4]> = nodes
        .iter()
        .filter(|n| {
            n["role"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case("window"))
        })
        .filter_map(rect)
        .collect();
    let vertical_scroll = bars.iter().any(|b| b[3] - b[1] > b[2] - b[0]);
    let horizontal_scroll = bars.iter().any(|b| b[2] - b[0] > b[3] - b[1]);
    let wide_bar = bars
        .iter()
        .any(|b| b[2] - b[0] >= 0.9 * w && b[3] - b[1] < b[2] - b[0] && b[1] < 0.5 * h);
    let mut clipped = Vec::new();
    let mut tiny = Vec::new();
    let mut unlabelled = 0usize;
    let mut items: Vec<(String, String, [f64; 4])> = Vec::new();
    for n in nodes {
        let role = n["role"].as_str().unwrap_or("");
        let label = n["label"].as_str().unwrap_or("").to_owned();
        let Some(r) = rect(n) else { continue };
        if !interactive(role) || n["disabled"] == json!(true) {
            continue;
        }
        let (rw, rh) = (r[2] - r[0], r[3] - r[1]);
        if rw <= 0.0 || rh <= 0.0 {
            continue; // not laid out (hidden)
        }
        let cut_x = r[0] < -2.0 || r[2] > w + 2.0;
        let cut_y = r[1] < -2.0 || r[3] > h + 2.0;
        let scrolled = (cut_x && horizontal_scroll) || (cut_y && vertical_scroll);
        let fully_visible = !cut_x && !cut_y;
        if (cut_x || cut_y) && !scrolled {
            clipped.push(format!(
                "{role} '{}' {:?}",
                short(&label),
                r.map(f64::round)
            ));
        }
        // A button that is just one or two characters (a page crumb "1") is as wide as its text.
        if (rw < 8.0 || rh < 8.0) && norm(&label).chars().count() > 2 {
            tiny.push(format!("{role} '{}' {rw:.0}x{rh:.0}", short(&label)));
        }
        if label.trim().is_empty() && role.eq_ignore_ascii_case("button") {
            unlabelled += 1;
        }
        if fully_visible {
            items.push((role.to_owned(), label, r));
        }
    }
    if wide_bar {
        hits.push((
            "S3",
            "layout",
            "a toolbar needs horizontal scrolling at this window width".into(),
            "A scroll bar as wide as the window sits in the upper part of the window: some controls are reachable only by scrolling sideways.".into(),
        ));
    }
    if !clipped.is_empty() {
        hits.push((
            "S3",
            "layout",
            format!("{} control(s) cut off by the window edge", clipped.len()),
            clipped.join("; "),
        ));
    }
    if !tiny.is_empty() {
        hits.push((
            "S3",
            "layout",
            format!("{} control(s) smaller than 8 points", tiny.len()),
            tiny.join("; "),
        ));
    }
    // Overlap: two small, fully visible, labelled controls whose boxes share
    // most of the smaller one. Wide rows (list entries under a floating dock)
    // are left out on purpose; at most five pairs are named.
    let mut overlaps = Vec::new();
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            if a.1.trim().is_empty() || b.1.trim().is_empty() || a.1 == b.1 {
                continue;
            }
            // A dialog or floating panel lies over the page by design: only
            // controls inside the same window are compared.
            let home = |r: &[f64; 4]| {
                let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
                windows
                    .iter()
                    .position(|w| cx >= w[0] && cx <= w[2] && cy >= w[1] && cy <= w[3])
            };
            if home(&a.2) != home(&b.2) {
                continue;
            }
            // A popup menu lies over the page by design.
            if a.0.eq_ignore_ascii_case("menuitem") != b.0.eq_ignore_ascii_case("menuitem") {
                continue;
            }
            let (aw, bw) = (a.2[2] - a.2[0], b.2[2] - b.2[0]);
            if aw > 300.0 || bw > 300.0 {
                continue;
            }
            let ox = (a.2[2].min(b.2[2]) - a.2[0].max(b.2[0])).max(0.0);
            let oy = (a.2[3].min(b.2[3]) - a.2[1].max(b.2[1])).max(0.0);
            let smaller = (aw * (a.2[3] - a.2[1])).min(bw * (b.2[3] - b.2[1]));
            if ox >= 4.0 && oy >= 4.0 && ox * oy >= 0.4 * smaller {
                overlaps.push(format!("'{}' over '{}'", short(&a.1), short(&b.1)));
            }
        }
    }
    if !overlaps.is_empty() {
        let n = overlaps.len();
        overlaps.truncate(5);
        hits.push((
            "S4",
            "layout-maybe",
            format!("{n} pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)"),
            overlaps.join("; "),
        ));
    }
    if unlabelled > 0 {
        hits.push((
            "S4",
            "accessibility",
            format!("{unlabelled} icon-only button(s) with no label in the widget tree"),
            "A screen reader and the test tool see no name; only a tooltip tells the user.".into(),
        ));
    }
    hits
}

/// A label cut to a readable length for a finding.
pub(crate) fn short(label: &str) -> String {
    let l = label.trim();
    if l.chars().count() > 40 {
        format!("{}...", l.chars().take(40).collect::<String>())
    } else {
        l.to_owned()
    }
}

/// Share of pixels that differ from the most common colour, 0 to 1. A frame
/// that is one flat colour (a blank or black window) gives about 0.
pub(crate) fn busy_fraction(png: &Path) -> Result<f64, String> {
    let img = image::open(png).map_err(|e| format!("{}: {e}", png.display()))?;
    let rgb = img.to_rgb8();
    let mut counts: std::collections::HashMap<[u8; 3], u32> = std::collections::HashMap::new();
    // Every 3rd pixel in both directions is plenty.
    let mut total = 0u32;
    for y in (0..rgb.height()).step_by(3) {
        for x in (0..rgb.width()).step_by(3) {
            *counts.entry(rgb.get_pixel(x, y).0).or_default() += 1;
            total += 1;
        }
    }
    let top = counts.values().copied().max().unwrap_or(0);
    Ok(if total == 0 {
        0.0
    } else {
        1.0 - f64::from(top) / f64::from(total)
    })
}

/// The share of pixels (sampled) that differ between two screenshots of the same size.
pub(crate) fn differing_fraction(a: &Path, b: &Path) -> Result<f64, String> {
    let open = |p: &Path| {
        image::open(p)
            .map(|i| i.to_rgb8())
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let (ia, ib) = (open(a)?, open(b)?);
    if ia.dimensions() != ib.dimensions() {
        return Err("the two shots have different sizes".into());
    }
    let (mut total, mut diff) = (0u32, 0u32);
    for y in (0..ia.height()).step_by(2) {
        for x in (0..ia.width()).step_by(2) {
            total += 1;
            let (p, q) = (ia.get_pixel(x, y).0, ib.get_pixel(x, y).0);
            if p.iter().zip(q).any(|(u, v)| u.abs_diff(v) > 6) {
                diff += 1;
            }
        }
    }
    Ok(if total == 0 {
        0.0
    } else {
        f64::from(diff) / f64::from(total)
    })
}

/// Lines of an app log that mean trouble.
pub(crate) fn log_trouble(log: &str) -> Vec<String> {
    log.lines()
        .filter(|l| {
            let l = l.to_lowercase();
            l.contains("panicked at")
                || l.contains("fatal runtime error")
                || l.contains("validation error")
                || l.contains("segmentation fault")
                || l.contains("stack overflow")
        })
        .take(6)
        .map(str::to_owned)
        .collect()
}
