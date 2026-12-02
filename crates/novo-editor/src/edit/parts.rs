//! Moving a corner or a run of a wire.

use super::*;

/// The part of a wire that is dragged (the canvas's `WirePartKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    /// A bend: index into the route.
    Corner(usize),
    /// A straight run: 0 leaves the first end, the last reaches the second.
    Segment(usize),
}

/// The route indices a dragged wire part moves: a corner moves itself; a
/// run moves the corners at its ends (an end of the wire is not a corner).
pub fn part_corners(kind: PartKind, route_len: usize) -> Vec<usize> {
    match kind {
        PartKind::Corner(i) => vec![i],
        PartKind::Segment(k) => [k.checked_sub(1), Some(k)]
            .into_iter()
            .flatten()
            .filter(|&i| i < route_len)
            .collect(),
    }
}

/// How far a wire part dragged from `from` to `to` moves, snapped to the
/// grid. A corner is free. A run keeps its direction: an inner run slides
/// across itself, a run that reaches an end of the wire along itself, so
/// no slanted piece appears. A run with no corner to move stays put.
pub fn part_delta(
    project: &Project,
    wire: WireId,
    kind: PartKind,
    grid: f64,
    from: Point,
    to: Point,
) -> Point {
    let delta = geometry::snap(to, grid) - geometry::snap(from, grid);
    let PartKind::Segment(k) = kind else {
        return delta;
    };
    let Some(pts) = wire_points(project, wire) else {
        return Point::ZERO;
    };
    if k + 1 >= pts.len() || part_corners(kind, pts.len() - 2).is_empty() {
        return Point::ZERO;
    }
    let (a, b) = (pts[k], pts[k + 1]);
    let vertical = (a.x - b.x).abs() < 1e-6;
    let horizontal = (a.y - b.y).abs() < 1e-6;
    let end = k == 0 || k + 2 == pts.len();
    match (vertical, horizontal, end) {
        (true, _, false) | (_, true, true) => Point::new(delta.x, 0.0),
        (_, true, false) | (true, _, true) => Point::new(0.0, delta.y),
        _ => delta,
    }
}

/// A wire's route from `a` to `b` with a dragged part moved by `delta`.
/// Stretches that were horizontal or vertical stay so: where a moved corner
/// would leave one slanted, an elbow is added next to the corner that did
/// not move, so the stretch keeps its direction at the fixed end. Stretches
/// that were slanted to begin with (a wire drawn in Lines mode) are left
/// alone, unless `square` (Corners mode) asks for every stretch at a moved
/// corner to end up horizontal or vertical.
pub fn moved_route(
    a: Point,
    route: &[Point],
    b: Point,
    kind: PartKind,
    delta: Point,
    square: bool,
) -> Vec<Point> {
    const EPS: f64 = 1e-6;
    let aligned = |u: Point, v: Point| (u.x - v.x).abs() < EPS || (u.y - v.y).abs() < EPS;
    let mut old = vec![a];
    old.extend_from_slice(route);
    old.push(b);
    let moved: Vec<usize> = part_corners(kind, route.len())
        .into_iter()
        .map(|i| i + 1)
        .collect();
    let new: Vec<Point> = old
        .iter()
        .enumerate()
        .map(|(i, &p)| if moved.contains(&i) { p + delta } else { p })
        .collect();
    let mut out: Vec<Point> = Vec::new();
    for i in 0..new.len() - 1 {
        if i > 0 {
            out.push(new[i]);
        }
        let (u, v) = (new[i], new[i + 1]);
        if aligned(u, v) || !(square || aligned(old[i], old[i + 1])) {
            continue;
        }
        let horizontal = (old[i].y - old[i + 1].y).abs() < EPS;
        let elbow = match (moved.contains(&i), moved.contains(&(i + 1))) {
            (false, _) if horizontal => Point::new(v.x, u.y),
            (false, _) => Point::new(u.x, v.y),
            (true, false) if horizontal => Point::new(u.x, v.y),
            (true, false) => Point::new(v.x, u.y),
            (true, true) => continue,
        };
        out.push(elbow);
    }
    // Drop bends that landed on their neighbour or on an end.
    let mut route: Vec<Point> = Vec::new();
    for p in out {
        let prev = route.last().copied().unwrap_or(a);
        if (p.x - prev.x).abs() > EPS || (p.y - prev.y).abs() > EPS {
            route.push(p);
        }
    }
    while route
        .last()
        .is_some_and(|p| (p.x - b.x).abs() < EPS && (p.y - b.y).abs() < EPS)
    {
        route.pop();
    }
    route
}

/// Moves a dragged wire part by `delta`; a result that would share a
/// stretch with another wire is refused.
pub fn move_wire_part(
    tx: &mut Tx<'_>,
    wire: WireId,
    kind: PartKind,
    delta: Point,
    square: bool,
) -> Result<()> {
    let Some(w) = tx.project().wire(wire) else {
        return Ok(());
    };
    let (Some(a), Some(b)) = (
        tx.project().endpoint_position(w.from),
        tx.project().endpoint_position(w.to),
    ) else {
        return Ok(());
    };
    let route = moved_route(a, &w.route, b, kind, delta, square);
    tx.update::<Wire>(wire, |w| w.route = route)?;
    check_kept(tx.project(), wire, &[wire])
}

/// The symbols among `ids`, for [`settle`].
pub fn symbols_in(ids: &[AnyId]) -> Vec<SymbolId> {
    ids.iter()
        .filter_map(|id| match id {
            AnyId::Symbol(s) => Some(*s),
            _ => None,
        })
        .collect()
}
