//! Dragging: wire parts, and the labels picked up on their own.

use super::*;

impl SchematicView {
    /// Drops whatever a press or a drag had begun (a second finger came
    /// down): the drawing is left as it was. A wire being drawn click by
    /// click stays.
    pub(super) fn cancel_drags(&mut self) {
        if self.editor.row_active() {
            self.editor.cancel_step();
        }
        if self.editor.dragging() {
            self.editor.leave_tool();
        }
        if std::mem::take(&mut self.drag_move) {
            self.editor.cancel_step();
        }
        if self.tool_drag.take().is_some() {
            self.editor.cancel_step();
        }
        self.label_drag = None;
        self.part_drag = None;
        self.wire_part = None;
        self.text_click = None;
    }

    /// A click of the tool at `w`, with the bubble that says why when it is refused.
    pub(super) fn click_or_refuse(
        &mut self,
        document: &mut Document,
        page: PageId,
        w: Vec2,
        tolerance: f64,
    ) {
        let clicked = self.editor.click(document, page, point(w), tolerance);
        self.refusal = match (clicked, self.editor.notice()) {
            (crate::tool::Clicked::Refused, Some(reason)) if !reason.is_empty() => {
                Some(RefusalMark {
                    at: w,
                    reason: reason.to_string(),
                    since: Instant::now(),
                    clash: self.editor.notice_clash().cloned(),
                })
            }
            _ => None,
        };
    }

    /// A drag whose release never came (the widget lost it, the window lost
    /// focus) is dropped, so that no later release can finish it: without
    /// this the next drag's end would be wired to the lost drag's start.
    pub(super) fn drop_lost_drag(&mut self) {
        if self.editor.row_active()
            || self.editor.dragging()
            || self.drag_move
            || self.label_drag.is_some()
            || self.part_drag.is_some()
            || self.tool_drag.is_some()
        {
            self.cancel_drags();
        }
    }

    /// Press on a wire and drag: a corner moves alone, a run moves its two
    /// corners, snapped to the grid; release drops, Esc puts it back.
    pub(super) fn part_drag_step(
        &mut self,
        document: &mut Document,
        out: &novo_canvas::widget::CanvasOutput,
        response: &egui::Response,
        ui: &egui::Ui,
    ) {
        let idle = !self.swallow
            && !self.popup_open()
            && !self.editor.tool_active()
            && !self.editor.dragging()
            && !self.drag_move
            && self.label_drag.is_none();
        if idle
            && self.part_drag.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some(o) = ui.input(|i| i.pointer.press_origin())
            && let Some(scene) = &self.scene
        {
            let local = o - self.rect.min;
            let w = self
                .canvas
                .viewport
                .screen_to_world(Vec2::new(local.x, local.y));
            let tol = self
                .canvas
                .viewport
                .screen_to_world_len(self.canvas.pick_points());
            if scene
                .scene()
                .pick(w, tol, self.canvas.viewport.zoom)
                .is_none()
                && let Some(part) = scene.wire_part_at(document.project(), w, tol)
            {
                // The canvas began a band on the same press.
                self.canvas.escape();
                self.canvas.selection.clear();
                self.wire_part = Some(part);
                self.part_drag = Some(PartDrag {
                    part,
                    from: point(w),
                    to: point(w),
                });
            }
        }
        let Some(drag) = &mut self.part_drag else {
            return;
        };
        if let Some(w) = out.cursor_raw {
            drag.to = point(w);
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            let (part, kind) = (drag.part, part_kind(drag.part.kind));
            let delta = self
                .editor
                .part_delta(document, part.wire, kind, drag.from, drag.to);
            self.part_drag = None;
            // Bends may be added, so the index no longer names the part.
            self.wire_part = None;
            self.editor.move_wire_part(document, part.wire, kind, delta);
        }
    }

    /// Whether a wire's line is under the pointer. Wires are not canvas
    /// hits, so "bare grid" has to ask.
    pub(super) fn wire_under(&self, document: &Document, at: Option<Vec2>) -> bool {
        let tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_points());
        at.zip(self.scene.as_ref())
            .is_some_and(|(w, scene)| scene.wire_part_at(document.project(), w, tol).is_some())
    }

    /// Wires are picked by part: a click selects the corner or the run
    /// under the pointer, a double click all of the wire, Esc drops the
    /// part. The part under the pointer is emphasised while nothing else
    /// is going on.
    pub(super) fn wire_parts(
        &mut self,
        document: &Document,
        page: PageId,
        out: &novo_canvas::widget::CanvasOutput,
        response: &egui::Response,
    ) {
        let project = document.project();
        let idle = !self.editor.tool_active()
            && !self.editor.dragging()
            && !self.drag_move
            && self.part_drag.is_none()
            && self.label_drag.is_none()
            && !self.popup_open()
            && !self.swallow;
        let tol = self
            .canvas
            .viewport
            .screen_to_world_len(self.canvas.pick_points());
        let Some(scene) = &mut self.scene else {
            return;
        };
        if self.wire_part.is_some_and(|p| !part_exists(project, p)) {
            self.wire_part = None;
        }
        let under = out
            .cursor_raw
            .filter(|_| idle && out.hit.is_none())
            .and_then(|w| scene.wire_part_at(project, w, tol));
        if idle && response.double_clicked_by(egui::PointerButton::Primary) {
            if let Some(part) = under {
                self.canvas
                    .selection
                    .apply([item_id(part.wire)], SelectOp::Replace);
                self.wire_part = None;
            }
        } else if idle && response.clicked_by(egui::PointerButton::Primary) {
            // Ctrl or Shift gathers wires (CHW-181): the run picked before joins the
            // selection as its whole wire, and the click adds or takes out the next one.
            let held = response.ctx.input(novo_canvas::selection::click_modifiers);
            let op = SelectOp::from_modifiers(held.shift, held.command);
            if op != SelectOp::Replace {
                if let Some(part) = self.wire_part.take() {
                    self.canvas
                        .selection
                        .apply([item_id(part.wire)], SelectOp::Add);
                }
                if let Some(part) = under.filter(|_| out.clicked_hit.is_none()) {
                    let id = item_id(part.wire);
                    let op = op.for_click(self.canvas.selection.contains(id));
                    self.canvas.selection.apply([id], op);
                }
            }
            // In the middle of a wire too short to show past the symbols' reach, the
            // wire wins over the symbol that was picked from beside it (B7-226).
            let short = out
                .cursor_raw
                .filter(|_| out.clicked_hit.is_some())
                .filter(|&w| short_wire_middle(project, page, point(w), f64::from(tol)))
                .and_then(|w| scene.wire_part_at(project, w, tol));
            if short.is_some() {
                self.canvas.selection.clear();
                self.wire_part = short;
            } else {
                self.wire_part =
                    under.filter(|_| out.clicked_hit.is_none() && op == SelectOp::Replace);
            }
        }
        // Anything selected on its own takes over from a wire part.
        if !self.canvas.selection.is_empty() {
            self.wire_part = None;
        }
        let want = self.wire_part.or(under);
        if want != self.wire_focus {
            scene.set_wire_focus(project, want);
            self.wire_focus = want;
        }
    }
}

pub(super) fn part_kind(kind: WirePartKind) -> crate::edit::PartKind {
    match kind {
        WirePartKind::Corner(i) => crate::edit::PartKind::Corner(i),
        WirePartKind::Segment(k) => crate::edit::PartKind::Segment(k),
    }
}

/// Whether the wire still has the corner or run `part` names.
pub(super) fn part_exists(project: &novo_core::Project, part: WirePart) -> bool {
    project.wire(part.wire).is_some_and(|w| match part.kind {
        WirePartKind::Corner(i) => i < w.route.len(),
        WirePartKind::Segment(k) => k <= w.route.len(),
    })
}

/// The label a press at `at` picked up, when it is text that can move on its
/// own: a text record, or text the canvas draws for a tag or wire number.
pub(super) fn label_drag_at(
    scene: &PageScene,
    document: &Document,
    hit: &novo_canvas::scene::Hit,
    at: Point,
) -> Option<LabelDrag> {
    let project = document.project();
    let found = scene.label_hit(project, hit)?;
    if matches!(found.kind, LabelKind::Fixed | LabelKind::StripTag) {
        return None;
    }
    let label = scene.scene().get(hit.id)?.labels.get(hit.label?)?.clone();
    let source = match found.text {
        _ if found.kind == LabelKind::Note => match found.owner {
            AnyId::Symbol(s) => LabelSource::Note(s),
            _ => return None,
        },
        Some(text) => LabelSource::Record(text),
        None => LabelSource::Drawn {
            owner: found.owner,
            content: match found.owner {
                AnyId::Wire(_) => TextContent::WireNumber,
                _ => TextContent::DeviceTag,
            },
            at: point(label.pos),
            anchor: model::text_anchor(label.anchor),
        },
    };
    Some(LabelDrag {
        source,
        label,
        from: at,
        to: at,
    })
}
