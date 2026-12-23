//! The way round the device bodies for a wire whose usual stubs (straight, along the edge, round
//! its own device) all cross a device: a search over the lines the bodies' edges lay down, so a
//! wire may leave its device, run in the corridor between two rows and go up a gap between two
//! devices to a duct.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::graph::Body;
use crate::{Facing, Point};

/// Clearance kept from a body's edge where the room allows, mm.
const MARGIN_MM: f64 = 5.0;
/// Gaps up to this wide get a line down their middle, mm.
const GAP_LINE_MM: f64 = 30.0;
/// What a bend costs, mm of wire.
const BEND_MM: f64 = 8.0;
/// Nodes the search may take off the queue before it gives up.
const BUDGET: usize = 40_000;
/// How far outside the box of start and goal the lines reach, mm.
const REACH_MM: f64 = 40.0;

#[derive(Clone, Copy, PartialEq)]
struct Item {
    f: f64,
    g: f64,
    node: usize,
}
impl Eq for Item {}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f).then(self.node.cmp(&o.node))
    }
}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

fn lines(mut v: Vec<f64>) -> Vec<f64> {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    v
}

/// A path from `start` (a terminal, which may lie inside its own body in `own`) to `goal` that
/// crosses no body, leaving across the edge it faces. `None` when there is none.
pub(crate) fn path_around(
    bodies: &[Body],
    own: &[usize],
    start: Point,
    facing: Facing,
    goal: Point,
) -> Option<Vec<Point>> {
    let (x_lo, x_hi) = (
        start.x.min(goal.x) - REACH_MM,
        start.x.max(goal.x) + REACH_MM,
    );
    let (y_lo, y_hi) = (
        start.y.min(goal.y) - REACH_MM,
        start.y.max(goal.y) + REACH_MM,
    );
    let near: Vec<&Body> = bodies
        .iter()
        .filter(|b| b.x1 >= x_lo && b.x0 <= x_hi && b.y1 >= y_lo && b.y0 <= y_hi)
        .collect();
    // Where the wire is out of its own device: straight out across the facing edge.
    let mut seeds: Vec<Point> = Vec::new();
    let leave = |dx: f64, dy: f64| {
        let mut p = start;
        for &i in own {
            let b = &bodies[i];
            if b.contains(start, 0.0) {
                if dx > 0.0 {
                    p.x = p.x.max(b.x1 + MARGIN_MM / 2.0);
                } else if dx < 0.0 {
                    p.x = p.x.min(b.x0 - MARGIN_MM / 2.0);
                } else if dy > 0.0 {
                    p.y = p.y.max(b.y1 + MARGIN_MM / 2.0);
                } else {
                    p.y = p.y.min(b.y0 - MARGIN_MM / 2.0);
                }
            }
        }
        if p == start {
            p = Point::new(start.x + dx * MARGIN_MM, start.y + dy * MARGIN_MM);
        }
        p
    };
    match facing {
        Facing::Up => seeds.push(leave(0.0, -1.0)),
        Facing::Down => seeds.push(leave(0.0, 1.0)),
        Facing::Left => seeds.push(leave(-1.0, 0.0)),
        Facing::Right => seeds.push(leave(1.0, 0.0)),
        Facing::Any => {
            for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
                seeds.push(leave(dx, dy));
            }
        }
    }
    let mut xs = vec![start.x, goal.x];
    let mut ys = vec![start.y, goal.y];
    for s in &seeds {
        xs.push(s.x);
        ys.push(s.y);
    }
    for b in &near {
        xs.extend([b.x0 - MARGIN_MM, b.x1 + MARGIN_MM]);
        ys.extend([b.y0 - MARGIN_MM, b.y1 + MARGIN_MM]);
    }
    // A line down the middle of each narrow gap between two bodies.
    for a in &near {
        for b in &near {
            let (gx, gy) = (b.x0 - a.x1, b.y0 - a.y1);
            if gx > 0.0 && gx <= GAP_LINE_MM {
                xs.push((a.x1 + b.x0) / 2.0);
            }
            if gy > 0.0 && gy <= GAP_LINE_MM {
                ys.push((a.y1 + b.y0) / 2.0);
            }
        }
    }
    let xs = lines(
        xs.into_iter()
            .filter(|x| *x >= x_lo.max(0.0) && *x <= x_hi)
            .collect(),
    );
    let ys = lines(
        ys.into_iter()
            .filter(|y| *y >= y_lo.max(0.0) && *y <= y_hi)
            .collect(),
    );
    let (nx, ny) = (xs.len(), ys.len());
    let index = |v: &[f64], t: f64| v.iter().position(|q| (q - t).abs() < 1e-3);
    let (gi, gj) = (index(&xs, goal.x)?, index(&ys, goal.y)?);
    let at = |i: usize, j: usize| Point::new(xs[i], ys[j]);
    let cut = |a: Point, b: Point| near.iter().any(|body| body.cuts(a, b));
    let goal_node = gj * nx + gi;
    // The first step may cross the wire's own device, never another one.
    let leaves = |s: Point| {
        bodies
            .iter()
            .enumerate()
            .all(|(k, b)| own.contains(&k) || !b.cuts(start, s))
    };
    // State: node and the direction the wire arrived in (0 right, 1 left, 2 down, 3 up, 4 none).
    let states = nx * ny * 5;
    let mut best = vec![f64::INFINITY; states];
    let mut from = vec![usize::MAX; states];
    let mut heap = BinaryHeap::new();
    let h = |i: usize, j: usize| (xs[i] - goal.x).abs() + (ys[j] - goal.y).abs();
    for s in &seeds {
        let (Some(i), Some(j)) = (index(&xs, s.x), index(&ys, s.y)) else {
            continue;
        };
        if !leaves(*s) {
            continue;
        }
        let g = (s.x - start.x).abs() + (s.y - start.y).abs();
        let st = (j * nx + i) * 5 + 4;
        if g < best[st] {
            best[st] = g;
            heap.push(Item {
                f: g + h(i, j),
                g,
                node: st,
            });
        }
    }
    let mut taken = 0;
    while let Some(Item { g, node: st, .. }) = heap.pop() {
        if g > best[st] {
            continue;
        }
        taken += 1;
        if taken > BUDGET {
            return None;
        }
        let (n, dir) = (st / 5, st % 5);
        if n == goal_node {
            let mut pts = vec![at(n % nx, n / nx)];
            let mut cur = st;
            while from[cur] != usize::MAX {
                cur = from[cur];
                pts.push(at((cur / 5) % nx, (cur / 5) / nx));
            }
            pts.push(start);
            pts.reverse();
            // Drop points that lie on a straight run.
            let mut out: Vec<Point> = Vec::new();
            for p in pts {
                while out.len() >= 2 {
                    let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                    let straight = ((a.x - b.x).abs() < 1e-6 && (b.x - p.x).abs() < 1e-6)
                        || ((a.y - b.y).abs() < 1e-6 && (b.y - p.y).abs() < 1e-6);
                    if straight {
                        out.pop();
                    } else {
                        break;
                    }
                }
                if out
                    .last()
                    .is_none_or(|l| (l.x - p.x).abs() > 1e-6 || (l.y - p.y).abs() > 1e-6)
                {
                    out.push(p);
                }
            }
            return Some(out);
        }
        let (i, j) = (n % nx, n / nx);
        let moves: [(isize, isize, usize); 4] = [(1, 0, 0), (-1, 0, 1), (0, 1, 2), (0, -1, 3)];
        for (di, dj, d) in moves {
            let (ni, nj) = (i as isize + di, j as isize + dj);
            if ni < 0 || nj < 0 || ni as usize >= nx || nj as usize >= ny {
                continue;
            }
            let (ni, nj) = (ni as usize, nj as usize);
            let (p, q) = (at(i, j), at(ni, nj));
            if cut(p, q) {
                continue;
            }
            let step = (p.x - q.x).abs() + (p.y - q.y).abs();
            let bend = if dir != 4 && dir != d { BEND_MM } else { 0.0 };
            let ng = g + step + bend;
            let nst = (nj * nx + ni) * 5 + d;
            if ng < best[nst] {
                best[nst] = ng;
                from[nst] = st;
                heap.push(Item {
                    f: ng + h(ni, nj),
                    g: ng,
                    node: nst,
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(id: u64, x0: f64, y0: f64, x1: f64, y1: f64) -> Body {
        Body { id, x0, y0, x1, y1 }
    }

    fn clear(bodies: &[Body], path: &[Point]) -> bool {
        path.windows(2)
            .all(|w| bodies.iter().all(|b| !b.cuts(w[0], w[1])))
    }

    /// A wide device on the lower row, a row of three devices 10 mm apart above it and a duct
    /// above that: the way is up out of the device, along the corridor and up a gap.
    fn board() -> Vec<Body> {
        vec![
            body(1, 140.0, 490.0, 270.0, 540.0),
            body(2, 60.0, 490.0, 130.0, 540.0),
            body(3, 60.0, 270.0, 130.0, 360.0),
            body(4, 140.0, 270.0, 210.0, 360.0),
            body(5, 220.0, 270.0, 290.0, 360.0),
        ]
    }

    #[test]
    fn a_wire_goes_up_a_gap_between_two_devices() {
        let bodies = board();
        let start = Point::new(190.0, 515.0);
        let goal = Point::new(215.0, 250.0);
        let path = path_around(&bodies, &[0], start, Facing::Up, goal).expect("a way round");
        assert_eq!(path.first(), Some(&start));
        assert_eq!(path.last(), Some(&goal));
        // Leaves its own device first (that segment may cross it), the rest clears every body.
        assert!(clear(&bodies, &path[1..]), "{path:?}");
        // Orthogonal only.
        assert!(
            path.windows(2)
                .all(|w| { (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6 })
        );
        // Up out of the device first: never sideways or down from the terminal.
        assert!(path[1].y < start.y && (path[1].x - start.x).abs() < 1e-6);
    }

    #[test]
    fn the_first_step_does_not_cross_a_neighbour() {
        // A neighbour 2 mm above the wire's own device: there is no leaving upwards.
        let bodies = vec![
            body(1, 140.0, 490.0, 270.0, 540.0),
            body(2, 140.0, 440.0, 270.0, 488.0),
        ];
        let r = path_around(
            &bodies,
            &[0],
            Point::new(190.0, 515.0),
            Facing::Up,
            Point::new(215.0, 250.0),
        );
        assert!(r.is_none(), "{r:?}");
    }

    #[test]
    fn a_goal_walled_in_has_no_way() {
        let mut bodies = board();
        // A wall across the whole plate between the rows and the duct.
        bodies.push(body(9, 0.0, 255.0, 400.0, 265.0));
        let r = path_around(
            &bodies,
            &[0],
            Point::new(190.0, 515.0),
            Facing::Up,
            Point::new(215.0, 250.0),
        );
        assert!(r.is_none());
    }
}
