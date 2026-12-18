//! Group B: drawing rules.

use std::collections::BTreeMap;

use super::{
    Dir, FacingPoint, InterruptionPoint, JunctionShape, Meets, Model, PageKind, Rect, Sink,
};

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    junctions(model, sink);
    auto_connect(model, sink);
    stacked_terminals(model, sink);
    height_index(model, sink);
    displayed_tags(model, sink);
    interruption_points(model, sink);
    crossings(model, sink);
    texts_in_frame(model, sink);
}

/// B01: every open side of a junction meets something; a corner is where the line ends, a T where
/// it continues.
fn junctions(model: &Model, sink: &mut Sink<'_>) {
    for j in &model.junctions {
        let subject = format!("junction {} (page {})", j.id, j.page);
        if j.sides.len() != j.shape.sides() {
            sink.add(
                "B01",
                &subject,
                format!(
                    "{:?} has {} used sides, expected {}",
                    j.shape,
                    j.sides.len(),
                    j.shape.sides()
                ),
            );
            continue;
        }
        let open = j.sides.iter().filter(|m| **m == Meets::Nothing).count();
        if open > 0 {
            let msg = match j.shape {
                JunctionShape::Tee => {
                    "T at the end of a line leaves a stub; use a corner".to_owned()
                }
                JunctionShape::Cross => format!("cross with {open} open side(s)"),
                JunctionShape::Corner => {
                    "corner with an open side: the line does not end on anything".to_owned()
                }
            };
            sink.add("B01", &subject, msg);
        }
        if j.shape == JunctionShape::Corner && j.line_continues {
            sink.add(
                "B01",
                &subject,
                "corner on a line that continues past it cuts the line; use a T",
            );
        }
    }
}

fn step(p: &FacingPoint, q: &FacingPoint) -> Option<i64> {
    // Distance along the shared axis if `p` points at `q`, else None.
    let (dx, dy) = (q.at.0 - p.at.0, q.at.1 - p.at.1);
    match p.dir {
        Dir::Right if dy == 0 && dx > 0 => Some(dx),
        Dir::Left if dy == 0 && dx < 0 => Some(-dx),
        Dir::Down if dx == 0 && dy > 0 => Some(dy),
        Dir::Up if dx == 0 && dy < 0 => Some(-dy),
        _ => None,
    }
}

fn crosses(r: &Rect, a: (i64, i64), b: (i64, i64)) -> bool {
    // Axis-aligned segment a-b strictly between its ends against the box (touching the ends does not count).
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    if x0 == x1 {
        a.0 >= r.x0 && a.0 <= r.x1 && y0 < r.y1 && y1 > r.y0
    } else {
        a.1 >= r.y0 && a.1 <= r.y1 && x0 < r.x1 && x1 > r.x0
    }
}

/// B02: connection points facing each other with nothing between connect, over any distance, in the
/// target program. Report pairs that are not both wired by a drawn wire.
fn auto_connect(model: &Model, sink: &mut Sink<'_>) {
    let min = (sink.settings.b.autoconnect_min_mm * 100.0).round() as i64;
    let pts = &model.facing_points;
    for (i, p) in pts.iter().enumerate() {
        for q in &pts[i + 1..] {
            if p.page != q.page {
                continue;
            }
            let (Some(d1), Some(d2)) = (step(p, q), step(q, p)) else {
                continue;
            };
            if d1 != d2 || d1 < min || (p.wired && q.wired) {
                continue;
            }
            let blocked = model
                .blockers
                .iter()
                .any(|b| b.page == p.page && crosses(&b.rect, p.at, q.at));
            let between = pts.iter().any(|o| {
                o.page == p.page
                    && o.id != p.id
                    && o.id != q.id
                    && on_open_segment(o.at, p.at, q.at)
            });
            if !blocked && !between {
                sink.add(
                    "B02",
                    if p.label.is_empty() || q.label.is_empty() {
                        format!("points {} and {} (page {})", p.id, q.id, p.page)
                    } else {
                        format!("{} and {} (page {})", p.label, q.label, p.page)
                    },
                    format!(
                        "face each other with nothing between, {:.1} mm apart: the target program connects them",
                        d1 as f64 / 100.0
                    ),
                );
            }
        }
    }
}

fn on_open_segment(p: (i64, i64), a: (i64, i64), b: (i64, i64)) -> bool {
    if a.0 == b.0 {
        p.0 == a.0 && p.1 > a.1.min(b.1) && p.1 < a.1.max(b.1)
    } else {
        p.1 == a.1 && p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0)
    }
}

/// B03: stacked terminals connect their field sides.
fn stacked_terminals(model: &Model, sink: &mut Sink<'_>) {
    for t in &model.stacked_terminals {
        if t.nothing_between && t.field_device_cores_drawn {
            sink.add(
                "B03",
                format!("{}:{}/{} (page {})", t.strip, t.upper, t.lower, t.page),
                "stacked terminals connect their field sides, and the field device is also drawn with cores: a second connection beside the cores",
            );
        }
    }
}

/// B04: height index on every schematic page.
fn height_index(model: &Model, sink: &mut Sink<'_>) {
    let required = &sink.settings.b.required_height_guides;
    for p in model.pages.iter().filter(|p| p.kind == PageKind::Schematic) {
        let missing: Vec<&str> = required
            .iter()
            .filter(|r| !p.height_guides.iter().any(|g| g == *r))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            sink.add(
                "B04",
                format!("page {}", p.number),
                format!("height index lacks: {}", missing.join(", ")),
            );
        }
    }
}

/// B05: a symbol of another function code carries that code in its displayed tag.
fn displayed_tags(model: &Model, sink: &mut Sink<'_>) {
    let pages: BTreeMap<u32, &str> = model
        .pages
        .iter()
        .map(|p| (p.number, p.function_code.as_str()))
        .collect();
    for t in &model.displayed_tags {
        let Some(&page_code) = pages.get(&t.page) else {
            continue;
        };
        let code = t.device_function.trim();
        if !code.is_empty() && code != page_code && !t.displayed.contains(code) {
            sink.add(
                "B05",
                format!("{} (page {})", t.device_tag, t.page),
                format!(
                    "device has function code {code} on a page with {page_code}, but the displayed tag `{}` does not show it: no cross references",
                    t.displayed
                ),
            );
        }
    }
}

/// Pair interruption points of one full name in page order. Returns pairs and leftover indices.
pub(super) fn pair_points(points: &[InterruptionPoint]) -> (Vec<[usize; 2]>, Vec<usize>) {
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, p) in points.iter().enumerate() {
        by_name.entry(p.full_name()).or_default().push(i);
    }
    let (mut pairs, mut left) = (Vec::new(), Vec::new());
    for mut v in by_name.into_values() {
        v.sort_by_key(|&i| (points[i].page, i));
        for chunk in v.chunks(2) {
            match chunk {
                [a, b] => pairs.push([*a, *b]),
                [a] => left.push(*a),
                _ => {}
            }
        }
    }
    pairs.sort_unstable();
    left.sort_unstable();
    (pairs, left)
}

/// B06 unpaired, B07 not connected on its page, B08 name not the full explicit name, B09 pair on
/// one page.
fn interruption_points(model: &Model, sink: &mut Sink<'_>) {
    let pts = &model.interruption_points;
    for p in pts {
        let subject = format!("interruption point {} (page {})", p.name, p.page);
        if !p.connected {
            sink.add("B07", &subject, "no wire is drawn to it on its page");
        }
        if p.function.trim().is_empty() || p.location.trim().is_empty() {
            sink.add(
                "B08",
                &subject,
                "name is not explicit: function and location must be part of the pairing name, or a later edit breaks the pair",
            );
        }
    }
    let (pairs, left) = pair_points(pts);
    for [a, b] in pairs {
        if pts[a].page == pts[b].page {
            sink.add(
                "B09",
                format!("interruption point {} (page {})", pts[a].name, pts[a].page),
                "both ends of the pair are on one page; the pair connects nothing",
            );
        }
    }
    let fan_min = sink.settings.b.fan_out_min;
    for i in left {
        let p = &pts[i];
        // A name on three or more pages is a fan-out (a source feeding several pages): the extra
        // points are intended, not unpaired.
        if fan_min > 0 {
            let same: Vec<&InterruptionPoint> = pts
                .iter()
                .filter(|o| o.full_name() == p.full_name())
                .collect();
            let pages: std::collections::BTreeSet<u32> = same.iter().map(|o| o.page).collect();
            if same.len() >= fan_min && pages.len() >= fan_min {
                continue;
            }
        }
        let near = pts
            .iter()
            .enumerate()
            .find(|(j, o)| *j != i && o.name == p.name && o.full_name() != p.full_name());
        let msg = match near {
            Some((_, o)) => format!(
                "no partner named {}; page {} has {}: same name, different function or location, so the target program does not pair them",
                p.full_name(),
                o.page,
                o.full_name()
            ),
            None => format!("no partner named {}", p.full_name()),
        };
        sink.add(
            "B06",
            format!("interruption point {} (page {})", p.name, p.page),
            msg,
        );
    }
}

/// B10: crossings without junction, one finding per page.
fn crossings(model: &Model, sink: &mut Sink<'_>) {
    let mut per_page: BTreeMap<u32, usize> = BTreeMap::new();
    for c in model.crossings.iter().filter(|c| !c.junction) {
        *per_page.entry(c.page).or_default() += 1;
    }
    for (page, n) in per_page {
        sink.add(
            "B10",
            format!("page {page}"),
            format!(
                "{n} crossing(s) without junction (information: lines cross without connecting)"
            ),
        );
    }
}

/// B11: texts inside the frame.
fn texts_in_frame(model: &Model, sink: &mut Sink<'_>) {
    for p in &model.pages {
        let Some(frame) = &p.frame else { continue };
        for t in p.texts.iter().filter(|t| !frame.contains(&t.rect)) {
            sink.add(
                "B11",
                format!("page {}", p.number),
                format!("text `{}` reaches outside the frame", t.text),
            );
        }
    }
}
