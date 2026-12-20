//! Routing of site links through the drawn trays, trenches and pipe corridors.
//!
//! The graph: every vertex of every route is a node (nodes closer than `snap_mm` are one node);
//! a vertex of one route that lies on the body of another splits it there, so a branch can join a
//! main tray anywhere along it. Routes that only cross between vertices do not join.
//!
//! A machine attaches at the centre of its footprint (the descriptor snapshot has no attach
//! points yet), with a rectilinear stub to the nearest node it can reach. Links are routed
//! largest cross-section first, each adding its section to every route it uses, so later links
//! see the fill of earlier ones only through the reported fill, not through rerouting.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use super::{PlanData, TrayId, dist, manhattan};
use crate::model::{Link, LinkId, Site};

/// The route of one link.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// Cable or pipe length including slack at both ends (m).
    pub length_m: f64,
    /// Routes used, in order along the way (empty for a straight link).
    pub trays: Vec<TrayId>,
    /// True when no route was reachable and the length is the rectilinear distance.
    pub straight: bool,
}

/// All routes of a site and the fill they cause.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Routed {
    pub routes: BTreeMap<LinkId, Route>,
    /// Cross-section used per tray (mm2).
    pub used_mm2: BTreeMap<TrayId, f64>,
    /// Link kinds present in each tray.
    pub kinds: BTreeMap<TrayId, BTreeSet<crate::model::LinkKind>>,
}

impl Routed {
    /// Fill of a tray as a fraction of its section.
    pub fn fill(&self, plan: &PlanData, tray: TrayId) -> f64 {
        match (self.used_mm2.get(&tray), plan.trays.get(&tray)) {
            (Some(used), Some(t)) => used / t.section_mm2,
            _ => 0.0,
        }
    }
}

struct Edge {
    to: usize,
    len: f64,
    tray: TrayId,
}

struct Graph {
    nodes: Vec<(f64, f64)>,
    adj: Vec<Vec<Edge>>,
}

fn node_at(nodes: &mut Vec<(f64, f64)>, p: (f64, f64), snap: f64) -> usize {
    if let Some(i) = nodes.iter().position(|n| dist(*n, p) <= snap) {
        return i;
    }
    nodes.push(p);
    nodes.len() - 1
}

/// Foot of the perpendicular from `p` on the segment `a..b`, with its parameter, when the foot
/// lies inside the segment.
fn foot(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> Option<((f64, f64), f64)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return None;
    }
    let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    Some(((a.0 + t * dx, a.1 + t * dy), t))
}

fn build(plan: &PlanData) -> Graph {
    let snap = plan.settings.snap_mm;
    let mut nodes: Vec<(f64, f64)> = Vec::new();
    let mut raw: Vec<(TrayId, Vec<usize>)> = Vec::new();
    for (id, tray) in &plan.trays {
        // Points along this tray: its vertices plus the vertices of other trays that lie on it.
        let mut pts: Vec<(f64, f64, f64)> = Vec::new();
        for (i, w) in tray.points.windows(2).enumerate() {
            pts.push((i as f64, w[0].0, w[0].1));
            for (oid, other) in &plan.trays {
                if oid == id {
                    continue;
                }
                for v in &other.points {
                    if let Some((f, t)) = foot(w[0], w[1], *v)
                        && dist(f, *v) <= snap
                        && t > 0.0
                        && t < 1.0
                    {
                        pts.push((i as f64 + t, f.0, f.1));
                    }
                }
            }
        }
        if let Some(last) = tray.points.last() {
            pts.push(((tray.points.len() - 1) as f64, last.0, last.1));
        }
        pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        let ids = pts
            .iter()
            .map(|p| node_at(&mut nodes, (p.1, p.2), snap))
            .collect();
        raw.push((*id, ids));
    }
    let mut adj: Vec<Vec<Edge>> = (0..nodes.len()).map(|_| Vec::new()).collect();
    for (tray, ids) in raw {
        for w in ids.windows(2) {
            if w[0] == w[1] {
                continue;
            }
            let len = dist(nodes[w[0]], nodes[w[1]]);
            adj[w[0]].push(Edge {
                to: w[1],
                len,
                tray,
            });
            adj[w[1]].push(Edge {
                to: w[0],
                len,
                tray,
            });
        }
    }
    Graph { nodes, adj }
}

#[derive(PartialEq)]
struct Item(f64, usize);
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Item {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.partial_cmp(&self.0).unwrap_or(Ordering::Equal)
    }
}

/// Shortest path over the edges a link of this kind may use. Returns the length and the trays
/// along the way.
fn shortest(
    g: &Graph,
    plan: &PlanData,
    kind: crate::model::LinkKind,
    from: usize,
    to: usize,
) -> Option<(f64, Vec<TrayId>)> {
    let mut best = vec![f64::INFINITY; g.nodes.len()];
    let mut prev: Vec<Option<(usize, TrayId)>> = vec![None; g.nodes.len()];
    let mut heap = BinaryHeap::new();
    best[from] = 0.0;
    heap.push(Item(0.0, from));
    while let Some(Item(d, n)) = heap.pop() {
        if d > best[n] {
            continue;
        }
        if n == to {
            break;
        }
        for e in &g.adj[n] {
            if !plan.trays.get(&e.tray).is_some_and(|t| t.carries(kind)) {
                continue;
            }
            let nd = d + e.len;
            if nd < best[e.to] {
                best[e.to] = nd;
                prev[e.to] = Some((n, e.tray));
                heap.push(Item(nd, e.to));
            }
        }
    }
    if !best[to].is_finite() {
        return None;
    }
    let mut trays = Vec::new();
    let mut n = to;
    while let Some((p, t)) = prev[n] {
        if trays.last() != Some(&t) {
            trays.push(t);
        }
        n = p;
    }
    trays.reverse();
    Some((best[to], trays))
}

/// The nodes a link of this kind can start from: those with at least one edge it may use.
fn usable_nodes(g: &Graph, plan: &PlanData, kind: crate::model::LinkKind) -> Vec<usize> {
    (0..g.nodes.len())
        .filter(|&n| {
            g.adj[n]
                .iter()
                .any(|e| plan.trays.get(&e.tray).is_some_and(|t| t.carries(kind)))
        })
        .collect()
}

fn centre(site: &Site, instance: crate::model::InstanceId) -> Option<(f64, f64)> {
    let r = site.instances.get(&instance)?.footprint();
    Some((r.x + r.w / 2.0, r.y + r.h / 2.0))
}

fn route_one(g: &Graph, plan: &PlanData, site: &Site, link: &Link) -> Option<Route> {
    let a = centre(site, link.from.instance)?;
    let b = centre(site, link.to.instance)?;
    let slack = 2.0 * plan.settings.slack_m;
    let straight = |a, b| Route {
        length_m: manhattan(a, b) / 1000.0 + slack,
        trays: Vec::new(),
        straight: true,
    };
    let usable = usable_nodes(g, plan, link.kind);
    let nearest = |p: (f64, f64)| {
        usable
            .iter()
            .map(|&n| (n, manhattan(p, g.nodes[n])))
            .filter(|(_, d)| *d <= plan.settings.reach_mm)
            .min_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(Ordering::Equal))
    };
    let (Some((na, da)), Some((nb, db))) = (nearest(a), nearest(b)) else {
        return Some(straight(a, b));
    };
    match shortest(g, plan, link.kind, na, nb) {
        Some((len, trays)) => Some(Route {
            length_m: (da + len + db) / 1000.0 + slack,
            trays,
            straight: false,
        }),
        None => Some(straight(a, b)),
    }
}

/// Routes every link of the site that has both machines on the plan.
pub fn route_all(site: &Site, plan: &PlanData) -> Routed {
    let g = build(plan);
    let mut order: Vec<&Link> = site.links.values().collect();
    order.sort_by(|x, y| {
        plan.settings
            .section_of(y.kind)
            .partial_cmp(&plan.settings.section_of(x.kind))
            .unwrap_or(Ordering::Equal)
            .then(x.id.cmp(&y.id))
    });
    let mut out = Routed::default();
    for link in order {
        let Some(route) = route_one(&g, plan, site, link) else {
            continue;
        };
        let section = plan.settings.section_of(link.kind);
        let used: BTreeSet<TrayId> = route.trays.iter().copied().collect();
        for t in used {
            *out.used_mm2.entry(t).or_insert(0.0) += section;
            out.kinds.entry(t).or_default().insert(link.kind);
        }
        out.routes.insert(link.id, route);
    }
    out
}
