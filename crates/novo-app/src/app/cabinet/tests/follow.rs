//! The Cabinet tab opens the cabinet the learner comes from, and another project starts with the
//! heat and EMC layers off.

use novo_core::{DeviceTag, MountingPlate, Page};
use novo_layout::enclosure::Enclosure;
use novo_layout::model::set_enclosure;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

#[test]
fn the_cabinet_tab_opens_the_cabinet_of_the_page_shown() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let mut pumps = None;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Two cabinets", |tx| {
            for name in ["+CAB1", "+CAB2"] {
                let cab = tx.add_structure(DeviceTag::parse(name)?, "Cabinet", true)?;
                tx.set_plate(
                    cab,
                    Some(MountingPlate {
                        width: 600.0,
                        height: 800.0,
                        margin: 10.0,
                    }),
                )?;
                set_enclosure(
                    tx,
                    cab,
                    &Enclosure {
                        width: 800.0,
                        height: 1000.0,
                        depth: 300.0,
                        plate_setback: 0.0,
                        door: None,
                        front_clearance: None,
                        hinge_side_clearance: None,
                    },
                )?;
            }
            let page = tx.add_page("9")?;
            let at = DeviceTag::parse("+CAB2")?;
            tx.update::<Page>(page, |p| p.structure = at)?;
            pumps = Some(page);
            Ok(())
        })
        .unwrap();
    d.app.current_page = pumps;
    d.app.switch_workspace(Workspace::Schematic);
    d.frame();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let shown = d.app.cabinet.location.clone().expect("a cabinet is shown");
    assert_eq!(shown.location, ["CAB2"]);
}

#[test]
fn a_lesson_starts_with_heat_and_another_project_with_emc_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_example();
    d.frame();
    d.app.cabinet.heat.on = true;
    d.app.cabinet.emc.on = true;
    d.app.open_example();
    d.frame();
    assert!(!d.app.cabinet.emc.on);
    d.app.cabinet.heat.on = true;
    d.app.start_lesson_now("heat-and-sizing");
    d.frame();
    assert!(!d.app.cabinet.heat.on);
}

#[test]
fn a_door_view_draws_no_busbar_of_the_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("A cabinet with a busbar", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                }),
            )?;
            tx.add_rail(cab, 20.0, 20.0, 500.0, novo_core::RailKind::Busbar)?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 800.0,
                    height: 1000.0,
                    depth: 300.0,
                    plate_setback: 0.0,
                    door: Some(novo_layout::enclosure::Door {
                        hinge: novo_layout::enclosure::Hinge::Left,
                        max_angle: 90.0,
                        inner_depth: 0.0,
                    }),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    d.frame();
    let items = |d: &Drive| d.app.cabinet.scene.scene().iter().count();
    assert_eq!(items(&d), 2, "the plate and its bar");
    d.app.cabinet.surface = Some("door".to_owned());
    d.frame();
    d.frame();
    assert_eq!(d.app.cabinet.surface.as_deref(), Some("door"));
    assert_eq!(items(&d), 1, "the door only");
}

#[test]
fn another_project_fits_its_plate_afresh() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.open_example();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    d.frame();
    assert!(d.app.cabinet.fitted.as_ref().is_some());
    d.app.open_example();
    assert!(d.app.cabinet.fitted.as_ref().is_none());
}

/// The Routes panel takes its room beside the plate and an untouched view still shows all of it
/// (R2B31-7). Showing a device, as a click on a problem row does, never zooms the plate in
/// (PC2-264).
#[test]
fn a_side_panel_refits_the_plate_and_a_reveal_never_zooms_in() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.open_example();
    // A wide plate, so the narrower view beside a panel cannot hold it at the old zoom.
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("A wide plate", |tx| {
            let cab = tx
                .project()
                .structures()
                .find(|s| s.plate.is_some())
                .map(|s| s.id)
                .expect("a plate");
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 900.0,
                    height: 500.0,
                    margin: 10.0,
                }),
            )?;
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    for _ in 0..8 {
        d.frame_sized(eframe::egui::vec2(1000.0, 700.0), Vec::new());
    }
    // The canvas snaps the drawing to whole pixels, which moves the centre by a fraction of one:
    // that is not the person moving the view.
    d.app.cabinet.view.viewport.center.x += 0.4 / d.app.cabinet.view.viewport.zoom;
    d.frame_sized(eframe::egui::vec2(1000.0, 700.0), Vec::new());
    let wide = d.app.cabinet.view.viewport;
    d.app.cabinet.routes = true;
    for _ in 0..12 {
        d.frame_sized(eframe::egui::vec2(1000.0, 700.0), Vec::new());
    }
    let narrow = d.app.cabinet.view.viewport;
    assert!(narrow.size.x < wide.size.x, "the panel takes room");
    // All of the plate is still in view, not under the panel.
    let width = d
        .app
        .backend
        .document()
        .unwrap()
        .project()
        .structures()
        .find_map(|s| s.plate.map(|p| p.width as f32))
        .expect("a plate");
    let (low, high) = (
        narrow.screen_to_world(novo_canvas::Vec2::ZERO),
        narrow.screen_to_world(narrow.size),
    );
    assert!(
        low.x <= 1.0 && high.x >= width - 1.0,
        "view {low} to {high}, plate 0 to {width}"
    );
    let device = d
        .doc()
        .project()
        .devices()
        .find(|dev| dev.tag.to_string().ends_with("-K1"))
        .map(|dev| dev.id.raw())
        .expect("a contactor");
    d.app
        .cabinet
        .view
        .reveal([novo_canvas::cabinet::box_item(device)]);
    for _ in 0..40 {
        d.frame_sized(eframe::egui::vec2(1000.0, 700.0), Vec::new());
    }
    let shown = d.app.cabinet.view.viewport;
    assert!(
        shown.zoom <= narrow.zoom * 1.001,
        "{} then {}",
        narrow.zoom,
        shown.zoom
    );
}
