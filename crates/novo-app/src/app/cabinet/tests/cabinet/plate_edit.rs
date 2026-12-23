//! Cabinet canvas tests: plate edit.

use super::*;

#[test]
fn drop_move_rotate_and_remove_are_each_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;

    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    let placed = |d: &Drive| {
        let l = novo_layout::model::load(d.app.backend.document().unwrap().project(), cab).unwrap();
        l.placements.first().map(|p| (p.x, p.y, p.rotated))
    };
    assert_eq!(placed(&d), Some((100.0, 120.0, false)));

    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Rotate(vec![device]), Some(cab), l, &[]);
    assert_eq!(placed(&d), Some((100.0, 120.0, true)));

    // Moving keeps the turn.
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 200.0, 40.0), Some(cab), l, &[]);
    assert_eq!(placed(&d), Some((200.0, 40.0, true)));

    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Remove(vec![device]), Some(cab), l, &[]);
    assert_eq!(placed(&d), None);
    d.app.run(&ctx, Action::Undo);
    assert_eq!(placed(&d), Some((200.0, 40.0, true)));
}

#[test]
fn a_ghost_is_drawn_but_never_stored() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    d.app.cabinet.ghost = Some((device, 100.0, 100.0));
    d.frame();
    d.frame();
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 0);
    // Without a hovering payload the ghost is cleared again.
    assert!(d.app.cabinet.ghost.is_none());
}

#[test]
fn a_device_off_the_middle_of_its_rail_is_reported() {
    use novo_layout::state::CabinetLayout;
    use novo_layout::{Placement, Plate, Rail, Size};
    let mut l = CabinetLayout::new(Plate {
        width: 300.0,
        height: 300.0,
        margin: 10.0,
    });
    l.rails = vec![Rail {
        id: 3,
        x: 20.0,
        y: 100.0,
        length: 250.0,
        vertical: false,
    }];
    let on = |id: u64, y: f64| Placement {
        id,
        x: 20.0 + 60.0 * id as f64,
        y,
        rotated: false,
        size: Size::from_part(Some(45.0), Some(90.0)),
        clearance: None,
        margins: Default::default(),
        rail: Some(3),
    };
    // -K1 is centred on the rail line (y 100), -K2 has it on its top edge.
    l.placements = vec![on(1, 55.0), on(2, 100.0)];
    let off: Vec<u64> = l.report().off_centre.iter().map(|o| o.0).collect();
    assert_eq!(off, vec![2], "only -K2 has the rail on its top edge");
    assert!(!l.report().is_clean());
}

#[test]
fn a_device_too_deep_for_the_door_gets_its_own_mark() {
    use novo_canvas::cabinet::BoxState;
    use novo_layout::enclosure::Enclosure;
    use novo_layout::state::CabinetLayout;
    use novo_layout::{Plate, Size};
    let mut l = CabinetLayout::new(Plate {
        width: 300.0,
        height: 300.0,
        margin: 10.0,
    });
    let size = Size::from_part(Some(45.0), Some(90.0));
    l.drop_device(1, size, 20.0, 20.0);
    l.drop_device(2, size, 120.0, 20.0);
    l.enclosure = Some(Enclosure {
        width: 400.0,
        height: 400.0,
        depth: 200.0,
        plate_setback: 20.0,
        door: None,
        front_clearance: None,
        hinge_side_clearance: None,
    });
    l.depths.insert(1, 220.0);
    l.depths.insert(2, 80.0);
    let name = |id: u64| format!("-K{id}");
    let view = crate::app::cabinet::cabinet_view(&l, &name);
    let state = |id| view.boxes.iter().find(|b| b.id == id).unwrap().state;
    assert_eq!(state(1), BoxState::TooDeep);
    assert_eq!(state(2), BoxState::Ok);
    let deep: Vec<(u64, f64)> = l.door_report().unwrap().too_deep.clone();
    assert_eq!(deep, vec![(1, 40.0)]);
}

#[test]
fn r_on_the_plate_turns_the_selected_device_in_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (cab, _) = selected_on_plate(&mut d);
    let size = |d: &Drive| {
        let l = layout_of(d, cab).unwrap();
        let p = &l.placements[0];
        (p.rotated, p.footprint().w, p.footprint().h)
    };
    let (r0, w0, h0) = size(&d);
    assert!(!r0);
    press(&mut d, egui::Key::R);
    d.frame();
    let (r1, w1, h1) = size(&d);
    assert!(r1, "R turned the device");
    assert_eq!((w1, h1), (h0, w0));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert_eq!(size(&d), (false, w0, h0));
}

#[test]
fn delete_on_the_plate_unplaces_the_device_and_keeps_it_in_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (cab, device) = selected_on_plate(&mut d);
    let devices = |d: &Drive| project(d).devices().count();
    let before = devices(&d);
    press(&mut d, egui::Key::Delete);
    d.frame();
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 0);
    assert_eq!(devices(&d), before, "the device stays in the project");
    let cands = novo_layout::model::candidates(project(&d), cab);
    let l = layout_of(&d, cab).unwrap();
    assert!(l.unplaced(&cands).iter().any(|c| c.id == device));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 1);
}

#[test]
fn x_on_the_plate_says_why_it_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (_, _) = selected_on_plate(&mut d);
    press(&mut d, egui::Key::X);
    assert!(d.app.messages().iter().any(|m| m.text.contains("Mirror")));
}

/// A right-click on the plate opens a menu for what is under it; its rows
/// run the same commands as the toolbar.
#[test]
fn right_click_on_the_plate_opens_a_menu_for_what_is_under_it() {
    use crate::app::cabinet::menu::Target;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    d.frame();
    d.frame();

    let right_click = |d: &mut Drive, at: egui::Pos2| {
        let ev = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        d.frame_with(vec![egui::Event::PointerMoved(at)]);
        d.frame_with(vec![ev(true)]);
        d.frame_with(vec![ev(false)]);
        d.frame();
    };

    // On the device: the menu is the device's, and the device is selected.
    let canvas = d.app.cabinet.plate_rect.expect("the plate was shown");
    let view = &d.app.cabinet.view;
    let world = novo_canvas::vec2(100.0 + 20.0, 120.0 + 40.0);
    let s = view.viewport.world_to_screen(world);
    right_click(&mut d, egui::pos2(canvas.left() + s.x, canvas.top() + s.y));
    let menu = d.app.cabinet.menu.expect("a menu opened on the device");
    assert_eq!(menu.target, Target::Device(device));
    assert_eq!(d.app.cabinet_selected(), vec![device]);

    // Escape closes it; a click on empty plate opens the plate menu.
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert!(d.app.cabinet.menu.is_none());
    let view = &d.app.cabinet.view;
    let s = view
        .viewport
        .world_to_screen(novo_canvas::vec2(400.0, 500.0));
    right_click(&mut d, egui::pos2(canvas.left() + s.x, canvas.top() + s.y));
    let menu = d.app.cabinet.menu.expect("a menu opened on the plate");
    assert_eq!(menu.target, Target::Plate);
}

#[test]
fn a_drop_on_a_rail_line_stays_mounted_and_one_off_it_leaves_the_rail() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let layout = layout_of(&d, cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();

    let device = cands[0].id;
    let on = |d: &Drive| {
        let l = layout_of(d, cab).unwrap();
        let p = l
            .placements
            .iter()
            .find(|p| p.id == device)
            .unwrap()
            .clone();
        let rail = p
            .rail
            .and_then(|r| l.rails.iter().find(|x| x.id == r).cloned());
        (p, rail)
    };
    let (p, rail) = on(&d);
    let rail = rail.expect("Place all mounts every device");
    let f = p.footprint();
    assert!(
        (f.y + f.h / 2.0 - rail.y).abs() < 1e-9,
        "the rail runs through the middle of the device"
    );

    // Along the rail, on its line: still mounted, with the new offset.
    let l = layout_of(&d, cab);
    // A free spot along the rail (a drop on a neighbour is refused).
    let dx = [60.0, -60.0, 120.0, -120.0, 180.0, -180.0]
        .into_iter()
        .find(|dx| {
            let lay = l.as_ref().unwrap();
            lay.drop_refusal(device, p.size, p.x + dx, p.y, p.rotated)
                .is_none()
                && lay
                    .drop_refusal(device, p.size, p.x + dx, p.y + 4.0, p.rotated)
                    .is_none()
        })
        .expect("a free spot on the rail");
    d.app
        .cabinet_ask(Ask::Drop(device, p.x + dx, p.y), Some(cab), l, &cands);
    let (moved, mounted) = on(&d);
    assert_eq!(moved.x, p.x + dx);
    assert_eq!(moved.rail, Some(rail.id));
    assert!(mounted.is_some());
    let record = project(&d)
        .all::<CabinetPlacement>()
        .find(|c| c.device.raw() == device)
        .unwrap();
    assert_eq!(record.rail_offset, Some(p.x + dx - rail.x));

    // Off the line by a few millimetres: not mounted any more.
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, p.x + dx, p.y + 4.0), Some(cab), l, &cands);
    assert_eq!(on(&d).0.rail, None);
}

#[test]
fn centre_rails_moves_only_the_rails_and_is_one_undo_step() {
    use crate::app::cabinet::rails::RailAsk;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    let layout = novo_layout::model::load(project(&d), cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();

    // An old plan: the rails sit 12 mm below the middle of their devices.
    // (Ducts are rails in the model too; only DIN rails with devices follow.)
    let l = layout_of(&d, cab).unwrap();
    let rails: Vec<_> = l
        .rails
        .iter()
        .filter(|r| l.placements.iter().any(|p| p.rail == Some(r.id)))
        .map(|r| (novo_core::RailId::from(r.id), r.y))
        .collect();
    assert!(!rails.is_empty());
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Old plan", |tx| {
            for (id, y) in &rails {
                tx.update::<Rail>(*id, |r| r.y = y + 12.0)?;
            }
            Ok(())
        })
        .unwrap();
    let devices = |d: &Drive| -> Vec<(u64, f64, f64)> {
        let mut v: Vec<_> = project(d)
            .all::<CabinetPlacement>()
            .map(|p| (p.id.raw(), p.x, p.y))
            .collect();
        v.sort_by_key(|a| a.0);
        v
    };
    let before = devices(&d);
    let off = |d: &Drive| {
        let l = layout_of(d, cab).unwrap();
        novo_layout::centre_rails(&l.rails, &l.placements).len()
    };
    assert_eq!(off(&d), rails.len());

    d.app.cabinet_rail_ask(Some(cab), RailAsk::CentreRails);
    d.frame();
    assert_eq!(off(&d), 0);
    for (id, y) in &rails {
        assert!((project(&d).get::<Rail>(*id).unwrap().y - y).abs() < 1e-6);
    }
    assert_eq!(devices(&d), before, "devices must not move");

    // One undo step brings the 12 mm back.
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(off(&d), rails.len());
    assert_eq!(devices(&d), before);
}

/// R2B33-1: turning a device that stands flush at the plate edge must not leave it sticking out
/// of the plate (the drill table then put holes beyond the plate): it is pushed back in, in the
/// same undo step, and the status line says so.
#[test]
fn turning_a_device_at_the_plate_edge_keeps_it_on_the_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    let l = layout_of(&d, cab);
    let usable = l.as_ref().unwrap().plate.usable();
    // The footprint of the device as the plan sizes it.
    let size = novo_layout::model::candidates(project(&d), cab)[0].size;
    assert!(
        (size.width - size.height).abs() > 1.0,
        "the test needs a device that is not square"
    );
    let (x, y) = (
        usable.x + usable.w - size.width,
        usable.y + usable.h - size.height,
    );
    d.app
        .cabinet_ask(Ask::Drop(device, x, y), Some(cab), l, &[]);
    let load = |d: &Drive| novo_layout::model::load(project(d), cab).unwrap();
    assert!(
        load(&d).report().outside.is_empty(),
        "flush is on the plate"
    );

    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Rotate(vec![device]), Some(cab), l, &[]);
    let after = load(&d);
    let p = after.placements.iter().find(|p| p.id == device).unwrap();
    assert!(p.rotated, "it was turned");
    assert!(
        after.report().outside.is_empty(),
        "turned at the edge it stuck out of the plate: {:?}",
        p.footprint()
    );
    assert!(
        d.app
            .messages
            .iter()
            .any(|m| m.text.contains("moved back inside")),
        "the person is told it moved"
    );
    // One undo step puts both the turn and the move back.
    d.app.run(&ctx, Action::Undo);
    let back = load(&d);
    let p = back.placements.iter().find(|p| p.id == device).unwrap();
    assert_eq!((p.x, p.y, p.rotated), (x, y, false));
}

/// Turning a device that is mounted on a DIN rail goes through the same placement as a drop: near
/// the plate edge it is pushed back inside (staying on its rail, or the rail grows as for a
/// drop); in the middle it only turns. Either way one undo puts everything back.
#[test]
fn turning_a_rail_mounted_device_stays_on_its_rail_and_on_the_plate() {
    for near_edge in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        add_cabinet(&mut d);
        d.app.run(&ctx, Action::ShowCabinet);
        d.frame();
        let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
        d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
        let usable = layout_of(&d, cab).unwrap().plate.usable();
        let rail_y = usable.y + usable.h / 2.0;
        d.app
            .backend
            .document_mut()
            .unwrap()
            .transact("Rail", |tx| {
                let r = tx.add_rail(
                    cab,
                    usable.x,
                    rail_y,
                    usable.w,
                    novo_core::RailKind::DinRail,
                )?;
                tx.set_rail_size(r, usable.w, 35.0, 7.5)
            })
            .unwrap();
        let cand = novo_layout::model::candidates(project(&d), cab)[0].clone();
        assert!(
            (cand.size.width - cand.size.height).abs() > 1.0,
            "the test needs a device that is not square"
        );
        let x = if near_edge {
            usable.x + usable.w - cand.size.width
        } else {
            usable.x + usable.w / 2.0
        };
        let y = rail_y - cand.size.height / 2.0;
        let l = layout_of(&d, cab);
        d.app
            .cabinet_ask(Ask::Drop(cand.id, x, y), Some(cab), l, &[]);
        let load = |d: &Drive| novo_layout::model::load(project(d), cab).unwrap();
        let before = load(&d);
        let p0 = before
            .placements
            .iter()
            .find(|p| p.id == cand.id)
            .expect("the device is placed")
            .clone();
        assert!(p0.rail.is_some(), "the drop mounted it on the rail");
        let rail_len = |l: &novo_core::Project, id: u64| {
            l.get::<novo_core::Rail>(novo_core::RailId::from(id))
                .map(|r| r.length)
        };
        let len0 = rail_len(project(&d), p0.rail.unwrap());

        let l = layout_of(&d, cab);
        d.app
            .cabinet_ask(Ask::Rotate(vec![cand.id]), Some(cab), l, &[]);
        let after = load(&d);
        let p = after.placements.iter().find(|p| p.id == cand.id).unwrap();
        assert!(p.rotated, "near_edge {near_edge}: it was turned");
        assert!(
            after.report().outside.is_empty(),
            "near_edge {near_edge}: turned, it left the plate: {:?}",
            p.footprint()
        );
        assert!(
            p.rail.is_some(),
            "near_edge {near_edge}: it came off its rail"
        );
        if !near_edge {
            let (old, new) = (p0.footprint(), p.footprint());
            assert!(
                ((old.x + old.w / 2.0) - (new.x + new.w / 2.0)).abs() < 1e-6
                    && ((old.y + old.h / 2.0) - (new.y + new.h / 2.0)).abs() < 1e-6,
                "in the middle it turns about its centre"
            );
            assert_eq!(p.rail, p0.rail);
        }
        let _ = len0;

        d.app.run(&ctx, Action::Undo);
        let back = load(&d);
        let p = back.placements.iter().find(|p| p.id == cand.id).unwrap();
        assert_eq!(
            (p.x, p.y, p.rotated, p.rail),
            (p0.x, p0.y, false, p0.rail),
            "near_edge {near_edge}: one undo puts it back"
        );
        assert_eq!(rail_len(project(&d), p0.rail.unwrap()), len0);
    }
}
