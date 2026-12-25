//! Making room on a page: everything past a line moves on together, and what crosses the line gets
//! longer. A wire keeps its corners square, a frame around the circuit grows with it, and nothing
//! is disconnected. The other way round it closes a gap.
//!
//! The line never runs through a symbol: it moves on to the far side of one that is in the way.

use std::collections::BTreeSet;

use novo_core::{
    AnyId, Document, Endpoint, Junction, PageId, Point, Project, Result, Rotation, SymbolInstance,
    Text, Tx, Value, Wire,
};
use novo_symbols::page_shape::{PageShape, SHAPE_KEY, ShapeKind};

use crate::catalog::Catalog;
use crate::geometry::wire_points;
use crate::relocate::{Box2, symbol_box};
use crate::tidy_page::{harm, score};

const EPS: f64 = 1e-6;
/// What stays at least between two parts when a gap is closed, in mm.
const LEAST_MM: f64 = 4.0;

/// Where room is made, and how much.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// The line stands upright and moves what is right of it; else it lies level and moves what is
    /// below it.
    pub right: bool,
    /// Where the line is, in mm.
    pub from: f64,
    /// How far things move on; back when negative.
    pub by: f64,
}

impl Room {
    fn along(&self, p: Point) -> f64 {
        if self.right { p.x } else { p.y }
    }

    fn moved(&self, p: Point) -> Point {
        if self.along(p) <= self.from + EPS {
            p
        } else if self.right {
            Point::new(p.x + self.by, p.y)
        } else {
            Point::new(p.x, p.y + self.by)
        }
    }

    /// The box of a symbol as `(near side, far side)` along the way things move.
    fn sides(&self, b: Box2) -> (f64, f64) {
        (self.along(b.0), self.along(b.1))
    }
}

/// Where `items` begin and end from left to right (`right`) or from top to bottom, in mm.
pub fn sides_of(
    project: &Project,
    catalog: &Catalog,
    items: &[AnyId],
    right: bool,
) -> Option<(f64, f64)> {
    let along = |p: Point| if right { p.x } else { p.y };
    let mut all: Vec<f64> = Vec::new();
    for id in items {
        match *id {
            AnyId::Symbol(s) => {
                let b = symbol_box(project, catalog, s)?;
                all.extend([along(b.0), along(b.1)]);
            }
            AnyId::Junction(j) => all.push(along(project.junction(j)?.position)),
            AnyId::Wire(w) => all.extend(wire_points(project, w)?.into_iter().map(along)),
            AnyId::Text(t) => all.push(along(project.text_position(t)?)),
            _ => {}
        }
    }
    let low = all.iter().copied().reduce(f64::min)?;
    Some((low, all.iter().copied().reduce(f64::max)?))
}

/// The line of `room` past every symbol it would cut.
fn clear_of_symbols(project: &Project, catalog: &Catalog, page: PageId, room: Room) -> Room {
    let mut sides: Vec<(f64, f64)> = (project.page_contents(page).symbols.iter())
        .filter_map(|&s| symbol_box(project, catalog, s))
        .map(|b| room.sides(b))
        .collect();
    sides.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = room;
    for (near, far) in sides {
        if near < out.from - EPS && far > out.from + EPS {
            out.from = far;
        }
    }
    out
}

/// A page with the room made, or the reason it cannot be.
#[derive(Debug, Clone)]
pub struct Tried {
    pub after: Project,
    /// What moved or got longer.
    pub changed: Vec<AnyId>,
    pub stopped: Option<String>,
}

/// Makes the room on `page`; returns what moved or got longer.
pub fn make_room(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: PageId,
    room: Room,
) -> Result<Vec<AnyId>> {
    let room = clear_of_symbols(tx.project(), catalog, page, room);
    let contents = tx.project().page_contents(page);
    let mut changed: Vec<AnyId> = Vec::new();
    for id in contents.symbols {
        let Some(b) = symbol_box(tx.project(), catalog, id) else {
            continue;
        };
        if room.sides(b).0 < room.from - EPS {
            continue;
        }
        tx.update::<SymbolInstance>(id, |s| {
            let at = &mut s.placement.origin;
            // The whole symbol is past the line, wherever its origin is.
            *at = if room.right {
                Point::new(at.x + room.by, at.y)
            } else {
                Point::new(at.x, at.y + room.by)
            };
        })?;
        changed.push(id.into());
    }
    for id in contents.junctions {
        let at = tx.project().junction(id).map(|j| j.position);
        if let Some(at) = at.filter(|&p| room.moved(p) != p) {
            tx.update::<Junction>(id, |j| j.position = room.moved(at))?;
            changed.push(id.into());
        }
    }
    for id in contents.wires {
        let Some(wire) = tx.project().wire(id) else {
            continue;
        };
        let route: Vec<Point> = wire.route.iter().map(|&p| room.moved(p)).collect();
        let end = |e: Endpoint| match e {
            Endpoint::Free { at } => Endpoint::Free { at: room.moved(at) },
            other => other,
        };
        let (from, to) = (end(wire.from), end(wire.to));
        if route != wire.route || (from, to) != (wire.from, wire.to) {
            tx.update::<Wire>(id, |w| {
                w.route = route;
                (w.from, w.to) = (from, to);
            })?;
            changed.push(id.into());
        }
    }
    for id in contents.texts {
        let Some(text) = tx.project().text(id).filter(|t| t.attached_to.is_none()) else {
            continue;
        };
        let at = text.placement.offset;
        let new = room.moved(at);
        // What is drawn around the circuit or along it grows with it; a picture keeps its size.
        let shape = match text.properties.get(SHAPE_KEY) {
            Some(Value::Text(t)) => PageShape::parse(t),
            _ => None,
        };
        let grown = shape
            .filter(|s| {
                text.placement.rotation == Rotation::R0
                    && !matches!(
                        s.kind,
                        ShapeKind::Picture | ShapeKind::Qr | ShapeKind::Table
                    )
            })
            .and_then(|mut s| {
                let far = room.moved(Point::new(at.x + s.to[0], at.y + s.to[1]));
                let to = [far.x - new.x, far.y - new.y];
                let same = (to[0] - s.to[0]).abs() < EPS && (to[1] - s.to[1]).abs() < EPS;
                s.to = to;
                (!same).then_some(s)
            });
        if new == at && grown.is_none() {
            continue;
        }
        tx.update::<Text>(id, |t| {
            t.placement.offset = new;
            if let Some(shape) = grown {
                t.properties
                    .insert(SHAPE_KEY.into(), Value::Text(shape.to_text()));
            }
        })?;
        changed.push(id.into());
    }
    Ok(changed)
}

/// How far a gap past the line can be closed, in mm.
fn closable(project: &Project, catalog: &Catalog, page: PageId, room: Room) -> f64 {
    let room = clear_of_symbols(project, catalog, page, room);
    let contents = project.page_contents(page);
    let mut near: Option<f64> = None;
    let mut last: Option<f64> = None;
    let mut see = |moves: bool, low: f64, high: f64| {
        if moves {
            near = Some(near.map_or(low, |n: f64| n.min(low)));
        } else {
            last = Some(last.map_or(high, |n: f64| n.max(high)));
        }
    };
    for &s in &contents.symbols {
        if let Some(b) = symbol_box(project, catalog, s) {
            let (low, high) = room.sides(b);
            see(low >= room.from - EPS, low, high);
        }
    }
    let corners: BTreeSet<_> = (contents.wires.iter())
        .filter_map(|&w| project.wire(w))
        .flat_map(|w| w.route.iter())
        .map(|&p| (room.along(p) * 1000.0).round() as i64)
        .collect();
    for at in corners {
        #[allow(clippy::cast_precision_loss)]
        let at = at as f64 / 1000.0;
        see(at > room.from + EPS, at, at);
    }
    match (near, last) {
        (Some(near), Some(last)) => (near - last - LEAST_MM).max(0.0),
        (Some(near), None) => (near - room.from).max(0.0),
        _ => 0.0,
    }
}

/// Tries the room on a copy of the project.
pub fn try_room(project: &Project, catalog: &Catalog, page: PageId, room: Room) -> Tried {
    let stop = |why: String| Tried {
        after: project.clone(),
        changed: Vec::new(),
        stopped: Some(why),
    };
    if room.by.abs() < EPS || !room.by.is_finite() {
        return stop("Give a distance".into());
    }
    let most = closable(project, catalog, page, room);
    if room.by < 0.0 && -room.by > most + EPS {
        return stop(if most < 1.0 {
            "There is no gap to close here".into()
        } else {
            format!("The gap can be closed by {} mm at most", most.floor())
        });
    }
    let mut doc = Document::new(project.clone());
    let changed = match doc.transact("Make room", |tx| make_room(tx, catalog, page, room)) {
        Ok((changed, _)) => changed,
        Err(e) => return stop(e.to_string()),
    };
    if changed.is_empty() {
        return stop("Nothing stands past this side".into());
    }
    let (was, now) = (
        harm(project, catalog, page),
        harm(doc.project(), catalog, page),
    );
    let slanted = |p: &Project| score(p, catalog, page).slanted;
    let why = if now.off_sheet > was.off_sheet {
        Some(
            "The page is not large enough: something would leave the sheet or cover the title block",
        )
    } else if now.parts_on_parts > was.parts_on_parts {
        Some("Two symbols would lie on each other")
    } else if now.wires_along_wires > was.wires_along_wires {
        Some("Two wires would lie on each other")
    } else if now.wires_over_pins > was.wires_over_pins {
        Some("A wire would run over a pin it is not connected to")
    } else if slanted(doc.project()) > slanted(project) {
        Some("A wire would no longer run straight")
    } else {
        None
    };
    Tried {
        after: doc.project().clone(),
        changed,
        stopped: why.map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{PlaceOptions, draw_wire, place};
    use crate::geometry::Target;
    use novo_core::{Placement, SymbolId, TextContent, TextPlacement, WireId};

    /// Two coils side by side with a wire over the top between them, and a frame around both.
    fn page() -> (Document, Catalog, PageId, [SymbolId; 2], WireId) {
        let mut doc = Document::new(Project::new("T"));
        let c = Catalog::builtin();
        let ((page, parts), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let coil = c.get("iec/coils/relay").unwrap().clone();
                let put = |tx: &mut Tx<'_>, x: f64| {
                    let at = Placement::at(Point::new(x, 100.0));
                    place(tx, page, &coil, at, &PlaceOptions::default())
                };
                let parts = [put(tx, 60.0)?, put(tx, 120.0)?];
                let end = |tx: &Tx<'_>, s: SymbolId| {
                    let e = Endpoint::pin(s, 0);
                    Target::Endpoint(e, tx.project().endpoint_position(e).unwrap())
                };
                let (a, b) = (end(tx, parts[0]), end(tx, parts[1]));
                let bends = [Point::new(60.0, 60.0), Point::new(120.0, 60.0)];
                draw_wire(tx, page, a, &bends, b)?;
                let at = TextPlacement {
                    offset: Point::new(40.0, 50.0),
                    ..TextPlacement::default()
                };
                let words = TextContent::Literal { text: "".into() };
                let frame = tx.add_text(page, words, at, None)?;
                let shape = PageShape::new(ShapeKind::Frame, [100.0, 80.0]);
                tx.update::<Text>(frame, |t| {
                    t.properties
                        .insert(SHAPE_KEY.into(), Value::Text(shape.to_text()));
                })?;
                Ok((page, parts))
            })
            .unwrap();
        let wire = doc.project().wires().next().unwrap().id;
        (doc, c, page, parts, wire)
    }

    fn room(from: f64, by: f64) -> Room {
        Room {
            right: true,
            from,
            by,
        }
    }

    #[test]
    fn what_is_past_the_line_moves_and_what_crosses_it_gets_longer() {
        let (doc, c, page, [a, b], wire) = page();
        let tried = try_room(doc.project(), &c, page, room(80.0, 40.0));
        assert_eq!(tried.stopped, None);
        let x = |s: SymbolId| tried.after.symbol(s).unwrap().placement.origin.x;
        assert_eq!((x(a), x(b)), (60.0, 160.0));
        let points = wire_points(&tried.after, wire).unwrap();
        assert!(
            points
                .windows(2)
                .all(|w| w[0].x == w[1].x || w[0].y == w[1].y),
            "{points:?}"
        );
        let right = points.iter().map(|p| p.x).fold(0.0, f64::max);
        assert_eq!(right, 160.0);
        let frame = tried.after.texts().find_map(|t| {
            let Some(Value::Text(s)) = t.properties.get(SHAPE_KEY) else {
                return None;
            };
            Some((t.placement.offset.x, PageShape::parse(s)?.to[0]))
        });
        assert_eq!(frame, Some((40.0, 140.0)));
    }

    #[test]
    fn a_line_through_a_symbol_goes_past_it() {
        let (doc, c, page, [a, b], _) = page();
        let tried = try_room(doc.project(), &c, page, room(60.5, 40.0));
        assert_eq!(tried.stopped, None);
        let x = |s: SymbolId| tried.after.symbol(s).unwrap().placement.origin.x;
        assert_eq!((x(a), x(b)), (60.0, 160.0));
    }

    #[test]
    fn a_gap_closes_until_the_parts_stand_beside_each_other() {
        let (doc, c, page, [_, b], _) = page();
        let tried = try_room(doc.project(), &c, page, room(80.0, -20.0));
        assert_eq!(tried.stopped, None);
        assert_eq!(tried.after.symbol(b).unwrap().placement.origin.x, 100.0);
        let far = try_room(doc.project(), &c, page, room(80.0, -200.0));
        assert!(far.stopped.unwrap().contains("at most"));
    }

    #[test]
    fn a_page_that_is_full_says_so() {
        let (doc, c, page, _, _) = page();
        let tried = try_room(doc.project(), &c, page, room(80.0, 400.0));
        assert!(tried.stopped.unwrap().contains("not large enough"));
        let none = try_room(doc.project(), &c, page, room(300.0, 20.0));
        assert!(none.stopped.unwrap().contains("Nothing"));
    }
}
