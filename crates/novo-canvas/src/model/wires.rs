//! Wires, junctions and branch dots.

use super::*;
use crate::geom::ChangedBoxes;

pub(super) fn junctions_of(w: &novo_core::Wire) -> [Option<JunctionId>; 2] {
    w.ends().map(|e| match e {
        Endpoint::Junction { junction } => Some(junction),
        Endpoint::Pin { .. } | Endpoint::Free { .. } => None,
    })
}

/// The straight segments of a frame shape, for keeping grid dots clear.
pub(super) fn frame_segments(shape: &Shape, out: &mut Vec<(Vec2, Vec2)>) {
    match shape {
        Shape::Line { a, b } => out.push((*a, *b)),
        Shape::Rect { min, max } => {
            let c = [*min, Vec2::new(max.x, min.y), *max, Vec2::new(min.x, max.y)];
            out.extend((0..4).map(|i| (c[i], c[(i + 1) % 4])));
        }
        Shape::Polyline { points, closed } => {
            out.extend(points.windows(2).map(|w| (w[0], w[1])));
            if let (true, Some(f), Some(l)) = (*closed, points.first(), points.last()) {
                out.push((*l, *f));
            }
        }
        _ => {}
    }
}

/// A wire's number and where it may stand; see [`PageScene::place_wire_numbers`].
#[derive(Clone, Debug)]
pub(super) struct NumberSlot {
    label: Label,
    points: Vec<Vec2>,
    /// How far it stands from the middle of its segment (mm).
    back: f32,
}

impl NumberSlot {
    /// The places for the number, best first: the middle of the longest segment, just above (or
    /// left of) the wire, then slid along it, then on the other segments that are long enough.
    fn places(&self) -> Vec<Label> {
        const STEP: f32 = 2.0;
        let width = self.label.size().x;
        let mut segments: Vec<(Vec2, Vec2)> =
            self.points.windows(2).map(|s| (s[0], s[1])).collect();
        // Longest first; of equal ones the last, as it always was.
        segments.reverse();
        segments.sort_by(|x, y| y.0.distance(y.1).total_cmp(&x.0.distance(x.1)));
        let mut out = Vec::new();
        for (k, (a, b)) in segments.into_iter().enumerate() {
            let length = a.distance(b);
            // Half the way the number can slide without leaving its segment.
            let room = (length - width) * 0.5;
            if k > 0 && room < 0.0 {
                continue;
            }
            let vertical = (b - a).y.abs() > (b - a).x.abs();
            let mid = (a + b) * 0.5;
            let mut slides = vec![self.back];
            slides.extend(crate::note_place::slides(room, STEP).flat_map(|by| [by, -by]));
            for slide in slides {
                let label = self.label.clone().anchored(Anchor::BottomCenter);
                out.push(if vertical {
                    Label {
                        pos: mid + Vec2::new(-1.0, slide),
                        ..label.rotated(-FRAC_PI_2)
                    }
                } else {
                    Label {
                        pos: mid + Vec2::new(slide, -0.8),
                        ..label
                    }
                });
            }
        }
        if out.is_empty() {
            out.push(self.label.clone());
        }
        out
    }
}

impl PageScene {
    /// Moves each wire number that a crossing wire or a symbol runs through along its own wire to
    /// the first free place (it stays at the middle when there is none). Run once the wires are
    /// drawn and before the tags, which keep clear of the numbers. A number keeps clear of the
    /// wires, the symbols and the numbers of the wires before it, never of a text that is placed
    /// later, so the result does not depend on the order of edits. `changed` limits the work to
    /// wires near those boxes. Returns where numbers were and are now.
    pub(super) fn place_wire_numbers(
        &mut self,
        changed: Option<&[crate::Aabb]>,
    ) -> Vec<crate::Aabb> {
        let mut ids: Vec<WireId> = self.number_slots.keys().copied().collect();
        ids.sort();
        let mut changed = changed.map(ChangedBoxes::from);
        let mut touched = Vec::new();
        for id in ids {
            let key = item_id(AnyId::Wire(id));
            let Some(item) = self.scene.get(key) else {
                continue;
            };
            let (slot, at) = &self.number_slots[&id];
            if let Some(boxes) = &changed {
                let reach = crate::Aabb::from_points(slot.points.iter().copied()).expand(4.0);
                if !boxes.touches(&reach) {
                    continue;
                }
            }
            let mut own = item.clone();
            own.labels.remove(0);
            let later = |k: ItemId| match self.ids.get(&k) {
                Some(AnyId::Wire(w)) => Some((usize::MAX, usize::from(*w < id))),
                Some(AnyId::Symbol(s)) => {
                    let drawn = self
                        .note_slots
                        .get(s)
                        .map_or(usize::MAX, |slot| slot.primitives);
                    // A terminal's name has a fixed place; every other text comes later.
                    let fixed = self.name_levels.contains_key(s);
                    Some((drawn, usize::from(fixed)))
                }
                Some(AnyId::Text(_)) => Some((0, 0)),
                _ => None,
            };
            let obstacles = crate::note_place::Obstacles {
                scene: &self.scene,
                own: &own,
                own_id: key,
                keep: (own.primitives.len(), 0),
                later: &later,
                no_tag: &|_| false,
            };
            let places = slot.places();
            let place = places
                .iter()
                .find(|l| !obstacles.blocks(&[], std::slice::from_ref(l)))
                .cloned()
                .unwrap_or_else(|| {
                    let mut middle = places[0].clone();
                    // A short link of a wire that is numbered right beside it (a star bridge)
                    // goes without: the same number over a crossing wire tells nothing more.
                    if self.numbered_beside(id) {
                        middle.text.clear();
                    }
                    middle
                });
            if place == *at {
                continue;
            }
            let before = self.scene.item_bounds(key);
            let mut item = item.clone();
            item.labels[0].text.clone_from(&place.text);
            item.labels[0].pos = place.pos;
            item.labels[0].anchor = place.anchor;
            item.labels[0].rotation = place.rotation;
            self.scene.insert(key, item);
            if let Some((_, at)) = self.number_slots.get_mut(&id) {
                *at = place;
            }
            let after = self.scene.item_bounds(key);
            for b in before.into_iter().chain(after) {
                touched.push(b);
                if let Some(boxes) = &mut changed {
                    boxes.push(b);
                }
            }
        }
        touched
    }

    /// Whether a longer wire with the same number ends where wire `id` ends (of equally long
    /// ones the first counts as longer, so one of them always keeps its number).
    fn numbered_beside(&self, id: WireId) -> bool {
        let rank = |id: &WireId, slot: &NumberSlot| {
            let length: f32 = slot.points.windows(2).map(|s| s[0].distance(s[1])).sum();
            ((length * 100.0) as i64, std::cmp::Reverse(*id))
        };
        let ends = |slot: &NumberSlot| [slot.points.first().copied(), slot.points.last().copied()];
        let (own, _) = &self.number_slots[&id];
        let own_rank = rank(&id, own);
        self.number_slots.iter().any(|(other, (slot, _))| {
            slot.label.text == own.label.text
                && rank(other, slot) > own_rank
                && ends(slot).into_iter().flatten().any(|a| {
                    ends(own)
                        .into_iter()
                        .flatten()
                        .any(|b| a.distance(b) < 0.01)
                })
        })
    }

    pub(super) fn sync_junction(&mut self, project: &Project, id: JunctionId) {
        let Some(j) = project.junction(id).filter(|j| j.page == self.page) else {
            self.remove(id.into());
            return;
        };
        let p = vec(j.position);
        // Which way each wire leaves: towards its first bend or far end.
        let dirs: Vec<Vec2> = project
            .wires_at(Endpoint::junction(id))
            .filter_map(|w| self.wire_points(project, w))
            .map(|pts| {
                let next = if pts[0].distance(p) < 1e-4 {
                    pts.iter().find(|q| q.distance(p) > 1e-4)
                } else {
                    pts.iter().rev().find(|q| q.distance(p) > 1e-4)
                };
                // A wire that never leaves the point still counts.
                next.map_or(Vec2::ZERO, |q| *q - p)
            })
            .collect();
        let mut item = Item::new(self.layers.wires).with_snap(SnapPoint::connection(p));
        let glyph = JunctionGlyph::from_directions(dirs.iter().copied());
        item.primitives = junction_glyph(glyph, p, &self.style);
        // A true junction keeps a readable solid dot at any zoom.
        if matches!(glyph, JunctionGlyph::Dot | JunctionGlyph::Tee { .. })
            && self.style.junction_min_px > 0.0
        {
            item.handles.push(Handle::dot(
                p,
                self.style.junction_min_px,
                self.style.joint_color,
            ));
        }
        // The end of a wire that names a potential (the outlet of a main switch) goes on at the
        // supply arrows of that name, so it says which.
        if let ([dir], Some(name)) = (dirs.as_slice(), self.named_end(project, id)) {
            let gap = self.style.tag_height * 0.4;
            let (off, anchor) = if dir.y.abs() >= dir.x.abs() {
                if dir.y > 0.0 {
                    (Vec2::new(0.0, -gap), Anchor::BottomCenter)
                } else {
                    (Vec2::new(0.0, gap), Anchor::TopCenter)
                }
            } else if dir.x > 0.0 {
                (Vec2::new(-gap, 0.0), Anchor::CenterRight)
            } else {
                (Vec2::new(gap, 0.0), Anchor::CenterLeft)
            };
            item.labels.push(
                Label::new(p + off, name, self.style.tag_height)
                    .anchored(anchor)
                    // The default label colour is black, unreadable on the dark sheet (PW-B-069).
                    .colored(self.style.tag_color),
            );
        }
        self.put(id.into(), item);
    }

    /// The potential defined by the only wire that ends at a junction.
    fn named_end(&self, project: &Project, id: JunctionId) -> Option<String> {
        let mut wires = project.wires_at(Endpoint::junction(id));
        let (wire, None) = (wires.next()?, wires.next()) else {
            return None;
        };
        let potential = project.wire(wire)?.potential?;
        Some(project.potential(potential)?.name.clone())
    }

    /// How many screen-size end markers the page shows: junction dots, dots where a wire lands
    /// on a pin, and rings on open ends. Counted from the scene's own handles, for the scene
    /// dump and tests.
    pub fn end_marker_counts(&self, project: &Project) -> (usize, usize, usize) {
        let contents = project.page_contents(self.page);
        let junction_dots = contents
            .junctions
            .iter()
            .filter_map(|&j| self.scene.get(item_id(j)))
            .flat_map(|item| item.handles.iter())
            .filter(|h| h.round && !h.ring && h.half == self.style.junction_min_px)
            .count();
        let (mut pin_dots, mut open_ends) = (0, 0);
        for w in project.wires().filter(|w| w.page == self.page) {
            let Some(item) = self.scene.get(item_id(w.id)) else {
                continue;
            };
            for h in &item.handles {
                if h.ring {
                    open_ends += 1;
                } else if h.round && h.half == self.style.pin_joint_min_px {
                    pin_dots += 1;
                }
            }
        }
        (junction_dots, pin_dots, open_ends)
    }

    /// How many branch dots the page draws where wires part after a shared stretch (each point
    /// once, however many wires draw it): counted from the scene's own primitives, so it is what
    /// is on screen. For the scene dump and tests.
    pub fn branch_dot_count(&self, project: &Project) -> usize {
        let mut seen = BTreeSet::new();
        for w in project.wires().filter(|w| w.page == self.page) {
            let Some(item) = self.scene.get(item_id(w.id)) else {
                continue;
            };
            for prim in &item.primitives {
                if let Shape::Circle { center, .. } = prim.shape
                    && prim.fill == Some(self.style.joint_color)
                {
                    seen.insert((
                        (center.x * 100.0).round() as i64,
                        (center.y * 100.0).round() as i64,
                    ));
                }
            }
        }
        seen.len()
    }

    /// A wire's polyline: start, route bends, end.
    pub(super) fn wire_points(&self, project: &Project, id: WireId) -> Option<Vec<Vec2>> {
        let w = project.wire(id)?;
        let a = project.endpoint_position(w.from)?;
        let b = project.endpoint_position(w.to)?;
        let mut pts = vec![vec(a)];
        pts.extend(w.route.iter().map(|p| vec(*p)));
        pts.push(vec(b));
        Some(pts)
    }

    /// The corners of this wire where it parts from another wire that starts at the same end:
    /// the two share a stretch and go different ways from there, which is a branch of the net
    /// that no stored junction marks. A touch of two unrelated wires is not one.
    fn divergence_points(&self, project: &Project, id: WireId, pts: &[Vec2]) -> Vec<Vec2> {
        const EPS: f32 = 1e-3;
        let Some(w) = project.wire(id) else {
            return Vec::new();
        };
        if pts.len() < 3 {
            return Vec::new();
        }
        let mut others: Vec<Vec<Vec2>> = Vec::new();
        let mut seen = BTreeSet::new();
        for end in w.ends() {
            for other in project.wires_at(end) {
                if other != id
                    && seen.insert(other)
                    && project.wire(other).is_some_and(|o| o.page == self.page)
                    && let Some(points) = self.wire_points(project, other)
                {
                    others.push(points);
                }
            }
        }
        let unit = |d: Vec2| {
            let l = d.length();
            if l < EPS { Vec2::ZERO } else { d / l }
        };
        let mut out = Vec::new();
        for i in 1..pts.len() - 1 {
            let p = pts[i];
            // The ways the wires leave this point.
            let mut dirs = vec![unit(pts[i - 1] - p), unit(pts[i + 1] - p)];
            for o in &others {
                for (k, q) in o.iter().enumerate() {
                    if q.distance(p) < EPS {
                        if k > 0 {
                            dirs.push(unit(o[k - 1] - p));
                        }
                        if k + 1 < o.len() {
                            dirs.push(unit(o[k + 1] - p));
                        }
                    }
                }
                for seg in o.windows(2) {
                    let (a, b) = (seg[0], seg[1]);
                    let ab = b - a;
                    let t = (p - a).dot(ab) / ab.length_squared().max(EPS);
                    if t > EPS && t < 1.0 - EPS && (a + ab * t).distance(p) < EPS {
                        dirs.push(unit(a - p));
                        dirs.push(unit(b - p));
                    }
                }
            }
            let mut distinct: Vec<Vec2> = Vec::new();
            for d in dirs.into_iter().filter(|d| *d != Vec2::ZERO) {
                if !distinct.iter().any(|e| (*e - d).length() < 0.01) {
                    distinct.push(d);
                }
            }
            let stored = project
                .junctions()
                .any(|j| j.page == self.page && vec(j.position).distance(p) < EPS);
            if distinct.len() >= 3 && !stored {
                out.push(p);
            }
        }
        out
    }

    pub(super) fn sync_wire(&mut self, project: &Project, id: WireId) {
        let Some(w) = project.wire(id).filter(|w| w.page == self.page) else {
            self.wire_junctions.remove(&id);
            self.wire_ends.remove(&id);
            self.wire_cables.remove(&id);
            self.number_slots.remove(&id);
            self.remove(id.into());
            return;
        };
        self.wire_junctions.insert(id, junctions_of(w));
        self.wire_ends.insert(id, w.ends());
        let Some(pts) = self.wire_points(project, id) else {
            self.remove(id.into());
            return;
        };
        let own = self.wire_texts.ink(w).filter(|_| self.style.wire_colors);
        let ink = match &self.coloring {
            // A wire without a value steps back.
            Some(c) => (c.color(project, w)).unwrap_or(self.style.wire.color.with_alpha(90)),
            None => own.unwrap_or(self.style.wire.color),
        };
        let stroke = self.wire_looks.get(&id).map_or(
            Stroke {
                color: ink,
                ..self.style.wire
            },
            |l| Stroke::screen(l.width, l.color),
        );
        // A wire that is a core of a cable lies in a wide sheath in the
        // cable colour, with the cable's tag along it, so the cable shows
        // on the drawing and not only in the Cables drawer.
        let cable = project.cable_of_wire(id).and_then(|c| project.cable(c));
        match cable {
            Some(c) => self.wire_cables.insert(id, c.id),
            None => self.wire_cables.remove(&id),
        };
        let drawn = self.drawn_line(id, &pts);
        let mut item = Item::new(self.layers.wires);
        if cable.is_some() && self.style.cable_sheath.0[3] > 0 {
            let sheath = Stroke::world(
                (self.style.wire.width * 3.0).max(0.8),
                self.style.cable_sheath,
            );
            item = item.with(Primitive::stroked(
                Shape::polyline(drawn.clone(), false),
                sheath,
            ));
        }
        let mut item = item
            .with(Primitive::stroked(Shape::polyline(drawn, false), stroke))
            .with_snap(SnapPoint::connection(pts[0]))
            .with_snap(SnapPoint::connection(pts[pts.len() - 1]));
        // A dot where the wire lands on a pin marks the connection.
        for (e, p) in w.ends().into_iter().zip([pts[0], pts[pts.len() - 1]]) {
            if matches!(e, Endpoint::Pin { .. }) {
                item = item.with(Primitive::filled(
                    Shape::circle(p, self.style.pin_joint_radius),
                    self.style.pin_joint_color,
                ));
                if self.style.pin_joint_min_px > 0.0 {
                    item.handles.push(Handle::dot(
                        p,
                        self.style.pin_joint_min_px,
                        self.style.pin_joint_color,
                    ));
                }
            }
        }
        // Where two wires from one pin part, a dot marks the branch like a junction does.
        for at in self.divergence_points(project, id, &pts) {
            item = item.with(Primitive::filled(
                Shape::circle(at, self.style.junction_radius),
                self.style.joint_color,
            ));
        }
        item.click_select = self.style.wires_pick_whole;
        // Every corner shows as a small square, so it can be told from the
        // straight runs and picked on its own.
        if self.style.corner_half > 0.0 {
            for c in &pts[1..pts.len() - 1] {
                item.handles.push(Handle::square(
                    *c,
                    self.style.corner_half,
                    self.style.corner_color,
                ));
            }
        }
        // The part under the pointer or selected: that run drawn heavier,
        // with its corners filled in the focus colour.
        if let Some(part) = self.focus.filter(|p| p.wire == id) {
            let focus = self.style.focus_color;
            let big = self.style.corner_half * 1.8;
            let mut corners = Vec::new();
            match part.kind {
                WirePartKind::Segment(k) if k + 1 < pts.len() => {
                    item.primitives.push(Primitive::stroked(
                        Shape::line(pts[k], pts[k + 1]),
                        Stroke::world(self.style.wire.width * 2.5, focus),
                    ));
                    corners.extend(
                        [k, k + 1]
                            .into_iter()
                            .filter(|&i| i > 0 && i + 1 < pts.len()),
                    );
                }
                WirePartKind::Corner(c) if c + 2 < pts.len() => corners.push(c + 1),
                _ => {}
            }
            for i in corners {
                item.handles.push(Handle::square(pts[i], big, focus));
            }
        }
        // An open end (a wire ended unconnected) shows a ring and a flag.
        let n = pts.len();
        for (e, end, inner) in [(w.from, pts[0], pts[1]), (w.to, pts[n - 1], pts[n - 2])] {
            if matches!(e, Endpoint::Free { .. }) {
                item.primitives
                    .extend(wire_end_glyph(end, end - inner, &self.style));
                item.handles.push(Handle::ring(
                    end,
                    self.style.wire_end_cap_px,
                    self.style.wire_end_color,
                ));
            }
        }
        // One mark for the cable: the first of its cores drawn on this page
        // carries the tag, the others show only the sheath.
        let carries_tag = |c: &novo_core::Cable| {
            c.cores
                .iter()
                .filter_map(|k| k.wire)
                .find(|&w| project.wire(w).is_some_and(|w| w.page == self.page))
                == Some(id)
        };
        // The longest run, less a bit at each end, is the room for the text.
        let room = pts
            .windows(2)
            .map(|s| s[0].distance(s[1]))
            .fold(0.0, f32::max)
            - 4.0;
        let height = self.style.wire_number_height;
        if let Some(n) = self.wire_texts.text(project, w, room, height) {
            // On the wires of a cable the number steps back along the wire, so the tag (which
            // slides the other way) leaves a gap to every number beside it (L4-03).
            let back = if cable.is_some() { -3.0 } else { 0.0 };
            let label = Label::new(Vec2::ZERO, n, self.style.wire_number_height)
                .secondary()
                .colored(self.style.wire.color);
            let slot = NumberSlot {
                label,
                points: pts.clone(),
                back,
            };
            // A redraw for a hover or a new colour keeps the place it had.
            let kept = self
                .number_slots
                .get(&id)
                .filter(|(old, _)| old.points == slot.points && old.label.text == slot.label.text)
                .map(|(_, at)| at.clone());
            let at = kept.unwrap_or_else(|| slot.places()[0].clone());
            item.labels.push(Label {
                color: self.style.wire.color,
                ..at.clone()
            });
            self.number_slots.insert(id, (slot, at));
        } else {
            self.number_slots.remove(&id);
        }
        if let Some(c) = cable.filter(|c| carries_tag(c)) {
            // Under the wire number, along the longest segment.
            let (s0, s1) = pts
                .windows(2)
                .map(|s| (s[0], s[1]))
                .max_by(|x, y| x.0.distance(x.1).total_cmp(&y.0.distance(y.1)))
                .unwrap_or((pts[0], pts[0]));
            let mid = (s0 + s1) * 0.5;
            let tag = c.tag.to_string();
            // Slid along the wire past the wire number, which stands at the middle: parallel
            // wires keep their numbers in one band, and a tag in that band reads as one of them
            // (L4-03). Kept inside the run.
            let len = s0.distance(s1);
            let text_len = tag.chars().count() as f32 * self.style.wire_number_height * 0.6;
            // The end stays free: a terminal prints its name there, and its letters reach
            // back to the wire's end (PW-C-003).
            let slide = (text_len * 0.5 + 1.5)
                .min((len - text_len) * 0.5 - 2.5)
                .max(0.0);
            let vertical = (s1 - s0).y.abs() > (s1 - s0).x.abs();
            let label = if vertical && len < text_len + 1.0 {
                // Too short to carry the tag along it: level, left of the cores and clear of
                // this wire's number (PW-A-040).
                Label::new(
                    mid + Vec2::new(-4.0, 0.0),
                    tag,
                    self.style.wire_number_height,
                )
                .anchored(Anchor::CenterRight)
            } else if vertical {
                Label::new(
                    mid + Vec2::new(1.2, slide),
                    tag,
                    self.style.wire_number_height,
                )
                .anchored(Anchor::TopCenter)
                .rotated(-FRAC_PI_2)
            } else {
                Label::new(
                    mid + Vec2::new(slide, 1.2),
                    tag,
                    self.style.wire_number_height,
                )
                .anchored(Anchor::TopCenter)
            };
            item.labels
                .push(label.secondary().colored(self.style.cable_color));
        }
        self.put(id.into(), item);
    }
}
