//! Cable routes on floor plan pages and the lengths that follow from them.
//!
//! A route is a polyline on a plan page that carries one circuit. It is kept
//! as the page property [`KEY_ROUTES`], so the model needs nothing new. The
//! routes of a circuit, joined where they touch, form a network that starts
//! at the distribution board symbol; its length on paper times the page
//! scale is the horizontal cable length.
//!
//! Lengths are estimates. What a plan cannot show (the drop from a ceiling
//! to a socket, the run into the board, slack) is one stated allowance per
//! point, [`KEY_DROP`].

use std::collections::BTreeMap;

use novo_core::{Command, DeviceId, Page, PageId, Point, Project, SymbolId, Value};
use novo_symbols::Pack;
use serde::{Deserialize, Serialize};

/// Page property holding the routes, as JSON text.
pub const KEY_ROUTES: &str = "plan.routes";
/// Page property: metres of cable added at each point and at the board.
pub const KEY_DROP: &str = "plan.drop_m";
/// The allowance when the page states none: about half a room height.
pub const DEFAULT_DROP_M: f64 = 1.5;
/// Device property of a breaker: the one way length of its circuit in
/// metres, read by the protection checks.
pub use crate::protection::earth_fault::CIRCUIT_LENGTH_M as KEY_CIRCUIT_LENGTH;

/// Route ends and bends closer than this are one place (page mm).
const JOIN_MM: f64 = 2.0;
/// A point or board this close to a route is connected to it (page mm).
const ATTACH_MM: f64 = 6.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
    /// Raw id of the protective device that feeds this cable.
    pub circuit: u64,
    /// Corners in page millimetres.
    pub points: Vec<(f64, f64)>,
}

impl Route {
    pub fn circuit(&self) -> DeviceId {
        DeviceId(self.circuit)
    }

    /// Length on paper in millimetres.
    pub fn paper_mm(&self) -> f64 {
        self.points.windows(2).map(|w| dist(w[0], w[1])).sum()
    }
}

/// What the plan says about one circuit's cable.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub circuit: DeviceId,
    /// Drawn length of all its routes in metres.
    pub drawn_m: f64,
    /// Drawn length plus the allowance at each connected point and the board.
    pub total_m: f64,
    /// One way from the board to the farthest point, with the allowance at
    /// both ends. `None` while no point is connected to the board.
    pub farthest_m: Option<f64>,
    /// Points of the circuit that no route connects to a board.
    pub unreached: usize,
}

/// The routes of a page. A damaged property reads as no routes.
pub fn routes(page: &Page) -> Vec<Route> {
    let Some(Value::Text(json)) = page.properties.get(KEY_ROUTES) else {
        return Vec::new();
    };
    let mut routes: Vec<Route> = serde_json::from_str(json).unwrap_or_default();
    routes.retain(|r| {
        r.points.len() >= 2 && r.points.iter().all(|p| p.0.is_finite() && p.1.is_finite())
    });
    routes
}

/// The command that stores the routes of a page.
pub fn set_routes(page: PageId, routes: &[Route]) -> Command {
    let value = (!routes.is_empty())
        .then(|| serde_json::to_string(routes).unwrap_or_default())
        .map(Value::Text);
    Command::SetProperty {
        target: page.into(),
        key: KEY_ROUTES.into(),
        value,
    }
}

/// The allowance of a page in metres.
pub fn drop_of(page: &Page) -> f64 {
    let stated = match page.properties.get(KEY_DROP) {
        Some(Value::Float(v)) => Some(*v),
        Some(Value::Int(v)) => Some(*v as f64),
        _ => None,
    };
    stated
        .filter(|d| d.is_finite() && (0.0..=20.0).contains(d))
        .unwrap_or(DEFAULT_DROP_M)
}

/// The cable of every circuit that has a route or a point on a plan page.
pub fn runs(project: &Project) -> BTreeMap<DeviceId, Run> {
    let mut runs: BTreeMap<DeviceId, Run> = BTreeMap::new();
    for page in project.pages_in_order() {
        let Some(scale) = super::scale_of(page) else {
            continue;
        };
        let routes = routes(page);
        let drop = drop_of(page);
        let board: Vec<(f64, f64)> = project
            .symbols()
            .filter(|s| s.page == page.id && is_board(&s.symbol.0))
            .map(|s| (s.placement.origin.x, s.placement.origin.y))
            .collect();
        let mut points: BTreeMap<DeviceId, Vec<(f64, f64)>> = BTreeMap::new();
        for s in super::points(project, Some(page.id)) {
            if let Some(c) = super::circuit_of(project, s) {
                points
                    .entry(c)
                    .or_default()
                    .push((s.placement.origin.x, s.placement.origin.y));
            }
        }
        let mut circuits: Vec<DeviceId> = routes
            .iter()
            .map(Route::circuit)
            .filter(|c| project.device(*c).is_some())
            .chain(points.keys().copied())
            .collect();
        circuits.sort();
        circuits.dedup();
        for circuit in circuits {
            let mine: Vec<&Route> = routes.iter().filter(|r| r.circuit() == circuit).collect();
            let at = points.get(&circuit).map_or(&[][..], Vec::as_slice);
            let metres = scale / 1000.0;
            let drawn = mine.iter().map(|r| r.paper_mm()).sum::<f64>() * metres;
            let reached = reach(&mine, &board, at);
            let connected = reached.iter().flatten().count();
            let farthest = reached
                .iter()
                .flatten()
                .copied()
                .reduce(f64::max)
                .map(|mm| mm * metres + 2.0 * drop);
            let ends = if connected > 0 { connected + 1 } else { 0 };
            let run = runs.entry(circuit).or_insert(Run {
                circuit,
                drawn_m: 0.0,
                total_m: 0.0,
                farthest_m: None,
                unreached: 0,
            });
            run.drawn_m += drawn;
            run.total_m += drawn + drop * ends as f64;
            run.farthest_m = match (run.farthest_m, farthest) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            run.unreached += at.len() - connected;
        }
    }
    runs
}

/// A first proposal for a circuit: from the board through its points,
/// nearest first, each leg along the walls' directions (across, then up or
/// down).
pub fn suggest(board: Point, points: &[Point]) -> Vec<(f64, f64)> {
    let mut left: Vec<(f64, f64)> = points.iter().map(|p| (p.x, p.y)).collect();
    let mut at = (board.x, board.y);
    let mut path = vec![at];
    while !left.is_empty() {
        let manhattan = |p: &(f64, f64)| (p.0 - at.0).abs() + (p.1 - at.1).abs();
        let mut next = 0;
        for i in 1..left.len() {
            if manhattan(&left[i]) < manhattan(&left[next]) {
                next = i;
            }
        }
        let to = left.remove(next);
        if (to.0 - at.0).abs() > 1e-9 && (to.1 - at.1).abs() > 1e-9 {
            path.push((to.0, at.1));
        }
        path.push(to);
        at = to;
    }
    path
}

/// The board symbol of a plan page.
pub fn board_on(project: &Project, page: PageId) -> Option<(SymbolId, Point)> {
    project
        .symbols()
        .find(|s| s.page == page && is_board(&s.symbol.0))
        .map(|s| (s.id, s.placement.origin))
}

fn is_board(symbol: &str) -> bool {
    Pack::path_of(symbol) == "installation/distribution_board"
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The point of segment `a`-`b` nearest to `p`.
fn project_on(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 <= 0.0 {
        return a;
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0);
    (a.0 + t * dx, a.1 + t * dy)
}

/// For each of `points`, the path length in page mm from a board along the
/// routes, or `None` when the routes do not connect them.
fn reach(routes: &[&Route], boards: &[(f64, f64)], points: &[(f64, f64)]) -> Vec<Option<f64>> {
    let segments: Vec<((f64, f64), (f64, f64))> = routes
        .iter()
        .flat_map(|r| r.points.windows(2).map(|w| (w[0], w[1])))
        .collect();
    // Places where a segment has to be cut: its own ends, the ends of the
    // others that touch it, and where a board or point taps into it.
    let mut cuts: Vec<Vec<(f64, f64)>> = segments.iter().map(|&(a, b)| vec![a, b]).collect();
    let ends: Vec<(f64, f64)> = segments.iter().flat_map(|&(a, b)| [a, b]).collect();
    for (i, &(a, b)) in segments.iter().enumerate() {
        for &e in &ends {
            let foot = project_on(e, a, b);
            if dist(e, foot) <= JOIN_MM {
                cuts[i].push(foot);
            }
        }
    }
    let mut tap = |p: (f64, f64)| -> Option<((f64, f64), f64)> {
        let (i, foot) = segments
            .iter()
            .enumerate()
            .map(|(i, &(a, b))| (i, project_on(p, a, b)))
            .min_by(|x, y| dist(p, x.1).total_cmp(&dist(p, y.1)))?;
        let off = dist(p, foot);
        (off <= ATTACH_MM).then(|| {
            cuts[i].push(foot);
            (foot, off)
        })
    };
    let starts: Vec<_> = boards.iter().filter_map(|&b| tap(b)).collect();
    let goals: Vec<_> = points.iter().map(|&p| tap(p)).collect();

    let mut nodes: Vec<(f64, f64)> = Vec::new();
    let mut node = |p: (f64, f64)| {
        nodes
            .iter()
            .position(|&n| dist(n, p) <= JOIN_MM)
            .unwrap_or_else(|| {
                nodes.push(p);
                nodes.len() - 1
            })
    };
    let mut edges: Vec<(usize, usize, f64)> = Vec::new();
    for (i, &(a, _)) in segments.iter().enumerate() {
        let along = &mut cuts[i];
        along.sort_by(|x, y| dist(a, *x).total_cmp(&dist(a, *y)));
        for w in along.windows(2) {
            let (u, v) = (node(w[0]), node(w[1]));
            if u != v {
                edges.push((u, v, dist(w[0], w[1])));
            }
        }
    }
    let starts: Vec<(usize, f64)> = starts.into_iter().map(|(p, off)| (node(p), off)).collect();
    let goals: Vec<Option<(usize, f64)>> = goals
        .into_iter()
        .map(|g| g.map(|(p, off)| (node(p), off)))
        .collect();

    let mut best = vec![f64::INFINITY; nodes.len()];
    for (n, off) in starts {
        best[n] = best[n].min(off);
    }
    let mut done = vec![false; nodes.len()];
    while let Some(n) = (0..nodes.len())
        .filter(|&n| !done[n] && best[n].is_finite())
        .min_by(|&a, &b| best[a].total_cmp(&best[b]))
    {
        done[n] = true;
        for &(u, v, len) in &edges {
            let other = if u == n {
                v
            } else if v == n {
                u
            } else {
                continue;
            };
            best[other] = best[other].min(best[n] + len);
        }
    }
    goals
        .into_iter()
        .map(|g| g.and_then(|(n, off)| best[n].is_finite().then(|| best[n] + off)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(points: &[(f64, f64)]) -> Route {
        Route {
            circuit: 1,
            points: points.to_vec(),
        }
    }

    #[test]
    fn the_far_point_is_measured_along_the_cable_not_straight() {
        // Board at the origin, 100 mm across then 50 mm up.
        let r = route(&[(0.0, 0.0), (100.0, 0.0), (100.0, 50.0)]);
        let got = reach(
            &[&r],
            &[(0.0, 0.0)],
            &[(100.0, 50.0), (60.0, 3.0), (60.0, 40.0)],
        );
        assert_eq!(got, [Some(150.0), Some(63.0), None]);
    }

    #[test]
    fn a_branch_that_starts_on_the_middle_of_a_run_is_joined() {
        let main = route(&[(0.0, 0.0), (100.0, 0.0)]);
        let branch = route(&[(40.0, 0.0), (40.0, 30.0)]);
        let got = reach(&[&main, &branch], &[(0.0, 0.0)], &[(40.0, 30.0)]);
        assert_eq!(got, [Some(70.0)]);
    }

    #[test]
    fn a_run_that_touches_nothing_leaves_its_point_unreached() {
        let main = route(&[(0.0, 0.0), (20.0, 0.0)]);
        let loose = route(&[(60.0, 0.0), (90.0, 0.0)]);
        let got = reach(&[&main, &loose], &[(0.0, 0.0)], &[(90.0, 0.0)]);
        assert_eq!(got, [None]);
        assert_eq!(reach(&[&main], &[], &[(20.0, 0.0)]), [None]);
    }

    #[test]
    fn a_suggestion_goes_to_the_nearest_first_and_turns_square() {
        let p = |x, y| Point::new(x, y);
        let got = suggest(p(0.0, 0.0), &[p(50.0, 20.0), p(10.0, 0.0)]);
        assert_eq!(got, [(0.0, 0.0), (10.0, 0.0), (50.0, 0.0), (50.0, 20.0)]);
    }
}
