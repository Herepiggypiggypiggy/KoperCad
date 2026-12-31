//! Pointer: hover, click and placing.

use super::*;

impl Editor {
    /// The pointer moved to `raw` (page millimetres). `tolerance` is the
    /// pick radius in millimetres at the current zoom.
    pub fn hover(&mut self, doc: &Document, page: PageId, raw: Point, tolerance: f64) {
        self.hovered = Some((page, tolerance));
        self.hover_raw = Some(raw);
        let project = doc.project();
        self.target = match &self.tool {
            Tool::Wire(_) => target_at(project, page, raw, tolerance),
            // A pin wins over the symbol body near it: dragging from it
            // connects (DESIGN.md §4).
            Tool::Select => target_at(project, page, raw, tolerance).filter(|t| {
                matches!(
                    t,
                    Target::Endpoint(Endpoint::Pin { .. } | Endpoint::Junction { .. }, _)
                )
            }),
            _ => None,
        };
        // A wire is joined on the grid, not wherever the pointer crosses it.
        if let Some(Target::Wire(w, q)) = self.target {
            let at = geometry::snap_along_wire(project, w, q, self.grid);
            self.target = Some(Target::Wire(w, at));
        }
        // The pin Tab picked stays the target while the pointer is on its
        // part; leaving the part forgets it.
        if let Tool::Wire(w) = &mut self.tool
            && let Some((symbol, pin)) = w.aim
        {
            match (
                part_at(project, page, raw),
                project.symbol(symbol).and_then(|s| s.pin_position(pin)),
            ) {
                (Some(under), Some(at)) if under == symbol => {
                    self.target = Some(Target::Endpoint(Endpoint::Pin { symbol, pin }, at));
                }
                _ => w.aim = None,
            }
        }
        // Measuring takes the place that was pointed at, not the grid's.
        let measuring = matches!(&self.tool, Tool::Cable(c) if c.kind == LineKind::Calibrate);
        self.cursor = Some(match self.target {
            Some(t) => t.position(),
            None if measuring => raw,
            None => snap(raw, self.grid),
        });
    }

    /// A primary click at `raw`.
    pub fn click(
        &mut self,
        doc: &mut Document,
        page: PageId,
        raw: Point,
        tolerance: f64,
    ) -> Clicked {
        self.hover(doc, page, raw, tolerance);
        let Some(at) = self.cursor else {
            return Clicked::Unhandled;
        };
        // Clicking elsewhere leaves proposals unaccepted.
        self.drop_proposals();
        match self.tool.clone() {
            // A click on a pin starts a wire there, with no tool switch; the
            // next click continues it.
            Tool::Select => match self.target {
                Some(start @ Target::Endpoint(Endpoint::Pin { .. }, _)) => {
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
                    Clicked::Step
                }
                _ => Clicked::Unhandled,
            },
            Tool::Place(p) => self.commit_place(doc, page, &p, at),
            Tool::Paste(_) => {
                self.paste_request = Some(at);
                self.tool = Tool::Select;
                self.notice = None;
                Clicked::Step
            }
            Tool::Text if self.shape.is_some() => match self.shape.take() {
                Some(hand) => self.shape_click(doc, page, hand, at),
                None => Clicked::Unhandled,
            },
            Tool::Text => {
                self.text_request = Some(at);
                self.tool = Tool::Select;
                self.notice = None;
                Clicked::Step
            }
            Tool::Wire(mut w) => {
                let target = self.target;
                match (w.start, target) {
                    (None, Some(t)) => {
                        w.start = Some(t);
                        self.tool = Tool::Wire(w);
                        self.notice = None;
                        Clicked::Step
                    }
                    (None, None) => {
                        self.notice = Some(START_NOTICE.into());
                        Clicked::Refused
                    }
                    (Some(start), None) if w.drag && w.pull => {
                        // A pulled end released on nothing stays open there.
                        let end = Target::Endpoint(Endpoint::Free { at }, at);
                        if end.position().approx_eq(start.position(), EPS) {
                            self.tool = Tool::Select;
                            return Clicked::Step;
                        }
                        self.commit_wire(doc, page, w, start, end)
                    }
                    (Some(_), None) if w.drag => {
                        // A drag released on nothing connects nothing.
                        self.tool = Tool::Select;
                        Clicked::Step
                    }
                    (Some(start), None) => {
                        let last = w.corners.last().copied().unwrap_or(start.position());
                        match self.wire_mode {
                            WiringMode::Corners => {
                                if w.flip
                                    && let Some(e) = lines::flip_elbow(
                                        doc.project(),
                                        start,
                                        w.corners.is_empty(),
                                        last,
                                        at,
                                    )
                                {
                                    w.corners.push(e);
                                }
                                w.flip = false;
                                w.corners.push(at);
                            }
                            WiringMode::Lines => {
                                let p = lock_axis(last, at);
                                if p.approx_eq(last, EPS) {
                                    self.notice =
                                        Some("Move away from the last point to draw a line".into());
                                    return Clicked::Refused;
                                }
                                let mut so_far = vec![start.position()];
                                so_far.extend(w.corners.iter().copied());
                                so_far.push(p);
                                if lines::route_overlaps_itself(&so_far).is_some() {
                                    self.notice = Some(SELF_OVERLAP_NOTICE.into());
                                    return Clicked::Refused;
                                }
                                let from_pin = (w.corners.is_empty()).then(|| pin_of(start));
                                let check = lines::check_leg(
                                    doc.project(),
                                    page,
                                    last,
                                    p,
                                    from_pin.flatten(),
                                    None,
                                );
                                if let Err(r) = check {
                                    self.notice = Some(overlap_notice(&r));
                                    return Clicked::Refused;
                                }
                                w.corners.push(p);
                            }
                        }
                        self.tool = Tool::Wire(w);
                        self.notice = None;
                        Clicked::Step
                    }
                    (Some(start), Some(end)) => {
                        if start == end {
                            if w.drag {
                                self.tool = Tool::Select;
                                return Clicked::Step;
                            }
                            self.notice = Some("Pick a different end for the wire".into());
                            return Clicked::Refused;
                        }
                        // Ask first: a refused final click keeps the wire in
                        // progress instead of discarding every point.
                        if let Err(reason) = self.preflight(doc.project(), page, &w, start, end) {
                            self.notice = Some(reason);
                            if w.drag {
                                self.tool = Tool::Select;
                            }
                            return Clicked::Refused;
                        }
                        self.commit_wire(doc, page, w, start, end)
                    }
                }
            }
            Tool::Cable(mut c) => {
                // Clicking the last point again finishes the line.
                if c.points.last().is_some_and(|&last| last == at) {
                    self.tool = Tool::Cable(c);
                    return if self.finish_cable(doc, page, tolerance) {
                        Clicked::Step
                    } else {
                        Clicked::Refused
                    };
                }
                c.points.push(at);
                // Some lines are complete after a set number of clicks.
                let done = c.kind.clicks() == Some(c.points.len());
                self.tool = Tool::Cable(c);
                self.notice = None;
                if done {
                    self.finish_cable(doc, page, tolerance);
                }
                Clicked::Step
            }
            Tool::Move(m) => {
                let delta = at - m.from;
                let grid = self.grid;
                let open_before = edit::open_end_count(doc.project());
                let wires_before = doc.project().wires().count();
                let result = doc.transact("Move", |tx| {
                    if delta != Point::ZERO {
                        let how = Transform::Move(delta);
                        if m.carry {
                            edit::transform_interactive(tx, &m.ids, how)?;
                        } else {
                            edit::transform_detached(tx, &m.ids, how)?;
                        }
                    }
                    let pivot = edit::pivot(tx.project(), &m.ids, grid);
                    if let Some(c) = pivot {
                        for _ in 0..m.turns {
                            edit::transform_interactive(tx, &m.ids, Transform::Rotate(c))?;
                        }
                        if m.mirrored {
                            edit::transform_interactive(tx, &m.ids, Transform::Mirror(c))?;
                        }
                    }
                    // The move lands on the grid, whatever the parts were
                    // standing on: the delta is a whole number of steps, so a
                    // part that began off the grid would stay off it and its
                    // pins would miss every wire and every facing pin.
                    edit::snap_to_grid(tx, &m.ids, grid)?;
                    // Nothing is put on top of another device: the whole move is
                    // taken back, with the reason.
                    if let Some(reason) =
                        self.device_clash(tx.project(), page, &edit::symbols_in(&m.ids))
                    {
                        return Err(reason);
                    }
                    if self.auto_connect {
                        edit::settle(tx, &edit::symbols_in(&m.ids))?;
                        self.draw_facing(tx, &edit::symbols_in(&m.ids));
                    }
                    Ok(())
                });
                self.tool = Tool::Select;
                let r = self.finish(result.map(|(_, c)| c), None);
                if r == Clicked::Edited {
                    self.propose(doc, &edit::symbols_in(&m.ids));
                    self.explain_facing(doc, &edit::symbols_in(&m.ids), wires_before);
                    let left = edit::open_end_count(doc.project()).saturating_sub(open_before);
                    if left > 0 {
                        self.notice = Some(if left == 1 {
                            "1 wire end left open".into()
                        } else {
                            format!("{left} wire ends left open")
                        });
                    }
                }
                self.select = Some(m.ids);
                r
            }
        }
    }

    /// The refusal for a symbol that would lie on another device's symbol, in
    /// the project as the edit has left it.
    fn device_clash(
        &self,
        project: &Project,
        page: PageId,
        mine: &[SymbolId],
    ) -> Option<novo_core::ModelError> {
        if let Some(reason) = row::sheet_clash(project, &self.catalog, page, mine) {
            return Some(novo_core::ModelError::Refused {
                what: "Not placed".into(),
                reason,
            });
        }
        let (a, b) = row::device_clash(project, &self.catalog, page, mine)?;
        let tag = |s: SymbolId| {
            project
                .symbol(s)
                .and_then(|s| match s.role {
                    SymbolRole::Device { device, .. } => project.device(device),
                    _ => None,
                })
                .map_or_else(|| "a device".to_owned(), |d| d.tag.to_string())
        };
        Some(novo_core::ModelError::Refused {
            what: "Not placed".into(),
            reason: format!("{} would lie on {}", tag(a), tag(b)),
        })
    }

    pub(super) fn commit_place(
        &mut self,
        doc: &mut Document,
        page: PageId,
        p: &PlaceTool,
        at: Point,
    ) -> Clicked {
        let Some(symbol) = self.catalog.get(&p.symbol).cloned() else {
            return Clicked::Refused;
        };
        // A symbol outside the frame prints nowhere: it is placed, and the
        // status line says so.
        let outside = doc.project().page(page).is_some_and(|pg| {
            let (w, h) = pg.format.size_mm();
            at.x < 0.0 || at.y < 0.0 || at.x > w || at.y > h
        });
        let dropped = Placement {
            origin: at,
            rotation: p.rotation,
            mirrored: p.mirrored,
        };
        let symbol =
            edit::through_form(doc.project(), &self.catalog, page, &symbol, dropped).clone();
        let placement = edit::feed_onto_pin(doc.project(), page, &symbol, dropped);
        let options = PlaceOptions {
            parent: p.parent.clone(),
            auto_connect: self.auto_connect,
            numbering: self.numbering,
            renumber_before_first: true,
            ..PlaceOptions::default()
        };
        if let Some(parent) = &options.parent {
            let tag = naming::complete_tag(doc.project(), page, parent);
            let project = doc.project();
            let device = project.devices_by_tag(&tag).first().copied();
            match (classify(&symbol), device) {
                (SymbolClass::Child { .. }, None) => {
                    self.notice = Some(format!("No device {tag}; place it first"));
                    return Clicked::Refused;
                }
                // A device has one main function (DESIGN.md: the coil is
                // where its contacts are referenced from).
                (SymbolClass::Main { .. }, Some(device)) => {
                    if let Some(main) =
                        edit::main_symbol(project, device).and_then(|s| project.symbol(s))
                    {
                        let page = project.page(main.page).map_or("", |p| p.name.as_str());
                        self.notice = Some(format!(
                            "{tag} already has its main function on page {page}; \
                             place a contact with `no {tag}`"
                        ));
                        return Clicked::Refused;
                    }
                }
                _ => {}
            }
        }
        let wires_before = doc.project().wires().count();
        let defaults = self.catalog.device_defaults(&p.symbol).cloned();
        let result = doc.transact(format!("Place {}", symbol.name), |tx| {
            let id = edit::place(tx, page, &symbol, placement, &options)?;
            if let Some(reason) = self.device_clash(tx.project(), page, &[id]) {
                return Err(reason);
            }
            if let Some(defaults) = &defaults {
                edit::apply_device_defaults(tx, id, defaults)?;
            }
            self.draw_facing(tx, &[id]);
            Ok(id)
        });
        let placed = result.as_ref().ok().map(|(id, _)| AnyId::Symbol(*id));
        if let Ok((id, _)) = &result {
            self.catalog.used(&p.symbol);
            if let Some(SymbolRole::Terminal { terminals }) =
                doc.project().symbol(*id).map(|s| &s.role)
            {
                self.strip = terminals
                    .first()
                    .and_then(|t| doc.project().terminal(*t))
                    .map(|t| t.strip);
            }
        }
        let r = self.finish(result.map(|(_, c)| c), placed);
        if let Some(AnyId::Symbol(s)) = placed {
            self.propose(doc, &[s]);
            self.explain_facing(doc, &[s], wires_before);
            if outside {
                self.notice = Some("Placed outside the sheet: it will not print".to_owned());
            }
        }
        r
    }
}
