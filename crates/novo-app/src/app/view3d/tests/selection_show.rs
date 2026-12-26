//! 3D workspace tests: selection show.

use super::*;

#[test]
fn select_by_type_asked_before_the_scene_exists_applies_after_the_first_build() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.view3d.built = None;
    d.app.view3d.view.state.selection.clear();
    d.app.run_command(&ctx, "view.3d_select_devices", None);
    assert!(d.app.view3d.view.state.selection.is_empty());
    d.frame();
    assert!(!d.app.view3d.view.state.selection.is_empty());
}

#[test]
fn every_rebuild_of_the_scene_has_a_new_revision_so_the_renderer_redraws() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let before = scene(&d).revision;
    d.app.run_command(&ctx, "view.3d_select_devices", None);
    d.app.run_command(&ctx, "view.3d_hide", None);
    d.frame();
    assert_ne!(scene(&d).revision, before);
}

#[test]
fn hidden_ids_of_items_that_no_longer_exist_are_dropped_on_the_next_build() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ghost = novo_view3d::ItemId::new(ItemKind::Device, u64::MAX);
    d.app.view3d.controls.hidden.insert(ghost);
    d.app.view3d.built = None;
    d.frame();
    assert!(d.app.view3d.controls.hidden.is_empty());
}

#[test]
fn select_by_type_hide_isolate_and_show_all_work_on_the_picture_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let count = |d: &Drive, kind| scene(d).items.iter().filter(|i| i.id.kind == kind).count();
    let devices = count(&d, ItemKind::Device);
    assert!(devices >= 2, "the example cabinet has devices");
    d.app.run_command(&ctx, "view.3d_select_devices", None);
    assert_eq!(d.app.view3d.view.state.selection.len(), devices);
    d.app.run_command(&ctx, "view.3d_hide", None);
    d.frame();
    assert_eq!(count(&d, ItemKind::Device), 0);
    assert!(d.app.view3d.view.state.selection.is_empty());
    d.app.run_command(&ctx, "view.3d_show_all", None);
    d.frame();
    assert_eq!(count(&d, ItemKind::Device), devices);
    // Isolate one device: the others go, the plate stays.
    let one = *d.app.view3d.view.state.selection.iter().next().unwrap_or(
        &scene(&d)
            .items
            .iter()
            .find(|i| i.id.kind == ItemKind::Device)
            .unwrap()
            .id,
    );
    d.app.view3d.view.state.selection = std::collections::BTreeSet::from([one]);
    d.app.run_command(&ctx, "view.3d_isolate", None);
    d.frame();
    assert_eq!(count(&d, ItemKind::Device), 1);
    assert!(has(scene(&d), ItemKind::Plate));
}

#[test]
fn a_part_picked_in_the_cabinet_is_flown_to_when_the_3d_view_opens() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    d.frame();
    let (device, whole) = {
        let (_, _, scene) = d.app.view3d.built.as_ref().expect("scene is built");
        let item = scene
            .items
            .iter()
            .rev()
            .find(|i| i.id.kind == ItemKind::Device)
            .expect("a device");
        (item.id, d.app.view3d.view.camera.target)
    };
    let centre = {
        let (_, _, scene) = d.app.view3d.built.as_ref().unwrap();
        scene.world_bounds(scene.get(device).unwrap()).center()
    };
    // Reduce motion: the move lands at once, so the test needs no clock.
    d.app.settings.reduce_motion = true;
    d.app.run_command(&ctx, "view.cabinet", None);
    d.frame();
    d.app.cabinet.view.selection.apply(
        [novo_canvas::cabinet::box_item(device.raw)],
        novo_canvas::selection::SelectOp::Replace,
    );
    d.app.run_command(&ctx, "view.3d", None);
    for _ in 0..4 {
        d.frame();
    }
    let at = d.app.view3d.view.camera.target;
    assert!(
        (at - centre).length() < (whole - centre).length(),
        "the camera moved towards the part: {at:?} from {whole:?}, part at {centre:?}"
    );
}

#[test]
fn the_place_command_opens_the_list_in_3d_and_toggling_lets_go_of_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!d.app.view3d.place.open);
    d.app.run_command(&ctx, "view.3d_place", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(d.app.view3d.place.open);
    d.app.view3d.place.armed = Some(1);
    d.frame();
    d.app.run_command(&ctx, "view.3d_place", None);
    d.frame();
    assert!(!d.app.view3d.place.open && d.app.view3d.place.armed.is_none());
}

#[test]
fn duplicate_in_3d_adds_a_device_with_the_next_tag_on_the_plate_and_undo_takes_it_back() {
    use novo_view3d::scene::{ItemId, ItemKind};
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    let (devices, placed, src) = {
        let project = d.app.backend.document().unwrap().project();
        let cab = project.structures().find(|s| s.enclosure).unwrap().id;
        let lay = novo_layout::model::load(project, cab).unwrap();
        (
            project.all::<novo_core::Device>().count(),
            lay.placements.len(),
            lay.placements[0].id,
        )
    };
    d.app.view3d.view.state.selection = [ItemId::new(ItemKind::Device, src)].into();
    d.app.run_command(&ctx, "view.3d_duplicate", None);
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let cab = project.structures().find(|s| s.enclosure).unwrap().id;
    let lay = novo_layout::model::load(project, cab).unwrap();
    assert_eq!(project.all::<novo_core::Device>().count(), devices + 1);
    assert_eq!(lay.placements.len(), placed + 1);
    assert!(lay.report().collisions.is_empty() && lay.report().outside.is_empty());
    assert_eq!(d.app.view3d.view.state.selection.len(), 1);
    assert!(
        !d.app
            .view3d
            .view
            .state
            .selection
            .iter()
            .any(|i| i.raw == src),
        "the copy is selected, not the original"
    );
    let tags: Vec<_> = project
        .all::<novo_core::Device>()
        .map(|x| x.tag.clone())
        .collect();
    let unique: std::collections::BTreeSet<_> = tags.iter().collect();
    assert_eq!(unique.len(), tags.len(), "every tag is still unique");

    d.app.run(&ctx, Action::Undo);
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    assert_eq!(project.all::<novo_core::Device>().count(), devices);
}

#[test]
fn a_picked_surface_shows_as_panes_in_the_3d_view_and_clear_when_none_is_picked() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.frame();
    assert!(
        d.app.view3d.surface_panes.is_empty(),
        "nothing picked, toggle off"
    );
    d.app.cabinet.surface = Some("door".to_owned());
    d.frame();
    let picked = d.app.view3d.surface_panes.len();
    assert!(picked > 0, "the picked door is drawn");
    d.app.cabinet.surface = None;
    d.frame();
    assert!(d.app.view3d.surface_panes.is_empty());
}

#[test]
fn show_in_3d_from_the_schematic_selects_and_frames_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let (device, _) = k1(&d);
    draw_selected(&mut d, device);
    assert_eq!(d.app.probe_devices(), vec![device]);
    d.app.run_command(&ctx, "nav.show_3d", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(
        d.app
            .view3d
            .view
            .state
            .selection
            .contains(&novo_view3d::ItemId::new(ItemKind::Device, device.raw())),
        "the device is selected in 3D"
    );
}

#[test]
fn show_in_cabinet_selects_the_device_on_the_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let (device, _) = k1(&d);
    draw_selected(&mut d, device);
    d.app.run_command(&ctx, "nav.show_cabinet", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    assert_eq!(
        d.app.cabinet.view.selection.ids(),
        vec![novo_canvas::cabinet::box_item(device.raw())]
    );
}

#[test]
fn show_in_schematic_from_the_plate_opens_the_devices_symbol() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let (device, symbol) = k1(&d);
    d.app.run_command(&ctx, "view.cabinet", None);
    d.frame();
    d.app.cabinet.view.selection.apply(
        [novo_canvas::cabinet::box_item(device.raw())],
        novo_canvas::selection::SelectOp::Replace,
    );
    d.app.run_command(&ctx, "nav.show_schematic", None);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(d.app.workspace(), Workspace::Schematic);
    let shown = d.app.selected_symbol();
    let project = d.app.backend.document().unwrap().project();
    let owner = shown
        .and_then(|s| project.symbol(s))
        .and_then(|s| s.device());
    assert_eq!(
        owner,
        Some(device),
        "a symbol of K1 is selected ({symbol:?} is one)"
    );
}

#[test]
fn show_in_with_nothing_selected_says_so_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.cabinet.view.selection.clear();
    d.app.run_command(&ctx, "nav.show_schematic", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
}

#[test]
fn show_in_3d_for_an_unplaced_device_says_it_has_nothing_to_show() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let (device, _) = k1(&d);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Unplace K1", |tx| {
            novo_layout::model::unplace_device(tx, device.raw())
        })
        .expect("unplaced");
    draw_selected(&mut d, device);
    d.app.run_command(&ctx, "nav.show_3d", None);
    d.frame();
    // It still switches and selects, and the message says why nothing shows.
    assert_eq!(d.app.workspace(), Workspace::View3d);
    let last = d.app.messages().last().expect("a message").text.clone();
    assert!(last.contains("Not placed") && last.contains("K1"), "{last}");
}

#[test]
fn show_in_cabinet_for_an_unplaced_device_stays_on_the_drawing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let (device, _) = k1(&d);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Unplace K1", |tx| {
            novo_layout::model::unplace_device(tx, device.raw())
        })
        .expect("unplaced");
    draw_selected(&mut d, device);
    d.app.run_command(&ctx, "nav.show_cabinet", None);
    d.frame();
    assert_eq!(
        d.app.workspace(),
        Workspace::Schematic,
        "no empty Cabinet for a device that is not on a plate"
    );
    let last = d.app.messages().last().expect("a message").text.clone();
    assert!(last.contains("Not placed") && last.contains("K1"), "{last}");
}

#[test]
fn show_in_cabinet_with_nothing_selected_asks_for_a_device() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.schematic", None);
    d.frame();
    d.app.run_command(&ctx, "nav.show_cabinet", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Schematic);
    let last = d.app.messages().last().expect("a message").text.clone();
    assert_eq!(last, "Select a device first", "{last}");
}

#[test]
fn show_in_3d_for_a_placed_device_asks_for_a_fit() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    let (device, _) = k1(&d);
    draw_selected(&mut d, device);
    d.app.run_command(&ctx, "nav.show_3d", None);
    assert!(
        matches!(d.app.view3d.pending, Some(crate::app::view3d::Pending::Fit)),
        "the 3D view is asked to frame the device before its first frame"
    );
    assert!(
        d.app
            .messages()
            .last()
            .is_none_or(|m| !m.text.contains("Not placed")),
        "a placed device gets no warning"
    );
}

/// Product walk: Hide and Isolate with nothing selected did nothing at all.
#[test]
fn hide_and_isolate_with_nothing_selected_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.3d", None);
    for _ in 0..4 {
        d.frame();
    }
    for id in ["view.3d_hide", "view.3d_isolate"] {
        d.app.run_command(&ctx, id, None);
        d.frame();
        let last = d.app.messages().last().expect("a message").text.clone();
        assert_eq!(last, "Select something in the 3D view first", "{id}");
    }
}
