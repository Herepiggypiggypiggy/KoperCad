//! Following a wire across the split: a wire picked in a drawing, on the plate
//! or in 3D is picked in the other views too. The plate shows its routed run.

use std::collections::BTreeSet;

use novo_canvas::SelectOp;
use novo_canvas::model::item_id;
use novo_core::{AnyId, WireId};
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
        let drawing = self.drawing_wire();
        let plate = self.cabinet.picked_wire;
        let model = self.model_wire();
        let seen = &self.split.wire;
        let picked = if drawing != seen.drawing {
            drawing
        } else if plate != seen.plate {
            plate
        } else if model != seen.model {
            model
        } else {
            return;
        };
        if drawing != picked {
            self.pick_wire_in_drawings(picked);
        }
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

    fn pick_wire_in_models(&mut self, wire: Option<u64>) {
        let item = wire.map(|w| SceneId::new(ItemKind::Wire, w));
        let set = |mode: &mut crate::app::view3d::View3dMode| {
            if let Some(item) = item {
                mode.select_without_telling(BTreeSet::from([item]));
            } else if mode
                .view
                .state
                .selection
                .iter()
                .any(|i| i.kind == ItemKind::Wire)
            {
                mode.select_without_telling(BTreeSet::new());
            }
        };
        set(&mut self.view3d);
        for pane in &mut self.split.panes {
            if let Some(ViewState::View3d(other)) = &mut pane.own {
                set(other);
            }
        }
    }

    /// Selects the wire in the drawings. A drawing pane that is not on the
    /// wire's page turns to it when it is the app's own.
    fn pick_wire_in_drawings(&mut self, wire: Option<u64>) {
        if !self.split.shows(Workspace::Schematic) {
            return;
        }
        let page = wire.and_then(|w| {
            let project = self.backend.document()?.project();
            project.wire(WireId::from(w)).map(|w| w.page)
        });
        let items: Vec<_> = wire
            .map(|w| item_id(AnyId::Wire(WireId::from(w))))
            .into_iter()
            .collect();
        if page.is_some() && page != self.current_page {
            self.current_page = page;
            self.wb.sheet_windows.sheet = 0;
        }
        if let Some(view) = self.canvas.schematic() {
            view.pick_wire_part(None);
            view.canvas.selection.clear();
            view.canvas
                .selection
                .apply(items.iter().copied(), SelectOp::Replace);
        }
        for pane in &mut self.split.panes {
            if let Some(ViewState::Schematic { canvas, page: own }) = &mut pane.own
                && let Some(view) = canvas.schematic()
            {
                view.pick_wire_part(None);
                view.canvas.selection.clear();
                if page.is_none() || *own == page {
                    view.canvas
                        .selection
                        .apply(items.iter().copied(), SelectOp::Replace);
                }
            }
        }
    }
}
