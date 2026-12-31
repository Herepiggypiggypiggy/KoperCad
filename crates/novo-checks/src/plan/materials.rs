//! What to buy for the floor plans, room by room: the points, a flush box for
//! each socket and switch, and the cable per size.

use std::collections::BTreeMap;

use novo_core::{PageId, Project, SymbolInstance};
use novo_symbols::{Library, Pack};

use super::{cable, points, rooms, route, scale_of, switching};

/// The room of points that are in no drawn room.
pub const NO_ROOM: &str = "Not in a room";
/// Room of the rows that are for the whole project.
pub const WHOLE: &str = "All rooms";

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub room: String,
    pub item: String,
    /// Pieces, or metres for cable.
    pub quantity: f64,
    pub unit: &'static str,
}

/// `Socket outlet`, from the symbol the point is drawn with.
fn item(point: &SymbolInstance) -> String {
    let id = &point.symbol.0;
    let pack = if id.starts_with("nfpa/") {
        Pack::Nfpa
    } else {
        Pack::Iec
    };
    Library::shared(pack)
        .get(id)
        .map_or_else(|| Pack::path_of(id).to_owned(), |s| s.name.clone())
}

/// One flush box per socket, data outlet or switch point; a planning estimate, as a double
/// socket is sometimes set in two.
fn takes_a_box(point: &SymbolInstance) -> bool {
    Pack::path_of(&point.symbol.0).starts_with("installation/socket")
        || Pack::path_of(&point.symbol.0) == "installation/data_outlet"
        || matches!(switching::kind(point), Some(k) if k != switching::Kind::Light)
}

/// The materials of every plan page, rooms in the order of their first point,
/// then the points outside them, then the cable.
pub fn list(project: &Project) -> Vec<Line> {
    // One entry per room, so that two rooms of one name stay two.
    let mut order: Vec<RoomKey> = Vec::new();
    let mut counts: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for page in project.pages() {
        if scale_of(page).is_none() {
            continue;
        }
        let outlines = rooms::rooms(page);
        for point in points(project, Some(page.id)) {
            let at = (point.placement.origin.x, point.placement.origin.y);
            let found = outlines.iter().position(|r| r.contains(at));
            let name = found.map_or(NO_ROOM, |i| outlines[i].name.as_str());
            let key = (page.id, found, name.to_owned());
            let index = order.iter().position(|r| *r == key).unwrap_or_else(|| {
                order.push(key);
                order.len() - 1
            });
            // Rows of points outside every room go last.
            let index = if found.is_none() { usize::MAX } else { index };
            *counts.entry((index, item(point))).or_default() += 1;
            if takes_a_box(point) {
                *counts
                    .entry((index, "Flush box (estimate)".into()))
                    .or_default() += 1;
            }
        }
    }
    let mut out: Vec<Line> = counts
        .into_iter()
        .map(|((index, item), n)| Line {
            room: room_label(project, &order, index),
            item,
            quantity: n as f64,
            unit: "pieces",
        })
        .collect();
    let runs = route::runs(project);
    out.extend(
        cable::to_order(project, &runs)
            .into_iter()
            .map(|(mm2, m)| Line {
                room: WHOLE.into(),
                item: format!("Cable {mm2} mm² (estimate)"),
                quantity: m,
                unit: "m",
            }),
    );
    let unsized_m = cable::unsized_m(project, &runs);
    if unsized_m > 0.0 {
        out.push(Line {
            room: WHOLE.into(),
            item: "Cable, size not chosen (estimate)".into(),
            quantity: unsized_m,
            unit: "m",
        });
    }
    out
}

/// The page, the room's place among the page's rooms and its name.
type RoomKey = (PageId, Option<usize>, String);

/// The room's name, with its page number when another page has a room of the
/// same name, and a count when its own page has more than one.
fn room_label(project: &Project, order: &[RoomKey], index: usize) -> String {
    let Some((page, room, name)) = order.get(index) else {
        return NO_ROOM.to_owned();
    };
    let shared = order.iter().any(|(p, _, n)| p != page && n == name);
    let namesakes = |r: &&RoomKey| r.0 == *page && r.1.is_some() && r.2 == *name;
    let mut label = name.clone();
    if order.iter().filter(namesakes).count() > 1 {
        let nth = order
            .iter()
            .filter(namesakes)
            .filter(|r| r.1 <= *room)
            .count();
        label = format!("{label} {nth}");
    }
    match project.page(*page) {
        Some(p) if shared => format!("{label} (page {})", p.name),
        _ => label,
    }
}
