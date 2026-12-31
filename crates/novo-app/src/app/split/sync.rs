//! What is picked in the split: the panes share one pick of devices and wires.
//!
//! 1. A plain click in a pane makes what that pane then holds the shared pick.
//! 2. A Ctrl or Shift click adds to it, or takes out of it. What that pane
//!    cannot show (another page, a second wire on the plate) is kept.
//! 3. Every pane then shows the part of the shared pick it can: a drawing what
//!    is on its page, the plate every device and the newest wire, 3D all of it.
//! 4. Only a plain pick made on the plate or in 3D turns the front drawing, and
//!    only when its page shows none of the pick.
//!
//! A pane picks something when it holds what the shared pick lacks, or when the
//! focused pane, still on the same page, lets something go. Every other
//! difference (a page turn, a view rebuilding itself) is put back to rule 3.

use std::collections::{BTreeMap, BTreeSet};

use novo_canvas::SelectOp;
use novo_canvas::model::item_id;
use novo_core::{AnyId, Device, DeviceId, PageId, Project, WireId};
use novo_editor::view::SchematicView;
use novo_view3d::{ItemId as SceneId, ItemKind};

use super::{PaneId, ViewState};
use crate::app::NovoApp;
use crate::app::cabinet::CabinetState;
use crate::app::part_picker::selected_devices;
use crate::app::view3d::View3dMode;
use crate::app::workspace::Workspace;
use crate::canvas::CanvasView;
use novo_xref::Place;

/// Ids from here up are the runs between the sections of a cabinet line-up,
/// which the 3D view makes itself: the project has no such wire.
const BETWEEN_SECTIONS: u64 = 1 << 50;

/// Devices and wires, as one pane holds them.
#[derive(Default, Clone, PartialEq)]
struct Held {
    devices: BTreeSet<DeviceId>,
    wires: BTreeSet<u64>,
}

/// The pick the panes share, and what each pane held when last looked at.
#[derive(Default)]
pub(super) struct Seen {
    devices: BTreeSet<DeviceId>,
    /// In the order they were picked: the plate shows the last one.
    wires: Vec<u64>,
    panes: BTreeMap<PaneId, (Held, Option<PageId>)>,
}

impl Seen {
    /// The newest picked wire of the drawings: a run between the sections of a
    /// cabinet line-up exists in 3D only.
    fn newest_wire(&self) -> Option<u64> {
        self.wires
            .iter()
            .rev()
            .copied()
            .find(|w| *w < BETWEEN_SECTIONS)
    }

    /// `pane` went from `before` to `now`.
    fn take(&mut self, before: &Held, now: &Held, additive: bool, one_wire: bool) {
        if !additive {
            self.devices.clone_from(&now.devices);
            self.wires = now.wires.iter().copied().collect();
            // The plate's wire stays in its slot while devices are picked beside it
            // (on the door, in the Unplaced list): a device pick lets it go.
            if one_wire && now.devices != before.devices && now.wires == before.wires {
                self.wires.clear();
            }
            return;
        }
        for device in before.devices.difference(&now.devices) {
            self.devices.remove(device);
        }
        // The plate has room for one wire: the one it held making way for another
        // is not a wire taken out.
        let made_way = one_wire && now.wires.difference(&before.wires).next().is_some();
        if !made_way {
            self.wires
                .retain(|w| now.wires.contains(w) || !before.wires.contains(w));
        }
        self.devices.extend(now.devices.difference(&before.devices));
        for wire in now.wires.difference(&before.wires) {
            self.wires.retain(|w| w != wire);
            self.wires.push(*wire);
        }
    }
}

impl NovoApp {
    /// The page a drawing pane shows.
    fn pane_page(&self, id: PaneId) -> Option<PageId> {
        match &self.split.pane(id)?.own {
            Some(ViewState::Schematic { page, .. }) => *page,
            Some(_) => None,
            None => self.current_page,
        }
    }

    /// What pane `id` holds now.
    fn pane_holds(&mut self, id: PaneId) -> Option<Held> {
        let project = self.backend.document().map(|d| d.project())?;
        let pane = self.split.panes.iter_mut().find(|p| p.id == id)?;
        Some(match (pane.kind, &mut pane.own) {
            (Workspace::Schematic, Some(ViewState::Schematic { canvas, .. })) => {
                drawing_holds(project, canvas.as_mut())
            }
            (Workspace::Schematic, _) => drawing_holds(project, self.canvas.as_mut()),
            (Workspace::Cabinet, Some(ViewState::Cabinet(own))) => plate_holds(project, own),
            (Workspace::Cabinet, _) => plate_holds(project, &self.cabinet),
            (Workspace::View3d, Some(ViewState::View3d(own))) => model_holds(own),
            (Workspace::View3d, _) => model_holds(&self.view3d),
            (Workspace::Reports | Workspace::Commissioning, _) => return None,
        })
    }

    pub(super) fn sync_split(&mut self, ctx: &eframe::egui::Context) {
        if self.backend.document().is_none() {
            return;
        }
        let mut picked = None;
        let ids: Vec<PaneId> = self.split.panes.iter().map(|p| p.id).collect();
        for &id in &ids {
            let Some(now) = self.pane_holds(id) else {
                continue;
            };
            let (before, page) = self.split.sync.panes.get(&id).cloned().unwrap_or_default();
            if now == before {
                continue;
            }
            let adds = now
                .devices
                .iter()
                .any(|d| !self.split.sync.devices.contains(d))
                || now.wires.iter().any(|w| !self.split.sync.wires.contains(w));
            if id == self.split.focus && (adds || page == self.pane_page(id)) {
                picked = Some((id, before, now));
                break;
            }
            if adds && picked.is_none() {
                picked = Some((id, before, now));
            }
        }
        if let Some((source, before, now)) = picked {
            let additive = ctx.input(|i| {
                let held = novo_canvas::selection::click_modifiers(i);
                held.shift || held.command
            });
            let kind = self.split.pane(source).map(|p| p.kind);
            self.split
                .sync
                .take(&before, &now, additive, kind == Some(Workspace::Cabinet));
            if !additive && kind != Some(Workspace::Schematic) {
                self.turn_to_the_pick();
            }
        }
        self.show_the_pick();
        for id in ids {
            if let Some(holds) = self.pane_holds(id) {
                let page = self.pane_page(id);
                self.split.sync.panes.insert(id, (holds, page));
            }
        }
    }

    /// The front drawing turns to the pick when its page shows none of it.
    fn turn_to_the_pick(&mut self) {
        if !self.split.shows(Workspace::Schematic) {
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let on_page = on_page(project, &self.split.sync, self.current_page);
        if on_page != Held::default() {
            return;
        }
        let wire_page = self
            .split
            .sync
            .newest_wire()
            .and_then(|w| project.wire(WireId::from(w)))
            .map(|w| w.page);
        let device = self.split.sync.devices.first().copied();
        let place: Option<Place> = device.and_then(|d| self.device_main(d));
        let Some(page) = wire_page.or(place.map(|p| p.page)) else {
            return;
        };
        if Some(page) == self.current_page {
            return;
        }
        // Not `show_page`: that would take the focus to the drawing.
        self.current_page = Some(page);
        self.wb.sheet_windows.sheet = 0;
        // A lone device is framed; a jump selects only the device it frames.
        if self.split.sync.wires.is_empty() && self.split.sync.devices.len() == 1 {
            self.wb.jump.pending = place;
        }
    }

    /// Gives every view its part of the shared pick, where it holds something else.
    fn show_the_pick(&mut self) {
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let pick = &mut self.split.sync;
        pick.devices.retain(|d| project.get::<Device>(*d).is_some());
        pick.wires
            .retain(|w| *w >= BETWEEN_SECTIONS || project.wire(WireId::from(*w)).is_some());

        show_in_drawing(project, pick, self.current_page, self.canvas.as_mut());
        show_on_plate(project, pick, &mut self.cabinet);
        for pane in &mut self.split.panes {
            match &mut pane.own {
                Some(ViewState::Schematic { canvas, page }) => {
                    show_in_drawing(project, pick, *page, canvas.as_mut());
                }
                Some(ViewState::Cabinet(own)) => show_on_plate(project, pick, own),
                Some(ViewState::View3d(_)) | None => {}
            }
        }
        // 3D last: it takes account of the plate's selection as it now stands.
        let cabinet = self.cabinet.view.selection.revision();
        show_in_model(pick, cabinet, &mut self.view3d);
        for pane in &mut self.split.panes {
            if let Some(ViewState::View3d(own)) = &mut pane.own {
                show_in_model(pick, cabinet, own);
            }
        }
    }
}

/// The part of the pick a drawing of `page` can show.
fn on_page(project: &Project, pick: &Seen, page: Option<PageId>) -> Held {
    Held {
        devices: project
            .symbols()
            .filter(|s| Some(s.page) == page)
            .filter_map(|s| s.device())
            .filter(|d| pick.devices.contains(d))
            .collect(),
        wires: pick
            .wires
            .iter()
            .copied()
            .filter(|w| {
                project
                    .wire(WireId::from(*w))
                    .is_some_and(|w| Some(w.page) == page)
            })
            .collect(),
    }
}

/// The selected ids, or the wire a single click picked one run of.
fn drawing_ids(view: &SchematicView) -> Vec<AnyId> {
    let selection = view.selection();
    if !selection.is_empty() {
        return selection;
    }
    view.picked_wire_part()
        .map(|w| vec![AnyId::Wire(w)])
        .unwrap_or_default()
}

fn drawing_holds(project: &Project, canvas: &mut dyn CanvasView) -> Held {
    let ids = canvas
        .schematic()
        .map(|view| drawing_ids(view))
        .unwrap_or_default();
    Held {
        devices: selected_devices(project, &ids).into_iter().collect(),
        wires: ids
            .iter()
            .filter_map(|id| match id {
                AnyId::Wire(w) => Some(w.raw()),
                _ => None,
            })
            .collect(),
    }
}

fn show_in_drawing(
    project: &Project,
    pick: &Seen,
    page: Option<PageId>,
    canvas: &mut dyn CanvasView,
) {
    let wanted = on_page(project, pick, page);
    if drawing_holds(project, canvas) == wanted {
        return;
    }
    let symbols = project
        .symbols()
        .filter(|s| Some(s.page) == page)
        .filter(|s| s.device().is_some_and(|d| wanted.devices.contains(&d)))
        .map(|s| item_id(AnyId::Symbol(s.id)));
    let wires = wanted
        .wires
        .iter()
        .map(|w| item_id(AnyId::Wire(WireId::from(*w))));
    let items: Vec<_> = symbols.chain(wires).collect();
    if let Some(view) = canvas.schematic() {
        view.pick_wire_part(None);
        view.canvas.selection.apply(items, SelectOp::Replace);
    }
}

fn plate_devices(project: &Project, plate: &CabinetState) -> BTreeSet<DeviceId> {
    plate
        .view
        .selection
        .ids()
        .iter()
        .filter_map(|i| novo_canvas::cabinet::box_of(*i))
        .map(DeviceId::from)
        .filter(|d| project.get::<Device>(*d).is_some())
        .collect()
}

fn plate_holds(project: &Project, plate: &CabinetState) -> Held {
    Held {
        devices: plate_devices(project, plate),
        wires: plate.picked_wire.into_iter().collect(),
    }
}

fn show_on_plate(project: &Project, pick: &Seen, plate: &mut CabinetState) {
    plate.picked_wire = pick.newest_wire();
    if plate_devices(project, plate) != pick.devices {
        let items = pick
            .devices
            .iter()
            .map(|d| novo_canvas::cabinet::box_item(d.raw()));
        plate.view.selection.apply(items, SelectOp::Replace);
    }
}

fn model_holds(model: &View3dMode) -> Held {
    let of = |kind| {
        model
            .view
            .state
            .selection
            .iter()
            .filter(move |i| i.kind == kind)
            .map(|i| i.raw)
    };
    Held {
        devices: of(ItemKind::Device).map(DeviceId::from).collect(),
        wires: of(ItemKind::Wire).collect(),
    }
}

fn show_in_model(pick: &Seen, cabinet: u64, model: &mut View3dMode) {
    let wanted = Held {
        devices: pick.devices.clone(),
        wires: pick.wires.iter().copied().collect(),
    };
    let items = if model_holds(model) == wanted {
        model.view.state.selection.clone()
    } else {
        let devices = wanted.devices.iter().map(|d| (ItemKind::Device, d.raw()));
        let wires = wanted.wires.iter().map(|w| (ItemKind::Wire, *w));
        devices
            .chain(wires)
            .map(|(kind, raw)| SceneId::new(kind, raw))
            .collect()
    };
    model.select_without_telling(items, cabinet);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(devices: &[u64], wires: &[u64]) -> Held {
        Held {
            devices: devices.iter().copied().map(DeviceId::from).collect(),
            wires: wires.iter().copied().collect(),
        }
    }

    fn pick(devices: &[u64], wires: &[u64]) -> Seen {
        Seen {
            devices: held(devices, &[]).devices,
            wires: wires.to_vec(),
            ..Seen::default()
        }
    }

    fn after(mut pick: Seen, before: Held, now: Held, additive: bool, one_wire: bool) -> Seen {
        pick.take(&before, &now, additive, one_wire);
        pick
    }

    fn assert_pick(pick: &Seen, devices: &[u64], wires: &[u64]) {
        assert_eq!(pick.devices, held(devices, &[]).devices);
        assert_eq!(pick.wires, wires);
    }

    #[test]
    fn a_plain_pick_replaces_everything() {
        for one_wire in [false, true] {
            let now = after(
                pick(&[1], &[7]),
                held(&[1], &[7]),
                held(&[], &[8]),
                false,
                one_wire,
            );
            assert_pick(&now, &[], &[8]);
        }
    }

    /// A device picked beside the plate's wire (door, list) lets that wire go; a drawing
    /// or 3D view that still holds its wire picked both.
    #[test]
    fn a_plain_device_pick_drops_only_the_plates_old_wire() {
        let plate = after(
            pick(&[], &[7]),
            held(&[], &[7]),
            held(&[1], &[7]),
            false,
            true,
        );
        assert_pick(&plate, &[1], &[]);
        let drawing = after(
            pick(&[], &[7]),
            held(&[], &[7]),
            held(&[1], &[7]),
            false,
            false,
        );
        assert_pick(&drawing, &[1], &[7]);
        // The wire alone, picked again with the same devices, stays.
        let again = after(
            pick(&[1], &[7, 8]),
            held(&[1], &[8]),
            held(&[1], &[8]),
            false,
            true,
        );
        assert_pick(&again, &[1], &[8]);
        // Devices unchanged and another wire: that wire is the pick.
        let other = after(
            pick(&[1], &[7]),
            held(&[1], &[7]),
            held(&[1], &[8]),
            false,
            true,
        );
        assert_pick(&other, &[1], &[8]);
    }

    #[test]
    fn adding_keeps_what_the_pane_cannot_show() {
        let now = after(
            pick(&[1, 2], &[7, 9]),
            held(&[1], &[7]),
            held(&[1, 3], &[7, 8]),
            true,
            false,
        );
        assert_pick(&now, &[1, 2, 3], &[7, 9, 8]);
    }

    #[test]
    fn adding_takes_out_what_the_pane_let_go() {
        let now = after(
            pick(&[1, 2], &[7, 9]),
            held(&[1, 2], &[7]),
            held(&[2], &[]),
            true,
            false,
        );
        assert_pick(&now, &[2], &[9]);
    }

    #[test]
    fn the_plates_one_wire_making_way_is_not_taken_out() {
        let replaced = after(
            pick(&[], &[7]),
            held(&[], &[7]),
            held(&[], &[8]),
            true,
            true,
        );
        assert_pick(&replaced, &[], &[7, 8]);
        let let_go = after(pick(&[], &[7]), held(&[], &[7]), held(&[], &[]), true, true);
        assert_pick(&let_go, &[], &[]);
        // In a drawing a wire that left was taken out, whatever joined.
        let swapped = after(
            pick(&[], &[7]),
            held(&[], &[7]),
            held(&[], &[8]),
            true,
            false,
        );
        assert_pick(&swapped, &[], &[8]);
    }

    /// A wire picked again is the newest; a run between cabinet sections is never the
    /// plate's.
    #[test]
    fn the_newest_wire_is_the_last_one_the_project_can_have() {
        let again = after(
            pick(&[], &[7, 8]),
            held(&[], &[]),
            held(&[], &[7]),
            true,
            false,
        );
        assert_pick(&again, &[], &[8, 7]);
        assert_eq!(again.newest_wire(), Some(7));
        assert_eq!(pick(&[], &[7, BETWEEN_SECTIONS]).newest_wire(), Some(7));
        assert_eq!(
            pick(&[], &[BETWEEN_SECTIONS - 1]).newest_wire(),
            Some((1 << 50) - 1)
        );
        assert_eq!(pick(&[], &[BETWEEN_SECTIONS + 3]).newest_wire(), None);
    }

    /// The front drawing turns to a pick its page shows nothing of, and frames a
    /// device only when it is the whole pick.
    #[test]
    fn the_drawing_turns_to_the_pick_and_frames_a_lone_device() {
        use crate::app::Action;
        use crate::app::NovoApp;
        use crate::app::gate1_tests::Drive;
        use crate::app::split::layout::Zone;
        use crate::app::workspace::Workspace;
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::OpenStarterExample);
        for _ in 0..4 {
            d.frame();
        }
        d.app.open_in_split(Workspace::Cabinet, None, Zone::Right);
        for _ in 0..4 {
            d.frame();
        }
        let here = d.app.current_page.unwrap();
        let project = d.app.backend.document().unwrap().project();
        let there = project.pages().map(|p| p.id).find(|p| *p != here).unwrap();
        // Devices drawn on the other page only.
        let elsewhere: Vec<DeviceId> = project
            .devices()
            .map(|dev| dev.id)
            .filter(|&dev| {
                let pages: Vec<_> = project
                    .symbols()
                    .filter(|s| s.device() == Some(dev))
                    .map(|s| s.page)
                    .collect();
                !pages.is_empty() && pages.iter().all(|p| *p == there)
            })
            .collect();
        let wire = project.wires().find(|w| w.page == there).unwrap().id.raw();
        let turn = |app: &mut NovoApp, devices: &[DeviceId], wires: &[u64]| {
            app.split.sync.devices = devices.iter().copied().collect();
            app.split.sync.wires = wires.to_vec();
            app.current_page = Some(here);
            app.wb.sheet_windows.sheet = 3;
            app.wb.jump.pending = None;
            app.turn_to_the_pick();
            assert_eq!(app.current_page, Some(there));
            assert_eq!(app.wb.sheet_windows.sheet, 0, "from the first sheet");
            app.wb.jump.pending.is_some()
        };
        assert!(turn(&mut d.app, &elsewhere[..1], &[]), "a lone device");
        assert!(!turn(&mut d.app, &elsewhere[..2], &[]), "two devices");
        assert!(!turn(&mut d.app, &elsewhere[..1], &[wire]), "with a wire");

        // A run between two sections of a lineup has no wire in the project and
        // is kept all the same.
        d.app.split.sync.wires = vec![1 << 50];
        d.app.show_the_pick();
        assert_eq!(d.app.split.sync.wires, [1 << 50]);
    }
}
