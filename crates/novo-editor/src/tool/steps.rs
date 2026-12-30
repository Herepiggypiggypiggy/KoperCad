//! Moving with a tool, Escape, and what a page change drops.

use super::*;

impl Editor {
    /// Picks up the selection to move it with the pointer.
    pub fn begin_move(&mut self, selection: &[AnyId]) -> bool {
        self.begin_move_with(selection, false)
    }

    /// Whether the move in hand takes the wires along; the view sets it
    /// from the default and the Shift key while the move runs.
    pub fn set_move_carry(&mut self, carry: bool) {
        if let Tool::Move(m) = &mut self.tool
            && !m.pinned
        {
            m.carry = carry;
        }
    }

    /// [`Self::begin_move`], with `carry` taking the wires along (Shift).
    pub fn begin_move_with(&mut self, selection: &[AnyId], carry: bool) -> bool {
        self.link_hint = None;
        let ids: Vec<AnyId> = selection
            .iter()
            .copied()
            .filter(|id| matches!(id, AnyId::Symbol(_) | AnyId::Junction(_) | AnyId::Wire(_)))
            .collect();
        let Some(from) = self.cursor else {
            return false;
        };
        if ids.is_empty() {
            self.notice = Some("Select something to move first".into());
            return false;
        }
        self.set_tool(Tool::Move(MoveTool {
            ids,
            from,
            turns: 0,
            mirrored: false,
            carry,
            pinned: false,
        }));
        true
    }

    /// Escape, first rung: cancels the step in progress.
    pub fn cancel_step(&mut self) -> bool {
        // Esc cancels a row drag and keeps the symbol on the pointer.
        if self.row.take().is_some() {
            return true;
        }
        if !self.proposals.is_empty() {
            self.drop_proposals();
            return true;
        }
        match &mut self.tool {
            Tool::Wire(w) if w.start.is_some() => {
                *w = WireTool::default();
                if self.implicit_wire {
                    self.tool = Tool::Select;
                    self.implicit_wire = false;
                }
                true
            }
            Tool::Cable(c) if !c.points.is_empty() => {
                c.points.clear();
                true
            }
            // Esc first drops the corner of a shape that was clicked, then the tool.
            Tool::Text if self.shape.as_ref().is_some_and(|s| s.from.is_some()) => {
                if let Some(shape) = &mut self.shape {
                    shape.from = None;
                }
                true
            }
            Tool::Move(_) | Tool::Paste(_) | Tool::Text => {
                self.tool = Tool::Select;
                true
            }
            _ => false,
        }
    }

    /// Escape, second rung: leaves the tool. Proposals go with it.
    pub fn leave_tool(&mut self) -> bool {
        self.clear_proposals();
        if matches!(self.tool, Tool::Select) {
            return false;
        }
        self.tool = Tool::Select;
        self.notice = None;
        self.wiring_note = None;
        true
    }

    /// The pointer is not over the drawing: with the Select tool nothing is
    /// under it, so a pin it passed last no longer counts as hovered.
    pub fn pointer_left(&mut self) {
        if matches!(self.tool, Tool::Select) {
            self.target = None;
        }
    }

    /// Another page was opened (or the document replaced): everything that
    /// refers to the old page's objects goes. The tool is left (a move in
    /// hand, a wire in progress, a placement and its proposals), and the
    /// hover target, pointer position, pending selection and notice are
    /// dropped, so the next click on the new page starts from nothing.
    pub fn page_changed(&mut self) {
        self.leave_tool();
        self.target = None;
        self.cursor = None;
        self.select = None;
        self.notice = None;
        self.wiring_note = None;
    }
}
