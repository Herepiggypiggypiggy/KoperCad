//! Keyboard handling while the drawing has the keyboard.

use super::*;

impl SchematicView {
    pub(super) fn handle_keys(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        page: PageId,
        out: &novo_canvas::widget::CanvasOutput,
        rect: egui::Rect,
    ) {
        // Exactly no modifiers: Shift+R is not R.
        let pressed = |key: Key| ctx.input_mut(|i| consume_plain_key(i, key));
        // Enter accepts the highlighted proposal, Tab moves to the next one
        // and Delete on it declines it (DESIGN.md §4, §5).
        if !self.editor.proposals().is_empty() {
            if pressed(Key::Enter) {
                self.editor.accept_proposal(document);
            } else if pressed(Key::Tab) {
                self.editor.next_proposal();
            } else if out.cursor_raw.is_some_and(|w| {
                // Only with the pointer on it; elsewhere Delete deletes.
                let zoom = self.canvas.viewport.zoom;
                let tolerance = f64::from(self.canvas.pick_points().max(self.pin_radius()) / zoom);
                self.editor.on_highlighted(point(w), tolerance)
            }) && pressed(Key::Delete)
            {
                self.editor.decline_proposal(document);
            }
        }
        let selection = self.selection();
        // Wiring (DESIGN.md §4): Shift+W switches mode, Backspace takes back
        // the last corner or line, Enter finishes on the last point.
        if consume_shift_key(ctx, Key::W) {
            self.editor.key(document, EditorKey::WireMode, &selection);
        }
        if pressed(Key::Backspace) {
            self.editor.key(document, EditorKey::Back, &selection);
        }
        if self.editor.proposals().is_empty() && !self.yield_escape && pressed(Key::Enter) {
            self.editor.key(document, EditorKey::Finish, &selection);
        }
        let page_keys = [
            (Key::PageUp, -1, "nav.previous_page"),
            (Key::PageDown, 1, "nav.next_page"),
        ];
        for (key, step, command) in page_keys {
            if pressed(key)
                && let Some(p) = crate::pages::neighbour(document.project(), page, step)
            {
                self.editor.leave_tool();
                self.goto = Some(p);
                self.page_key = Some(command);
            }
        }
        if !self.yield_escape && pressed(Key::Escape) {
            // The first Esc puts a dragged label or wire part back, the next
            // drops a selected wire part.
            if self.label_drag.take().is_none()
                && self.part_drag.take().is_none()
                && self.wire_part.take().is_none()
            {
                self.canvas.escape_with(Some(&mut Ladder(&mut self.editor)));
            }
        }
        if pressed(Key::I) || pressed(Key::Q) {
            let anchor = ctx
                .pointer_latest_pos()
                .filter(|p| rect.contains(*p))
                .unwrap_or(rect.center());
            self.insert = Some(InsertSearch {
                query: String::new(),
                anchor,
                selected: 0,
                focus: true,
            });
        }
        let f2 = pressed(Key::F2);
        if f2 && selection.len() > 1 {
            // The menu row is greyed for this; the key says why too.
            self.editor.refuse("Select one device first");
        } else if f2 {
            let device = selection
                .iter()
                .find_map(|&id| device_of(document.project(), id));
            let note = selection.iter().find_map(|&id| match id {
                AnyId::Text(t) => free_text(document.project(), t).map(|w| (t, w)),
                _ => None,
            });
            if device.is_none()
                && let Some((t, _)) = &note
                && is_table(document.project(), *t)
            {
                self.commands.push("draw.table");
            } else if device.is_none()
                && let Some((t, words)) = note
            {
                // At the pointer, unless it rests outside the drawing (on a lesson card).
                let anchor = ctx
                    .pointer_latest_pos()
                    .filter(|p| rect.contains(*p))
                    .unwrap_or(rect.center());
                self.rename = Some(RenameBox {
                    target: RenameTarget::Note(t),
                    text: words,
                    anchor,
                    error: None,
                    focus: true,
                });
            } else if let Some(device) = device
                && let Some(d) = document.project().device(device)
            {
                // At the pointer, unless it rests outside the drawing (on a lesson card).
                let anchor = ctx
                    .pointer_latest_pos()
                    .filter(|p| rect.contains(*p))
                    .unwrap_or(rect.center());
                self.rename = Some(RenameBox {
                    target: RenameTarget::Device(device),
                    text: d.tag.to_string(),
                    anchor,
                    error: None,
                    focus: true,
                });
            }
        }
        if out.cursor_raw.is_some()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::M))
        {
            self.editor
                .key(document, EditorKey::MoveWithWires, &selection);
        }
        // Shift+arrows nudge the selection one grid step (DESIGN.md §4: plain
        // arrows stay with the terminal strip keys). The wires follow the
        // "Moving a symbol" preference; Ctrl+Shift+arrow does the other.
        if !selection.is_empty() && matches!(self.editor.tool(), crate::tool::Tool::Select) {
            let step = self.editor.grid;
            for (key, delta) in [
                (Key::ArrowLeft, Point::new(-step, 0.0)),
                (Key::ArrowRight, Point::new(step, 0.0)),
                (Key::ArrowUp, Point::new(0.0, -step)),
                (Key::ArrowDown, Point::new(0.0, step)),
            ] {
                let (plain, flipped) = ctx.input_mut(|i| {
                    (
                        i.consume_key(egui::Modifiers::SHIFT, key),
                        i.consume_key(egui::Modifiers::SHIFT | egui::Modifiers::COMMAND, key),
                    )
                });
                if plain || flipped {
                    let carry = flipped != self.move_carries;
                    self.editor
                        .nudge_selection(document, &selection, delta, carry);
                }
            }
        }
        for (key, action) in [
            (Key::W, EditorKey::Wire),
            (Key::M, EditorKey::Move),
            (Key::R, EditorKey::Rotate),
            (Key::X, EditorKey::Mirror),
            (Key::Delete, EditorKey::Delete),
        ] {
            if pressed(key) {
                if key == Key::M && out.cursor_raw.is_none() {
                    continue;
                }
                // Delete on a selected corner takes that bend out; on a run
                // it deletes the wire (DESIGN.md §4).
                if key == Key::Delete
                    && selection.is_empty()
                    && let Some(part) = self.wire_part
                {
                    match part.kind {
                        WirePartKind::Corner(i) => {
                            self.editor.remove_corner(document, part.wire, i);
                        }
                        WirePartKind::Segment(_) => {
                            self.editor.delete(document, &[AnyId::Wire(part.wire)]);
                        }
                    }
                    self.wire_part = None;
                    continue;
                }
                // Delete on a picked part number hides that label only.
                if key == Key::Delete
                    && let Some(symbol) = self.picked_part
                    && selection == [AnyId::Symbol(symbol)]
                {
                    self.editor.hide_part_number(document, symbol);
                    self.picked_part = None;
                    continue;
                }
                self.editor.key(document, action, &selection);
            }
        }
    }
}

/// Consumes a press of `key` with no modifiers at all. egui's
/// `consume_key` ignores extra Shift and Alt, which would make Shift+R
/// rotate.
pub(super) fn consume_plain_key(input: &mut egui::InputState, key: Key) -> bool {
    let found = input.events.iter().position(|e| {
        matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. }
            if *k == key && modifiers.is_none())
    });
    found.map(|i| input.events.remove(i)).is_some()
}

/// Shift plus `key`, once per press: a held key repeats and is swallowed, so
/// Shift+W never flips the wiring mode back and forth.
pub(super) fn consume_shift_key(ctx: &egui::Context, key: Key) -> bool {
    ctx.input_mut(|input| {
        let mut pressed = false;
        input.events.retain(|e| match e {
            egui::Event::Key {
                key: k,
                pressed: true,
                repeat,
                modifiers,
                ..
            } if *k == key && modifiers.shift && !modifiers.ctrl && !modifiers.alt => {
                pressed |= !repeat;
                false
            }
            _ => true,
        });
        pressed
    })
}
