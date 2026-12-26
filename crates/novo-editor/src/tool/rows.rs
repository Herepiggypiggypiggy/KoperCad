//! Dragging a row of symbols.

use super::*;

impl Editor {
    /// A press with a symbol on the pointer: a drag from here places a row
    /// (DESIGN.md §4, "Placing a row"). `false` when there is nothing to
    /// place in a row (no symbol, or a child symbol of a given device).
    pub fn begin_row(&mut self) -> bool {
        let (Tool::Place(p), Some(at)) = (&self.tool, self.cursor) else {
            return false;
        };
        if p.parent.is_some() {
            return false;
        }
        self.drop_proposals();
        self.row = Some(RowDrag::new(at));
        true
    }

    /// Whether a row is being dragged out.
    pub fn row_active(&self) -> bool {
        self.row.is_some() && matches!(self.tool, Tool::Place(_))
    }

    /// The pointer moved during a row drag.
    pub fn row_follow(&mut self, pointer: Point, hysteresis: f64) {
        if let Some(r) = &mut self.row {
            r.follow(pointer, hysteresis);
        }
    }

    /// `+` or `-` (or the wheel) during a row drag: one grid step wider or
    /// narrower.
    pub fn row_step(&mut self, delta: i32) {
        if let Some(r) = &mut self.row {
            r.extra_steps += delta;
        }
    }

    /// Where the row's symbols go now and the position it stopped before.
    pub(super) fn row_plan(
        &self,
        doc: &Document,
        page: PageId,
    ) -> Option<(Vec<Point>, Option<Point>, f64)> {
        let (Tool::Place(p), Some(r)) = (&self.tool, &self.row) else {
            return None;
        };
        let symbol = self.catalog.get(&p.symbol)?;
        let placement = Placement {
            origin: r.press,
            rotation: p.rotation,
            mirrored: p.mirrored,
        };
        // A row of terminals matches the strip it joins.
        let strip_pitch = match classify(symbol) {
            SymbolClass::Terminal { .. } => edit::adjacent_strip(doc.project(), page, r.press)
                .and_then(|strip| row::strip_pitch(doc.project(), page, strip, r, self.grid)),
            _ => None,
        };
        let pitch = row::pitch(symbol, &placement, r, self.grid, strip_pitch);
        let (at, stopped) = row::positions(
            doc.project(),
            &self.catalog,
            page,
            symbol,
            placement,
            r,
            pitch,
        );
        Some((at, stopped, pitch))
    }

    /// A drag with a 1-pole symbol along its pole axis places one
    /// multi-pole symbol (poles at the strip pitch), not several 1-poles.
    pub(super) fn pole_plan(&self) -> Option<row::PoleRow> {
        let (Tool::Place(p), Some(r)) = (&self.tool, &self.row) else {
            return None;
        };
        let placement = Placement {
            origin: r.press,
            rotation: p.rotation,
            mirrored: p.mirrored,
        };
        row::pole_row(&p.symbol, &placement, r)
    }

    /// Release: places the whole row as one undo step (a drag that never
    /// got past one pitch places the single symbol).
    pub fn end_row(&mut self, doc: &mut Document, page: PageId) -> Clicked {
        self.end_row_as(doc, page, false)
    }

    /// Like [`Editor::end_row`]. A row of contacts (secondary functions) is
    /// one device with that many contacts, named by the first one; with
    /// `separate` (Alt held) each contact gets its own device instead.
    pub fn end_row_as(&mut self, doc: &mut Document, page: PageId, separate: bool) -> Clicked {
        if let (Some(poles), Tool::Place(p)) = (self.pole_plan(), self.tool.clone()) {
            self.row = None;
            let multi = PlaceTool {
                symbol: poles.symbol.to_owned(),
                ..p
            };
            return self.commit_place(doc, page, &multi, poles.origin);
        }
        let Some((at, _, _)) = self.row_plan(doc, page) else {
            self.row = None;
            return Clicked::Unhandled;
        };
        let Tool::Place(p) = self.tool.clone() else {
            self.row = None;
            return Clicked::Unhandled;
        };
        let press = self.row.take().map_or(Point::ZERO, |r| r.press);
        if at.len() <= 1 {
            return self.commit_place(doc, page, &p, at.first().copied().unwrap_or(press));
        }
        let Some(symbol) = self.catalog.get(&p.symbol).cloned() else {
            return Clicked::Refused;
        };
        let label = format!("Place {} x{}", symbol.name, at.len());
        let result = doc.transact(label, |tx| {
            self.place_row(tx, page, &p, &symbol, &at, separate)
        });
        let ids = result.as_ref().ok().map(|(ids, _)| ids.clone());
        if result.is_ok() {
            self.catalog.used(&p.symbol);
        }
        let r = self.finish(result.map(|(_, c)| c), None);
        if let Some(ids) = ids {
            self.propose(doc, &ids);
        }
        r
    }

    /// The places of a row, as one transaction: shared by the drop and by the
    /// preview that names the feeds.
    fn place_row(
        &self,
        tx: &mut novo_core::Tx<'_>,
        page: PageId,
        p: &PlaceTool,
        symbol: &novo_symbols::Symbol,
        at: &[Point],
        separate: bool,
    ) -> novo_core::Result<Vec<SymbolId>> {
        let mut options = PlaceOptions {
            parent: None,
            auto_connect: self.auto_connect,
            numbering: self.numbering,
            ..PlaceOptions::default()
        };
        let joins = !separate && matches!(classify(symbol), SymbolClass::Child { .. });
        let defaults = self.catalog.device_defaults(&p.symbol).cloned();
        let mut ids = Vec::new();
        for &origin in at {
            let placement = Placement {
                origin,
                rotation: p.rotation,
                mirrored: p.mirrored,
            };
            // A terminal dragged across the wires of a cable is feed-through on each.
            let symbol = edit::through_form(tx.project(), &self.catalog, page, symbol, placement);
            let placement = edit::feed_onto_pin(tx.project(), page, symbol, placement);
            let id = edit::place(tx, page, symbol, placement, &options)?;
            // The contacts of one drag belong to the device the first
            // one created: it takes the next free contact numbers.
            if joins && options.parent.is_none() {
                options.parent = tx
                    .project()
                    .symbol(id)
                    .and_then(|s| s.device())
                    .and_then(|d| tx.project().device(d))
                    .map(|d| d.tag.clone());
            }
            if let Some(defaults) = &defaults {
                edit::apply_device_defaults(tx, id, defaults)?;
            }
            // The whole row is one strip, wherever its first terminal went.
            if options.strip.is_none() {
                options.strip = edit::strip_of_symbol(tx.project(), id);
            }
            ids.push(id);
        }
        self.draw_facing(tx, &ids);
        Ok(ids)
    }

    /// While a row of potential feeds is dragged out: the name each feed would
    /// get on release, above its place. Worked out by placing the row on a
    /// copy of the document, so it says what the drop will do (SO-24).
    pub(super) fn row_feed_names(&self, doc: &Document, page: PageId) -> Vec<(Point, String)> {
        let (Tool::Place(p), Some((at, _, _))) = (&self.tool, self.row_plan(doc, page)) else {
            return Vec::new();
        };
        let Some(symbol) = self.catalog.get(&p.symbol) else {
            return Vec::new();
        };
        if classify(symbol) != SymbolClass::PotentialFeed {
            return Vec::new();
        }
        let mut trial = doc.clone();
        let Ok((ids, _)) = trial.transact("Preview row", |tx| {
            self.place_row(tx, page, p, symbol, &at, false)
        }) else {
            return Vec::new();
        };
        let project = trial.project();
        ids.iter()
            .filter_map(|id| {
                let origin = project.symbol(*id)?.placement.origin;
                let SymbolRole::PotentialFeed { potential } = project.symbol(*id)?.role else {
                    return None;
                };
                let name = project.potential(potential)?.name.clone();
                Some((origin, name))
            })
            .collect()
    }
}
