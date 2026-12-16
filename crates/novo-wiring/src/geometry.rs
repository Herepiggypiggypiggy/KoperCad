//! Page geometry the editor works with: wire polylines, orthogonal routes and
//! hit testing on model objects.
//!
//! Hit testing here is on the model, not on the canvas scene, so the editing
//! logic runs (and is tested) without a window.

use novo_core::{Direction, Endpoint, JunctionId, PageId, Point, Project, WireId};

/// Tolerance for "the same point", in millimetres.
pub const EPS: f64 = 1e-6;

/// The points of a wire from its start through its bends to its end.
pub fn wire_points(project: &Project, wire: WireId) -> Option<Vec<Point>> {
    let w = project.wire(wire)?;
    let a = project.endpoint_position(w.from)?;
    let b = project.endpoint_position(w.to)?;
    let mut pts = Vec::with_capacity(w.route.len() + 2);
    pts.push(a);
    pts.extend(w.route.iter().copied());
    pts.push(b);
    Some(pts)
}

/// Closest point on segment `a`–`b` to `p`, and its parameter in 0..=1.
pub fn closest_on_segment(p: Point, a: Point, b: Point) -> (Point, f64) {
    let ab = b - a;
    let len2 = ab.x * ab.x + ab.y * ab.y;
    if len2 == 0.0 {
        return (a, 0.0);
    }
    let ap = p - a;
    let t = ((ap.x * ab.x + ap.y * ab.y) / len2).clamp(0.0, 1.0);
    (Point::new(a.x + ab.x * t, a.y + ab.y * t), t)
}

/// Where `p` lies on a polyline: segment index, the point itself and its
/// distance from `p`.
pub fn locate_on_polyline(points: &[Point], p: Point) -> Option<(usize, Point, f64)> {
    (0..points.len().saturating_sub(1))
        .map(|i| {
            let (q, _) = closest_on_segment(p, points[i], points[i + 1]);
            (i, q, q.distance(p))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// Length of a polyline up to point `q` on segment `seg`: the position of
/// `q` along it, used to sort points along a wire.
pub fn arc_position(points: &[Point], seg: usize, q: Point) -> f64 {
    let before: f64 = points
        .windows(2)
        .take(seg)
        .map(|s| s[0].distance(s[1]))
        .sum();
    before + points[seg].distance(q)
}

/// Snaps a point to the grid.
pub fn snap(p: Point, grid: f64) -> Point {
    if grid <= 0.0 {
        return p;
    }
    Point::new((p.x / grid).round() * grid, (p.y / grid).round() * grid)
}

fn is_vertical(d: Direction) -> bool {
    matches!(d, Direction::Up | Direction::Down)
}

/// Bend points of an orthogonal route from `a` to `b`, at most two.
///
/// `from` is the direction the wire leaves `a` (a pin's exit direction),
/// `to` the direction it leaves `b`. Two vertical pins get a Z route with
/// the cross-over halfway, a vertical and a horizontal pin an L route that
/// leaves each pin along its axis, and aligned points a straight wire.
pub fn route(a: Point, from: Option<Direction>, b: Point, to: Option<Direction>) -> Vec<Point> {
    route_offset(a, from, b, to, 0.0)
}

/// [`route`] with the cross-over of a Z route moved `shift` millimetres from
/// halfway (down or right when positive). L and straight routes have no
/// cross-over and ignore it.
pub fn route_offset(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    shift: f64,
) -> Vec<Point> {
    detour(a, from, b, to, shift).unwrap_or_else(|| route_plain(a, from, b, to, shift))
}

/// [`route_offset`] without the detour: the legs of a route through clicked
/// corners, where the directions are not pins' exits.
fn route_plain(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    shift: f64,
) -> Vec<Point> {
    let dx = (b.x - a.x).abs();
    let dy = (b.y - a.y).abs();
    if dx < EPS || dy < EPS {
        return Vec::new();
    }
    let a_vert = from.map(is_vertical);
    let b_vert = to.map(is_vertical);
    match (a_vert, b_vert) {
        (Some(true), Some(true)) => {
            let mid = grid_line((a.y + b.y) / 2.0) + shift;
            vec![Point::new(a.x, mid), Point::new(b.x, mid)]
        }
        (Some(false), Some(false)) => {
            let mid = grid_line((a.x + b.x) / 2.0) + shift;
            vec![Point::new(mid, a.y), Point::new(mid, b.y)]
        }
        // Leave `a` vertically, or arrive at `b` horizontally.
        (Some(true), _) | (None, Some(false)) => vec![Point::new(a.x, b.y)],
        // Leave `a` horizontally, or arrive at `b` vertically.
        (Some(false), _) | (None, Some(true)) => vec![Point::new(b.x, a.y)],
        // Free corner to free corner: go the longer way first.
        (None, None) => {
            if dy >= dx {
                vec![Point::new(a.x, b.y)]
            } else {
                vec![Point::new(b.x, a.y)]
            }
        }
    }
}

/// How far a wire runs straight out of a pin before it turns, when it has to
/// go around the symbol, in mm.
pub(crate) const STUB: f64 = novo_symbols::GRID;

/// How far from the pins a detour's side leg runs when the pins leave no room
/// between them, in mm.
const CHANNEL: f64 = 2.0 * novo_symbols::GRID;

fn grid_line(value: f64) -> f64 {
    (value / novo_symbols::GRID).round() * novo_symbols::GRID
}

fn sign(v: f64) -> i32 {
    if v > EPS {
        1
    } else if v < -EPS {
        -1
    } else {
        0
    }
}

/// A route for pins whose plain route would run against an exit direction:
/// out of a pin back through its own symbol, or into a pin through its body
/// (a breaker's output wired to the input of a device that stands above it
/// ran straight up through both symbols). It leaves each pin a short way in
/// its own direction and goes around by a side leg. `None` when the plain
/// route respects both pins, or a pin's direction is not known.
pub(crate) fn detour(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    shift: f64,
) -> Option<Vec<Point>> {
    let (fa, fb) = (from?, to?);
    let (va, vb) = (fa.vector(), fb.vector());
    let (sx, sy) = (sign(b.x - a.x), sign(b.y - a.y));
    if sx == 0 && sy == 0 {
        return None;
    }
    // A leg against the exit direction runs through the pin's own symbol.
    let leaves = |d: i32, exit: f64| d != 0 && f64::from(d) != exit;
    // A nudge also lengthens the stubs, so wires leaving side by side do not
    // share their first leg.
    let stub = STUB + shift.abs();
    let a1 = Point::new(a.x + va.x * stub, a.y + va.y * stub);
    let b1 = Point::new(b.x + vb.x * stub, b.y + vb.y * stub);
    // Pins facing the same way form a loop-back. Keep the long legs on
    // their pin axes and turn beyond the outermost pin, rather than adding
    // a side channel halfway between them. This keeps a return from a push
    // button in line with its terminal, above or below the button.
    if fa == fb {
        if is_vertical(fa) && sx != 0 {
            let y = if va.y < 0.0 {
                a1.y.min(b1.y)
            } else {
                a1.y.max(b1.y)
            };
            return Some(vec![Point::new(a.x, y), Point::new(b.x, y)]);
        }
        if !is_vertical(fa) && sy != 0 {
            let x = if va.x < 0.0 {
                a1.x.min(b1.x)
            } else {
                a1.x.max(b1.x)
            };
            return Some(vec![Point::new(x, a.y), Point::new(x, b.y)]);
        }
    }
    match (is_vertical(fa), is_vertical(fb)) {
        (true, true) => {
            if !(leaves(sy, va.y) || leaves(sy, -vb.y)) {
                return None;
            }
            // A side leg between the pins when they are far enough apart,
            // else beside both.
            let side = if sx == 0 { 1 } else { sx };
            let x = if (b.x - a.x).abs() >= 2.0 * STUB {
                grid_line((a.x + b.x) / 2.0)
            } else {
                a.x + f64::from(side) * CHANNEL
            } + shift;
            Some(simplify(
                a,
                vec![a1, Point::new(x, a1.y), Point::new(x, b1.y), b1],
                b,
            ))
        }
        (false, false) => {
            if !(leaves(sx, va.x) || leaves(sx, -vb.x)) {
                return None;
            }
            let side = if sy == 0 { 1 } else { sy };
            let y = if (b.y - a.y).abs() >= 2.0 * STUB {
                grid_line((a.y + b.y) / 2.0)
            } else {
                a.y + f64::from(side) * CHANNEL
            } + shift;
            Some(simplify(
                a,
                vec![a1, Point::new(a1.x, y), Point::new(b1.x, y), b1],
                b,
            ))
        }
        // Out vertically, into a horizontal pin.
        (true, false) => {
            if !(leaves(sy, va.y) || leaves(sx, -vb.x)) {
                return None;
            }
            Some(simplify(a, vec![a1, Point::new(b1.x, a1.y), b1], b))
        }
        // Out horizontally, into a vertical pin.
        (false, true) => {
            if !(leaves(sx, va.x) || leaves(sy, -vb.y)) {
                return None;
            }
            Some(simplify(a, vec![a1, Point::new(a1.x, b1.y), b1], b))
        }
    }
}

/// A route that leaves each pin a short way along its own direction and goes
/// round by a side leg `side` millimetres from the first pin's line (the
/// second pin's for a horizontal pair), for two pins that face the same way
/// along one axis. `None` for pins on different axes or without directions.
pub(crate) fn sidestep(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    side: f64,
) -> Option<Vec<Point>> {
    let (fa, fb) = (from?, to?);
    let (va, vb) = (fa.vector(), fb.vector());
    let a1 = Point::new(a.x + va.x * STUB, a.y + va.y * STUB);
    let b1 = Point::new(b.x + vb.x * STUB, b.y + vb.y * STUB);
    match (is_vertical(fa), is_vertical(fb)) {
        (true, true) => {
            let x = a.x + side;
            Some(simplify(
                a,
                vec![a1, Point::new(x, a1.y), Point::new(x, b1.y), b1],
                b,
            ))
        }
        (false, false) => {
            let y = a.y + side;
            Some(simplify(
                a,
                vec![a1, Point::new(a1.x, y), Point::new(b1.x, y), b1],
                b,
            ))
        }
        _ => None,
    }
}

/// A full route through user corners: bends between `a`, each corner and
/// `b`, with the corners themselves included.
pub fn route_through(
    a: Point,
    from: Option<Direction>,
    corners: &[Point],
    b: Point,
    to: Option<Direction>,
) -> Vec<Point> {
    let mut out = Vec::new();
    let mut prev = a;
    let mut prev_dir = from;
    for &c in corners {
        out.extend(route_plain(prev, prev_dir, c, None, 0.0));
        out.push(c);
        // Leave a corner at right angles to how we arrived.
        let last = out.len().checked_sub(2).map_or(prev, |i| out[i]);
        prev_dir = Some(if (c.x - last.x).abs() > (c.y - last.y).abs() {
            Direction::Down
        } else {
            Direction::Right
        });
        prev = c;
    }
    // Without corners the pins' own directions decide the route; after one,
    // `prev_dir` only says which way the last leg ran.
    if corners.is_empty() {
        out.extend(route(prev, prev_dir, b, to));
    } else {
        out.extend(route_plain(prev, prev_dir, b, to, 0.0));
    }
    simplify(a, out, b)
}

/// Drops bend points that repeat a neighbour or lie on a straight line
/// between their neighbours.
pub fn simplify(a: Point, bends: Vec<Point>, b: Point) -> Vec<Point> {
    let mut pts = vec![a];
    pts.extend(bends);
    pts.push(b);
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if out.last().is_some_and(|l: &Point| l.approx_eq(p, EPS)) {
            continue;
        }
        while out.len() >= 2 {
            let (u, v) = (out[out.len() - 2], out[out.len() - 1]);
            let collinear = ((u.x - v.x).abs() < EPS && (v.x - p.x).abs() < EPS)
                || ((u.y - v.y).abs() < EPS && (v.y - p.y).abs() < EPS);
            if collinear {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    if out.len() <= 2 {
        return Vec::new();
    }
    out[1..out.len() - 1].to_vec()
}

/// How far the interruption point's arrow reaches from its pin, in mm (the
/// drawn arrow of both symbol packs).
const INTERRUPTION_ARROW: f64 = 7.0;

/// What sits under a point on a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// A pin or junction, with its exact position.
    Endpoint(Endpoint, Point),
    /// A point inside a wire (not at its ends).
    Wire(WireId, Point),
}

impl Target {
    pub fn position(&self) -> Point {
        match *self {
            Target::Endpoint(_, p) | Target::Wire(_, p) => p,
        }
    }
}

/// The connectable object nearest to `p` within `tolerance`: pins and
/// junctions win over wires, so a click near a pin on a wire ends on the pin.
pub fn target_at(project: &Project, page: PageId, p: Point, tolerance: f64) -> Option<Target> {
    let contents = project.page_contents(page);
    let mut best: Option<(f64, Target)> = None;
    let offer = |best: &mut Option<(f64, Target)>, d: f64, t: Target| {
        if d <= tolerance && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            *best = Some((d, t));
        }
    };
    for &sid in &contents.symbols {
        let Some(sym) = project.symbol(sid) else {
            continue;
        };
        for pin in 0..sym.pins.len() {
            let pin = pin as u16;
            if let Some(q) = sym.pin_position(pin) {
                offer(
                    &mut best,
                    q.distance(p),
                    Target::Endpoint(Endpoint::pin(sid, pin), q),
                );
            }
        }
        // An interruption point has one pin, at the arrow's tail. The whole
        // arrow counts as that pin, so a click on its tip connects too; the
        // pins of other symbols still win where they are nearer.
        if matches!(sym.role, novo_core::SymbolRole::Interruption { .. })
            && let [only] = sym.pins.as_slice()
            && let Some(q) = sym.pin_position(0)
        {
            let tip = sym.placement.apply(Point::new(
                only.offset.x,
                only.offset.y + INTERRUPTION_ARROW,
            ));
            let (near, _) = closest_on_segment(p, q, tip);
            offer(
                &mut best,
                near.distance(p) + tolerance * 0.25,
                Target::Endpoint(Endpoint::pin(sid, 0), q),
            );
        }
    }
    for &jid in &contents.junctions {
        if let Some(j) = project.junction(jid) {
            offer(
                &mut best,
                j.position.distance(p),
                Target::Endpoint(Endpoint::junction(jid), j.position),
            );
        }
    }
    // An open end is a place to connect too: a click near one lands on its exact point, and
    // not on the wire a little inside it (which left a stub of the wire past a junction).
    for &wid in &contents.wires {
        let Some(wire) = project.wire(wid) else {
            continue;
        };
        for end in [wire.from, wire.to] {
            if let Endpoint::Free { at } = end {
                offer(
                    &mut best,
                    at.distance(p),
                    Target::Endpoint(Endpoint::Free { at }, at),
                );
            }
        }
    }
    let found_endpoint = best.is_some();
    for &wid in &contents.wires {
        let Some(pts) = wire_points(project, wid) else {
            continue;
        };
        if found_endpoint {
            break;
        }
        // A corner of a wire is a node too: near one, the junction goes exactly on the
        // corner, not on the grid line next to it along one of its two runs.
        let last = pts.len() - 1;
        for &c in &pts[1..last] {
            let d = c.distance(p);
            // Weighted so a corner beats the run it sits on while the pointer is near it.
            if d <= tolerance {
                offer(&mut best, d * 0.3, Target::Wire(wid, c));
            }
        }
        if let Some((_, q, d)) = locate_on_polyline(&pts, p) {
            let at_end = q.approx_eq(pts[0], EPS) || q.approx_eq(pts[last], EPS);
            if !at_end {
                offer(&mut best, d, Target::Wire(wid, q));
            }
        }
    }
    best.map(|(_, t)| t)
}

/// `q`, a point inside `wire`, moved along its segment to the nearest grid
/// line, so a junction made there sits on the grid and the pointer does not
/// glide along the wire. The grid wins: when the nearest grid line falls
/// outside the segment's inside (a short stretch, near a corner or an end),
/// the nearest grid line that does fall inside it is used instead. Only a
/// slanted segment, or one with no grid line inside it, keeps `q` as it is.
pub fn snap_along_wire(project: &Project, wire: WireId, q: Point, grid: f64) -> Point {
    let Some(pts) = wire_points(project, wire) else {
        return q;
    };
    let Some((seg, _, _)) = locate_on_polyline(&pts, q) else {
        return q;
    };
    if grid <= 0.0 {
        return q;
    }
    // A corner stays where it is: a junction there is a real node of the wire.
    if pts[1..pts.len() - 1].iter().any(|c| c.approx_eq(q, EPS)) {
        return q;
    }
    let (a, b) = (pts[seg], pts[seg + 1]);
    let horizontal = (a.y - b.y).abs() < EPS;
    if !horizontal && (a.x - b.x).abs() >= EPS {
        return q;
    }
    // Position along the segment axis; ends are excluded from the lines.
    let axis = |p: Point| if horizontal { p.x } else { p.y };
    let (lo, hi) = (axis(a).min(axis(b)), axis(a).max(axis(b)));
    let first = ((lo + EPS) / grid).floor() as i64;
    let last = ((hi - EPS) / grid).ceil() as i64;
    let best = (first..=last)
        .map(|k| k as f64 * grid)
        .filter(|v| *v > lo + EPS && *v < hi - EPS)
        .min_by(|u, v| (u - axis(q)).abs().total_cmp(&(v - axis(q)).abs()));
    match best {
        Some(v) if horizontal => Point::new(v, a.y),
        Some(v) => Point::new(a.x, v),
        None => q,
    }
}

/// Wires of a page with a point inside them (not at an end), with the
/// segment index.
pub fn wires_through(project: &Project, page: PageId, p: Point) -> Vec<(WireId, usize)> {
    project
        .page_contents(page)
        .wires
        .into_iter()
        .filter_map(|w| {
            let pts = wire_points(project, w)?;
            let (seg, q, d) = locate_on_polyline(&pts, p)?;
            let at_end = q.approx_eq(pts[0], EPS) || q.approx_eq(pts[pts.len() - 1], EPS);
            (d < EPS && !at_end).then_some((w, seg))
        })
        .collect()
}

/// The exit direction of an endpoint: the pin's direction, or `None` for a
/// junction or an open end.
pub fn endpoint_direction(project: &Project, end: Endpoint) -> Option<Direction> {
    match end {
        Endpoint::Pin { symbol, pin } => project.symbol(symbol)?.pin_direction(pin),
        Endpoint::Junction { .. } | Endpoint::Free { .. } => None,
    }
}

/// Junctions of a page, by position.
pub fn junction_at(project: &Project, page: PageId, p: Point) -> Option<JunctionId> {
    project
        .page_contents(page)
        .junctions
        .into_iter()
        .find(|&j| {
            project
                .junction(j)
                .is_some_and(|j| j.position.approx_eq(p, EPS))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn aligned_points_route_straight() {
        assert!(
            route(
                p(0.0, 0.0),
                Some(Direction::Down),
                p(0.0, 40.0),
                Some(Direction::Up)
            )
            .is_empty()
        );
    }

    #[test]
    fn two_vertical_pins_get_a_z_route() {
        let bends = route(
            p(0.0, 0.0),
            Some(Direction::Down),
            p(20.0, 40.0),
            Some(Direction::Up),
        );
        assert_eq!(bends, vec![p(0.0, 20.0), p(20.0, 20.0)]);
    }

    #[test]
    fn automatic_crossovers_and_detours_stay_on_the_symbol_grid() {
        let grid = novo_symbols::GRID;
        for (a, from, b, to) in [
            (p(0.0, 0.0), Direction::Down, p(8.0, 20.0), Direction::Up),
            (p(0.0, 0.0), Direction::Right, p(20.0, 8.0), Direction::Left),
            (p(0.0, 0.0), Direction::Up, p(8.0, 44.0), Direction::Up),
            (p(0.0, 0.0), Direction::Left, p(44.0, 8.0), Direction::Left),
        ] {
            for shift in [-grid, 0.0, grid] {
                let bends = route_offset(a, Some(from), b, Some(to), shift);
                assert!(!bends.is_empty());
                assert!(
                    bends.iter().all(|q| q.approx_eq(snap(*q, grid), EPS)),
                    "{bends:?}"
                );
            }
        }
    }

    #[test]
    fn loopbacks_keep_both_pin_axes_in_all_four_directions() {
        for (a, b, direction, expected) in [
            (
                p(0.0, 0.0),
                p(8.0, 40.0),
                Direction::Up,
                vec![p(0.0, -STUB), p(8.0, -STUB)],
            ),
            (
                p(0.0, 40.0),
                p(8.0, 0.0),
                Direction::Down,
                vec![p(0.0, 40.0 + STUB), p(8.0, 40.0 + STUB)],
            ),
            (
                p(0.0, 0.0),
                p(40.0, 8.0),
                Direction::Left,
                vec![p(-STUB, 0.0), p(-STUB, 8.0)],
            ),
            (
                p(40.0, 0.0),
                p(0.0, 8.0),
                Direction::Right,
                vec![p(40.0 + STUB, 0.0), p(40.0 + STUB, 8.0)],
            ),
        ] {
            assert_eq!(route(a, Some(direction), b, Some(direction)), expected);
            let mut reversed = expected.clone();
            reversed.reverse();
            assert_eq!(route(b, Some(direction), a, Some(direction)), reversed);
        }
    }

    #[test]
    fn vertical_to_horizontal_gets_an_l_route() {
        let bends = route(
            p(0.0, 0.0),
            Some(Direction::Down),
            p(20.0, 40.0),
            Some(Direction::Left),
        );
        assert_eq!(bends, vec![p(0.0, 40.0)]);
        let bends = route(
            p(0.0, 0.0),
            Some(Direction::Right),
            p(20.0, 40.0),
            Some(Direction::Up),
        );
        assert_eq!(bends, vec![p(20.0, 0.0)]);
    }

    #[test]
    fn corners_are_kept_and_routes_simplified() {
        let bends = route_through(
            p(0.0, 0.0),
            Some(Direction::Down),
            &[p(0.0, 20.0), p(40.0, 20.0)],
            p(40.0, 60.0),
            Some(Direction::Up),
        );
        assert_eq!(bends, vec![p(0.0, 20.0), p(40.0, 20.0)]);
    }

    #[test]
    fn an_output_wired_to_an_input_above_it_goes_around_both_symbols() {
        // Pin 2 of a breaker leaves downwards; the next device stands above
        // it with its pin 1 leaving upwards: a straight line would run up
        // through both bodies.
        let bends = route(
            p(0.0, 0.0),
            Some(Direction::Down),
            p(0.0, -40.0),
            Some(Direction::Up),
        );
        assert_eq!(
            bends,
            vec![
                p(0.0, STUB),
                p(CHANNEL, STUB),
                p(CHANNEL, -40.0 - STUB),
                p(0.0, -40.0 - STUB),
            ]
        );
        // Offset sideways, the side leg runs halfway when there is room.
        let bends = route(
            p(0.0, 0.0),
            Some(Direction::Down),
            p(60.0, -40.0),
            Some(Direction::Up),
        );
        assert_eq!(bends[1], p(32.0, STUB));
        assert!(bends.iter().all(|b| b.y >= -40.0 - STUB && b.y <= STUB));
    }

    #[test]
    fn a_route_that_respects_both_pins_is_left_alone() {
        // Below: the straight line and the Z are what they always were.
        assert!(
            route(
                p(0.0, 0.0),
                Some(Direction::Down),
                p(0.0, 40.0),
                Some(Direction::Up)
            )
            .is_empty()
        );
        assert_eq!(
            route(
                p(0.0, 0.0),
                Some(Direction::Down),
                p(20.0, 40.0),
                Some(Direction::Up)
            ),
            vec![p(0.0, 20.0), p(20.0, 20.0)]
        );
        // A pin whose direction is not known never detours.
        assert!(route(p(0.0, 0.0), None, p(0.0, -40.0), Some(Direction::Up)).is_empty());
    }

    #[test]
    fn simplify_drops_collinear_points() {
        let bends = simplify(p(0.0, 0.0), vec![p(0.0, 10.0), p(0.0, 20.0)], p(0.0, 30.0));
        assert!(bends.is_empty());
    }
}
