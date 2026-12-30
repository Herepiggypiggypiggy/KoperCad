//! Following a wire across the split: a wire picked in a drawing, on the plate
//! or in 3D is picked in the other views too. The plate shows its routed run.

use std::collections::BTreeSet;

use novo_canvas::SelectOp;
use novo_canvas::model::item_id;
use novo_core::{AnyId, WireId};
use novo_editor::view::SchematicView;
use novo_view3d::{ItemId as SceneId, ItemKind};

use super::ViewState;
use crate::app::NovoApp;
use crate::app::workspace::Workspace;

/// The picked wire as each side last had it, to tell which one changed.
#[derive(Default)]
pub(super) struct SeenWire {
    drawing: Option<u64>,
    plate: Option<u64>,
    model: Option<u64>,
    /// A wire the drawing turned to another page for: it can be selected only once
    /// that page is drawn, a frame later.
    pending: Option<u64>,
    /// The focused pane then: another drawing comes to the front with its own selection.
    focus: super::PaneId,
}

impl NovoApp {
    fn drawing_wire(&self) -> Option<u64> {
        // A click on a wire picks one run of it and selects nothing.
        self.selection_or_picked_wire()
            .into_iter()
            .find_map(|id| match id {
                AnyId::Wire(w) => Some(w.raw()),
                _ => None,
            })
    }

    fn model_wire(&self) -> Option<u64> {
        self.view3d
            .view
            .state
            .selection
            .iter()
            .find(|i| i.kind == ItemKind::Wire)
            .map(|i| i.raw)
    }

    pub(super) fn sync_split_wire(&mut self) {
        if let Some(wire) = self.split.wire.pending.take()
            && self.cabinet.picked_wire == Some(wire)
        {
            self.pick_wire_in_drawings(Some(wire), true);
            self.split.wire.drawing = self.drawing_wire();
        }
        let drawing = self.drawing_wire();
        let plate = self.cabinet.picked_wire;
        let model = self.model_wire();
        let focus_moved = self.split.focus != self.split.wire.focus;
        self.split.wire.focus = self.split.focus;
        let seen = &self.split.wire;
        // A drawing just brought to the front that has no wire picked lets nothing go.
        let drawing_changed = drawing != seen.drawing && !(focus_moved && drawing.is_none());
        let changed = [
            drawing_changed.then_some(drawing),
            (plate != seen.plate).then_some(plate),
            (model != seen.model).then_some(model),
        ];
        // The wire just clicked wins over a side that only lost its own: a click on the
        // plate or in 3D empties the device selection, which clears the drawing.
        let newest = changed.iter().flatten().find(|w| w.is_some()).copied();
        let Some(picked) = newest.or_else(|| changed.into_iter().flatten().next()) else {
            self.split.wire.drawing = drawing;
            return;
        };
        self.pick_wire_in_drawings(picked, drawing != picked);
        self.pick_wire_on_plates(picked);
        self.pick_wire_in_models(picked);
        self.split.wire.drawing = self.drawing_wire();
        self.split.wire.plate = self.cabinet.picked_wire;
        self.split.wire.model = self.model_wire();
    }

    fn pick_wire_on_plates(&mut self, wire: Option<u64>) {
        self.cabinet.picked_wire = wire;
        for pane in &mut self.split.panes {
            if let Some(ViewState::Cabinet(other)) = &mut pane.own {
                other.picked_wire = wire;
            }
        }
    }

    /// A 3D view that already has the wire keeps all it has picked (it may be the one that
    /// picked it). The others get it beside the devices picked on the plate.
    fn pick_wire_in_models(&mut self, wire: Option<u64>) {
        let item = wire.map(|w| SceneId::new(ItemKind::Wire, w));
        let cabinet = self.cabinet.view.selection.revision();
        let devices: BTreeSet<SceneId> = self
            .cabinet
            .view
            .selection
            .ids()
            .iter()
            .filter_map(|i| novo_canvas::cabinet::box_of(*i))
            .map(|d| SceneId::new(ItemKind::Device, d))
            .collect();
        let set = |mode: &mut crate::app::view3d::View3dMode| {
            let now = &mode.view.state.selection;
            let items = match item {
                Some(item) if now.contains(&item) => now.clone(),
                Some(item) => {
                    let mut items = devices.clone();
                    items.insert(item);
                    items
                }
                None if now.iter().any(|i| i.kind == ItemKind::Wire) => devices.clone(),
                None => return,
            };
            mode.select_without_telling(items, cabinet);
        };
        set(&mut self.view3d);
        for pane in &mut self.split.panes {
            if let Some(ViewState::View3d(other)) = &mut pane.own {
                set(other);
            }
        }
    }

    /// Selects the wire in the drawings. The app's drawing (`front`, not when it is where
    /// the wire was picked) turns to the wire's page; the others stay on theirs.
    fn pick_wire_in_drawings(&mut self, wire: Option<u64>, front: bool) {
        if !self.split.shows(Workspace::Schematic) {
            return;
        }
        let page = wire.and_then(|w| {
            let project = self.backend.document()?.project();
            project.wire(WireId::from(w)).map(|w| w.page)
        });
        let item = wire.map(|w| item_id(AnyId::Wire(WireId::from(w))));
        if front && page.is_some() && page != self.current_page {
            self.current_page = page;
            self.wb.sheet_windows.sheet = 0;
            self.split.wire.pending = wire;
        }
        if front && let Some(view) = self.canvas.schematic() {
            replace_wires(view, item);
        }
        for pane in &mut self.split.panes {
            if let Some(ViewState::Schematic { canvas, page: own }) = &mut pane.own
                && let Some(view) = canvas.schematic()
            {
                replace_wires(view, item.filter(|_| page.is_none() || *own == page));
            }
        }
    }
}

/// Swaps the selected wires of a drawing for `wire`. Devices picked with them stay.
fn replace_wires(view: &mut SchematicView, wire: Option<novo_canvas::ItemId>) {
    let mut items: Vec<_> = view
        .selection()
        .into_iter()
        .filter(|id| !matches!(id, AnyId::Wire(_)))
        .map(item_id)
        .collect();
    items.extend(wire);
    view.pick_wire_part(None);
    view.canvas.selection.clear();
    view.canvas.selection.apply(items, SelectOp::Replace);
}
