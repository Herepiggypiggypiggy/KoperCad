//! A device picked in one pane lights up in the others: the schematic's
//! selection and the cabinet's (which the 3D view already follows) are kept
//! to the same devices.

use novo_canvas::SelectOp;
use novo_canvas::model::item_id;
use novo_core::{AnyId, Device, DeviceId};

use super::ViewState;
use crate::app::NovoApp;
use crate::app::part_picker::selected_devices;
use crate::app::workspace::Workspace;
use novo_view3d::{ItemId as SceneId, ItemKind};

/// The selections as last seen, to tell which side changed.
#[derive(Default)]
pub(super) struct Seen {
    schematic: Vec<DeviceId>,
    cabinet: u64,
}

impl NovoApp {
    fn schematic_devices(&self) -> Vec<DeviceId> {
        self.backend
            .document()
            .map(|d| selected_devices(d.project(), &self.selection()))
            .unwrap_or_default()
    }

    fn cabinet_devices(&self) -> Vec<DeviceId> {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return Vec::new();
        };
        let mut devices = Vec::new();
        for item in self.cabinet.view.selection.ids() {
            if let Some(raw) = novo_canvas::cabinet::box_of(*item) {
                let id = DeviceId::from(raw);
                if project.get::<Device>(id).is_some() && !devices.contains(&id) {
                    devices.push(id);
                }
            }
        }
        devices
    }

    pub(super) fn sync_split_selection(&mut self) {
        let schematic = self.schematic_devices();
        if schematic != self.split.sync.schematic {
            let items: Vec<_> = schematic
                .iter()
                .map(|d| novo_canvas::cabinet::box_item(d.raw()))
                .collect();
            if schematic != self.cabinet_devices() {
                self.cabinet
                    .view
                    .selection
                    .apply(items.iter().copied(), SelectOp::Replace);
            }
            self.share_schematic_selection(&schematic);
            self.split.sync.schematic = schematic;
            self.share_cabinet_selection();
        } else if self.cabinet.view.selection.revision() != self.split.sync.cabinet {
            let devices = self.cabinet_devices();
            if devices != schematic {
                self.light_in_schematic(&devices);
            }
            self.split.sync.schematic = self.schematic_devices();
            let now = self.split.sync.schematic.clone();
            self.share_schematic_selection(&now);
            self.share_cabinet_selection();
        }
        self.split.sync.cabinet = self.cabinet.view.selection.revision();
    }

    /// The other drawings pick the same devices, on the pages they show.
    fn share_schematic_selection(&mut self, devices: &[DeviceId]) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        for pane in &mut self.split.panes {
            let Some(ViewState::Schematic { canvas, page }) = &mut pane.own else {
                continue;
            };
            let mut items: Vec<_> = project
                .symbols()
                .filter(|s| Some(s.page) == *page)
                .filter(|s| s.device().is_some_and(|d| devices.contains(&d)))
                .map(|s| item_id(AnyId::Symbol(s.id)))
                .collect();
            if let Some(view) = canvas.schematic() {
                items.extend(wires(view.selection()));
                view.canvas.selection.clear();
                view.canvas
                    .selection
                    .apply(items.iter().copied(), SelectOp::Replace);
            }
        }
    }

    /// The other Cabinet panes pick the same devices.
    fn share_cabinet_selection(&mut self) {
        let items: Vec<_> = self.cabinet.view.selection.ids().to_vec();
        for pane in &mut self.split.panes {
            if let Some(ViewState::Cabinet(other)) = &mut pane.own {
                other
                    .view
                    .selection
                    .apply(items.iter().copied(), SelectOp::Replace);
            }
        }
    }

    /// Selects the symbols of `devices` in the schematic pane. When none is on
    /// the page shown, the pane turns to the first device's page.
    fn light_in_schematic(&mut self, devices: &[DeviceId]) {
        if !self.split.shows(Workspace::Schematic) {
            return;
        }
        let on_page = |app: &Self| -> Vec<_> {
            let Some(project) = app.backend.document().map(|d| d.project()) else {
                return Vec::new();
            };
            project
                .symbols()
                .filter(|s| Some(s.page) == app.current_page)
                .filter(|s| s.device().is_some_and(|d| devices.contains(&d)))
                .map(|s| item_id(AnyId::Symbol(s.id)))
                .collect()
        };
        // A followed wire is not a device: it stays, and so does its page. A click that
        // let it go on the plate or in 3D leaves it to neither.
        let followed = self.cabinet.picked_wire.is_some_and(|w| {
            let item = SceneId::new(ItemKind::Wire, w);
            self.view3d.view.state.selection.contains(&item)
        });
        let kept: Vec<_> = if followed {
            wires(self.selection_or_picked_wire()).collect()
        } else {
            Vec::new()
        };
        let mut items = on_page(self);
        if items.is_empty()
            && kept.is_empty()
            && let Some(place) = devices.first().and_then(|&d| self.device_main(d))
            && Some(place.page) != self.current_page
        {
            // Not `show_page`: that would take the focus to the schematic.
            self.current_page = Some(place.page);
            self.wb.sheet_windows.sheet = 0;
            self.wb.jump.pending = Some(place);
            items = on_page(self);
        }
        items.extend(kept);
        if let Some(view) = self.canvas.schematic() {
            view.canvas.selection.clear();
            view.canvas
                .selection
                .apply(items.iter().copied(), SelectOp::Replace);
        }
    }
}

/// The wires among `ids`, as canvas items.
fn wires(ids: Vec<AnyId>) -> impl Iterator<Item = novo_canvas::ItemId> {
    ids.into_iter()
        .filter(|id| matches!(id, AnyId::Wire(_)))
        .map(item_id)
}
