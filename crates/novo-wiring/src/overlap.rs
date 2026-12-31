//! Wires never share a stretch of line (docs/DESIGN.md §4, "Wiring modes").
//!
//! This module is the read-only half of the rule: finding the stretches two
//! routes share. It is pure geometry over the model, so the editor, the
//! checks (`wire.overlap`) and tests all ask the same question. Routes are
//! orthogonal in this version; a stretch is a piece of line of positive
//! length where two segments lie on the same horizontal or vertical line.
//!
//! Touching at a point, crossing and a wire ending on the side of another are
//! not overlaps. A wire that ends *along* another is: its last segment
//! shares a stretch with it.

use std::collections::HashMap;

use novo_core::{Direction, PageId, Point, Project, WireId};

use crate::geometry::{EPS, route, route_offset, route_through, simplify, wire_points};

/// How far the router first tries to move a cross-over, in snap steps
/// (DESIGN: up to 3).
pub const MAX_NUDGE_STEPS: u32 = 3;

/// How far it goes when those are all taken: a busy page has wires on every
/// row near the pins, and refusing there made a wire between close pins
/// impossible. The nearest free row wins, so a route that fitted before is
/// unchanged.
pub const WIDE_NUDGE_STEPS: u32 = 12;

/// One snap step in millimetres.
pub const NUDGE_STEP: f64 = novo_symbols::GRID;

/// Bucket size of the segment index, in millimetres. Large enough that a
/// typical segment spans a few buckets, small enough that a dense page does
/// not put every wire in one.
const CELL: f64 = 50.0;

/// A stretch of line shared with an existing wire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overlap {
    /// The existing wire.
    pub wire: WireId,
    /// Ends of the shared stretch, ordered by x then y.
    pub from: Point,
    pub to: Point,
}

impl Overlap {
    pub fn length(&self) -> f64 {
        self.from.distance(self.to)
    }
}

/// The stretch two segments share, if it has positive length.
pub fn segment_overlap(a1: Point, a2: Point, b1: Point, b2: Point) -> Option<(Point, Point)> {
    let horizontal = |p: Point, q: Point| (p.y - q.y).abs() < EPS && (p.x - q.x).abs() >= EPS;
    let vertical = |p: Point, q: Point| (p.x - q.x).abs() < EPS && (p.y - q.y).abs() >= EPS;
    if horizontal(a1, a2) && horizontal(b1, b2) && (a1.y - b1.y).abs() < EPS {
        let lo = a1.x.min(a2.x).max(b1.x.min(b2.x));
        let hi = a1.x.max(a2.x).min(b1.x.max(b2.x));
        (hi - lo > EPS).then(|| (Point::new(lo, a1.y), Point::new(hi, a1.y)))
    } else if vertical(a1, a2) && vertical(b1, b2) && (a1.x - b1.x).abs() < EPS {
        let lo = a1.y.min(a2.y).max(b1.y.min(b2.y));
        let hi = a1.y.max(a2.y).min(b1.y.max(b2.y));
        (hi - lo > EPS).then(|| (Point::new(a1.x, lo), Point::new(a1.x, hi)))
    } else {
        None
    }
}

fn cell(v: f64) -> i64 {
    (v / CELL).floor() as i64
}

/// The segments of every wire on a page, bucketed by grid cell so a drag
/// asks only about its neighbours.
pub struct SegmentIndex {
    segments: Vec<(WireId, Point, Point)>,
    buckets: HashMap<(i64, i64), Vec<usize>>,
}

impl SegmentIndex {
    pub fn new(project: &Project, page: PageId) -> Self {
        let mut index = SegmentIndex {
            segments: Vec::new(),
            buckets: HashMap::new(),
        };
        for wire in project.wires().filter(|w| w.page == page) {
            let Some(points) = wire_points(project, wire.id) else {
                continue;
            };
            for s in points.windows(2) {
                index.insert(wire.id, s[0], s[1]);
            }
        }
        index
    }

    fn insert(&mut self, wire: WireId, a: Point, b: Point) {
        let i = self.segments.len();
        self.segments.push((wire, a, b));
        let (x0, x1) = (cell(a.x.min(b.x)), cell(a.x.max(b.x)));
        let (y0, y1) = (cell(a.y.min(b.y)), cell(a.y.max(b.y)));
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                self.buckets.entry((cx, cy)).or_default().push(i);
            }
        }
    }

    /// Stretches `route` (a polyline) shares with indexed wires other than
    /// those in `ignore`, in route order.
    pub fn overlaps(&self, route: &[Point], ignore: &[WireId]) -> Vec<Overlap> {
        let mut out: Vec<Overlap> = Vec::new();
        let mut seen: Vec<usize> = Vec::new();
        for s in route.windows(2) {
            let (x0, x1) = (cell(s[0].x.min(s[1].x)), cell(s[0].x.max(s[1].x)));
            let (y0, y1) = (cell(s[0].y.min(s[1].y)), cell(s[0].y.max(s[1].y)));
            seen.clear();
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    let Some(ids) = self.buckets.get(&(cx, cy)) else {
                        continue;
                    };
                    for &i in ids {
                        if seen.contains(&i) {
                            continue;
                        }
                        seen.push(i);
                        let (wire, a, b) = self.segments[i];
                        if ignore.contains(&wire) {
                            continue;
                        }
                        if let Some((from, to)) = segment_overlap(s[0], s[1], a, b) {
                            out.push(Overlap { wire, from, to });
                        }
                    }
                }
            }
        }
        out
    }
}

/// Every pair of wires on a page that share a stretch, each pair once, for
/// the `wire.overlap` check.
pub fn page_overlaps(project: &Project, page: PageId) -> Vec<(WireId, Overlap)> {
    let index = SegmentIndex::new(project, page);
    let mut out = Vec::new();
    for wire in project.wires().filter(|w| w.page == page) {
        let Some(points) = wire_points(project, wire.id) else {
            continue;
        };
        for o in index.overlaps(&points, &[wire.id]) {
            // Report a pair once: from the wire with the smaller id.
            if wire.id < o.wire {
                out.push((wire.id, o));
            }
        }
    }
    out
}

/// Why a route was refused: the first stretch it would share with another
/// wire. Returned as data so the UI can draw it and tests can assert on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Refusal {
    pub other: WireId,
    pub from: Point,
    pub to: Point,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "overlaps {}", self.other)
    }
}

/// Wires that leave the same pin may run together for their first stretch.
/// Keeps only the overlaps that are not that stretch: the stretches that
/// chain from `a` along `start_wires` (and from `b` along `end_wires`) are
/// dropped, anything after the wires part is blocking.
fn blocking(
    mut found: Vec<Overlap>,
    a: Point,
    start_wires: &[WireId],
    b: Point,
    end_wires: &[WireId],
    (a_pin, b_pin): (bool, bool),
) -> Vec<Overlap> {
    for (pin, other, other_pin, wires) in [(a, b, b_pin, start_wires), (b, a, a_pin, end_wires)] {
        let mut at = pin;
        let mut allowed: Vec<Overlap> = Vec::new();
        while let Some(i) = found.iter().position(|o| {
            wires.contains(&o.wire) && (o.from.approx_eq(at, EPS) || o.to.approx_eq(at, EPS))
        }) {
            let o = found.remove(i);
            at = if o.from.approx_eq(at, EPS) {
                o.to
            } else {
                o.from
            };
            allowed.push(o);
        }
        // A wire that runs along its pin's wires all the way to its other
        // end adds nothing of its own: it is a second copy of that stretch,
        // not a branch that parts from it.
        if !other_pin && !allowed.is_empty() && at.approx_eq(other, EPS) {
            found.extend(allowed);
        }
    }
    found
}

/// The first blocking stretch a fixed polyline shares with other wires on
/// `page` (ignoring `ignore`, and the contiguous stretch from the pins `a`
/// and `b` along `start_wires` and `end_wires`), as a [`Refusal`]. For
/// routes that must not be moved: a translated hand-drawn wire, a straight
/// facing wire.
pub fn route_refusal(
    project: &Project,
    page: PageId,
    points: &[Point],
    ignore: &[WireId],
    start_wires: &[WireId],
    end_wires: &[WireId],
) -> Option<Refusal> {
    let (a, b) = (*points.first()?, *points.last()?);
    let found = SegmentIndex::new(project, page).overlaps(points, ignore);
    blocking(found, a, start_wires, b, end_wires, (true, true))
        .first()
        .map(|o| Refusal {
            other: o.wire,
            from: o.from,
            to: o.to,
        })
}

/// The bends for a wire from `a` to `b` through the user's `corners` that
/// share no stretch with the wires on `page`. `start_wires` and `end_wires`
/// are the wires already at the pins `a` and `b` (empty for a junction or a
/// point on a wire); the stretch a new wire shares with them contiguously
/// from the pin is allowed, because it becomes a derived junction later.
///
/// The default route is kept when it is clear. Otherwise, with no user
/// corners, the router tries moving a Z route's cross-over up to
/// [`MAX_NUDGE_STEPS`] steps either way, nearest first. Corners the user
/// clicked are never moved, so a route through them that overlaps is refused.
/// `ignore` lists wires that do not count as obstacles: the wire being
/// re-routed itself, whose old geometry is about to be replaced.
#[allow(clippy::too_many_arguments)]
pub fn plan_route(
    project: &Project,
    page: PageId,
    a: Point,
    from: Option<Direction>,
    corners: &[Point],
    b: Point,
    to: Option<Direction>,
    start_wires: &[WireId],
    end_wires: &[WireId],
    ignore: &[WireId],
) -> Result<Vec<Point>, Refusal> {
    let routed = plan_any_route(
        project,
        page,
        a,
        from,
        corners,
        b,
        to,
        start_wires,
        end_wires,
        ignore,
    );
    if !corners.is_empty() {
        return routed;
    }
    let foreign = foreign_pins(project, page, a, b);
    // The route found, or the pins' own route that was turned away for it.
    let passes = |bends: &[Point]| through_pin(a, bends, b, &foreign);
    let own = route_through(a, from, &[], b, to);
    // Pins less than two stubs apart along the way they face leave no room for a clean way.
    let cramped = match from.or(to) {
        Some(Direction::Up | Direction::Down) => (a.y - b.y).abs() <= 2.0 * crate::geometry::STUB,
        Some(Direction::Left | Direction::Right) => {
            (a.x - b.x).abs() <= 2.0 * crate::geometry::STUB
        }
        None => false,
    };
    // Elsewhere a route that already goes round the pin stays as it is.
    let through = routed
        .as_ref()
        .is_ok_and(|bends| !bends.is_empty() && passes(bends))
        || (!own.is_empty() && passes(&own) && (cramped || routed.is_err()));
    if !through {
        return routed;
    }
    // Where no short shape fits, the route through the pin is kept as it was.
    // A routed wire that runs through another pin reads as joined to it (PC2-72: two wires from
    // the outputs of a supply each ran through the other's pin). Where the pins leave no room for
    // the usual route, turn once at a pin's level or cross over halfway between the two.
    let index = SegmentIndex::new(project, page);
    let boxes = device_boxes(project, page, a, b);
    let own = own_boxes(project, page, a, b);
    let clear = |bends: &Vec<Point>| {
        let mut pts = vec![a];
        pts.extend_from_slice(bends);
        pts.push(b);
        blocking(
            index.overlaps(&pts, ignore),
            a,
            start_wires,
            b,
            end_wires,
            (pin_at(project, page, a), pin_at(project, page, b)),
        )
        .is_empty()
    };
    tight_routes(a, b)
        .into_iter()
        .filter(|bends| {
            eases_out(a, from, b, to, bends)
                && clear(bends)
                && !through_pin(a, bends, b, &foreign)
                && !on_body(a, bends, b, &boxes)
                && !on_own_body(a, bends, b, &own)
        })
        .min_by_key(|bends| route_cost(a, bends, b))
        .map_or(routed, Ok)
}

/// Whether a symbol's pin is at `at`.
fn pin_at(project: &Project, page: PageId, at: Point) -> bool {
    project.page_contents(page).symbols.iter().any(|id| {
        project.symbol(*id).is_some_and(|s| {
            (0..s.pins.len()).any(|i| {
                s.pin_position(i as u16)
                    .is_some_and(|p| p.approx_eq(at, EPS))
            })
        })
    })
}

/// [`plan_route`] before the look at the pins it passes over.
#[allow(clippy::too_many_arguments)]
fn plan_any_route(
    project: &Project,
    page: PageId,
    a: Point,
    from: Option<Direction>,
    corners: &[Point],
    b: Point,
    to: Option<Direction>,
    start_wires: &[WireId],
    end_wires: &[WireId],
    ignore: &[WireId],
) -> Result<Vec<Point>, Refusal> {
    let index = SegmentIndex::new(project, page);
    // A copy of a stretch is refused where the wire ends in the open (on
    // another wire); between two pins it is the wire the pins already have.
    let pins = (pin_at(project, page, a), pin_at(project, page, b));
    let check = |bends: &[Point]| -> Vec<Overlap> {
        let mut pts = vec![a];
        pts.extend_from_slice(bends);
        pts.push(b);
        blocking(
            index.overlaps(&pts, ignore),
            a,
            start_wires,
            b,
            end_wires,
            pins,
        )
    };
    let boxes = if corners.is_empty() {
        device_boxes(project, page, a, b)
    } else {
        Vec::new()
    };
    let default = route_through(a, from, corners, b, to);
    let first = check(&default);
    let on_device = |bends: &[Point]| {
        // Simplifying a detour whose side leg coincides with a pin can
        // erase its stub. Do not accept a shorter route through that pin's
        // body as a result.
        if corners.is_empty() && !valid_exits(a, from, b, to, bends) {
            return true;
        }
        !boxes.is_empty() && {
            let mut pts = vec![a];
            pts.extend_from_slice(bends);
            pts.push(b);
            pts.windows(2)
                .any(|s| boxes.iter().any(|bx| segment_hits_box(s[0], s[1], *bx)))
        }
    };
    let Some(refusal) = first.first() else {
        if !on_device(&default) {
            return Ok(default);
        }
        // The plain route runs through another device: take the shortest
        // route clear of it and of the wires, else keep the plain one.
        return Ok(
            clear_route(a, from, b, to, &default, &check, &on_device, true).unwrap_or(default),
        );
    };
    let refusal = Refusal {
        other: refusal.wire,
        from: refusal.from,
        to: refusal.to,
    };
    if !corners.is_empty() {
        return Err(refusal);
    }
    // A detour around the symbols runs outside the box of the two pins.
    let room = if crate::geometry::detour(a, from, b, to, 0.0).is_some() {
        crate::geometry::STUB + f64::from(WIDE_NUDGE_STEPS) * NUDGE_STEP + 10.0
    } else {
        0.0
    };
    let (lo, hi) = (
        Point::new(a.x.min(b.x) - room, a.y.min(b.y) - room),
        Point::new(a.x.max(b.x) + room, a.y.max(b.y) + room),
    );
    let mut wire_clear: Option<Vec<Point>> = None;
    let mut best: Option<Vec<Point>> = None;
    for step in 1..=WIDE_NUDGE_STEPS {
        for sign in [1.0, -1.0] {
            let bends = simplify(
                a,
                route_offset(a, from, b, to, sign * f64::from(step) * NUDGE_STEP),
                b,
            );
            let inside = bends.iter().all(|p| {
                p.x >= lo.x - EPS && p.x <= hi.x + EPS && p.y >= lo.y - EPS && p.y <= hi.y + EPS
            });
            if inside
                && bends != default
                && valid_exits(a, from, b, to, &bends)
                && check(&bends).is_empty()
            {
                if !on_device(&bends) {
                    if best
                        .as_ref()
                        .is_none_or(|old| route_cost(a, &bends, b) < route_cost(a, old, b))
                    {
                        best = Some(bends);
                    }
                } else {
                    wire_clear.get_or_insert(bends);
                }
            }
        }
    }
    // A node has no exit direction of its own: when the plain route runs along a wire there (a
    // node with wires on three sides), leave it the other way instead. Open ends and points on a
    // wire keep their refusal.
    let junction_at = |at: Point| {
        project.page_contents(page).junctions.iter().any(|j| {
            project
                .junction(*j)
                .is_some_and(|j| j.position.approx_eq(at, EPS))
        })
    };
    if (from.is_none() && junction_at(a) || to.is_none() && junction_at(b))
        && (from.is_none() || to.is_none())
    {
        let options = |d: Option<Direction>| match d {
            Some(d) => vec![Some(d)],
            None => [
                Direction::Right,
                Direction::Down,
                Direction::Left,
                Direction::Up,
            ]
            .into_iter()
            .map(Some)
            .collect(),
        };
        for df in options(from) {
            for dt in options(to) {
                let bends = simplify(a, route(a, df, b, dt), b);
                if bends != default
                    && check(&bends).is_empty()
                    && !on_device(&bends)
                    && best
                        .as_ref()
                        .is_none_or(|old| route_cost(a, &bends, b) < route_cost(a, old, b))
                {
                    best = Some(bends);
                }
            }
        }
    }
    if let Some(bends) = clear_route(a, from, b, to, &default, &check, &on_device, false)
        && best
            .as_ref()
            .is_none_or(|old| route_cost(a, &bends, b) < route_cost(a, old, b))
    {
        best = Some(bends);
    }
    best.or(wire_clear).ok_or(refusal)
}

/// The shortest route that goes out of the pins and round by a side leg and
/// clears both the wires and the devices. With
/// `plain`, the pins' own routes with other shifts count too.
#[allow(clippy::too_many_arguments)]
fn clear_route(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    default: &[Point],
    check: &dyn Fn(&[Point]) -> Vec<Overlap>,
    on_device: &dyn Fn(&[Point]) -> bool,
    plain: bool,
) -> Option<Vec<Point>> {
    let mut best: Option<Vec<Point>> = None;
    for step in 1..=WIDE_NUDGE_STEPS {
        for sign in [1.0, -1.0] {
            let shift = sign * f64::from(step) * NUDGE_STEP;
            let mut tries = Vec::new();
            if plain {
                tries.push(simplify(a, route_offset(a, from, b, to, shift), b));
            }
            if let Some(r) = crate::geometry::sidestep(a, from, b, to, shift) {
                tries.push(r);
            }
            for bends in tries {
                if bends != default
                    && valid_exits(a, from, b, to, &bends)
                    && check(&bends).is_empty()
                    && !on_device(&bends)
                    && best
                        .as_ref()
                        .is_none_or(|old| route_cost(a, &bends, b) < route_cost(a, old, b))
                {
                    best = Some(bends);
                }
            }
        }
    }
    best
}

fn route_cost(a: Point, bends: &[Point], b: Point) -> (u64, usize) {
    let mut previous = a;
    let mut length = 0.0;
    for point in bends.iter().copied().chain(std::iter::once(b)) {
        length += (point.x - previous.x).abs() + (point.y - previous.y).abs();
        previous = point;
    }
    // Quantize below the geometry tolerance so floating point noise cannot
    // decide between otherwise equal routes. Prefer fewer bends on a tie.
    ((length / EPS).round() as u64, bends.len())
}

fn valid_exits(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    bends: &[Point],
) -> bool {
    let leaves = |pin: Point, next: Point, direction: Option<Direction>| {
        direction.is_none_or(|d| {
            let v = d.vector();
            let delta = next - pin;
            delta.x * v.x + delta.y * v.y > EPS && (delta.x * v.y - delta.y * v.x).abs() < EPS
        })
    };
    leaves(a, bends.first().copied().unwrap_or(b), from)
        && leaves(b, bends.last().copied().unwrap_or(a), to)
}

/// The pins of `page` other than the wire's own two ends.
fn foreign_pins(project: &Project, page: PageId, a: Point, b: Point) -> Vec<Point> {
    let mut out = Vec::new();
    for id in project.page_contents(page).symbols {
        let Some(s) = project.symbol(id) else {
            continue;
        };
        out.extend(
            (0..s.pins.len())
                .filter_map(|i| s.pin_position(i as u16))
                .filter(|p| !p.approx_eq(a, EPS) && !p.approx_eq(b, EPS)),
        );
    }
    out
}

/// Whether the wire from `a` through `bends` to `b` passes over one of `pins`.
fn through_pin(a: Point, bends: &[Point], b: Point, pins: &[Point]) -> bool {
    pins.iter().any(|p| on_body(a, bends, b, &[(*p, *p)]))
}

/// Whether a wire runs through one of `boxes`.
fn on_body(a: Point, bends: &[Point], b: Point, boxes: &[(Point, Point)]) -> bool {
    let mut pts = vec![a];
    pts.extend_from_slice(bends);
    pts.push(b);
    pts.windows(2)
        .any(|s| boxes.iter().any(|bx| segment_hits_box(s[0], s[1], *bx)))
}

/// The routes left for two pins with no room for stubs between them: one bend at either pin's
/// level, or a cross-over halfway, off the grid if need be.
fn tight_routes(a: Point, b: Point) -> [Vec<Point>; 4] {
    let (mx, my) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    [
        vec![Point::new(a.x, b.y)],
        vec![Point::new(b.x, a.y)],
        vec![Point::new(a.x, my), Point::new(b.x, my)],
        vec![Point::new(mx, a.y), Point::new(mx, b.y)],
    ]
}

/// Whether neither end of the route runs back into its own symbol: each end leaves its pin along
/// the pin's direction or across it.
fn eases_out(
    a: Point,
    from: Option<Direction>,
    b: Point,
    to: Option<Direction>,
    bends: &[Point],
) -> bool {
    let eases = |pin: Point, next: Point, direction: Option<Direction>| {
        direction.is_none_or(|d| {
            let v = d.vector();
            let delta = next - pin;
            delta.x * v.x + delta.y * v.y > -EPS
        })
    };
    eases(a, bends.first().copied().unwrap_or(b), from)
        && eases(b, bends.last().copied().unwrap_or(a), to)
}

/// How far a device's body is taken to reach beyond its outermost pins
/// sideways, in mm.
const BODY_MARGIN: f64 = 3.0;

/// The page-space boxes of the devices on `page` a wire from `a` to `b`
/// must not cross: the box of each symbol's pins, grown by [`BODY_MARGIN`].
/// A symbol with a pin at `a` or `b` is the wire's own and is left out. The
/// symbols' drawn bounds live in the catalog the model does not carry, so
/// this is the box a wire could not pass without touching a pin or the body
/// between them.
fn device_boxes(project: &Project, page: PageId, a: Point, b: Point) -> Vec<(Point, Point)> {
    let mut out = Vec::new();
    for id in project.page_contents(page).symbols {
        let Some(s) = project.symbol(id) else {
            continue;
        };
        let pins: Vec<Point> = (0..s.pins.len())
            .filter_map(|i| s.pin_position(i as u16))
            .collect();
        if pins.is_empty()
            || pins
                .iter()
                .any(|p| p.approx_eq(a, EPS) || p.approx_eq(b, EPS))
        {
            continue;
        }
        let min = |f: fn(&Point) -> f64| pins.iter().map(f).fold(f64::INFINITY, f64::min);
        let max = |f: fn(&Point) -> f64| pins.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        out.push((
            Point::new(min(|p| p.x) - BODY_MARGIN, min(|p| p.y) - BODY_MARGIN),
            Point::new(max(|p| p.x) + BODY_MARGIN, max(|p| p.y) + BODY_MARGIN),
        ));
    }
    out
}

/// The bodies of the symbols the wire's own two ends are on: the box of each symbol's pins, and
/// where the pins stand in one column or row (a coil, a contact), [`BODY_MARGIN`] to each side of
/// it. With each box, whether `a` and `b` are on that symbol.
fn own_boxes(
    project: &Project,
    page: PageId,
    a: Point,
    b: Point,
) -> Vec<((Point, Point), bool, bool)> {
    let mut out = Vec::new();
    for id in project.page_contents(page).symbols {
        let Some(s) = project.symbol(id) else {
            continue;
        };
        let pins: Vec<Point> = (0..s.pins.len())
            .filter_map(|i| s.pin_position(i as u16))
            .collect();
        let at_a = pins.iter().any(|p| p.approx_eq(a, EPS));
        let at_b = pins.iter().any(|p| p.approx_eq(b, EPS));
        if !at_a && !at_b {
            continue;
        }
        let min = |f: fn(&Point) -> f64| pins.iter().map(f).fold(f64::INFINITY, f64::min);
        let max = |f: fn(&Point) -> f64| pins.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        let (mut lo, mut hi) = (
            Point::new(min(|p| p.x), min(|p| p.y)),
            Point::new(max(|p| p.x), max(|p| p.y)),
        );
        if hi.x - lo.x < EPS {
            (lo.x, hi.x) = (lo.x - BODY_MARGIN, hi.x + BODY_MARGIN);
        }
        if hi.y - lo.y < EPS {
            (lo.y, hi.y) = (lo.y - BODY_MARGIN, hi.y + BODY_MARGIN);
        }
        out.push(((lo, hi), at_a, at_b));
    }
    out
}

/// Whether a leg of the route touches one of the wire's own symbols. The leg that starts at a
/// symbol's own pin necessarily touches it there and is left to [`eases_out`].
fn on_own_body(a: Point, bends: &[Point], b: Point, own: &[((Point, Point), bool, bool)]) -> bool {
    let mut pts = vec![a];
    pts.extend_from_slice(bends);
    pts.push(b);
    let last = pts.len() - 2;
    pts.windows(2).enumerate().any(|(i, leg)| {
        own.iter().any(|(bx, at_a, at_b)| {
            !(*at_a && i == 0 || *at_b && i == last) && segment_hits_box(leg[0], leg[1], *bx)
        })
    })
}

/// Whether the axis-aligned segment `a`-`b` touches the box.
fn segment_hits_box(a: Point, b: Point, (lo, hi): (Point, Point)) -> bool {
    a.x.max(b.x) >= lo.x && a.x.min(b.x) <= hi.x && a.y.max(b.y) >= lo.y && a.y.min(b.y) <= hi.y
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The route found already goes round the pin the plain route would pass: it stays.
    #[test]
    fn a_clean_detour_is_left_as_it_is() {
        use novo_core::{Document, Pin, Placement, SymbolRole};
        let mut doc = Document::default();
        let (page, _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                tx.place_symbol(
                    page,
                    "test/coil",
                    Placement::at(Point::new(160.0, 124.0)),
                    vec![Pin::new("A1", 0.0, 0.0), Pin::new("A2", 0.0, 16.0)],
                    SymbolRole::Unassigned,
                )?;
                Ok(page)
            })
            .unwrap();
        let (a, b) = (Point::new(200.0, 116.0), Point::new(160.0, 160.0));
        let (from, to) = (Some(Direction::Down), Some(Direction::Up));
        let project = doc.project();
        let foreign = foreign_pins(project, page, a, b);
        let plain = route_through(a, from, &[], b, to);
        assert!(through_pin(a, &plain, b, &foreign), "{plain:?}");
        let found = plan_any_route(project, page, a, from, &[], b, to, &[], &[], &[]).unwrap();
        assert!(!through_pin(a, &found, b, &foreign), "{found:?}");
        let planned = plan_route(project, page, a, from, &[], b, to, &[], &[], &[]).unwrap();
        assert_eq!(planned, found);
    }

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn collinear_runs_overlap_by_their_common_length() {
        let o = segment_overlap(p(0.0, 0.0), p(10.0, 0.0), p(4.0, 0.0), p(20.0, 0.0)).unwrap();
        assert_eq!(o, (p(4.0, 0.0), p(10.0, 0.0)));
        let v = segment_overlap(p(5.0, 9.0), p(5.0, 0.0), p(5.0, 3.0), p(5.0, 1.0)).unwrap();
        assert_eq!(v, (p(5.0, 1.0), p(5.0, 3.0)));
    }

    #[test]
    fn touching_crossing_and_parallel_apart_are_not_overlaps() {
        // End to end at a point.
        assert!(segment_overlap(p(0.0, 0.0), p(5.0, 0.0), p(5.0, 0.0), p(9.0, 0.0)).is_none());
        // A crossing.
        assert!(segment_overlap(p(0.0, 0.0), p(10.0, 0.0), p(5.0, -3.0), p(5.0, 3.0)).is_none());
        // A T: one ends on the side of the other.
        assert!(segment_overlap(p(0.0, 0.0), p(10.0, 0.0), p(5.0, 0.0), p(5.0, 3.0)).is_none());
        // Parallel, one step apart.
        assert!(segment_overlap(p(0.0, 0.0), p(10.0, 0.0), p(0.0, 2.5), p(10.0, 2.5)).is_none());
    }

    #[test]
    fn a_wire_laid_along_another_overlaps_even_inside_it() {
        let o = segment_overlap(p(2.0, 0.0), p(4.0, 0.0), p(0.0, 0.0), p(10.0, 0.0)).unwrap();
        assert_eq!(o, (p(2.0, 0.0), p(4.0, 0.0)));
    }

    #[test]
    fn clear_routes_are_compared_by_length_before_candidate_order() {
        let (a, b) = (p(0.0, 0.0), p(24.0, 40.0));
        let direction = Some(Direction::Up);
        let default = route_offset(a, direction, b, direction, 0.0);
        let bends = clear_route(
            a,
            direction,
            b,
            direction,
            &default,
            &|_| Vec::new(),
            &|_| false,
            true,
        )
        .unwrap();
        let first_candidate = route_offset(a, direction, b, direction, NUDGE_STEP);
        assert!(route_cost(a, &bends, b) < route_cost(a, &first_candidate, b));
        assert_eq!(
            bends,
            crate::geometry::sidestep(a, direction, b, direction, NUDGE_STEP).unwrap()
        );
    }

    /// Wires on every row the first three nudges would use must not make a
    /// route impossible: the next free row beyond them is taken.
    #[test]
    fn a_busy_band_of_rows_is_crossed_at_the_nearest_free_row() {
        use novo_core::{Document, Endpoint};
        let mut doc = Document::default();
        let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
        doc.transact("rows", |tx| {
            // The default cross-over is at y 32; rows one grid step apart for three
            // steps either way are taken.
            for k in -3..=3 {
                let y = 32.0 + f64::from(k) * NUDGE_STEP;
                let a = tx.add_junction(page, p(-10.0, y))?;
                let b = tx.add_junction(page, p(40.0, y))?;
                tx.connect(Endpoint::junction(a), Endpoint::junction(b))?;
            }
            Ok(())
        })
        .unwrap();
        let (a, b) = (p(0.0, 0.0), p(32.0, 64.0));
        let route = plan_route(
            doc.project(),
            page,
            a,
            Some(Direction::Down),
            &[],
            b,
            Some(Direction::Up),
            &[],
            &[],
            &[],
        )
        .expect("a free row exists beyond the band");
        let y = route[0].y;
        assert!(
            (y - 32.0).abs() > 3.0 * NUDGE_STEP,
            "cross-over beyond the busy band, got {y}"
        );
        assert!(
            (y - 32.0).abs() <= f64::from(WIDE_NUDGE_STEPS) * NUDGE_STEP,
            "and still near"
        );
        // Everything taken out to the wide limit: still a refusal, not a
        // route through the wires.
        doc.transact("more rows", |tx| {
            for k in -12_i32..=12 {
                if k.abs() > 3 {
                    let y = 32.0 + f64::from(k) * NUDGE_STEP;
                    let a = tx.add_junction(page, p(-10.0, y))?;
                    let b = tx.add_junction(page, p(40.0, y))?;
                    tx.connect(Endpoint::junction(a), Endpoint::junction(b))?;
                }
            }
            Ok(())
        })
        .unwrap();
        assert!(
            plan_route(
                doc.project(),
                page,
                a,
                Some(Direction::Down),
                &[],
                b,
                Some(Direction::Up),
                &[],
                &[],
                &[],
            )
            .is_err()
        );
    }

    /// A page with 10 000 straight wires in rows, nothing overlapping: the
    /// whole-page query must stay interactive. Run with
    /// `cargo test -p novo-editor --release -- --ignored overlap_benchmark`.
    #[test]
    #[ignore = "benchmark"]
    fn overlap_benchmark_on_a_dense_page() {
        use novo_core::{Document, Endpoint};
        let mut doc = Document::default();
        let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
        doc.transact("wires", |tx| {
            for row in 0..100 {
                for col in 0..100 {
                    let (x, y) = (f64::from(col) * 20.0, f64::from(row) * 5.0);
                    let a = tx.add_junction(page, p(x, y))?;
                    let b = tx.add_junction(page, p(x + 10.0, y))?;
                    tx.connect(Endpoint::junction(a), Endpoint::junction(b))?;
                }
            }
            Ok(())
        })
        .unwrap();
        let start = std::time::Instant::now();
        let index = SegmentIndex::new(doc.project(), page);
        let built = start.elapsed();
        let probe = [p(0.0, 2.5), p(2000.0, 2.5)];
        let start = std::time::Instant::now();
        let found = index.overlaps(&probe, &[]);
        let queried = start.elapsed();
        let start = std::time::Instant::now();
        let all = page_overlaps(doc.project(), page);
        let whole = start.elapsed();
        eprintln!("index {built:?}, one query {queried:?}, whole page {whole:?}");
        assert!(found.is_empty() && all.is_empty());
    }
}
