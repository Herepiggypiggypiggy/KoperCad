//! Where things go on the page, for Claude and for the audit.
//!
//! Claude draws through coordinates, so it has to know the drawing area, how
//! big a symbol is and where a pin ends up, and the program has to say when a
//! build is a heap: symbols outside the frame or on the title block, symbols
//! on top of each other, wires running through a symbol that is not theirs.
//! These findings are computed here from the project, never by the model.

use super::verify::Line;
use novo_core::{Endpoint, Page, PageKind, Placement, Point, Project, Rotation, SymbolInstance};
use novo_symbols::Library;

/// The frame margin of every page, in mm (the canvas and the PDF draw the same).
pub const FRAME_MARGIN: f64 = 10.0;
const TITLE_WIDTH: f64 = 140.0;
const TITLE_HEIGHT: f64 = 36.0;
/// Space kept free around a symbol when new ones are placed next to it.
const GAP: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Rect {
    pub(crate) fn grow(self, d: f64) -> Rect {
        Rect {
            min_x: self.min_x - d,
            min_y: self.min_y - d,
            max_x: self.max_x + d,
            max_y: self.max_y + d,
        }
    }

    pub(crate) fn overlaps_rect(&self, o: &Rect) -> bool {
        self.overlaps(o)
    }

    pub(crate) fn inside_rect(&self, outer: &Rect) -> bool {
        self.inside(outer, 0.0)
    }

    pub(crate) fn overlaps(&self, o: &Rect) -> bool {
        self.min_x < o.max_x && o.min_x < self.max_x && self.min_y < o.max_y && o.min_y < self.max_y
    }

    pub(crate) fn inside(&self, outer: &Rect, tolerance: f64) -> bool {
        self.min_x >= outer.min_x - tolerance
            && self.min_y >= outer.min_y - tolerance
            && self.max_x <= outer.max_x + tolerance
            && self.max_y <= outer.max_y + tolerance
    }

    /// Whether the segment passes through the inside of the rectangle.
    fn crossed_by(&self, a: Point, b: Point) -> bool {
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        for (p, q) in [
            (-dx, a.x - self.min_x),
            (dx, self.max_x - a.x),
            (-dy, a.y - self.min_y),
            (dy, self.max_y - a.y),
        ] {
            if p == 0.0 {
                if q <= 0.0 {
                    return false;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
                if t0 >= t1 {
                    return false;
                }
            }
        }
        true
    }
}

/// The area inside the page frame, in page mm.
pub fn drawing_area(page: &Page) -> Rect {
    let (w, h) = page.format.size_mm();
    Rect {
        min_x: FRAME_MARGIN,
        min_y: FRAME_MARGIN,
        max_x: w - FRAME_MARGIN,
        max_y: h - FRAME_MARGIN,
    }
}

/// The title block in the bottom-right corner of the frame.
pub fn title_block(page: &Page) -> Rect {
    let area = drawing_area(page);
    Rect {
        min_x: area.max_x - TITLE_WIDTH,
        min_y: area.max_y - TITLE_HEIGHT,
        max_x: area.max_x,
        max_y: area.max_y,
    }
}

fn bounds_of(points: impl Iterator<Item = Point>) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    for p in points {
        let b = r.get_or_insert(Rect {
            min_x: p.x,
            min_y: p.y,
            max_x: p.x,
            max_y: p.y,
        });
        b.min_x = b.min_x.min(p.x);
        b.min_y = b.min_y.min(p.y);
        b.max_x = b.max_x.max(p.x);
        b.max_y = b.max_y.max(p.y);
    }
    r
}

/// The box of a symbol as drawn on its page (body, pins and the estimated text).
pub fn symbol_rect(library: &Library, s: &SymbolInstance) -> Rect {
    let local = library.get(&s.symbol.0).map(|sym| sym.bounds());
    match local {
        Some((min, max)) if min[0].is_finite() && max[0].is_finite() => {
            local_rect(min, max, s.placement)
        }
        _ => bounds_of(s.pins.iter().map(|p| s.placement.apply(p.offset)))
            .unwrap_or(Rect {
                min_x: s.placement.origin.x,
                min_y: s.placement.origin.y,
                max_x: s.placement.origin.x,
                max_y: s.placement.origin.y,
            })
            .grow(5.0),
    }
}

pub(crate) fn local_rect(min: [f64; 2], max: [f64; 2], placement: Placement) -> Rect {
    let corners = [
        Point::new(min[0], min[1]),
        Point::new(max[0], min[1]),
        Point::new(min[0], max[1]),
        Point::new(max[0], max[1]),
    ];
    bounds_of(corners.into_iter().map(|c| placement.apply(c))).expect("four corners")
}

/// An origin for a new symbol that lies inside the frame, clear of the title
/// block and of the symbols already on the page, filling the page from the top
/// left in rows. `None` when nothing fits.
pub fn free_slot(
    project: &Project,
    library: &Library,
    page: &Page,
    symbol: &str,
    rotation: Rotation,
) -> Option<Point> {
    let (min, max) = library.get(symbol)?.bounds();
    let area = drawing_area(page);
    let title = title_block(page);
    let taken: Vec<Rect> = project
        .symbols()
        .filter(|s| s.page == page.id)
        .map(|s| symbol_rect(library, s).grow(GAP / 2.0))
        .collect();
    let step = 5.0;
    let mut y = area.min_y;
    while y <= area.max_y {
        let mut x = area.min_x;
        while x <= area.max_x {
            let placement = Placement {
                origin: Point::new(x, y),
                rotation,
                mirrored: false,
            };
            let r = local_rect(min, max, placement);
            if r.grow(GAP / 2.0).inside(&area, 0.0)
                && !r.grow(GAP / 2.0).overlaps(&title)
                && !taken.iter().any(|t| t.overlaps(&r.grow(GAP / 2.0)))
            {
                return Some(Point::new(x, y));
            }
            x += step;
        }
        y += step;
    }
    None
}

/// Room kept above a placed circuit for its feed terminals, in mm below the frame.
const TOP_ROOM: f64 = 35.0;

/// The origin for a ready-made circuit whose drawn box (relative to its origin)
/// is `min` and `size`: top left of the drawing area on an empty page, else
/// right of what is there at the same height, else below it when the row is
/// full. Always leaves room above for feed terminals.
pub fn macro_origin(
    project: &Project,
    library: &Library,
    page: &Page,
    min: Point,
    size: (f64, f64),
) -> Point {
    let area = drawing_area(page);
    let top = area.min_y + TOP_ROOM;
    let left = area.min_x + 15.0;
    let boxes: Vec<Rect> = project
        .symbols()
        .filter(|s| s.page == page.id)
        .map(|s| symbol_rect(library, s))
        .collect();
    let at = |x: f64, y: f64| Point::new(x - min.x, y - min.y);
    let Some(right) = boxes.iter().map(|r| r.max_x).reduce(f64::max) else {
        return at(left, top);
    };
    let x = right + 30.0;
    if x + size.0 <= area.max_x - 10.0 {
        return at(x, top);
    }
    let bottom = boxes
        .iter()
        .map(|r| r.max_y)
        .fold(f64::NEG_INFINITY, f64::max);
    at(left, bottom + TOP_ROOM)
}

pub(crate) fn name_of(project: &Project, s: &SymbolInstance) -> String {
    s.device()
        .and_then(|d| project.device(d))
        .map(|d| d.tag.to_string())
        .unwrap_or_else(|| match &s.role {
            novo_core::SymbolRole::Terminal { .. } => "a terminal".to_string(),
            _ => format!("symbol {}", s.id.raw()),
        })
}

/// What looks wrong about the drawing, as design-check lines. Existing pages
/// are judged too; the change set shows only what is new.
pub fn audit(project: &Project, library: &Library) -> Vec<Line> {
    let mut out = Vec::new();
    for page in project.pages() {
        if page.kind != PageKind::Schematic {
            continue;
        }
        let area = drawing_area(page);
        let title = title_block(page);
        let line = |severity: &'static str, message: String| Line {
            severity,
            kind: "Layout".to_string(),
            message,
            page: Some(page.name.clone()),
        };
        let symbols: Vec<(&SymbolInstance, Rect)> = project
            .symbols()
            .filter(|s| s.page == page.id)
            .map(|s| (s, symbol_rect(library, s)))
            .collect();
        for (s, r) in &symbols {
            if !r.inside(&area, 1.0) {
                out.push(line(
                    "warning",
                    format!(
                        "{} is outside the page frame (at {:.0}, {:.0} mm)",
                        name_of(project, s),
                        s.placement.origin.x,
                        s.placement.origin.y
                    ),
                ));
            } else if r.overlaps(&title) {
                out.push(line(
                    "warning",
                    format!("{} lies on the title block", name_of(project, s)),
                ));
            }
        }
        for (i, (a, ra)) in symbols.iter().enumerate() {
            for (b, rb) in &symbols[i + 1..] {
                if ra.grow(-3.0).overlaps(&rb.grow(-3.0)) {
                    let (mut x, mut y) = (name_of(project, a), name_of(project, b));
                    if y < x {
                        std::mem::swap(&mut x, &mut y);
                    }
                    out.push(line("warning", format!("{x} and {y} overlap")));
                }
            }
        }
        for wire in project.wires().filter(|w| w.page == page.id) {
            let Some(points) = novo_wiring::geometry::wire_points(project, wire.id) else {
                continue;
            };
            let ends: Vec<_> = [wire.from, wire.to]
                .iter()
                .filter_map(|e| match e {
                    Endpoint::Pin { symbol, .. } => Some(*symbol),
                    _ => None,
                })
                .collect();
            let label = {
                let end = |e: &Endpoint| match e {
                    Endpoint::Pin { symbol, pin } => project
                        .symbol(*symbol)
                        .map(|s| {
                            let pn = s.pins.get(usize::from(*pin)).map(|p| p.name.as_str());
                            format!("{}:{}", name_of(project, s), pn.unwrap_or("?"))
                        })
                        .unwrap_or_else(|| "?".into()),
                    _ => "a junction".into(),
                };
                format!("the wire {} to {}", end(&wire.from), end(&wire.to))
            };
            for (s, r) in &symbols {
                if ends.contains(&s.id) {
                    continue;
                }
                let inner = r.grow(-4.0);
                if inner.min_x < inner.max_x
                    && inner.min_y < inner.max_y
                    && points.windows(2).any(|w| inner.crossed_by(w[0], w[1]))
                {
                    out.push(line(
                        "warning",
                        format!("{label} runs through {}", name_of(project, s)),
                    ));
                }
            }
            let bends = points.len().saturating_sub(2);
            if bends > 6 {
                out.push(line(
                    "info",
                    format!("{label} winds around with {bends} bends"),
                ));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};
    use serde_json::json;

    fn host() -> EngineerHost {
        let mut h = EngineerHost::new(
            novo_core::Project::new("T"),
            Vec::new(),
            DataScope::Project,
            Resources::new(Vec::new()),
            Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
        );
        h.apply("add_page", &json!({"name": "1"})).unwrap();
        h
    }

    #[test]
    fn symbols_without_a_position_stay_in_the_frame_and_apart() {
        let mut h = host();
        for sym in [
            "fuse",
            "lamp",
            "iec/coils/relay",
            "fuse",
            "lamp",
            "pbm",
            "fuse",
            "lamp",
        ]
        .repeat(3)
        {
            h.apply("place_symbol", &json!({"symbol": sym, "page": "1"}))
                .unwrap();
        }
        let found: Vec<_> = audit(h.draft(), crate::engineer::host::library())
            .into_iter()
            .filter(|l| l.severity == "warning")
            .collect();
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn the_old_heap_at_the_page_corner_is_reported() {
        let mut h = host();
        for (i, sym) in ["fuse", "lamp", "iec/coils/relay"].iter().enumerate() {
            h.apply(
                "place_symbol",
                &json!({"symbol": sym, "page": "1", "x": 0, "y": i}),
            )
            .unwrap();
        }
        let found = audit(h.draft(), crate::engineer::host::library());
        assert!(
            found
                .iter()
                .any(|l| l.message.contains("outside the page frame")),
            "{found:?}"
        );
        assert!(
            found.iter().any(|l| l.message.contains("overlap")),
            "{found:?}"
        );
        // and run_checks shows it to Claude
        let reply = crate::tools::ToolHost::call(&mut h, "run_checks", &json!({}));
        assert!(
            reply.text.contains("outside the page frame"),
            "{}",
            reply.text
        );
    }

    #[test]
    fn a_starter_with_its_feed_terminals_fits_the_frame() {
        let mut h = host();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        for (pin, potential) in [
            ("-F1:1", "L1"),
            ("-F1:3", "L2"),
            ("-F1:5", "L3"),
            ("-K1:A2", "N"),
        ] {
            h.apply(
                "terminate_pin",
                &json!({"pin": pin, "potential": potential}),
            )
            .unwrap();
        }
        let found = audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
        // a second circuit lands beside the first, still inside the frame
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        let found = audit(h.draft(), crate::engineer::host::library());
        assert!(found.iter().all(|l| l.severity != "warning"), "{found:?}");
    }

    #[test]
    fn a_segment_through_a_box_is_found_and_one_beside_it_is_not() {
        let r = Rect {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 10.0,
            max_y: 10.0,
        };
        assert!(r.crossed_by(Point::new(-5.0, 5.0), Point::new(15.0, 5.0)));
        assert!(!r.crossed_by(Point::new(-5.0, 12.0), Point::new(15.0, 12.0)));
        assert!(!r.crossed_by(Point::new(10.0, -5.0), Point::new(10.0, 15.0)));
    }
}
