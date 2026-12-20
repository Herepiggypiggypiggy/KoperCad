//! Wires that leave one pin or junction side by side and share their first stretch become a
//! T: a junction where they part, one stub from the pin to it, and each wire on from there.
//! A drawing then has one wire per stretch (the `wire.overlap` rule), and the net is unchanged.

use std::collections::BTreeMap;

use super::*;

/// A wire and its points, from the shared endpoint on.
type Oriented = Vec<(WireId, Vec<Point>)>;

/// The first stretch of a wire as seen from `end`: direction (axis unit vector) and length.
fn first_stretch(points: &[Point]) -> Option<((i8, i8), f64)> {
    let (a, b) = (points.first()?, points.get(1)?);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    if dx.abs() < EPS && dy.abs() >= EPS {
        Some(((0, if dy > 0.0 { 1 } else { -1 }), dy.abs()))
    } else if dy.abs() < EPS && dx.abs() >= EPS {
        Some(((if dx > 0.0 { 1 } else { -1 }, 0), dx.abs()))
    } else {
        None
    }
}

/// The points of a wire oriented to start at `end`, collinear points merged.
fn oriented(project: &Project, wire: WireId, end: Endpoint) -> Option<Vec<Point>> {
    let w = project.wire(wire)?;
    let mut pts = wire_points(project, wire)?;
    if w.from != end {
        pts.reverse();
    }
    let (a, b) = (*pts.first()?, *pts.last()?);
    let inner = pts[1..pts.len() - 1].to_vec();
    let mut out = vec![a];
    out.extend(simplify(a, inner, b));
    out.push(b);
    Some(out)
}

/// Splits the wires of `page` that run together from a shared pin or junction. Returns how many
/// junctions it made.
pub fn split_fanouts(tx: &mut Tx<'_>, page: PageId) -> Result<usize> {
    let mut made = 0;
    for _ in 0..2000 {
        let project = tx.project();
        let mut at: BTreeMap<Endpoint, Vec<WireId>> = BTreeMap::new();
        for &w in &project.page_contents(page).wires {
            let Some(wire) = project.wire(w) else {
                continue;
            };
            for e in [wire.from, wire.to] {
                if !matches!(e, Endpoint::Free { .. }) {
                    at.entry(e).or_default().push(w);
                }
            }
        }
        // One group to split per round: the first endpoint with two wires on one stretch.
        let mut job = None;
        'search: for (&end, wires) in &at {
            if wires.len() < 2 {
                continue;
            }
            let mut by_dir: BTreeMap<(i8, i8), Oriented> = BTreeMap::new();
            for &w in wires {
                let Some(pts) = oriented(project, w, end) else {
                    continue;
                };
                if let Some((dir, _)) = first_stretch(&pts) {
                    by_dir.entry(dir).or_default().push((w, pts));
                }
            }
            for (_, group) in by_dir {
                if group.len() >= 2 {
                    job = Some((end, group));
                    break 'search;
                }
            }
        }
        let Some((end, group)) = job else {
            break;
        };
        let start = group[0].1[0];
        let shortest = group
            .iter()
            .map(|(_, p)| first_stretch(p).map_or(f64::MAX, |(_, l)| l))
            .fold(f64::MAX, f64::min);
        let dir = first_stretch(&group[0].1).map_or((0, 0), |(d, _)| d);
        let joint = Point::new(
            start.x + f64::from(dir.0) * shortest,
            start.y + f64::from(dir.1) * shortest,
        );
        // A wire that ends exactly at the joint carries the stretch: the others part there.
        let ender = group.iter().find(|(w, p)| {
            p.len() == 2
                && first_stretch(p).is_some_and(|(_, l)| (l - shortest).abs() < EPS)
                && tx.project().wire(*w).is_some_and(|wire| {
                    let other = if wire.from == end { wire.to } else { wire.from };
                    !matches!(other, Endpoint::Free { .. })
                })
        });
        let (joint_end, stub): (Endpoint, Option<WireId>) = match ender {
            Some((w, _)) => {
                let wire = tx.project().wire(*w).expect("the wire exists").clone();
                let other = if wire.from == end { wire.to } else { wire.from };
                (other, None)
            }
            None => {
                let j = tx.add_junction(page, joint)?;
                made += 1;
                let template = tx.project().wire(group[0].0).cloned();
                let stub = tx.connect_on(page, end, Endpoint::from(j))?;
                if let Some(t) = template {
                    tx.update::<Wire>(stub, |w| {
                        w.cross_section_mm2 = t.cross_section_mm2;
                        w.color = t.color.clone();
                    })?;
                }
                (Endpoint::from(j), Some(stub))
            }
        };
        let skip = ender.map(|(w, _)| *w);
        for (w, pts) in &group {
            if Some(*w) == skip {
                continue;
            }
            // The wire from the joint on: the points past it.
            let mut rest: Vec<Point> = vec![joint];
            for (i, p) in pts.iter().enumerate().skip(1) {
                // The first point is the end of the shared stretch when the wire turns there.
                if i == 1 && p.approx_eq(joint, EPS) {
                    continue;
                }
                rest.push(*p);
            }
            let wire = tx.project().wire(*w).expect("the wire exists").clone();
            let from_end = wire.from == end;
            let other = if from_end { wire.to } else { wire.from };
            if other == joint_end {
                // The same two ends wired twice: one wire is the connection, the copy goes.
                tx.remove(*w)?;
                continue;
            }
            let bends: Vec<Point> = if rest.len() > 2 {
                let inner = &rest[1..rest.len() - 1];
                if from_end {
                    inner.to_vec()
                } else {
                    inner.iter().rev().copied().collect()
                }
            } else {
                Vec::new()
            };
            tx.update::<Wire>(*w, |x| {
                if from_end {
                    x.from = joint_end;
                } else {
                    x.to = joint_end;
                }
                x.route = bends;
            })?;
        }
        let _ = stub;
    }
    Ok(made)
}
