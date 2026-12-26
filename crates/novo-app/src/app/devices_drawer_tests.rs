//! The Devices drawer: ticked rows take a location together.

use novo_core::{DeviceTag, Project};

use super::gate1_tests::Drive;
use crate::actions::Action;
use eframe::egui;

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

fn location_of(d: &Drive, tag: &str) -> String {
    project(d)
        .devices()
        .find(|x| x.tag.to_string().ends_with(tag))
        .map(|x| {
            x.tag
                .location
                .iter()
                .map(|l| format!("+{l}"))
                .collect::<String>()
        })
        .unwrap()
}

#[test]
fn ticked_devices_get_their_location_in_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let ids: Vec<u64> = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Devices", |tx| {
            ["-B1", "-B2", "-B3", "-K1"]
                .iter()
                .map(|t| Ok(tx.add_device(DeviceTag::parse(t).unwrap(), "")?.raw()))
                .collect::<Result<Vec<_>, novo_core::ModelError>>()
        })
        .unwrap()
        .0;
    // The first three are ticked in the drawer; the contactor is not.
    d.app.wb.devices_checked.extend(ids[..3].iter().copied());
    d.app.set_selection_location("FIELD");
    d.frame();
    for tag in ["-B1", "-B2", "-B3"] {
        assert_eq!(location_of(&d, tag), "+FIELD", "{tag}");
    }
    assert_eq!(location_of(&d, "-K1"), "");
    d.app.backend.document_mut().unwrap().undo().unwrap();
    for tag in ["-B1", "-B2", "-B3"] {
        assert_eq!(location_of(&d, tag), "", "undone together: {tag}");
    }
}

#[test]
fn ticks_do_not_follow_into_another_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let ids: Vec<u64> = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Devices", |tx| {
            Ok(vec![
                tx.add_device(DeviceTag::parse("-B1").unwrap(), "")?.raw(),
            ])
        })
        .unwrap()
        .0;
    d.app.wb.devices_checked.extend(ids.iter().copied());
    // Another project replaces this one; its first device has a small id too.
    d.app.new_project();
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Devices", |tx| {
            tx.add_device(DeviceTag::parse("-B1").unwrap(), "")?;
            Ok(())
        })
        .unwrap();
    assert!(d.app.wb.devices_checked.is_empty());
    d.app.set_selection_location("FIELD");
    d.frame();
    assert_eq!(location_of(&d, "-B1"), "");
}

#[test]
fn a_nearly_empty_tab_keeps_the_drawer_tall_and_its_edge_drags_it_taller() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.app.wb.drawer = Some(super::workbench::Drawer::Terminals);
    for _ in 0..3 {
        d.frame();
    }
    let rect = || {
        egui::PanelState::load(&ctx, egui::Id::new("drawer"))
            .expect("the drawer is shown")
            .outer_rect
    };
    let first = rect();
    // Its share of a 900 point window, not the 120 point minimum.
    assert!(first.height() > 250.0, "{first:?}");
    let grab = egui::pos2(first.center().x, first.top() + 2.0);
    let to = grab - egui::vec2(0.0, 150.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(grab)]);
    d.frame_with(vec![button(grab, true)]);
    for step in 1..=5 {
        let at = grab.lerp(to, step as f32 / 5.0);
        d.frame_with(vec![egui::Event::PointerMoved(at)]);
    }
    d.frame_with(vec![button(to, false)]);
    d.frame();
    let after = rect();
    assert!(
        after.height() > first.height() + 100.0,
        "{first:?} {after:?}"
    );
}
