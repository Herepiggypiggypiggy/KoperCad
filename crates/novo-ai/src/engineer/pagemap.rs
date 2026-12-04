//! What is already on a page, in words and numbers Claude can plan an edit with.
//!
//! Editing a hand-drawn page needs three things the plain project read does
//! not give: which parts belong together (circuits, columns, rows), where each
//! pin really is and whether it is wired, and where the page is still empty.
//! All of it is computed here from the project, never guessed by the model.

use super::layout::{Rect, drawing_area, name_of, symbol_rect, title_block};
use novo_core::{Endpoint, Page, PageKind, Project, SymbolInstance};
use novo_symbols::Library;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Grid of the free-space search, in mm.
const CELL: f64 = 5.0;
/// Clearance kept around parts and wires when looking for free space, in mm.
const CLEAR: f64 = 6.0;
/// Smallest free region worth reporting, in mm.
const MIN_FREE: f64 = 30.0;
/// Columns and rows: parts whose centres differ by less than this line up.
const ALIGN: f64 = 8.0;

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn rect_json(r: &Rect) -> Value {
    json!({"x": r1(r.min_x), "y": r1(r.min_y), "w": r1(r.max_x - r.min_x), "h": r1(r.max_y - r.min_y)})
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Symbol(u64),
    Junction(u64),
}

fn node_of(e: &Endpoint) -> Option<Node> {
    match e {
        Endpoint::Pin { symbol, .. } => Some(Node::Symbol(symbol.raw())),
        Endpoint::Junction { junction } => Some(Node::Junction(junction.raw())),
        Endpoint::Free { .. } => None,
    }
}

fn find(parent: &mut BTreeMap<Node, Node>, n: &Node) -> Node {
    let p = parent.get(n).cloned().unwrap_or_else(|| n.clone());
    if &p == n {
        return p;
    }
    let root = find(parent, &p);
    parent.insert(n.clone(), root.clone());
    root
}

/// The parts of a page that are wired together, as groups of symbol ids.
pub fn circuits(project: &Project, page: &Page) -> Vec<Vec<u64>> {
    let mut parent: BTreeMap<Node, Node> = BTreeMap::new();
    for s in project.symbols().filter(|s| s.page == page.id) {
        parent.insert(Node::Symbol(s.id.raw()), Node::Symbol(s.id.raw()));
    }
    for w in project.wires().filter(|w| w.page == page.id) {
        if let (Some(a), Some(b)) = (node_of(&w.from), node_of(&w.to)) {
            parent.entry(a.clone()).or_insert_with(|| a.clone());
            parent.entry(b.clone()).or_insert_with(|| b.clone());
            let (ra, rb) = (find(&mut parent, &a), find(&mut parent, &b));
            if ra != rb {
                parent.insert(ra, rb);
            }
        }
    }
    let keys: Vec<Node> = parent.keys().cloned().collect();
    let mut groups: BTreeMap<Node, Vec<u64>> = BTreeMap::new();
    for k in keys {
        if let Node::Symbol(id) = k {
            let root = find(&mut parent, &Node::Symbol(id));
            groups.entry(root).or_default().push(id);
        }
    }
    let mut out: Vec<Vec<u64>> = groups.into_values().collect();
    out.sort_by_key(|g| g[0]);
    out
}

fn union(rects: &[Rect]) -> Option<Rect> {
    rects.iter().copied().reduce(|a, b| Rect {
        min_x: a.min_x.min(b.min_x),
        min_y: a.min_y.min(b.min_y),
        max_x: a.max_x.max(b.max_x),
        max_y: a.max_y.max(b.max_y),
    })
}

/// Everything that takes room on the page: parts, wires and the title block.
fn obstacles(project: &Project, library: &Library, page: &Page) -> Vec<Rect> {
    let mut out: Vec<Rect> = project
        .symbols()
        .filter(|s| s.page == page.id)
        .map(|s| symbol_rect(library, s))
        .collect();
    for w in project.wires().filter(|w| w.page == page.id) {
        if let Some(points) = novo_wiring::geometry::wire_points(project, w.id) {
            for seg in points.windows(2) {
                out.push(Rect {
                    min_x: seg[0].x.min(seg[1].x),
                    min_y: seg[0].y.min(seg[1].y),
                    max_x: seg[0].x.max(seg[1].x),
                    max_y: seg[0].y.max(seg[1].y),
                });
            }
        }
    }
    for j in project.junctions().filter(|j| j.page == page.id) {
        out.push(Rect {
            min_x: j.position.x,
            min_y: j.position.y,
            max_x: j.position.x,
            max_y: j.position.y,
        });
    }
    // free notes take room too (estimated from their length; anchored at the bottom left)
    for t in project
        .texts()
        .filter(|t| t.page == page.id && t.attached_to.is_none())
    {
        let chars = match &t.content {
            novo_core::TextContent::Literal { text } => text.chars().count().max(1),
            _ => 8,
        };
        let w = (chars as f64 * t.height_mm * 0.65).max(5.0);
        out.push(Rect {
            min_x: t.placement.offset.x,
            min_y: t.placement.offset.y - t.height_mm,
            max_x: t.placement.offset.x + w,
            max_y: t.placement.offset.y,
        });
    }
    out.push(title_block(page));
    out
}

/// The largest empty rectangles inside the frame (largest first, disjoint),
/// at least `min` mm on each side, with `CLEAR` kept around everything drawn.
pub fn free_regions(
    project: &Project,
    library: &Library,
    page: &Page,
    min: f64,
    limit: usize,
) -> Vec<Rect> {
    let area = drawing_area(page);
    let cols = ((area.max_x - area.min_x) / CELL).floor() as usize;
    let rows = ((area.max_y - area.min_y) / CELL).floor() as usize;
    if cols == 0 || rows == 0 {
        return Vec::new();
    }
    let mut taken = vec![vec![false; cols]; rows];
    let cell_rect = |c: usize, r: usize| Rect {
        min_x: area.min_x + c as f64 * CELL,
        min_y: area.min_y + r as f64 * CELL,
        max_x: area.min_x + (c + 1) as f64 * CELL,
        max_y: area.min_y + (r + 1) as f64 * CELL,
    };
    for o in obstacles(project, library, page) {
        let grown = o.grow(CLEAR);
        // only the cells the obstacle can reach
        let c0 = (((grown.min_x - area.min_x) / CELL).floor().max(0.0)) as usize;
        let c1 = ((((grown.max_x - area.min_x) / CELL).ceil()).max(0.0) as usize).min(cols);
        let r0 = (((grown.min_y - area.min_y) / CELL).floor().max(0.0)) as usize;
        let r1_ = ((((grown.max_y - area.min_y) / CELL).ceil()).max(0.0) as usize).min(rows);
        for (r, row) in taken.iter_mut().enumerate().take(r1_).skip(r0) {
            for (c, cell) in row.iter_mut().enumerate().take(c1).skip(c0) {
                if grown.overlaps(&cell_rect(c, r)) {
                    *cell = true;
                }
            }
        }
    }
    let need = (min / CELL).ceil() as usize;
    let mut found = Vec::new();
    for _ in 0..limit {
        let Some((c, r, w, h)) = largest_empty(&taken, cols, rows) else {
            break;
        };
        if w < need || h < need {
            break;
        }
        for row in taken.iter_mut().skip(r).take(h) {
            for cell in row.iter_mut().skip(c).take(w) {
                *cell = true;
            }
        }
        found.push(Rect {
            min_x: area.min_x + c as f64 * CELL,
            min_y: area.min_y + r as f64 * CELL,
            max_x: area.min_x + (c + w) as f64 * CELL,
            max_y: area.min_y + (r + h) as f64 * CELL,
        });
    }
    found
}

/// Largest all-empty rectangle of the grid: (column, row, width, height) in cells.
fn largest_empty(
    taken: &[Vec<bool>],
    cols: usize,
    rows: usize,
) -> Option<(usize, usize, usize, usize)> {
    let mut heights = vec![0usize; cols];
    let mut best: Option<(usize, usize, usize, usize)> = None;
    let mut best_area = 0;
    for (r, row) in taken.iter().enumerate().take(rows) {
        for (height, &cell) in heights.iter_mut().zip(row.iter()) {
            *height = if cell { 0 } else { *height + 1 };
        }
        for c in 0..cols {
            let mut h = heights[c];
            if h == 0 {
                continue;
            }
            let mut left = c;
            let mut right = c;
            while left > 0 && heights[left - 1] >= h {
                left -= 1;
            }
            while right + 1 < cols && heights[right + 1] >= h {
                right += 1;
            }
            // try every height down to 1, so a wide strip also wins when it is tall enough
            while h > 0 {
                while left > 0 && heights[left - 1] >= h {
                    left -= 1;
                }
                while right + 1 < cols && heights[right + 1] >= h {
                    right += 1;
                }
                let w = right - left + 1;
                if w * h > best_area {
                    best_area = w * h;
                    best = Some((left, r + 1 - h, w, h));
                }
                h -= 1;
            }
        }
    }
    best
}

fn pins_json(project: &Project, s: &SymbolInstance) -> Vec<Value> {
    s.pins
        .iter()
        .enumerate()
        .filter_map(|(i, pin)| {
            let at = s.pin_position(i as u16)?;
            let wired = project
                .wires_at(Endpoint::Pin {
                    symbol: s.id,
                    pin: i as u16,
                })
                .next()
                .is_some();
            Some(json!({
                "name": pin.name,
                "x": r1(at.x),
                "y": r1(at.y),
                "wired": wired,
            }))
        })
        .collect()
}

/// Parts that line up, as `[{at, tags}]`, for columns (same x) or rows (same y).
fn alignments(items: &[(String, f64)]) -> Vec<Value> {
    let mut sorted: Vec<&(String, f64)> = items.iter().collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut groups: Vec<Vec<&(String, f64)>> = Vec::new();
    for it in sorted {
        match groups.last_mut() {
            Some(g) if it.1 - g[0].1 <= ALIGN => g.push(it),
            _ => groups.push(vec![it]),
        }
    }
    groups
        .into_iter()
        .filter(|g| g.len() >= 2)
        .map(|g| {
            let at = g.iter().map(|i| i.1).sum::<f64>() / g.len() as f64;
            let mut tags: Vec<String> = g.iter().map(|i| i.0.clone()).collect();
            tags.sort();
            tags.dedup();
            json!({"at": r1(at), "tags": tags})
        })
        .collect()
}

/// The map of one page for the model.
pub fn page_map(project: &Project, library: &Library, page: &Page) -> Value {
    let area = drawing_area(page);
    let (w, h) = page.format.size_mm();
    let symbols: Vec<(&SymbolInstance, Rect)> = project
        .symbols()
        .filter(|s| s.page == page.id)
        .map(|s| (s, symbol_rect(library, s)))
        .collect();
    let by_id: BTreeMap<u64, &(&SymbolInstance, Rect)> =
        symbols.iter().map(|x| (x.0.id.raw(), x)).collect();
    let circuit_list: Vec<Value> = circuits(project, page)
        .iter()
        .map(|ids| {
            let members: Vec<&(&SymbolInstance, Rect)> =
                ids.iter().filter_map(|id| by_id.get(id).copied()).collect();
            let rects: Vec<Rect> = members.iter().map(|m| m.1).collect();
            let mut tags: Vec<String> = members
                .iter()
                .map(|m| name_of(project, m.0))
                .filter(|t| t.starts_with('-') || t.starts_with('='))
                .collect();
            tags.sort();
            tags.dedup();
            let terminals = members
                .iter()
                .filter(|m| matches!(m.0.role, novo_core::SymbolRole::Terminal { .. }))
                .count();
            let mut open: Vec<String> = Vec::new();
            for m in &members {
                let tag = name_of(project, m.0);
                for (i, p) in m.0.pins.iter().enumerate() {
                    let end = Endpoint::Pin {
                        symbol: m.0.id,
                        pin: i as u16,
                    };
                    if !p.optional && project.wires_at(end).next().is_none() {
                        open.push(format!("{tag}:{}", p.name));
                    }
                }
            }
            open.sort();
            json!({
                "devices": tags,
                "terminals": terminals,
                "box": union(&rects).map(|r| rect_json(&r)),
                "open_pins": open,
            })
        })
        .collect();
    let parts: Vec<Value> = symbols
        .iter()
        .map(|(s, r)| {
            json!({
                "tag": name_of(project, s),
                "symbol": s.symbol.0,
                "box": rect_json(r),
                "pins": pins_json(project, s),
            })
        })
        .collect();
    let centres_x: Vec<(String, f64)> = symbols
        .iter()
        .map(|(s, r)| (name_of(project, s), (r.min_x + r.max_x) / 2.0))
        .collect();
    let centres_y: Vec<(String, f64)> = symbols
        .iter()
        .map(|(s, r)| (name_of(project, s), (r.min_y + r.max_y) / 2.0))
        .collect();
    let free: Vec<Value> = free_regions(project, library, page, MIN_FREE, 5)
        .iter()
        .map(rect_json)
        .collect();
    // devices of this page that are also drawn on other pages: deleting one takes those along
    let here: BTreeSet<novo_core::DeviceId> =
        symbols.iter().filter_map(|(s, _)| s.device()).collect();
    let mut linked: Vec<Value> = Vec::new();
    for device in here {
        let own: Vec<novo_core::SymbolId> = symbols
            .iter()
            .filter(|(s, _)| s.device() == Some(device))
            .map(|(s, _)| s.id)
            .collect();
        let elsewhere = super::xrefs::drawn_elsewhere(project, device, &own);
        if let (false, Some(d)) = (elsewhere.is_empty(), project.device(device)) {
            linked.push(json!({"device": d.tag.to_string(), "also_drawn_at": elsewhere}));
        }
    }
    let wires = project.wires().filter(|w| w.page == page.id).count();
    let numbered = project
        .wires()
        .filter(|w| w.page == page.id && w.number.is_some())
        .count();
    json!({
        "page": page.name,
        "kind": format!("{:?}", page.kind),
        "size": {"w": w, "h": h},
        "drawing_area": rect_json(&area),
        "title_block": rect_json(&title_block(page)),
        "parts": parts.len(),
        "wires": wires,
        "wires_numbered": numbered,
        "circuits": circuit_list,
        "columns_x": alignments(&centres_x),
        "rows_y": alignments(&centres_y),
        "free_regions": free,
        "linked_elsewhere": linked,
        "part_details": parts,
        "note": "free_regions are clear of parts, wires and the title block with 6 mm margin; \
                 put new parts there or call make_room first. Pin x, y are absolute page mm. \
                 linked_elsewhere names devices that are also drawn on other pages (cross references): \
                 deleting one removes those too.",
    })
}

/// Whether the page is one a schematic edit can be planned on.
pub fn is_schematic(page: &Page) -> bool {
    page.kind == PageKind::Schematic
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::DataScope;
    use crate::engineer::snapshot::snapshot_of;
    use crate::engineer::{EngineerHost, Resources};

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

    fn page_of(h: &EngineerHost) -> &Page {
        h.draft().pages().next().unwrap()
    }

    #[test]
    fn an_empty_page_is_one_big_free_region() {
        let h = host();
        let lib = crate::engineer::host::library();
        let free = free_regions(h.draft(), lib, page_of(&h), MIN_FREE, 5);
        assert!(!free.is_empty());
        let big = free[0];
        assert!(big.max_x - big.min_x > 200.0 && big.max_y - big.min_y > 100.0);
    }

    #[test]
    fn placed_parts_and_their_wires_leave_no_free_region_on_top_of_them() {
        let mut h = host();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        let lib = crate::engineer::host::library();
        let page = page_of(&h);
        let free = free_regions(h.draft(), lib, page, MIN_FREE, 5);
        assert!(!free.is_empty());
        let used = obstacles(h.draft(), lib, page);
        for f in &free {
            for o in &used {
                assert!(!f.overlaps(o), "free {f:?} overlaps {o:?}");
            }
        }
        // the free regions are disjoint
        for (i, a) in free.iter().enumerate() {
            for b in &free[i + 1..] {
                assert!(!a.overlaps(b), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_starter_is_a_power_and_a_control_circuit_and_the_map_names_its_open_pins() {
        let mut h = host();
        h.apply(
            "place_macro",
            &json!({"macro": "Motor starter DOL", "page": "1"}),
        )
        .unwrap();
        let lib = crate::engineer::host::library();
        let map = page_map(h.draft(), lib, page_of(&h));
        let circuits = map["circuits"].as_array().unwrap();
        // power part and control part are wired separately and share the contactor -K1
        assert_eq!(circuits.len(), 2, "{map}");
        let devices = circuits[0]["devices"].to_string();
        assert!(
            devices.contains("-K1") && devices.contains("-F1"),
            "{devices}"
        );
        assert!(
            circuits[0]["open_pins"].to_string().contains("-F1:1"),
            "{}",
            circuits[0]
        );
        assert!(map["parts"].as_u64().unwrap() >= 4);
        assert!(map["part_details"][0]["pins"][0]["x"].is_number());
    }

    #[test]
    fn two_separate_parts_are_two_circuits() {
        let mut h = host();
        for s in ["iec/signalling/lamp", "iec/protection/fuse"] {
            h.apply("place_symbol", &json!({"symbol": s, "page": "1"}))
                .unwrap();
        }
        let lib = crate::engineer::host::library();
        let map = page_map(h.draft(), lib, page_of(&h));
        assert_eq!(map["circuits"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn aligned_parts_form_a_column() {
        let items = vec![
            ("-F1".to_string(), 50.0),
            ("-K1".to_string(), 52.0),
            ("-M1".to_string(), 51.0),
            ("-H1".to_string(), 120.0),
        ];
        let cols = alignments(&items);
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0]["tags"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_free_note_is_not_reported_as_free_space() {
        let h = host();
        let mut p = h.draft().clone();
        let page_id = page_of(&h).id;
        p.transact("note", |tx| {
            tx.add_text(
                page_id,
                novo_core::TextContent::Literal {
                    text: "NOTE: keep this clear".to_string(),
                },
                novo_core::TextPlacement {
                    offset: novo_core::Point::new(100.0, 60.0),
                    ..Default::default()
                },
                None,
            )
        })
        .unwrap();
        let lib = crate::engineer::host::library();
        let page = p.page(page_id).unwrap();
        let used = obstacles(&p, lib, page);
        assert!(used.iter().any(|r| r.min_x == 100.0 && r.max_y == 60.0));
        for f in free_regions(&p, lib, page, MIN_FREE, 5) {
            assert!(
                !(f.min_x < 110.0 && f.max_x > 101.0 && f.min_y < 60.0 && f.max_y > 57.0),
                "{f:?}"
            );
        }
    }
}
