//! What the status bar says and what the preview shows.

use super::*;

impl Editor {
    /// Lines: the points the pointer would add to the wire in progress, up
    /// to the first line that would lie over another wire, which is returned
    /// as the reason. A pin or wire under the pointer ends the wire, with one
    /// right-angle bend when the last point is not lined up with it.
    fn lines_pending(
        &self,
        doc: &Document,
        page: PageId,
        w: &WireTool,
        cursor: Point,
    ) -> (Vec<Point>, Option<(Point, Point)>) {
        let Some(start) = w.start else {
            return (Vec::new(), None);
        };
        let last = w.corners.last().copied().unwrap_or(start.position());
        let points = match self.target {
            Some(end) => {
                let other = wires::clear_elbow(doc.project(), page, start, &w.corners, end);
                let mut v = exact_bends(last, other.as_slice(), cursor);
                v.push(cursor);
                v
            }
            None => vec![lock_axis(last, cursor)],
        };
        let mut legal = Vec::new();
        let mut so_far = vec![start.position()];
        so_far.extend(w.corners.iter().copied());
        let mut prev = last;
        for (i, &q) in points.iter().enumerate() {
            so_far.push(q);
            if let Some(stretch) = lines::route_overlaps_itself(&so_far) {
                return (legal, Some(stretch));
            }
            let from_pin = (w.corners.is_empty() && i == 0).then(|| pin_of(start));
            let to_pin = (i + 1 == points.len())
                .then(|| self.target.and_then(pin_of))
                .flatten();
            if let Err(r) =
                lines::check_leg(doc.project(), page, prev, q, from_pin.flatten(), to_pin)
            {
                return (legal, Some((r.from, r.to)));
            }
            legal.push(q);
            prev = q;
        }
        (legal, None)
    }

    /// What the next click would do, for the status bar (principle 8).
    pub fn status(&self, doc: &Document, page: PageId) -> String {
        let text = match &self.tool {
            // Quiet until something is in hand (DESIGN.md §3).
            Tool::Select if self.pin_hovered() => "Drag from the pin to connect".into(),
            Tool::Select => String::new(),
            Tool::Place(_) if self.pole_plan().is_some() => {
                let poles = self.pole_plan().map_or(0, |p| p.poles);
                format!(
                    "{poles}-pole · pitch {} mm · R/X turn · Esc cancels",
                    row::POLE_PITCH
                )
            }
            Tool::Place(_) if self.row.is_some() => {
                match self.row_plan(doc, page) {
                    Some((at, stopped, pitch)) => format!(
                        "Row ×{}, pitch {pitch} mm{} · +/- or wheel spacing · R/X turn · Esc cancels",
                        at.len(),
                        if stopped.is_some() {
                            " · stops before another device"
                        } else {
                            ""
                        }
                    ),
                    None => String::new(),
                }
            }
            Tool::Place(p) => {
                let name = self
                    .catalog
                    .get(&p.symbol)
                    .map_or(p.symbol.as_str(), |s| s.name.as_str());
                let tag = self.catalog.get(&p.symbol).and_then(|s| match classify(s) {
                    SymbolClass::Main { letter } | SymbolClass::Child { letter } => Some(match &p
                        .parent
                    {
                        Some(t) => naming::complete_tag(doc.project(), page, t).to_string(),
                        None => {
                            let letter = crate::catalog::letter_for(s, doc.project(), letter);
                            match (classify(s), self.cursor) {
                                (SymbolClass::Main { .. }, Some(at)) => naming::new_device_tag_at(
                                    doc.project(),
                                    page,
                                    letter,
                                    at,
                                    self.numbering,
                                ),
                                _ => naming::new_device_tag(
                                    doc.project(),
                                    page,
                                    letter,
                                    self.numbering,
                                ),
                            }
                            .to_string()
                        }
                    }),
                    _ => None,
                });
                match tag {
                    Some(tag) => format!(
                        "Click to place {name} as {tag} · R rotate · X mirror · Esc to stop"
                    ),
                    None => format!("Click to place {name} · R rotate · X mirror · Esc to stop"),
                }
            }
            Tool::Wire(w) if w.drag => "Release on a pin or wire to connect".into(),
            Tool::Wire(w) if w.start.is_none() => {
                "Click a pin, junction or wire to start a wire · Esc to stop".into()
            }
            Tool::Wire(w) if self.wire_mode == WiringMode::Lines && !w.drag => {
                let blocked = self.cursor.is_some_and(|c| {
                    self.lines_pending(doc, page, w, c)
                        .1
                        .is_some()
                });
                if blocked && w.corners.is_empty() {
                    // Nothing to take back yet: Backspace would drop the whole wire.
                    "Overlaps another wire · click empty space to go round · Esc cancels".into()
                } else if blocked {
                    "Overlaps another wire · Backspace takes back the last line".into()
                } else {
                    "Lines: click a pin to finish, empty space for a line · Backspace undo · Esc or right-click cancels"
                        .into()
                }
            }
            Tool::Wire(_) => {
                "Corners: click a pin to finish, empty space to bend · R flips · Backspace undo · Esc or right-click cancels"
                    .into()
            }
            Tool::Cable(c) if c.kind == LineKind::Wall && c.points.is_empty() => {
                "Wall: click its corners, Enter".into()
            }
            Tool::Cable(c) if c.kind == LineKind::Room && c.points.is_empty() => {
                "Room: click its corners, Enter; the outline closes by itself".into()
            }
            Tool::Cable(c) if c.kind == LineKind::Tray => {
                if c.points.is_empty() {
                    "Bath or tray: click one corner".into()
                } else {
                    "Click the opposite corner · Esc cancels".into()
                }
            }
            Tool::Cable(c) if c.kind == LineKind::OpenShower => {
                "Open shower: click where the water comes out".into()
            }
            Tool::Cable(c) if c.kind == LineKind::Calibrate => {
                if c.points.is_empty() {
                    "Set scale: click one end of a length you know".into()
                } else {
                    "Click the other end · Esc cancels".into()
                }
            }
            Tool::Cable(c) if c.kind == LineKind::MoveCorner => {
                if c.points.is_empty() {
                    "Move a corner: click the corner of a route or wall".into()
                } else {
                    "Click where the corner goes · Esc cancels".into()
                }
            }
            Tool::Cable(c) if c.points.is_empty() && self.route_lines => {
                "Cable route: click its corners from the board to the points, Enter".into()
            }
            Tool::Cable(c) if c.points.is_empty() => {
                "Cable: click over one wire of the feed, Enter".into()
            }
            Tool::Cable(_) => {
                "Click the next point · Enter or click the last point again to finish · Esc or right-click cancels"
                    .into()
            }
            Tool::Text if self.shape.is_some() => {
                let from = self.shape.as_ref().and_then(|s| s.from);
                match from {
                    None => "Click the first corner or end \u{b7} Esc cancels".into(),
                    Some(_) => "Click the opposite corner or the other end \u{b7} Esc takes the first back".into(),
                }
            }
            Tool::Text => "Text: click where it goes, then type · Esc cancels".into(),
            Tool::Paste(_) => {
                "Click to drop it · Esc cancels".into()
            }
            Tool::Move(m) => self.link_hint.clone().unwrap_or_else(|| {
                let wires = if m.carry {
                    String::new()
                } else {
                    match edit::detaching_ends(doc.project(), &m.ids) {
                        0 => String::new(),
                        1 => " · 1 wire end stays behind open".into(),
                        n => format!(" · {n} wire ends stay behind open"),
                    }
                };
                let shift = if m.carry {
                    "Shift: leave the wires"
                } else {
                    "Shift: take the wires along"
                };
                format!(
                    "Click to drop · R rotate · X mirror · {shift} · Esc cancels the move{wires}"
                )
            }),
        };
        let text = if self.proposals.is_empty() {
            text
        } else {
            let n = self.proposals.len();
            let what = if n == 1 {
                "1 connection proposed".to_string()
            } else {
                format!("{n} connections proposed")
            };
            [format!("{what} · ↵ accept · Tab next"), text]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let text = match &self.wiring_note {
            Some(n) if text.is_empty() => n.clone(),
            Some(n) => format!("{n} · {text}"),
            None => text,
        };
        match &self.notice {
            Some(n) if text.is_empty() => n.clone(),
            // The refusal of a start already says what to click: do not
            // repeat it in the same line.
            Some(n)
                if n == START_NOTICE
                    && matches!(&self.tool, Tool::Wire(w) if w.start.is_none()) =>
            {
                format!("{n} · Esc to stop")
            }
            // The hint may already say the same thing (Lines over a wire).
            Some(n) if text.starts_with(n.as_str()) => text,
            Some(n) => format!("{n} · {text}"),
            None => text,
        }
    }

    /// The wire tool's step for the guide: 0 start, 1 turn or finish while a
    /// wire is in progress, 2 when the pointer is on something to finish on.
    /// `None` when the wire tool is not on.
    pub fn wire_step(&self) -> Option<usize> {
        match &self.tool {
            Tool::Wire(w) if w.start.is_none() => Some(0),
            Tool::Wire(_) if self.target.is_some() => Some(2),
            Tool::Wire(_) => Some(1),
            _ => None,
        }
    }

    /// What to draw over the page for the active tool.
    pub fn preview(&self, doc: &Document, page: PageId) -> Preview {
        let mut preview = Preview {
            target: self.target.map(|t| t.position()),
            target_label: self.target.and_then(|t| target_label(doc.project(), t)),
            ..Preview::default()
        };
        if matches!(self.tool, Tool::Wire(_)) {
            preview.free_pins = free_pins(doc.project(), page);
        }
        let Some(cursor) = self.cursor else {
            return preview;
        };
        let project = doc.project();
        match &self.tool {
            Tool::Select => {}
            Tool::Text => {
                if let Some(ShapeInHand {
                    look,
                    from: Some(from),
                }) = &self.shape
                {
                    let to = cursor - *from;
                    let drawn = novo_symbols::page_shape::PageShape {
                        to: [to.x, to.y],
                        ..look.clone()
                    };
                    preview.paths = drawn
                        .strokes()
                        .into_iter()
                        .map(|line| {
                            line.into_iter()
                                .map(|[x, y]| *from + Point::new(x, y))
                                .collect()
                        })
                        .collect();
                }
            }
            Tool::Place(p) => {
                let pole_plan = self.pole_plan();
                let shown = pole_plan.as_ref().map_or(p.symbol.as_str(), |r| r.symbol);
                if let Some(symbol) = self.catalog.get(shown) {
                    preview.names = self.row_feed_names(doc, page);
                    let origins = match pole_plan.as_ref() {
                        Some(r) => vec![r.origin],
                        None => match self.row_plan(doc, page) {
                            Some((at, stopped, _)) => {
                                preview.refused = stopped.map(|origin| {
                                    row::bounds_on_page(
                                        symbol,
                                        &Placement {
                                            origin,
                                            rotation: p.rotation,
                                            mirrored: p.mirrored,
                                        },
                                    )
                                });
                                if at.is_empty() { vec![cursor] } else { at }
                            }
                            None => vec![cursor],
                        },
                    };
                    for origin in origins {
                        let dropped = Placement {
                            origin,
                            rotation: p.rotation,
                            mirrored: p.mirrored,
                        };
                        let symbol =
                            edit::through_form(project, &self.catalog, page, symbol, dropped);
                        let (bridges, pass_through) = model_groups(symbol);
                        let placement = edit::feed_onto_pin(project, page, symbol, dropped);
                        preview.symbols.push(SymbolInstance {
                            id: SymbolId::from(PREVIEW_ID),
                            page,
                            symbol: SymbolKey(symbol.id.clone()),
                            placement,
                            role: SymbolRole::Unassigned,
                            pins: model_pins(symbol),
                            bridges,
                            pass_through,
                            feeds: Vec::new(),
                            properties: Default::default(),
                        });
                    }
                }
            }
            Tool::Cable(c) => {
                if !c.points.is_empty() {
                    preview.wire.extend(c.points.iter().copied());
                    preview.wire.push(cursor);
                }
            }
            Tool::Wire(w) => {
                if let Some(start) = w.start {
                    let a = start.position();
                    preview.wire.push(a);
                    if self.wire_mode == WiringMode::Lines && !w.drag {
                        let (legal, refusal) = self.lines_pending(doc, page, w, cursor);
                        preview.wire.extend(w.corners.iter().copied());
                        preview.wire.extend(legal);
                        preview.blocked.extend(refusal);
                    } else {
                        let from = match start {
                            Target::Endpoint(e, _) => endpoint_direction(project, e),
                            Target::Wire(..) => None,
                        };
                        let to = match self.target {
                            Some(Target::Endpoint(e, _)) => endpoint_direction(project, e),
                            _ => None,
                        };
                        // The elbow R flips is built toward the point the wire
                        // ends at: the target's position, as the commit does.
                        let corners_toward = |to_point: Point| {
                            let mut corners = w.corners.clone();
                            if w.flip {
                                let last = corners.last().copied().unwrap_or(a);
                                corners.extend(lines::flip_elbow(
                                    project,
                                    start,
                                    w.corners.is_empty(),
                                    last,
                                    to_point,
                                ));
                            }
                            corners
                        };
                        // On a pin or wire the preview is the route the click
                        // would store, nudged clear of other wires as the
                        // commit does; elsewhere (or when refused) the plain one.
                        let planned = self.target.and_then(|end| {
                            let corners = corners_toward(end.position());
                            edit::planned_bends(project, page, start, &corners, end)
                                .ok()
                                .map(|bends| (bends, end.position()))
                        });
                        let (bends, end_at) = planned.unwrap_or_else(|| {
                            let corners = corners_toward(cursor);
                            (route_through(a, from, &corners, cursor, to), cursor)
                        });
                        preview.wire.extend(bends);
                        preview.wire.push(end_at);
                        // A drag from a pin is the quick connection: the router
                        // picks the route, so there is no piece to place.
                        if !w.drag {
                            preview.piece =
                                pending_piece(project, page, &preview.wire, self.target);
                        }
                    }
                }
            }
            Tool::Paste(p) => {
                let by = p.hold.unwrap_or(cursor) - p.origin;
                preview.symbols = p
                    .symbols
                    .iter()
                    .map(|s| {
                        let mut s = s.clone();
                        s.id = SymbolId::from(PREVIEW_ID);
                        s.page = page;
                        s.placement.origin = s.placement.origin + by;
                        s
                    })
                    .collect();
                preview.paths = p
                    .paths
                    .iter()
                    .map(|path| path.iter().map(|&q| q + by).collect())
                    .collect();
            }
            Tool::Move(m) => {
                preview.moving = m.ids.clone();
                preview.symbols = move_ghosts(project, m, cursor, self.grid);
            }
        }
        if !self.proposals.is_empty() {
            preview.proposals = self.proposals.iter().map(|f| (f.a, f.b)).collect();
            preview.current = Some(self.proposal.min(self.proposals.len() - 1));
        } else if matches!(self.tool, Tool::Place(_) | Tool::Move(_))
            && self.auto_connect
            && self.connect != ConnectMode::Never
        {
            let found = self.facing(project, &preview.symbols);
            let ask = self.connect == ConnectMode::Ask;
            preview.proposals = found
                .wires
                .iter()
                .chain(
                    found
                        .held
                        .iter()
                        .filter(|h| ask && h.possible)
                        .map(|h| &h.wire),
                )
                .map(|f| (f.a, f.b))
                .collect();
        }
        preview
    }
}
