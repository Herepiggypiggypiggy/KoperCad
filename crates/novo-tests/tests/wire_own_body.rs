//! A wire routed between close pins never runs through the body of its own two symbols.

use novo_core::{Document, Endpoint, Placement, Point, Rotation};
use novo_editor::edit;
use novo_editor::geometry::{self, Target};
use novo_symbols::{Graphic, Library, Symbol};

fn point([x, y]: [f64; 2]) -> Point {
    Point::new(x, y)
}

/// The drawn body of a symbol (lines, boxes and circles, no texts or pins) on the page.
fn body(symbol: &Symbol, at: Placement) -> Option<(Point, Point)> {
    let mut drawn = symbol.clone();
    drawn
        .graphics
        .retain(|g| !matches!(g, Graphic::Text { .. }));
    let (lo, hi) = drawn.bounds();
    let (p, q) = (at.apply(point(lo)), at.apply(point(hi)));
    Some((
        Point::new(p.x.min(q.x), p.y.min(q.y)),
        Point::new(p.x.max(q.x), p.y.max(q.y)),
    ))
}

fn enters(leg: &[Point], (lo, hi): (Point, Point)) -> bool {
    let (a, b) = (leg[0], leg[1]);
    let e = 0.01;
    a.x.max(b.x) > lo.x + e
        && a.x.min(b.x) < hi.x - e
        && a.y.max(b.y) > lo.y + e
        && a.y.min(b.y) < hi.y - e
}

/// The review's case: two coils in line, the wire from one to the other, and a pin of a third
/// device on the route the program would take first.
#[test]
fn a_tight_route_between_two_coils_goes_round_them() {
    let lib = Library::builtin().unwrap();
    let coil = lib.get("iec/coils/contactor").unwrap();
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
    doc.transact("draw", |tx| {
        let low = Placement::at(Point::new(100.0, 84.0));
        let high = Placement::at(Point::new(104.0, 64.0));
        let first = edit::place(tx, page, coil, low, &Default::default())?;
        let second = edit::place(tx, page, coil, high, &Default::default())?;
        let pin = |p: &novo_core::Project, s, i: u16| {
            (
                Endpoint::pin(s, i),
                p.symbol(s).unwrap().pin_position(i).unwrap(),
            )
        };
        let (a, pa) = pin(tx.project(), first, 1);
        let (b, pb) = pin(tx.project(), second, 0);
        // A third coil with its first pin on the way of the usual route.
        let at = Placement::at(Point::new(pb.x + 4.0, pa.y + 4.0));
        edit::place(tx, page, coil, at, &Default::default())?;
        let wire = edit::draw_wire(
            tx,
            page,
            Target::Endpoint(a, pa),
            &[],
            Target::Endpoint(b, pb),
        )?;
        let points = geometry::wire_points(tx.project(), wire).unwrap();
        for at in [low, high] {
            let body = body(coil, at).unwrap();
            for leg in points.windows(2) {
                assert!(!enters(leg, body), "{points:?} enters {body:?}");
            }
        }
        Ok(())
    })
    .unwrap();
}

/// The points of the wire drawn from pin `i` of one copy to pin `j` of the other.
fn draw(symbol: &Symbol, one: Placement, two: Placement, i: u16, j: u16) -> Option<Vec<Point>> {
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).ok()?;
    let (points, _) = doc
        .transact("draw", |tx| {
            let first = edit::place(tx, page, symbol, one, &Default::default())?;
            let second = edit::place(tx, page, symbol, two, &Default::default())?;
            let pin = |p: &novo_core::Project, s, n: u16| {
                let at = p.symbol(s).and_then(|s| s.pin_position(n));
                at.map(|at| Target::Endpoint(Endpoint::pin(s, n), at))
            };
            let (Some(a), Some(b)) = (pin(tx.project(), first, i), pin(tx.project(), second, j))
            else {
                return Ok(None);
            };
            let wire = edit::draw_wire(tx, page, a, &[], b);
            Ok(wire
                .ok()
                .and_then(|w| geometry::wire_points(tx.project(), w)))
        })
        .ok()?;
    points
}

/// Every symbol of the library, wired to a copy of itself a few millimetres away, in all four
/// rotations: where the router had to take one of its short shapes, it stays outside both bodies.
#[test]
fn no_short_route_enters_the_body_of_any_symbol_with_close_pins() {
    let lib = Library::builtin().unwrap();
    let mut short = 0;
    let mut bad = Vec::new();
    for symbol in lib.iter() {
        for rotation in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
            for (dx, dy) in [
                (4.0, -24.0),
                (4.0, -16.0),
                (-4.0, 24.0),
                (8.0, -8.0),
                (24.0, 4.0),
                (-16.0, -4.0),
            ] {
                let one = Placement {
                    rotation,
                    ..Placement::at(Point::new(100.0, 100.0))
                };
                let two = Placement {
                    rotation,
                    ..Placement::at(Point::new(100.0 + dx, 100.0 + dy))
                };
                let (lo1, hi1) = body(symbol, one).unwrap();
                let (lo2, hi2) = body(symbol, two).unwrap();
                // Two symbols drawn over each other have no way round.
                if lo1.x < hi2.x && lo2.x < hi1.x && lo1.y < hi2.y && lo2.y < hi1.y {
                    continue;
                }
                let pins = symbol.connections.len() as u16;
                for (i, j) in (0..pins).flat_map(|i| (0..pins).map(move |j| (i, j))) {
                    let (pa, pb) = (
                        one.apply(point(symbol.connections[i as usize].at)),
                        two.apply(point(symbol.connections[j as usize].at)),
                    );
                    if pa.distance(pb) > 16.0 || pa.approx_eq(pb, 0.01) {
                        continue;
                    }
                    let Some(points) = draw(symbol, one, two, i, j) else {
                        continue;
                    };
                    let (mx, my) = ((pa.x + pb.x) / 2.0, (pa.y + pb.y) / 2.0);
                    // A cross-over halfway: a shape only the short routes have.
                    let halfway = points.len() == 4
                        && (points[1..3].iter().all(|p| (p.x - mx).abs() < 0.01)
                            || points[1..3].iter().all(|p| (p.y - my).abs() < 0.01));
                    // The other short shape turns once, at a pin's level.
                    let turns_once = points.len() == 3
                        && (points[0].x - points[2].x).abs() > 0.01
                        && (points[0].y - points[2].y).abs() > 0.01;
                    if !halfway && !turns_once {
                        continue;
                    }
                    short += 1;
                    for at in [one, two] {
                        let body = body(symbol, at).unwrap();
                        if points.windows(2).any(|leg| enters(leg, body)) {
                            bad.push(format!(
                                "{} {rotation:?} {dx},{dy} pins {i} {j}: {points:?}",
                                symbol.id
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(short > 0, "no short route was tried");
    assert!(
        bad.is_empty(),
        "{} of {short}:\n{}",
        bad.len(),
        bad[..bad.len().min(20)].join("\n")
    );
}
