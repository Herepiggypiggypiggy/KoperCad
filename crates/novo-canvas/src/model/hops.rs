//! Wires that hop over each other: where two wires cross without being joined, the horizontal one
//! goes over the other in a small bow. A project turns it on in its drawing style; without it a
//! crossing is two plain lines, and only a dot joins wires.

use std::collections::BTreeMap;

use glam::Vec2;
use novo_core::{Project, WireId};

use super::PageScene;

/// Lines closer than this to horizontal or vertical count as that, mm.
const STRAIGHT: f32 = 1e-3;
/// Straight pieces a quarter of a bow is drawn with.
const STEPS: u8 = 4;

/// Where along the horizontal runs of a wire it crosses another, by run.
pub(super) type Hops = Vec<(usize, f32)>;

/// The crossings of the wires in `lines` that a bow of `radius` has room for.
pub(super) fn crossings(lines: &[(WireId, Vec<Vec2>)], radius: f32) -> BTreeMap<WireId, Hops> {
    let mut upright: Vec<(f32, f32, f32, WireId)> = Vec::new();
    for (id, points) in lines {
        for s in points.windows(2) {
            if (s[0].x - s[1].x).abs() < STRAIGHT {
                upright.push((s[0].x, s[0].y.min(s[1].y), s[0].y.max(s[1].y), *id));
            }
        }
    }
    upright.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: BTreeMap<WireId, Hops> = BTreeMap::new();
    for (id, points) in lines {
        for (run, s) in points.windows(2).enumerate() {
            if (s[0].y - s[1].y).abs() >= STRAIGHT {
                continue;
            }
            let (y, from, to) = (s[0].y, s[0].x.min(s[1].x), s[0].x.max(s[1].x));
            let first = upright.partition_point(|u| u.0 < from + radius);
            for &(x, top, bottom, other) in
                upright[first..].iter().take_while(|u| u.0 <= to - radius)
            {
                // A wire that ends on this one meets it; it does not cross.
                if other != *id && top < y - STRAIGHT && bottom > y + STRAIGHT {
                    out.entry(*id).or_default().push((run, x));
                }
            }
        }
    }
    for hops in out.values_mut() {
        hops.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < STRAIGHT);
    }
    out
}

/// `points` with a bow of `radius` over each of `hops`. Crossings closer together than two bows are
/// taken in one, with a flat top.
pub(super) fn bowed(points: &[Vec2], hops: &Hops, radius: f32) -> Vec<Vec2> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    for (run, s) in points.windows(2).enumerate() {
        let mut spans: Vec<(f32, f32)> = Vec::new();
        for (_, x) in hops.iter().filter(|h| h.0 == run) {
            match spans.last_mut() {
                Some(last) if x - last.1 < 2.0 * radius + STRAIGHT => last.1 = *x,
                _ => spans.push((*x, *x)),
            }
        }
        let y = s[0].y;
        let mut bow: Vec<Vec2> = Vec::new();
        for (a, b) in spans {
            for (centre, from) in [(a, 180.0_f32), (b, 90.0)] {
                for k in 0..=STEPS {
                    let angle = (from - 90.0 * f32::from(k) / f32::from(STEPS)).to_radians();
                    // Up on the page is a smaller y.
                    let p = Vec2::new(centre + radius * angle.cos(), y - radius * angle.sin());
                    if bow.last().is_none_or(|q| q.distance(p) > STRAIGHT) {
                        bow.push(p);
                    }
                }
            }
        }
        if s[1].x < s[0].x {
            bow.reverse();
        }
        out.extend(bow);
        out.push(s[1]);
    }
    out
}

impl PageScene {
    /// Works the crossings of the page out again and redraws the wires that got or lost one.
    /// Returns where it drew.
    pub(super) fn sync_hops(&mut self, project: &Project) -> Vec<crate::Aabb> {
        let radius = self.look.hop;
        if radius <= 0.0 && self.hops.is_empty() {
            return Vec::new();
        }
        let now = if radius > 0.0 {
            let lines: Vec<(WireId, Vec<Vec2>)> = project
                .page_contents(self.page)
                .wires
                .into_iter()
                .filter_map(|id| Some((id, self.wire_points(project, id)?)))
                .collect();
            crossings(&lines, radius)
        } else {
            BTreeMap::new()
        };
        let before = std::mem::replace(&mut self.hops, now);
        let changed: Vec<WireId> = before
            .keys()
            .chain(self.hops.keys())
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|id| before.get(id) != self.hops.get(id))
            .collect();
        let mut touched = Vec::new();
        for id in changed {
            self.sync_wire(project, id);
            touched.extend(self.scene.item_bounds(super::item_id(id)));
        }
        touched
    }

    /// The line of a wire as it is drawn: its points, with the bows of its crossings.
    pub(super) fn drawn_line(&self, id: WireId, points: &[Vec2]) -> Vec<Vec2> {
        match self.hops.get(&id) {
            Some(hops) => bowed(points, hops, self.look.hop),
            None => points.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use crate::Shape;
    use novo_core::{Document, Endpoint, Point, Value};

    fn line(points: &[(f32, f32)]) -> Vec<Vec2> {
        points.iter().map(|p| Vec2::new(p.0, p.1)).collect()
    }

    #[test]
    fn a_wire_that_ends_on_another_does_not_cross_it() {
        let lines = [
            (WireId(1), line(&[(0.0, 20.0), (60.0, 20.0)])),
            (WireId(2), line(&[(20.0, 0.0), (20.0, 40.0)])),
            (WireId(3), line(&[(40.0, 0.0), (40.0, 20.0)])),
        ];
        let found = crossings(&lines, 1.2);
        assert_eq!(found.len(), 1);
        assert_eq!(found[&WireId(1)], [(0, 20.0)]);
    }

    #[test]
    fn a_bow_goes_up_and_comes_back_whichever_way_the_wire_was_drawn() {
        let there = bowed(&line(&[(0.0, 20.0), (60.0, 20.0)]), &vec![(0, 20.0)], 1.2);
        let mut back = bowed(&line(&[(60.0, 20.0), (0.0, 20.0)]), &vec![(0, 20.0)], 1.2);
        back.reverse();
        assert_eq!(there, back);
        let top = there.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        assert!((top - 18.8).abs() < 1e-3);
        assert!(there.windows(2).all(|s| s[1].x >= s[0].x - 1e-3));
    }

    #[test]
    fn wires_close_together_are_taken_in_one_bow() {
        let points = line(&[(0.0, 20.0), (60.0, 20.0)]);
        let bow = bowed(&points, &vec![(0, 20.0), (0, 22.0)], 1.2);
        // Down to the line only before the first and after the last.
        let low = bow.iter().filter(|p| (p.y - 20.0).abs() < 1e-3).count();
        assert_eq!(low, 4);
    }

    #[test]
    fn the_bow_follows_an_edit_and_goes_with_the_choice() {
        let mut doc = Document::default();
        let at = |x: f64, y: f64| Endpoint::Free {
            at: Point::new(x, y),
        };
        let ((page, flat, tall), _) = doc
            .transact("draw", |tx| {
                let page = tx.add_page("1")?;
                let flat = tx.connect_on(page, at(20.0, 60.0), at(100.0, 60.0))?;
                let tall = tx.connect_on(page, at(60.0, 20.0), at(60.0, 100.0))?;
                tx.set_info(|i| {
                    (i.properties).insert("drawing.crossing_hop".into(), Value::Float(1.2));
                })?;
                Ok((page, flat, tall))
            })
            .unwrap();
        let mut scene = PageScene::new(doc.project(), page, &PlaceholderArt);
        let corners = |scene: &PageScene, id: WireId| {
            let item = scene.scene().get(item_id(id)).unwrap();
            match &item.primitives[0].shape {
                Shape::Polyline { points, .. } => points.len(),
                other => panic!("{other:?}"),
            }
        };
        assert!(corners(&scene, flat) > 6);
        assert_eq!(corners(&scene, tall), 2);
        // The other wire is taken away: the bow goes with it.
        let (_, changes) = doc.transact("delete", |tx| tx.remove(tall)).unwrap();
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        assert_eq!(corners(&scene, flat), 2);
        let changes = doc.undo().unwrap().unwrap();
        scene.apply(doc.project(), &changes, &PlaceholderArt);
        assert!(corners(&scene, flat) > 6);
    }
}
