//! Edits on the selection: labels, wire parts, moving, deleting, renaming, linking and potentials.

use super::*;
use novo_core::{Junction, Text, Wire};
use std::collections::BTreeSet;

/// Which way [`Editor::align_selection`] lines symbols up. Positions are the symbols'
/// own origins, so like symbols end up with their pins in line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
    /// Even horizontal steps between the outermost two.
    Across,
    /// Even vertical steps between the outermost two.
    Down,
}

impl Align {
    /// The fewest symbols that give it something to do.
    pub fn needs(self) -> usize {
        match self {
            Self::Across | Self::Down => 3,
            _ => 2,
        }
    }
}

impl Editor {
    /// How far a label dragged from `from` to `to` moves: both ends snap to
    /// the grid, as a moved symbol does.
    pub fn label_delta(&self, from: Point, to: Point) -> Point {
        snap(to, self.grid) - snap(from, self.grid)
    }

    /// Moves one label by `delta`, one undo step. The thing it names stays.
    pub fn move_label(
        &mut self,
        doc: &mut Document,
        page: PageId,
        source: &LabelSource,
        delta: Point,
    ) -> bool {
        if delta == Point::ZERO {
            return false;
        }
        self.run(doc, "Move label", |tx| {
            match source {
                LabelSource::Record(id) => {
                    let mut placement = tx
                        .project()
                        .text(*id)
                        .map(|t| t.placement)
                        .ok_or(novo_core::ModelError::NotFound(AnyId::Text(*id)))?;
                    placement.offset = placement.offset + delta;
                    tx.move_text(*id, placement)
                }
                // A note's offset is worked out from the scene it is drawn
                // in: see `set_note_offset`.
                LabelSource::Note(_) => Ok(()),
                LabelSource::Drawn {
                    owner,
                    content,
                    at,
                    anchor,
                } => {
                    let id = tx.add_text(
                        page,
                        content.clone(),
                        TextPlacement {
                            anchor: *anchor,
                            ..Default::default()
                        },
                        Some(*owner),
                    )?;
                    // The offset is from the host's own origin, whatever
                    // the host is: read it back instead of knowing it.
                    let origin = tx
                        .project()
                        .text_position(id)
                        .ok_or(novo_core::ModelError::NotFound(AnyId::Text(id)))?;
                    tx.move_text(
                        id,
                        TextPlacement {
                            offset: *at + delta - origin,
                            anchor: *anchor,
                            ..Default::default()
                        },
                    )
                }
            }
        })
    }

    /// Puts a symbol's note `offset` mm from its default place, or back
    /// there for `None`, one undo step. The note then stays where it was put
    /// whatever is drawn around it.
    #[cfg(feature = "art")]
    pub fn set_note_offset(
        &mut self,
        doc: &mut Document,
        symbol: SymbolId,
        offset: Option<Point>,
    ) -> bool {
        use novo_canvas::model::{NOTE_DX, NOTE_DY};
        use novo_core::{SymbolInstance, Value};
        self.run(doc, "Move note", |tx| {
            tx.update::<SymbolInstance>(symbol, |s| match offset {
                Some(o) => {
                    s.properties.insert(NOTE_DX.into(), Value::Float(o.x));
                    s.properties.insert(NOTE_DY.into(), Value::Float(o.y));
                }
                None => {
                    s.properties.remove(NOTE_DX);
                    s.properties.remove(NOTE_DY);
                }
            })
        })
    }

    /// Puts the notes of the selected symbols back to their default
    /// places, one undo step. False when none of them was moved.
    #[cfg(feature = "art")]
    pub fn reset_notes(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        use novo_canvas::model::{NOTE_DX, NOTE_DY};
        let moved: Vec<SymbolId> = selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .filter(|s| {
                doc.project().symbol(*s).is_some_and(|s| {
                    s.properties.contains_key(NOTE_DX) || s.properties.contains_key(NOTE_DY)
                })
            })
            .collect();
        if moved.is_empty() {
            self.notice = Some("No moved note on the selection".into());
            return false;
        }
        self.run(doc, "Reset note position", |tx| {
            for s in &moved {
                tx.update::<novo_core::SymbolInstance>(*s, |s| {
                    s.properties.remove(NOTE_DX);
                    s.properties.remove(NOTE_DY);
                })?;
            }
            Ok(())
        })
    }

    /// Drops a dragged wire part `delta` further on, one undo step.
    pub fn move_wire_part(
        &mut self,
        doc: &mut Document,
        wire: WireId,
        kind: edit::PartKind,
        delta: Point,
    ) -> bool {
        if delta == Point::ZERO {
            return false;
        }
        let square = self.wire_mode == WiringMode::Corners;
        self.run(doc, "Move wire", |tx| {
            edit::move_wire_part(tx, wire, kind, delta, square)
        })
    }

    /// The route a wire would have with a part dragged by `delta`: what the
    /// drop will store, in the current wiring mode.
    pub fn moved_route(
        &self,
        doc: &Document,
        wire: WireId,
        kind: edit::PartKind,
        delta: Point,
    ) -> Option<Vec<Point>> {
        let project = doc.project();
        let w = project.wire(wire)?;
        let a = project.endpoint_position(w.from)?;
        let b = project.endpoint_position(w.to)?;
        let square = self.wire_mode == WiringMode::Corners;
        Some(edit::moved_route(a, &w.route, b, kind, delta, square))
    }

    /// How far a wire part dragged from `from` to `to` moves.
    pub fn part_delta(
        &self,
        doc: &Document,
        wire: WireId,
        kind: edit::PartKind,
        from: Point,
        to: Point,
    ) -> Point {
        edit::part_delta(doc.project(), wire, kind, self.grid, from, to)
    }

    /// Removes one corner of a wire's route, one undo step.
    pub fn remove_corner(&mut self, doc: &mut Document, wire: WireId, index: usize) -> bool {
        self.run(doc, "Delete corner", |tx| {
            edit::remove_corner(tx, wire, index)
        })
    }

    /// Hides the part number a device writes on the drawing (Delete on the
    /// picked label), one undo step. The device and its part stay.
    pub fn hide_part_number(&mut self, doc: &mut Document, symbol: SymbolId) -> bool {
        let Some(device) = doc.project().symbol(symbol).and_then(|s| s.device()) else {
            return false;
        };
        self.run(doc, "Hide part number", |tx| {
            tx.set_property(
                device,
                // The key novo-canvas reads (`novo_canvas::model::SHOW_PART_KEY`); the
                // canvas crate is not a dependency of the editor without `art`.
                "show_part",
                Some(novo_core::Value::Bool(false)),
            )
        })
    }

    /// Lines up the symbols of the selection on `page` (a device stands for its symbols
    /// there), their wires following, as one undo step. Returns how many moved; `None`
    /// when fewer than [`Align::needs`] symbols are selected.
    pub fn align_selection(
        &mut self,
        doc: &mut Document,
        page: PageId,
        selection: &[AnyId],
        how: Align,
    ) -> Option<usize> {
        let project = doc.project();
        let mut at: Vec<(SymbolId, Point)> = Vec::new();
        for id in selection {
            let found: Vec<_> = match *id {
                AnyId::Symbol(s) => project.symbol(s).into_iter().collect(),
                AnyId::Device(d) => project
                    .symbols()
                    .filter(|s| s.device() == Some(d))
                    .collect(),
                _ => Vec::new(),
            };
            for s in found {
                if s.page == page && !at.iter().any(|(k, _)| *k == s.id) {
                    at.push((s.id, s.placement.origin));
                }
            }
        }
        if at.len() < how.needs() {
            return None;
        }
        let grid = self.grid;
        let horizontal = matches!(
            how,
            Align::Left | Align::Centre | Align::Right | Align::Across
        );
        let coord = |p: Point| if horizontal { p.x } else { p.y };
        let lo = at.iter().map(|a| coord(a.1)).fold(f64::INFINITY, f64::min);
        let hi = at
            .iter()
            .map(|a| coord(a.1))
            .fold(f64::NEG_INFINITY, f64::max);
        let on_grid = |v: f64| {
            if grid > 0.0 {
                (v / grid).round() * grid
            } else {
                v
            }
        };
        at.sort_by(|a, b| coord(a.1).total_cmp(&coord(b.1)).then(a.0.cmp(&b.0)));
        let step = (hi - lo) / (at.len() - 1) as f64;
        let moves: Vec<(SymbolId, Point)> = at
            .iter()
            .enumerate()
            .filter_map(|(i, &(id, p))| {
                let to = match how {
                    Align::Left | Align::Top => lo,
                    Align::Right | Align::Bottom => hi,
                    Align::Centre | Align::Middle => on_grid((lo + hi) / 2.0),
                    Align::Across | Align::Down => on_grid(lo + step * i as f64),
                };
                let by = to - coord(p);
                let delta = if horizontal {
                    Point::new(by, 0.0)
                } else {
                    Point::new(0.0, by)
                };
                (by.abs() > EPS).then_some((id, delta))
            })
            .collect();
        let count = moves.len();
        if count == 0 {
            return Some(0);
        }
        let settle = self.auto_connect;
        let done = self.run(doc, "Align", |tx| {
            for &(id, delta) in &moves {
                edit::transform_interactive(tx, &[AnyId::Symbol(id)], Transform::Move(delta))?;
            }
            if settle {
                let ids: Vec<AnyId> = moves.iter().map(|m| AnyId::Symbol(m.0)).collect();
                edit::settle(tx, &edit::symbols_in(&ids))?;
            }
            Ok(())
        });
        done.then_some(count)
    }

    /// Moves the selected symbols and texts to page `to`, keeping their places, devices and
    /// tags. Wires between two moved points go along; a wire that would have to reach across
    /// pages is removed. One undo step.
    pub fn move_to_page(&mut self, doc: &mut Document, selection: &[AnyId], to: PageId) -> bool {
        let project = doc.project();
        let symbols: BTreeSet<SymbolId> = selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Symbol(s) => Some(*s),
                _ => None,
            })
            .filter(|&s| project.symbol(s).is_some_and(|s| s.page != to))
            .collect();
        let Some(from) = symbols
            .iter()
            .find_map(|&s| project.symbol(s).map(|s| s.page))
        else {
            return false;
        };
        // Junctions whose every wire leads, directly or through other junctions, only to
        // moved symbols or to each other go along.
        let contents = project.page_contents(from);
        let mut junctions: BTreeSet<_> = contents.junctions.iter().copied().collect();
        let moves = |e: Endpoint, junctions: &BTreeSet<_>| match e {
            Endpoint::Pin { symbol, .. } => symbols.contains(&symbol),
            Endpoint::Junction { junction } => junctions.contains(&junction),
            Endpoint::Free { .. } => true,
        };
        let wires: Vec<_> = contents
            .wires
            .iter()
            .filter_map(|&w| project.wire(w).map(|x| (w, x.from, x.to)))
            .collect();
        loop {
            let before = junctions.len();
            for &(_, a, b) in &wires {
                for (end, other) in [(a, b), (b, a)] {
                    if let Endpoint::Junction { junction } = end
                        && !moves(other, &junctions)
                    {
                        junctions.remove(&junction);
                    }
                }
            }
            if junctions.len() == before {
                break;
            }
        }
        // A junction no moved symbol reaches stays.
        let mut reached: BTreeSet<_> = BTreeSet::new();
        loop {
            let before = reached.len();
            for &(_, a, b) in &wires {
                for (end, other) in [(a, b), (b, a)] {
                    if let Endpoint::Junction { junction } = end
                        && junctions.contains(&junction)
                        && match other {
                            Endpoint::Pin { symbol, .. } => symbols.contains(&symbol),
                            Endpoint::Junction { junction } => reached.contains(&junction),
                            Endpoint::Free { .. } => false,
                        }
                    {
                        reached.insert(junction);
                    }
                }
            }
            if reached.len() == before {
                break;
            }
        }
        let touches = |e: Endpoint| match e {
            Endpoint::Pin { symbol, .. } => symbols.contains(&symbol),
            Endpoint::Junction { junction } => reached.contains(&junction),
            Endpoint::Free { .. } => false,
        };
        let (mut go, mut cut) = (Vec::new(), Vec::new());
        for &(w, a, b) in &wires {
            match (touches(a), touches(b)) {
                (true, true) => go.push(w),
                (true, false) if matches!(b, Endpoint::Free { .. }) => go.push(w),
                (false, true) if matches!(a, Endpoint::Free { .. }) => go.push(w),
                (true, false) | (false, true) => cut.push(AnyId::Wire(w)),
                (false, false) => {}
            }
        }
        // Texts go with what they are attached to.
        let texts: Vec<_> = project
            .texts()
            .filter(|t| {
                selection.contains(&AnyId::Text(t.id))
                    || match t.attached_to {
                        Some(AnyId::Symbol(s)) => symbols.contains(&s),
                        Some(AnyId::Wire(w)) => go.contains(&w),
                        Some(AnyId::Junction(j)) => reached.contains(&j),
                        _ => false,
                    }
            })
            .map(|t| t.id)
            .collect();
        let done = self.run(doc, "Move to page", |tx| {
            edit::delete(tx, &cut)?;
            for &s in &symbols {
                tx.update::<SymbolInstance>(s, |x| x.page = to)?;
            }
            for &t in &texts {
                tx.update::<Text>(t, |x| x.page = to)?;
            }
            for &j in &reached {
                tx.update::<Junction>(j, |x| x.page = to)?;
            }
            for &w in &go {
                tx.update::<Wire>(w, |x| x.page = to)?;
            }
            Ok(())
        });
        if done {
            self.select = Some(selection.to_vec());
        }
        done
    }

    /// The two devices drawn by the symbols `ids`, when they are exactly two.
    pub fn swappable_devices(&self, doc: &Document, ids: &[SymbolId]) -> Option<[DeviceId; 2]> {
        let mut found: Vec<DeviceId> = Vec::new();
        for &id in ids {
            if let Some(SymbolRole::Device { device, .. }) =
                doc.project().symbol(id).map(|s| &s.role)
                && !found.contains(device)
            {
                found.push(*device);
            }
        }
        found.try_into().ok()
    }

    /// Gives each of two devices the other's tag, as one undo step. Every
    /// symbol, cross reference and report follows the device, so they all read
    /// the new tags.
    pub fn swap_tags(&mut self, doc: &mut Document, [a, b]: [DeviceId; 2]) -> bool {
        let project = doc.project();
        let (Some(ta), Some(tb)) = (
            project.device(a).map(|d| d.tag.clone()),
            project.device(b).map(|d| d.tag.clone()),
        ) else {
            return false;
        };
        if ta == tb {
            return false;
        }
        self.run(doc, "Swap tags", |tx| {
            edit::rename(tx, a, tb)?;
            edit::rename(tx, b, ta)
        })
    }

    /// The library symbols the placed symbols `ids` (all drawn with one symbol) can turn into
    /// without moving a wire: the same kind of part with its pins in the same places (a make
    /// contact to a break contact). Name order; empty when the ids are of different symbols.
    pub fn swap_options(&self, doc: &Document, ids: &[SymbolId]) -> Vec<(String, String)> {
        let project = doc.project();
        let placed: Vec<_> = ids.iter().filter_map(|&s| project.symbol(s)).collect();
        let Some(first) = placed.first() else {
            return Vec::new();
        };
        if placed.iter().any(|s| s.symbol != first.symbol) {
            return Vec::new();
        }
        let Some(current) = self.catalog.get(&first.symbol.0) else {
            return Vec::new();
        };
        let kind = classify(current);
        let mut out: Vec<(String, String)> = self
            .catalog
            .library()
            .iter()
            .filter(|c| {
                c.id != current.id
                    && c.connections.len() == first.pins.len()
                    && classify(c) == kind
                    && model_pins(c)
                        .iter()
                        .zip(&first.pins)
                        .all(|(a, b)| a.offset.approx_eq(b.offset, EPS))
            })
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        out.sort_by(|a, b| a.1.cmp(&b.1));
        out
    }

    /// Redraws the placed symbols `ids` with library symbol `key`, one of
    /// [`Self::swap_options`]. Wires, tags and places stay; pin numbers the person typed stay,
    /// the library's own are replaced. One undo step. Returns how many changed.
    pub fn change_symbol(&mut self, doc: &mut Document, ids: &[SymbolId], key: &str) -> usize {
        if !self.swap_options(doc, ids).iter().any(|o| o.0 == key) {
            return 0;
        }
        let Some(to) = self.catalog.get(key).cloned() else {
            return 0;
        };
        let was: Vec<String> = ids
            .first()
            .and_then(|&s| doc.project().symbol(s))
            .and_then(|s| self.catalog.get(&s.symbol.0))
            .map(|s| model_pins(s).into_iter().map(|p| p.name).collect())
            .unwrap_or_default();
        let (bridges, pass_through) = model_groups(&to);
        let done = self.run(doc, "Change symbol", |tx| {
            for &id in ids {
                let mut pins = model_pins(&to);
                if let Some(old) = tx.project().symbol(id) {
                    for (i, pin) in pins.iter_mut().enumerate() {
                        if let Some(o) = old.pins.get(i)
                            && was.get(i) != Some(&o.name)
                        {
                            pin.name.clone_from(&o.name);
                        }
                    }
                }
                tx.update::<SymbolInstance>(id, |s| {
                    s.symbol = SymbolKey(to.id.clone());
                    s.pins = pins;
                    s.bridges.clone_from(&bridges);
                    s.pass_through.clone_from(&pass_through);
                })?;
            }
            Ok(())
        });
        if done { ids.len() } else { 0 }
    }

    /// Moves the selection by a distance in one step (arrow keys, scripts).
    pub fn move_selection(
        &mut self,
        doc: &mut Document,
        selection: &[AnyId],
        delta: Point,
    ) -> bool {
        let settle = self.auto_connect;
        let grid = self.grid;
        self.run(doc, "Move", |tx| {
            edit::transform_interactive(tx, selection, Transform::Move(delta))?;
            edit::snap_to_grid(tx, selection, grid)?;
            // No preview here, so only pins dropped inside wires connect.
            if settle {
                edit::settle(tx, &edit::symbols_in(selection))?;
            }
            Ok(())
        })
    }

    /// [`Self::move_selection`] for a person's arrow key: `carry` takes the
    /// wires on the moved pins along, otherwise they stay behind as open
    /// ends, as when dragging (DESIGN.md §4).
    pub fn nudge_selection(
        &mut self,
        doc: &mut Document,
        selection: &[AnyId],
        delta: Point,
        carry: bool,
    ) -> bool {
        let settle = self.auto_connect;
        let grid = self.grid;
        self.run(doc, "Move", |tx| {
            let how = Transform::Move(delta);
            if carry {
                edit::transform_interactive(tx, selection, how)?;
            } else {
                edit::transform_detached(tx, selection, how)?;
            }
            edit::snap_to_grid(tx, selection, grid)?;
            if settle {
                edit::settle(tx, &edit::symbols_in(selection))?;
            }
            Ok(())
        })
    }

    /// Puts the selection on the grid, or everything on `page` when nothing is
    /// selected: symbols and junctions by their own corrections, their wires
    /// following (so the pins meet again and wires between them run straight),
    /// then facing pins that now coincide join when auto-connect is on. One
    /// undo step; nothing is recorded when everything is already on the grid.
    pub fn snap_selection_to_grid(
        &mut self,
        doc: &mut Document,
        page: PageId,
        selection: &[AnyId],
    ) -> edit::Snapped {
        let grid = self.grid;
        let ids: Vec<AnyId> = if selection.is_empty() {
            edit::page_items(doc.project(), page)
        } else {
            // A device picked by its tag stands for its symbols on this page.
            selection
                .iter()
                .flat_map(|&id| match id {
                    AnyId::Device(d) => doc
                        .project()
                        .symbols()
                        .filter(|s| s.device() == Some(d) && s.page == page)
                        .map(|s| AnyId::Symbol(s.id))
                        .collect::<Vec<_>>(),
                    other => vec![other],
                })
                .collect()
        };
        if edit::off_grid_count(doc.project(), &ids, grid) == 0 {
            return edit::Snapped::default();
        }
        let settle = self.auto_connect;
        let mut done = edit::Snapped::default();
        self.run(doc, "Snap to grid", |tx| {
            done = edit::snap_to_grid(tx, &ids, grid)?;
            if settle && done.symbols > 0 {
                edit::settle(tx, &edit::symbols_in(&ids))?;
            }
            Ok(())
        });
        done
    }

    /// Deletes the selection; wires on deleted pins go with it.
    pub fn delete(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        let ok = self.run(doc, "Delete", |tx| edit::delete(tx, selection));
        if ok {
            self.select = Some(Vec::new());
        }
        ok
    }

    /// Renames a device from what the user typed (F2). A tag in use or a
    /// malformed one is refused with the reason, and nothing changes. An
    /// emptied tag makes the device part of the device on its left (the
    /// nearest on its row, see `join_left_plan`), as one undo step.
    pub fn rename(
        &mut self,
        doc: &mut Document,
        device: DeviceId,
        input: &str,
    ) -> Result<(), String> {
        let old = doc
            .project()
            .device(device)
            .map(|d| d.tag.clone())
            .ok_or("The device no longer exists")?;
        if input.trim().is_empty() {
            // An emptied tag joins the device on the left; contacts that
            // are one device already stay as they are.
            let (mine, partner, other) = match join_left_plan(doc.project(), device) {
                Ok(plan) => plan,
                Err(_) if already_joined(doc.project(), device) => return Ok(()),
                Err(why) => return Err(why),
            };
            let tag = doc
                .project()
                .device(other)
                .map(|d| d.tag.clone())
                .ok_or("The device on its left no longer exists")?;
            return self
                .check_link(doc.project(), &mine, partner)
                .and_then(|()| self.link_contacts(doc, &mine, partner, &tag));
        }
        let tag = parse_tag_input(input, &old)?;
        if tag == old {
            return Ok(());
        }
        if let Some(reason) = tag_conflict(doc.project(), device, &tag) {
            // A contact given its coil's tag joins the coil's device.
            return match link_plan(doc.project(), device, &tag) {
                Some((mine, partner)) => self
                    .check_link(doc.project(), &mine, partner)
                    .map_err(|why| format!("{reason}: {why}"))
                    .and_then(|()| self.link_contacts(doc, &mine, partner, &tag)),
                None => Err(reason),
            };
        }
        let result = doc.transact(format!("Rename {old} to {tag}"), |tx| {
            edit::rename(tx, device, tag)
        });
        match result {
            Ok((_, changes)) => {
                self.changes.merge(&changes);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Links each of `mine` to `partner`'s device as one undo step ("Linked
    /// to -K1"), or says in plain words why it cannot, changing nothing.
    pub fn link_contacts(
        &mut self,
        doc: &mut Document,
        mine: &[SymbolId],
        partner: SymbolId,
        tag: &DeviceTag,
    ) -> Result<(), String> {
        self.check_link(doc.project(), mine, partner)?;
        let result = doc.transact(format!("Link to {tag}"), |tx| {
            for &s in mine {
                let old = tx.project().symbol(s).and_then(SymbolInstance::device);
                let command =
                    novo_xref::link_command(tx.project(), self.catalog.library(), s, partner)
                        .map_err(|e| novo_core::ModelError::Refused {
                            what: "link".into(),
                            reason: e.to_string(),
                        })?;
                tx.execute(command)?;
                // The contact's own device is left empty (placing gave it a
                // description, which keeps the link from removing it).
                if let Some(old) = old
                    && tx.project().referrers(old).next().is_none()
                    && tx
                        .project()
                        .device(old)
                        .is_some_and(|d| d.parts.is_empty() && d.properties.is_empty())
                {
                    tx.execute(novo_core::Command::Remove {
                        id: AnyId::Device(old),
                    })?;
                }
            }
            Ok(())
        });
        match result {
            Ok((_, changes)) => {
                self.changes.merge(&changes);
                self.notice = Some(format!("Linked to {tag}"));
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// A contact dragged onto a coil (DESIGN.md §4, "row place and link"):
    /// links it to the coil's device instead of dropping it there. `true`
    /// when the drop was a link (done or refused with a notice), `false`
    /// when it is an ordinary drop. Esc has already cancelled nothing here:
    /// the caller ends the move.
    pub fn drop_link(&mut self, doc: &mut Document, selection: &[AnyId], target: AnyId) -> bool {
        let Some((mine, coil, tag)) = link_target(doc.project(), selection, target) else {
            return false;
        };
        if let Err(reason) = self.link_contacts(doc, &[mine], coil, &tag) {
            self.notice = Some(reason);
        }
        if matches!(self.tool, Tool::Move(_)) {
            self.tool = Tool::Select;
        }
        self.link_hint = None;
        true
    }

    /// While a contact is carried over a coil, the hint that dropping links
    /// it ("Link to -K1"); `None` clears it.
    pub fn hint_link(&mut self, project: &Project, selection: &[AnyId], over: Option<AnyId>) {
        self.link_hint = over
            .and_then(|t| link_target(project, selection, t))
            .map(|(_, _, tag)| format!("Link to {tag} · Esc cancels"));
    }

    /// Whether `mine` can be linked to `partner`, as the reason if not.
    fn check_link(
        &self,
        project: &Project,
        mine: &[SymbolId],
        partner: SymbolId,
    ) -> Result<(), String> {
        for &s in mine {
            novo_xref::link_command(project, self.catalog.library(), s, partner)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Checks what the user is typing as a new tag, for live feedback in
    /// the rename box.
    pub fn check_rename(
        &self,
        doc: &Document,
        device: DeviceId,
        input: &str,
    ) -> Result<DeviceTag, String> {
        let old = doc
            .project()
            .device(device)
            .map(|d| d.tag.clone())
            .ok_or("The device no longer exists")?;
        if input.trim().is_empty() {
            let (mine, partner, other) = match join_left_plan(doc.project(), device) {
                Ok(plan) => plan,
                Err(_) if already_joined(doc.project(), device) => return Ok(old),
                Err(why) => return Err(why),
            };
            self.check_link(doc.project(), &mine, partner)?;
            return doc
                .project()
                .device(other)
                .map(|d| d.tag.clone())
                .ok_or_else(|| "The device on its left no longer exists".into());
        }
        let tag = parse_tag_input(input, &old)?;
        if tag != old
            && let Some(reason) = tag_conflict(doc.project(), device, &tag)
        {
            return match link_plan(doc.project(), device, &tag) {
                Some((mine, partner)) => {
                    self.check_link(doc.project(), &mine, partner).map(|()| tag)
                }
                None => Err(reason),
            };
        }
        Ok(tag)
    }

    /// Right-click potential choices for the selected wires.
    pub fn potential_menu(&self, doc: &Document, selection: &[AnyId]) -> PotentialMenu {
        let wires: Vec<WireId> = selection
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(*w),
                _ => None,
            })
            .collect();
        potential::menu(doc.project(), &wires, self.supply_names)
    }

    /// Right-click a feed, Set potential: one undo step for all `feeds`.
    pub fn set_feed_potential(
        &mut self,
        doc: &mut Document,
        feeds: &[novo_core::SymbolId],
        spec: &potential::PotentialSpec,
    ) -> bool {
        let label = format!("Set potential {}", spec.name);
        let symbols = FeedSymbols {
            line: self.catalog.in_pack(FEED_SYMBOL),
            earth: self.catalog.in_pack(FEED_PE_SYMBOL),
        };
        self.run(doc, &label, |tx| {
            potential::set_feed_potential(tx, feeds, spec, &symbols).map(|_| ())
        })
    }

    /// "Number feeds" (Shift+N, right-click a feed): names the selected
    /// feeds L1, L2, L3, then PE, and N before PE when there are five. One
    /// undo step. Returns how many feeds changed, or the refusal text.
    pub fn number_feeds(
        &mut self,
        doc: &mut Document,
        feeds: &[novo_core::SymbolId],
    ) -> Result<usize, String> {
        let symbols = FeedSymbols {
            line: self.catalog.in_pack(FEED_SYMBOL),
            earth: self.catalog.in_pack(FEED_PE_SYMBOL),
        };
        let mut outcome: Result<usize, String> = Ok(0);
        let ran = self.run(doc, "Number feeds", |tx| {
            outcome = potential::number_feeds(tx, feeds, &symbols)?;
            Ok(())
        });
        match (&outcome, ran) {
            (Ok(0), _) => outcome,
            (Ok(_), true) => outcome,
            (Ok(_), false) => Err(self.notice.clone().unwrap_or_else(|| "Refused".into())),
            (Err(_), _) => outcome,
        }
    }

    /// Right-click wires, Override potential: each wire takes `spec` for
    /// itself, or with `None` goes back to what its net carries. One step.
    pub fn override_wire_potential(
        &mut self,
        doc: &mut Document,
        wires: &[WireId],
        spec: Option<&potential::PotentialSpec>,
    ) -> bool {
        let label = match spec {
            Some(s) => format!("Override potential {}", s.name),
            None => "Remove potential override".to_string(),
        };
        self.run(doc, &label, |tx| {
            let id = match spec {
                Some(s) => Some(edit::find_or_add_potential(tx, &s.name, s.kind, s.voltage)?),
                None => None,
            };
            for &w in wires {
                tx.set_wire_potential(w, id)?;
            }
            Ok(())
        })
    }

    /// Applies a potential suggestion to wires in page order, as one step.
    pub fn assign_potentials(
        &mut self,
        doc: &mut Document,
        wires: &[WireId],
        suggestion: &Suggestion,
    ) -> bool {
        let Some(feed) = self
            .catalog
            .get(&self.catalog.in_pack(FEED_SYMBOL))
            .cloned()
        else {
            self.notice = Some("The symbol library has no potential feed".into());
            return false;
        };
        let Some(earth) = self
            .catalog
            .get(&self.catalog.in_pack(FEED_PE_SYMBOL))
            .cloned()
        else {
            self.notice = Some("The symbol library has no earth feed".into());
            return false;
        };
        let label = suggestion.label.clone();
        self.run(doc, &label, |tx| {
            potential::assign(tx, &feed, &earth, wires, &suggestion.specs)
        })
    }
}
