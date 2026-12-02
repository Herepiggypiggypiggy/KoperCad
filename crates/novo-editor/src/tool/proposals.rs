//! Facing-pin proposals: showing, stepping, accepting and declining.

use super::*;

impl Editor {
    /// The facing wires of `ghosts`, judged by what the pins are
    /// ([`crate::pinkind`]): different circuits are held back.
    pub(super) fn facing(
        &self,
        project: &novo_core::Project,
        ghosts: &[SymbolInstance],
    ) -> edit::Facing {
        edit::facing_checked(project, ghosts, &|s| self.outline(s), &|a, ai, b, bi| {
            let (Some(da), Some(db)) =
                (self.catalog.get(&a.symbol.0), self.catalog.get(&b.symbol.0))
            else {
                return crate::pinkind::Verdict::Wire;
            };
            let (Some(pa), Some(pb)) = (a.pins.get(ai as usize), b.pins.get(bi as usize)) else {
                return crate::pinkind::Verdict::Wire;
            };
            crate::pinkind::judge((da, &pa.name), (db, &pb.name))
        })
    }

    /// After a drop in [`ConnectMode::Draw`]: what was wired on its own and
    /// what was left alone and why, on the status line. The wires are part
    /// of the drop's undo step.
    pub(super) fn explain_facing(
        &mut self,
        doc: &Document,
        symbols: &[SymbolId],
        wires_before: usize,
    ) {
        if !self.auto_connect || self.connect != ConnectMode::Draw {
            return;
        }
        let project = doc.project();
        let placed: Vec<SymbolInstance> = symbols
            .iter()
            .filter_map(|&s| project.symbol(s).cloned())
            .collect();
        let found = self.facing(project, &placed);
        let drew = project.wires().count().saturating_sub(wires_before);
        let doubts: Vec<String> = found
            .held
            .iter()
            .filter(|h| h.possible)
            .map(|h| format!("{} ({})", pair_name(project, &h.wire), h.reason))
            .collect();
        let refused: Vec<_> = found.held.iter().filter(|h| !h.possible).collect();
        let held = held_notice(project, &doubts, &refused, "Not wired, check");
        let did = (drew > 0).then(|| {
            format!(
                "Connected {drew} facing pin pair{} that belong together (Ctrl+Z undoes them with the drop)",
                if drew == 1 { "" } else { "s" }
            )
        });
        self.wiring_note = match (did, held) {
            (Some(a), Some(b)) => Some(format!("{a}. {b}")),
            (a, b) => a.or(b),
        };
    }

    /// Proposes the facing-pin wires of symbols just dropped.
    pub(super) fn propose(&mut self, doc: &Document, symbols: &[SymbolId]) {
        if !self.auto_connect || self.connect != ConnectMode::Ask {
            return;
        }
        let project = doc.project();
        let placed: Vec<SymbolInstance> = symbols
            .iter()
            .filter_map(|&s| project.symbol(s).cloned())
            .collect();
        let found = self.facing(project, &placed);
        self.drop_proposals();
        self.proposals = found.wires;
        // Unusual pairs are asked about, with the reason on the status line.
        let mut doubts = Vec::new();
        for h in found.held.iter().filter(|h| h.possible) {
            doubts.push(format!("{} ({})", pair_name(project, &h.wire), h.reason));
            self.proposals.push(h.wire);
        }
        let refused: Vec<_> = found.held.iter().filter(|h| !h.possible).collect();
        self.wiring_note = held_notice(project, &doubts, &refused, "Check before accepting");
        self.proposal = 0;
        self.held = None;
    }

    /// The drawn extent of a placed symbol on its page.
    pub fn body(&self, sym: &SymbolInstance) -> Option<(Point, Point)> {
        let (a, b) = self.catalog.get(&sym.symbol.0)?.bounds();
        let corners = [[a[0], a[1]], [b[0], a[1]], [a[0], b[1]], [b[0], b[1]]]
            .map(|c| sym.placement.apply(Point::new(c[0], c[1])));
        let min = corners
            .iter()
            .fold(corners[0], |m, c| Point::new(m.x.min(c.x), m.y.min(c.y)));
        let max = corners
            .iter()
            .fold(corners[0], |m, c| Point::new(m.x.max(c.x), m.y.max(c.y)));
        Some((min, max))
    }

    /// The drawn lines of a placed symbol on its page, as segments: what a
    /// proposed wire may not run through. Curves are flattened; text and the
    /// empty space inside the bounding box do not count.
    pub fn outline(&self, sym: &SymbolInstance) -> Option<Vec<(Point, Point)>> {
        use novo_symbols::Graphic;
        let def = self.catalog.get(&sym.symbol.0)?;
        let at = |p: [f64; 2]| sym.placement.apply(Point::new(p[0], p[1]));
        let mut out = Vec::new();
        let mut chain = |pts: Vec<[f64; 2]>, closed: bool| {
            for w in pts.windows(2) {
                out.push((at(w[0]), at(w[1])));
            }
            if closed && pts.len() > 2 {
                out.push((at(pts[pts.len() - 1]), at(pts[0])));
            }
        };
        let curve = |c: [f64; 2], rx: f64, ry: f64, a0: f64, a1: f64| -> Vec<[f64; 2]> {
            const STEPS: usize = 24;
            (0..=STEPS)
                .map(|i| {
                    let a = (a0 + (a1 - a0) * i as f64 / STEPS as f64).to_radians();
                    [c[0] + rx * a.cos(), c[1] + ry * a.sin()]
                })
                .collect()
        };
        for g in &def.graphics {
            match g {
                Graphic::Line { from, to, .. } => chain(vec![*from, *to], false),
                Graphic::Polyline { points, closed, .. } => chain(points.clone(), *closed),
                Graphic::Rect { at: a, size, .. } => chain(
                    vec![
                        *a,
                        [a[0] + size[0], a[1]],
                        [a[0] + size[0], a[1] + size[1]],
                        [a[0], a[1] + size[1]],
                    ],
                    true,
                ),
                Graphic::Circle { center, r, .. } => {
                    chain(curve(*center, *r, *r, 0.0, 360.0), false)
                }
                Graphic::Ellipse { center, rx, ry, .. } => {
                    chain(curve(*center, *rx, *ry, 0.0, 360.0), false);
                }
                Graphic::Arc {
                    center,
                    r,
                    start,
                    end,
                    ..
                } => chain(curve(*center, *r, *r, *start, *end), false),
                Graphic::Text { .. } => {}
            }
        }
        Some(out)
    }

    /// The facing-pin wires the last drop proposes.
    pub fn proposals(&self) -> &[edit::FacingWire] {
        &self.proposals
    }

    /// Drops the proposals of the last drop. They belong to that drop only:
    /// a page change, undo or redo, or any other edit ends them, so Enter
    /// never draws a line the preview no longer shows.
    pub fn clear_proposals(&mut self) {
        self.drop_proposals();
        self.proposal = 0;
        self.held = None;
    }

    /// Empties the proposals and says so: they never vanish without a word.
    pub(super) fn drop_proposals(&mut self) {
        let n = self.proposals.len();
        if n > 0 {
            self.proposals.clear();
            self.dropped = Some(format!(
                "{n} proposed connection{} dropped (place the part again to see {})",
                if n == 1 { "" } else { "s" },
                if n == 1 { "it" } else { "them" },
            ));
        }
    }

    /// The highlighted proposal: the one Enter accepts and Delete declines.
    pub fn highlighted(&self) -> Option<usize> {
        (!self.proposals.is_empty()).then(|| self.proposal.min(self.proposals.len() - 1))
    }

    /// The pointer moved to `at`: the highlight follows it to the nearest
    /// proposal, unless Tab holds it there; the hold ends once the pointer
    /// travels more than `hold` (24 px in world units) from where it was
    /// (DESIGN.md §5).
    pub fn follow_pointer(&mut self, at: Point, hold: f64) {
        self.pointer = Some(at);
        match self.held {
            Some(None) => {
                self.held = Some(Some(at));
                return;
            }
            Some(Some(from)) if from.distance(at) <= hold => return,
            _ => self.held = None,
        }
        let nearest = self
            .proposals
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let (q, _) = crate::geometry::closest_on_segment(at, f.a, f.b);
                (i, q.distance(at))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, _)) = nearest {
            self.proposal = i;
        }
    }

    /// Tab: highlights the next proposal and holds it there.
    pub fn next_proposal(&mut self) -> bool {
        if self.proposals.is_empty() {
            return false;
        }
        self.proposal = (self.proposal + 1) % self.proposals.len();
        self.held = Some(self.pointer);
        true
    }

    /// Whether `at` is on the highlighted proposal, within `tolerance`.
    pub fn on_highlighted(&self, at: Point, tolerance: f64) -> bool {
        self.highlighted().is_some_and(|i| {
            let f = &self.proposals[i];
            let (q, _) = crate::geometry::closest_on_segment(at, f.a, f.b);
            q.distance(at) <= tolerance
        })
    }

    /// Delete on the highlighted proposal: declines it for good, as one
    /// undo step, drawing nothing; it is not proposed again.
    pub fn decline_proposal(&mut self, doc: &mut Document) -> bool {
        let Some(i) = self.highlighted() else {
            return false;
        };
        let proposal = self.proposals.remove(i);
        if self.proposal >= self.proposals.len() {
            self.proposal = 0;
        }
        let result = doc.transact("Decline connection", |tx| edit::decline(tx, &proposal));
        self.finish(result.map(|(_, c)| c), None) == Clicked::Edited
    }

    /// Accepts every proposal that still holds, in one undo step. Returns
    /// how many wires were drawn.
    pub fn accept_all_proposals(&mut self, doc: &mut Document) -> usize {
        let proposals = std::mem::take(&mut self.proposals);
        self.proposal = 0;
        self.held = None;
        if proposals.is_empty() {
            return 0;
        }
        let result = doc.transact("Connect all", |tx| {
            let mut drawn = 0;
            for proposal in &proposals {
                if edit::proposal_holds(tx.project(), proposal)
                    && edit::accept(tx, proposal)?.is_some()
                {
                    drawn += 1;
                }
            }
            Ok(drawn)
        });
        match result {
            Ok((drawn, changes)) => {
                self.changes.merge(&changes);
                self.notice = None;
                drawn
            }
            Err(e) => {
                self.notice = Some(e.to_string());
                0
            }
        }
    }

    /// Enter: accepts the highlighted proposal as one undo step.
    pub fn accept_proposal(&mut self, doc: &mut Document) -> bool {
        if self.proposals.is_empty() {
            return false;
        }
        let i = self.proposal.min(self.proposals.len() - 1);
        let proposal = self.proposals.remove(i);
        if self.proposal >= self.proposals.len() {
            self.proposal = 0;
        }
        // The pins moved or got a wire since the drop: what was shown is no
        // longer what Enter would draw, so the proposal just goes.
        if !edit::proposal_holds(doc.project(), &proposal) {
            return false;
        }
        let result = doc.transact("Connect", |tx| edit::accept(tx, &proposal));
        self.finish(result.map(|(_, c)| c), None) == Clicked::Edited
    }
}
