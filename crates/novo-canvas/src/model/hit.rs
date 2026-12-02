//! Wire parts and double-click targets: hit testing on the page scene.

use super::*;

/// A wire's own stroke, in place of [`ModelStyle::wire`]: the live view
/// lights wires in the colour of what they carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireLook {
    pub color: Color,
    /// Screen points, the same at every zoom.
    pub width: f32,
}

/// What a double click acts on ([`PageScene::double_click_target`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoubleClickTarget {
    /// Text to edit: the object that owns it (a symbol, wire or text record).
    Text(AnyId),
    Component(SymbolId),
    Wire(WireId),
    Empty,
}

/// A part of a wire that can be picked on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WirePart {
    pub wire: WireId,
    pub kind: WirePartKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WirePartKind {
    /// A bend point: index into the wire's `route`.
    Corner(usize),
    /// A straight run between two points: 0 is the one leaving the first
    /// end; the last is the one reaching the second end. Its corners are
    /// the route points at `i - 1` and `i` (an end is not a corner).
    Segment(usize),
}

impl PageScene {
    /// The wire part at `p` within `tolerance` (mm): a corner when one is
    /// near, else the nearest straight run. Wires are never picked whole by
    /// a click; a double click selects the whole wire.
    pub fn wire_part_at(&self, project: &Project, p: Vec2, tolerance: f32) -> Option<WirePart> {
        let mut best: Option<(f32, WirePart)> = None;
        let mut offer = |d: f32, part: WirePart, pref: f32| {
            let score = d - pref;
            if d <= tolerance && best.is_none_or(|(b, _)| score < b) {
                best = Some((score, part));
            }
        };
        for wire in project.page_contents(self.page).wires {
            // Most wires are nowhere near: skip them on their drawn bounds.
            if let Some(b) = self.scene.item_bounds(item_id(wire))
                && (p.x < b.min.x - tolerance
                    || p.x > b.max.x + tolerance
                    || p.y < b.min.y - tolerance
                    || p.y > b.max.y + tolerance)
            {
                continue;
            }
            let Some(pts) = self.wire_points(project, wire) else {
                continue;
            };
            // A corner within reach beats a run through the same spot.
            for (i, c) in pts[1..pts.len().saturating_sub(1)].iter().enumerate() {
                let part = WirePart {
                    wire,
                    kind: WirePartKind::Corner(i),
                };
                offer(c.distance(p), part, tolerance);
            }
            for (k, w) in pts.windows(2).enumerate() {
                let part = WirePart {
                    wire,
                    kind: WirePartKind::Segment(k),
                };
                offer(crate::geom::dist_point_segment(p, w[0], w[1]), part, 0.0);
            }
        }
        best.map(|(_, part)| part)
    }

    /// Draws the given wires in their own look, in the wire layer under
    /// symbols and text; every other wire goes back to the style's. Only the
    /// wires whose look changed are redrawn.
    pub fn set_wire_looks(&mut self, project: &Project, looks: HashMap<WireId, WireLook>) {
        if looks == self.wire_looks {
            return;
        }
        let old = std::mem::replace(&mut self.wire_looks, looks);
        let changed: Vec<WireId> = old
            .keys()
            .chain(self.wire_looks.keys())
            .copied()
            .filter(|w| old.get(w) != self.wire_looks.get(w))
            .collect();
        for wire in changed {
            self.sync_wire(project, wire);
        }
    }

    /// Emphasises one wire part (or none): the pointer's, or the selected
    /// one. Only the wires involved are redrawn.
    pub fn set_wire_focus(&mut self, project: &Project, focus: Option<WirePart>) {
        if self.focus == focus {
            return;
        }
        let old = std::mem::replace(&mut self.focus, focus);
        for wire in [old, focus].into_iter().flatten().map(|p| p.wire) {
            self.sync_wire(project, wire);
        }
    }

    /// What a double click at a pick should act on: the text when text was
    /// hit (a tag, a wire number or a free text), else the component or
    /// wire, else nothing. Wires are told from components so a double click
    /// on a wire can end it there while one on text edits it.
    pub fn double_click_target(&self, hit: Option<&Hit>) -> DoubleClickTarget {
        let Some(hit) = hit else {
            return DoubleClickTarget::Empty;
        };
        let Some(id) = self.model_id(hit.id) else {
            return DoubleClickTarget::Empty;
        };
        match id {
            AnyId::Text(_) => DoubleClickTarget::Text(id),
            _ if hit.label.is_some() => DoubleClickTarget::Text(id),
            AnyId::Symbol(s) => DoubleClickTarget::Component(s),
            AnyId::Wire(w) => DoubleClickTarget::Wire(w),
            _ => DoubleClickTarget::Empty,
        }
    }
}
