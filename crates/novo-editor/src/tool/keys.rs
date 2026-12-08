//! Keys, and rotating or mirroring the selection.

use super::*;

impl Editor {
    /// A key press while the drawing has focus. Returns whether it was used.
    pub fn key(&mut self, doc: &mut Document, key: EditorKey, selection: &[AnyId]) -> bool {
        match key {
            EditorKey::WireMode => {
                self.toggle_wire_mode();
                true
            }
            EditorKey::Back => match &mut self.tool {
                Tool::Wire(w) if w.start.is_some() && !w.drag => {
                    w.flip = false;
                    if w.corners.pop().is_none() {
                        // Nothing left to take back: the start goes too.
                        *w = WireTool::default();
                    }
                    true
                }
                _ => false,
            },
            EditorKey::Finish if matches!(self.tool, Tool::Cable(_)) => match self.hovered {
                Some((page, tolerance)) => self.finish_cable(doc, page, tolerance),
                None => false,
            },
            // Tab picked a pin of the part under the pointer: Enter ends the wire on
            // it, as Q does, instead of looking for a corner that is not there.
            EditorKey::Finish if matches!(&self.tool, Tool::Wire(w) if w.start.is_some() && w.aim.is_some()) => {
                self.end_on_part(doc)
            }
            EditorKey::Finish => self.finish_wire_here(doc, false),
            EditorKey::FinishOpen => self.finish_wire_here(doc, true),
            EditorKey::StartFree => self.start_free(doc),
            EditorKey::EndOnPart => self.end_on_part(doc),
            EditorKey::NextPin => self.next_pin(doc),
            EditorKey::Rotate | EditorKey::Mirror => {
                let rotate = key == EditorKey::Rotate;
                let corners = self.wire_mode == WiringMode::Corners;
                // A wire that only a click on a pin started, with a part selected:
                // the click was a pick, so the key turns the part and the wire goes.
                // Only while the pointer is still on that part: once it has moved away
                // the wire is a real one and R flips its elbow.
                let on_part = match (&self.tool, self.hovered, self.hover_raw) {
                    (
                        Tool::Wire(WireTool {
                            start: Some(Target::Endpoint(Endpoint::Pin { symbol, .. }, _)),
                            ..
                        }),
                        Some((page, _)),
                        Some(raw),
                    ) => part_at(doc.project(), page, raw) == Some(*symbol),
                    _ => false,
                };
                if let Tool::Wire(w) = &self.tool
                    && w.picked
                    && on_part
                    && w.corners.is_empty()
                    && !w.drag
                    && picked_part_selected(doc, w, selection)
                {
                    self.tool = Tool::Select;
                    return if rotate {
                        self.rotate_selection(doc, selection)
                    } else {
                        self.mirror_selection(doc, selection)
                    };
                }
                match &mut self.tool {
                    // R flips the elbow of the leg in progress; in Lines it
                    // does nothing, and it never rotates the wire.
                    Tool::Wire(w) if rotate && w.start.is_some() => {
                        if corners {
                            w.flip = !w.flip;
                        }
                        true
                    }
                    Tool::Place(p) => {
                        if rotate {
                            p.rotation = p.rotation.then(Rotation::R90);
                        } else {
                            p.mirrored = !p.mirrored;
                        }
                        true
                    }
                    Tool::Move(m) => {
                        if rotate {
                            m.turns = (m.turns + 1) % 4;
                        } else {
                            m.mirrored = !m.mirrored;
                        }
                        true
                    }
                    _ if !selection.is_empty() => {
                        if rotate {
                            self.rotate_selection(doc, selection)
                        } else {
                            self.mirror_selection(doc, selection)
                        }
                    }
                    _ => false,
                }
            }
            EditorKey::Wire => {
                // W on an open end's cap resumes that wire (DESIGN.md §4).
                if let (Some((page, tolerance)), Some(at)) = (self.hovered, self.cursor)
                    && self.begin_open_end(doc, page, at, tolerance, false)
                {
                    return true;
                }
                self.begin_wire();
                true
            }
            EditorKey::Move => self.begin_move(selection),
            EditorKey::MoveWithWires => {
                let began = self.begin_move_with(selection, true);
                if let Tool::Move(m) = &mut self.tool {
                    m.pinned = true;
                }
                began
            }
            EditorKey::Delete => {
                if selection.is_empty() {
                    return false;
                }
                self.delete(doc, selection)
            }
            EditorKey::Repeat => {
                let idle = match &self.tool {
                    Tool::Select => true,
                    Tool::Wire(w) => w.start.is_none(),
                    _ => false,
                };
                match (&self.last, idle) {
                    (Some(last), true) if matches!(self.tool, Tool::Select) => {
                        self.tool = last.clone();
                        true
                    }
                    _ => false,
                }
            }
        }
    }

    pub(super) fn run(
        &mut self,
        doc: &mut Document,
        label: &str,
        edit: impl FnOnce(&mut novo_core::Tx<'_>) -> novo_core::Result<()>,
    ) -> bool {
        // Rotating, mirroring, moving or deleting changes what the last drop
        // faced.
        self.clear_proposals();
        let result = doc.transact(label, edit);
        self.finish(result.map(|(_, c)| c), None) == Clicked::Edited
    }

    /// Rotates the selection a quarter turn (R with nothing in hand).
    pub fn rotate_selection(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        self.turn_selection(doc, selection, "Rotate", Transform::Rotate)
    }

    /// Mirrors the selection (X with nothing in hand).
    pub fn mirror_selection(&mut self, doc: &mut Document, selection: &[AnyId]) -> bool {
        self.turn_selection(doc, selection, "Mirror", Transform::Mirror)
    }

    /// Rotates or mirrors the selection about its centre. Wires on the turned
    /// parts are re-routed clear of other wires; where no route is clear the
    /// part still turns (the key must never be refused for a wire's sake) and
    /// the wire keeps the plain route, which `wire.overlap` reports.
    fn turn_selection(
        &mut self,
        doc: &mut Document,
        selection: &[AnyId],
        label: &str,
        how: impl Fn(Point) -> Transform,
    ) -> bool {
        // A device picked by its tag (search, the outline) turns by its
        // drawn symbols on this page.
        let page = self.hovered.map(|(page, _)| page);
        let expanded: Vec<AnyId> = selection
            .iter()
            .flat_map(|&id| match id {
                AnyId::Device(d) => doc
                    .project()
                    .symbols()
                    .filter(|s| s.device() == Some(d) && page.is_none_or(|p| s.page == p))
                    .map(|s| AnyId::Symbol(s.id))
                    .collect::<Vec<_>>(),
                other => vec![other],
            })
            .collect();
        let selection = expanded.as_slice();
        // Free text turns where it stands (R only; a mirrored text would
        // read backwards).
        let texts: Vec<novo_core::TextId> = if label == "Rotate" {
            selection
                .iter()
                .filter_map(|id| match id {
                    AnyId::Text(t) => Some(*t),
                    _ => None,
                })
                .filter(|t| {
                    doc.project()
                        .text(*t)
                        .is_some_and(|t| t.attached_to.is_none())
                })
                .collect()
        } else {
            Vec::new()
        };
        let Some(c) = edit::pivot(doc.project(), selection, self.grid)
            .or_else(|| (!texts.is_empty()).then_some(Point::ZERO))
        else {
            return false;
        };
        let settle = self.auto_connect;
        let how = &how;
        let texts = &texts;
        // The edit is repeatable: a refused first attempt rolled back.
        let attempt = |refuse: bool| {
            move |tx: &mut novo_core::Tx<'_>| {
                for &t in texts {
                    if let Some(mut placement) = tx.project().text(t).map(|t| t.placement) {
                        placement.rotation = placement.rotation.then(Rotation::R90);
                        tx.move_text(t, placement)?;
                    }
                }
                if refuse {
                    edit::transform_interactive(tx, selection, how(c))?;
                } else {
                    edit::transform(tx, selection, how(c))?;
                }
                // No preview here, so only pins dropped inside wires connect.
                if settle {
                    edit::settle(tx, &edit::symbols_in(selection))?;
                }
                Ok(())
            }
        };
        if self.run(doc, label, attempt(true)) {
            return true;
        }
        if !matches!(self.notice.as_deref(), Some(n) if n.contains("run along")) {
            return false;
        }
        let edited = self.run(doc, label, attempt(false));
        if edited {
            self.notice = Some(
                "Turned. A wire now runs along another; move a corner of it, the check lists it"
                    .into(),
            );
        }
        edited
    }
}
