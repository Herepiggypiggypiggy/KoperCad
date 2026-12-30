//! Drawing a wire: dragging, open ends, finishing and the pin cycle.

use super::*;

impl Editor {
    /// Starts a wire by dragging from the pin under the pointer (DESIGN.md
    /// §4). Returns whether a pin was there.
    pub fn begin_drag(&mut self) -> bool {
        self.begin_drag_from(false)
    }

    /// The node (junction dot) under the pointer, if the pointer is on one.
    pub fn node_hovered(&self) -> Option<novo_core::JunctionId> {
        match self.target {
            Some(Target::Endpoint(Endpoint::Junction { junction }, _)) if !self.tool_active() => {
                Some(junction)
            }
            _ => None,
        }
    }

    /// A double click on a node: a wire starts there and goes on with clicks.
    /// Returns whether a node was under the pointer.
    pub fn begin_wire_at_node(&mut self) -> bool {
        if self.node_hovered().is_none() {
            return false;
        }
        let Some(start) = self.target else {
            return false;
        };
        self.proposals.clear();
        self.tool = Tool::Wire(WireTool {
            start: Some(start),
            corners: Vec::new(),
            drag: false,
            flip: false,
            aim: None,
            replacing: None,
            pull: false,
            picked: true,
        });
        self.notice = None;
        true
    }

    /// [`Editor::begin_drag`], also from a node when `node_ok`: a drag from a
    /// node starts a wire there, which makes a three-way junction.
    pub fn begin_drag_from(&mut self, node_ok: bool) -> bool {
        let Some(start @ Target::Endpoint(end, _)) = self.target else {
            return false;
        };
        if !(matches!(end, Endpoint::Pin { .. })
            || node_ok && matches!(end, Endpoint::Junction { .. }))
        {
            return false;
        }
        if !matches!(self.tool, Tool::Select) {
            return false;
        }
        self.proposals.clear();
        self.tool = Tool::Wire(WireTool {
            start: Some(start),
            corners: Vec::new(),
            drag: true,
            flip: false,
            aim: None,
            replacing: None,
            pull: false,
            picked: false,
        });
        self.notice = None;
        true
    }

    /// The open end of a wire under `raw` (within `tolerance`), if any: the
    /// wire, whether it is the wire's `from` end, and where the cap is.
    pub fn open_end_at(
        &self,
        doc: &Document,
        page: PageId,
        raw: Point,
        tolerance: f64,
    ) -> Option<(WireId, bool, Point)> {
        let project = doc.project();
        project
            .page_contents(page)
            .wires
            .into_iter()
            .filter_map(|id| {
                let w = project.wire(id)?;
                let mut ends = Vec::new();
                if let Endpoint::Free { at } = w.from {
                    ends.push((id, true, at));
                }
                if let Endpoint::Free { at } = w.to {
                    ends.push((id, false, at));
                }
                Some(ends)
            })
            .flatten()
            .map(|e| (e.2.distance(raw), e))
            .filter(|(d, _)| *d <= tolerance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e)
    }

    /// Takes hold of the open end under `raw`: with `pull` the end follows
    /// the pointer (a drag, released on a pin or wire it connects, else it
    /// stays open where it is dropped); without it the wire is resumed from
    /// that end and goes on with clicks. The wire is replaced when the new
    /// one is committed (DESIGN.md §4, "Open ends").
    pub fn begin_open_end(
        &mut self,
        doc: &Document,
        page: PageId,
        raw: Point,
        tolerance: f64,
        pull: bool,
    ) -> bool {
        if !matches!(self.tool, Tool::Select | Tool::Wire(_)) {
            return false;
        }
        if matches!(&self.tool, Tool::Wire(w) if w.start.is_some()) {
            return false;
        }
        let Some((id, is_from, at)) = self.open_end_at(doc, page, raw, tolerance) else {
            return false;
        };
        let project = doc.project();
        let (Some(w), Some(route)) = (project.wire(id), crate::geometry::wire_points(project, id))
        else {
            return false;
        };
        let other = if is_from { w.to } else { w.from };
        let Some(other_at) = project.endpoint_position(other) else {
            return false;
        };
        // The route from the other end to the cap, without both ends.
        let mut corners: Vec<Point> = route[1..route.len() - 1].to_vec();
        if is_from {
            corners.reverse();
        }
        if !pull {
            corners.push(at);
        }
        self.proposals.clear();
        self.tool = Tool::Wire(WireTool {
            start: Some(Target::Endpoint(other, other_at)),
            corners,
            drag: pull,
            flip: false,
            aim: None,
            replacing: Some(id),
            pull,
            picked: false,
        });
        self.notice = None;
        true
    }

    /// Whether the pointer is on a pin a drag would connect from.
    pub fn pin_hovered(&self) -> bool {
        matches!(self.tool, Tool::Select)
            && matches!(self.target, Some(Target::Endpoint(Endpoint::Pin { .. }, _)))
    }

    /// Whether a wire is being dragged from a pin.
    pub fn dragging(&self) -> bool {
        matches!(&self.tool, Tool::Wire(w) if w.drag)
    }

    /// Stores the wire in progress from `start` to `end`: Corners lets the
    /// router join the points, Lines stores them exactly as drawn.
    pub(super) fn commit_wire(
        &mut self,
        doc: &mut Document,
        page: PageId,
        w: WireTool,
        start: Target,
        end: Target,
    ) -> Clicked {
        let mut corners = w.corners.clone();
        // A drag from a pin is always routed, in either mode (DESIGN.md §4).
        let mode = if w.drag {
            WiringMode::Corners
        } else {
            self.wire_mode
        };
        let replacing = w.replacing;
        let clash = crate::clash::clash_between(doc.project(), start, end);
        // The wire being replaced goes first and its numbering and colour
        // come back on the new one, all in this one undo step.
        let old = replacing.and_then(|id| doc.project().wire(id).cloned());
        // The cable core the old wire is on: removing the wire frees it.
        let core = replacing.and_then(|id| doc.project().core_of_wire(id));
        let swap = |tx: &mut novo_core::Tx<'_>, new: WireId| -> novo_core::Result<()> {
            if let Some((cable, index)) = core {
                tx.assign_core(cable, index, Some(new))?;
            }
            if let Some(old) = &old {
                tx.update::<novo_core::Wire>(new, |n| {
                    n.number = old.number.clone();
                    n.color = old.color.clone();
                    n.cross_section_mm2 = old.cross_section_mm2;
                    n.potential = old.potential;
                    n.properties = old.properties.clone();
                })?;
            }
            Ok(())
        };
        let result = match mode {
            WiringMode::Corners => {
                if w.flip {
                    let last = corners.last().copied().unwrap_or(start.position());
                    if let Some(e) = lines::flip_elbow(
                        doc.project(),
                        start,
                        corners.is_empty(),
                        last,
                        end.position(),
                    ) {
                        corners.push(e);
                    }
                }
                doc.transact(
                    if old.is_some() {
                        "Move wire end"
                    } else {
                        "Draw wire"
                    },
                    |tx| {
                        if let Some(id) = replacing {
                            tx.remove(AnyId::Wire(id))?;
                        }
                        let new = edit::draw_wire(tx, page, start, &corners, end)?;
                        swap(tx, new)?;
                        Ok(new)
                    },
                )
            }
            WiringMode::Lines => {
                corners.extend(clear_elbow(doc.project(), page, start, &corners, end));
                doc.transact(
                    if old.is_some() {
                        "Move wire end"
                    } else {
                        "Draw wire"
                    },
                    |tx| {
                        if let Some(id) = replacing {
                            tx.remove(AnyId::Wire(id))?;
                        }
                        let new = lines::draw_wire_exact(tx, page, start, &corners, end)?;
                        swap(tx, new)?;
                        Ok(new)
                    },
                )
            }
        };
        // A wire that could not be stored leaves the one in progress as it
        // was (a drag, which has nothing to go back to, ends).
        if result.is_ok() {
            self.tool = if w.drag {
                Tool::Select
            } else {
                Tool::Wire(WireTool::default())
            };
        } else if w.drag {
            self.tool = Tool::Select;
        }
        let clicked = self.finish(result.map(|(_, c)| c), None);
        self.clash = clash.filter(|c| {
            clicked == Clicked::Refused
                && self
                    .notice
                    .as_deref()
                    .is_some_and(|n| n.ends_with(&c.message()))
        });
        clicked
    }

    /// Whether the wire in progress may end at `end`, asked of the same
    /// overlap rule the commit uses, as the reason to show when it may not.
    pub(super) fn preflight(
        &self,
        project: &Project,
        page: PageId,
        w: &WireTool,
        start: Target,
        end: Target,
    ) -> std::result::Result<(), String> {
        if let Some(reason) = redundant_wire_reason(project, w.replacing, start, end) {
            return Err(reason);
        }
        let (a, b) = (start.position(), end.position());
        let lines = self.wire_mode == WiringMode::Lines && !w.drag;
        let corners = if lines {
            let mut vertices = w.corners.clone();
            vertices.extend(clear_elbow(project, page, start, &w.corners, end));
            let drawn = exact_bends(a, &vertices, b);
            let mut route = vec![a];
            route.extend(drawn.iter().copied());
            route.push(b);
            if lines::route_overlaps_itself(&route).is_some() {
                return Err(SELF_OVERLAP_NOTICE.into());
            }
            drawn
        } else {
            let mut corners = w.corners.clone();
            if w.flip && !w.drag {
                let last = corners.last().copied().unwrap_or(a);
                corners.extend(lines::flip_elbow(
                    project,
                    start,
                    w.corners.is_empty(),
                    last,
                    b,
                ));
            }
            corners
        };
        edit::check_draw(project, page, start, &corners, end).map_err(|r| overlap_notice(&r))
    }

    /// A double click with the Connect tool and no wire in progress starts
    /// a wire open at the pointer, on empty canvas only.
    pub(super) fn start_free(&mut self, doc: &Document) -> bool {
        let Some(mut at) = self.cursor else {
            return false;
        };
        // On another wire's open end the new wire starts at exactly that point, so the
        // two join there.
        if let Some((page, tolerance)) = self.hovered
            && let Some((_, _, end)) =
                self.open_end_at(doc, page, at, tolerance.max(self.grid * 1.1))
        {
            at = end;
        }
        let Tool::Wire(w) = &mut self.tool else {
            return false;
        };
        if w.start.is_some() || self.target.is_some() {
            return false;
        }
        w.start = Some(Target::Endpoint(Endpoint::Free { at }, at));
        self.notice = None;
        true
    }

    /// Enter or a double click: finishes on the last point of the wire in
    /// progress when that point is on a pin or a wire.
    pub(super) fn finish_wire_here(&mut self, doc: &mut Document, open_ok: bool) -> bool {
        let Tool::Wire(w) = self.tool.clone() else {
            return false;
        };
        let (Some(start), Some((page, tolerance))) = (w.start, self.hovered) else {
            return false;
        };
        let Some(&last) = w.corners.last() else {
            // A double click on a pin that has just started a wire has
            // nothing to finish yet, and nothing to complain about.
            if !open_ok {
                self.notice = Some("Click a pin or wire to finish".into());
            }
            return true;
        };
        let end = match target_at(doc.project(), page, last, tolerance) {
            Some(end) => end,
            // A double click on nothing leaves an open end.
            None if open_ok => {
                // On another wire's open end the wire ends at exactly that point, so
                // the two join there.
                let at = self
                    .open_end_at(doc, page, last, tolerance.max(self.grid * 1.1))
                    .map_or(last, |(_, _, end)| end);
                Target::Endpoint(Endpoint::Free { at }, at)
            }
            None => {
                self.notice = Some("The last point is not on a pin or a wire".into());
                return true;
            }
        };
        let mut rest = w;
        rest.corners.pop();
        if start == end {
            self.notice = Some("Pick a different end for the wire".into());
            return true;
        }
        if let Some(reason) = redundant_wire_reason(doc.project(), rest.replacing, start, end) {
            self.notice = Some(reason);
            return true;
        }
        self.commit_wire(doc, page, rest, start, end);
        true
    }

    /// Finishes the cable line: every wire on the page that is on no cable
    /// yet and that the line touches goes into [`Editor::take_cable_request`].
    pub(super) fn finish_cable(&mut self, doc: &Document, page: PageId, tolerance: f64) -> bool {
        let Tool::Cable(c) = &mut self.tool else {
            return false;
        };
        let points = std::mem::take(&mut c.points);
        let kind = c.kind;
        if self.route_lines {
            if points.len() < kind.clicks().unwrap_or(2) {
                self.notice = Some(
                    match kind {
                        LineKind::Wall => "Click two or more corners of the wall, then Enter",
                        LineKind::Room => "Click the corners of the room, then Enter",
                        LineKind::Tray => "Click two opposite corners of the bath",
                        LineKind::OpenShower => "Click where the water comes out",
                        LineKind::Calibrate => "Click both ends of the length you know",
                        LineKind::MoveCorner => "Click the corner, then where it goes",
                        _ => "Click two or more corners of the route, then Enter",
                    }
                    .into(),
                );
                return false;
            }
            self.notice = None;
            self.route_request = Some((kind, points));
            return true;
        }
        if points.len() < 2 {
            self.notice = Some("Click two or more points over the wires, then Enter".into());
            return false;
        }
        let project = doc.project();
        let wires: Vec<WireId> = project
            .page_contents(page)
            .wires
            .into_iter()
            .filter(|&w| project.cable_of_wire(w).is_none())
            .filter(|&w| {
                geometry::wire_points(project, w).is_some_and(|route| {
                    points.windows(2).any(|line| {
                        route
                            .windows(2)
                            .any(|seg| segments_touch(line[0], line[1], seg[0], seg[1], tolerance))
                    })
                })
            })
            .collect();
        if wires.is_empty() {
            self.notice = Some("The line touches no wire that is free for a cable".into());
            return false;
        }
        // A feed runs as one bundle: the free wires between the same two
        // parts as a wire the line touched are its other cores, so a line
        // over one of four wires takes all four.
        let ends = |w: WireId| -> Option<(SymbolId, SymbolId)> {
            let w = project.wire(w)?;
            let (a, b) = (w.from.as_pin()?.symbol, w.to.as_pin()?.symbol);
            Some(if a <= b { (a, b) } else { (b, a) })
        };
        let pairs: Vec<(SymbolId, SymbolId)> = wires.iter().filter_map(|&w| ends(w)).collect();
        let mut wires = wires;
        for w in project.page_contents(page).wires {
            if !wires.contains(&w)
                && project.cable_of_wire(w).is_none()
                && ends(w).is_some_and(|p| pairs.contains(&p))
            {
                wires.push(w);
            }
        }
        self.notice = None;
        self.cable_request = Some(wires);
        true
    }

    /// The part under the pointer and its pins a wire in progress could
    /// end on (not the pin it started from), in pin order.
    fn aim_candidates(&self, doc: &Document) -> Option<(SymbolId, Vec<(u16, Point)>)> {
        let (Tool::Wire(w), Some((page, _)), Some(raw)) =
            (&self.tool, self.hovered, self.hover_raw)
        else {
            return None;
        };
        w.start?;
        let project = doc.project();
        let symbol = part_at(project, page, raw)?;
        let s = project.symbol(symbol)?;
        let pins: Vec<(u16, Point)> = (0..s.pins.len() as u16)
            .filter(|&i| {
                !matches!(w.start, Some(Target::Endpoint(Endpoint::Pin { symbol: a, pin }, _))
                    if a == symbol && pin == i)
            })
            .filter_map(|i| s.pin_position(i).map(|p| (i, p)))
            .collect();
        (!pins.is_empty()).then_some((symbol, pins))
    }

    /// Tab while wiring: the next connection point of the part under the
    /// pointer. The first press takes the pin nearest the pointer.
    pub(super) fn next_pin(&mut self, doc: &Document) -> bool {
        let Some((symbol, pins)) = self.aim_candidates(doc) else {
            if matches!(&self.tool, Tool::Wire(w) if w.start.is_some()) {
                self.notice = Some("Move the pointer over a part to pick a pin".into());
                return true;
            }
            return false;
        };
        let raw = self.hover_raw.unwrap_or_default();
        let current = match &self.tool {
            Tool::Wire(w) => w.aim.filter(|(s, _)| *s == symbol).map(|(_, pin)| pin),
            _ => None,
        };
        let pick = match current.and_then(|pin| pins.iter().position(|(i, _)| *i == pin)) {
            Some(at) => pins[(at + 1) % pins.len()],
            None => nearest_pin(&pins, raw),
        };
        let name = doc
            .project()
            .symbol(symbol)
            .and_then(|s| s.pins.get(usize::from(pick.0)))
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let place = pins.iter().position(|(i, _)| *i == pick.0).unwrap_or(0) + 1;
        if let Tool::Wire(w) = &mut self.tool {
            w.aim = Some((symbol, pick.0));
        }
        let target = Target::Endpoint(
            Endpoint::Pin {
                symbol,
                pin: pick.0,
            },
            pick.1,
        );
        self.target = Some(target);
        self.cursor = Some(pick.1);
        self.notice = Some(format!(
            "Pin {name} ({place} of {}): Tab for the next, Enter or Q to end here",
            pins.len()
        ));
        true
    }

    /// Q while wiring: ends the wire on the part under the pointer, on the
    /// pin Tab picked or else the nearest one.
    pub(super) fn end_on_part(&mut self, doc: &mut Document) -> bool {
        let Some((symbol, pins)) = self.aim_candidates(doc) else {
            if matches!(&self.tool, Tool::Wire(w) if w.start.is_some()) {
                self.notice = Some("Move the pointer over a part to end the wire on it".into());
                return true;
            }
            return false;
        };
        let (Tool::Wire(w), Some((page, _)), Some(raw)) =
            (self.tool.clone(), self.hovered, self.hover_raw)
        else {
            return false;
        };
        let Some(start) = w.start else {
            return false;
        };
        let pick = w
            .aim
            .filter(|(s, _)| *s == symbol)
            .and_then(|(_, pin)| pins.iter().find(|(i, _)| *i == pin).copied())
            .unwrap_or_else(|| nearest_pin(&pins, raw));
        let end = Target::Endpoint(
            Endpoint::Pin {
                symbol,
                pin: pick.0,
            },
            pick.1,
        );
        if start == end {
            self.notice = Some("Pick a different end for the wire".into());
            return true;
        }
        self.commit_wire(doc, page, w, start, end);
        true
    }

    pub(super) fn finish(
        &mut self,
        result: novo_core::Result<ChangeSet>,
        select: Option<AnyId>,
    ) -> Clicked {
        match result {
            Ok(changes) => {
                self.changes.merge(&changes);
                self.notice = None;
                if let Some(id) = select {
                    self.select = Some(vec![id]);
                }
                Clicked::Edited
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                Clicked::Refused
            }
        }
    }
}

/// Lines: a wire that ends on a pin or wire not lined up with its last point bends once, along
/// the longer axis first. When that bend lies over another wire and the other one does not,
/// this is the other corner, to go in as the last point (F15-4: the click was refused until
/// the person added that corner by hand).
pub(super) fn clear_elbow(
    project: &Project,
    page: PageId,
    start: Target,
    corners: &[Point],
    end: Target,
) -> Option<Point> {
    let (a, b) = (start.position(), end.position());
    let last = corners.last().copied().unwrap_or(a);
    if (last.x - b.x).abs() < EPS || (last.y - b.y).abs() < EPS {
        return None;
    }
    let free = |vertices: &[Point]| {
        let bends = exact_bends(a, vertices, b);
        let mut route = vec![a];
        route.extend(bends.iter().copied());
        route.push(b);
        lines::route_overlaps_itself(&route).is_none()
            && edit::check_draw(project, page, start, &bends, end).is_ok()
    };
    if free(corners) {
        return None;
    }
    let usual = lock_axis(last, b);
    let other = if (usual.x - b.x).abs() < EPS {
        Point::new(last.x, b.y)
    } else {
        Point::new(b.x, last.y)
    };
    let mut vertices = corners.to_vec();
    vertices.push(other);
    free(&vertices).then_some(other)
}
