//! Cabinet canvas tests: lessons.

use super::*;

#[test]
fn cabinet_actions_tick_their_lesson_steps() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at(&mut d, dir.path(), "cabinet-layout", "drag-first");
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let devices = novo_layout::model::candidates(project(&d), cab);
    let (a, b) = (devices[0].id, devices[1].id);

    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(a, 100.0, 100.0), Some(cab), l, &[]);
    assert!(
        step_done(&mut d, "drag-first"),
        "a drop raises cabinet_dropped"
    );

    while d
        .app
        .learn
        .run
        .as_ref()
        .unwrap()
        .step()
        .is_some_and(|s| s.id != "rotate")
    {
        d.app.learn.run.as_mut().unwrap().skip();
    }
    let l = layout_of(&d, cab);
    d.app.cabinet_ask(Ask::Rotate(vec![a]), Some(cab), l, &[]);
    assert!(step_done(&mut d, "rotate"), "a turn raises cabinet_rotated");

    while d
        .app
        .learn
        .run
        .as_ref()
        .unwrap()
        .step()
        .is_some_and(|s| s.id != "take-off")
    {
        d.app.learn.run.as_mut().unwrap().skip();
    }
    let l = layout_of(&d, cab);
    d.app.cabinet_ask(Ask::Remove(vec![a]), Some(cab), l, &[]);
    assert!(
        step_done(&mut d, "take-off"),
        "a removal raises cabinet_removed"
    );
    let _ = b;

    while d
        .app
        .learn
        .run
        .as_ref()
        .unwrap()
        .step()
        .is_some_and(|s| s.id != "accept")
    {
        d.app.learn.run.as_mut().unwrap().skip();
    }
    let layout = layout_of(&d, cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    assert!(
        step_done(&mut d, "accept"),
        "accepting raises cabinet_plan_accepted"
    );
}

#[test]
fn exporting_the_wire_cut_ticks_its_lesson_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at(&mut d, dir.path(), "cut-lengths", "export-cut");
    let path = dir.path().join("cut.csv");
    assert!(d.app.export_wire_cut_to(&path).is_some());
    assert!(step_done(&mut d, "export-cut"));
}

#[test]
fn the_cabinet_registers_the_controls_and_panels_lessons_point_at() {
    use novo_layout::enclosure::{Door, Enclosure, Hinge};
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
    let e = Enclosure {
        width: 650.0,
        height: 850.0,
        depth: 250.0,
        plate_setback: 20.0,
        door: Some(Door {
            hinge: Hinge::Right,
            max_angle: 110.0,
            inner_depth: 0.0,
        }),
        front_clearance: Some(400.0),
        hinge_side_clearance: None,
    };
    d.app
        .cabinet_ask(Ask::SetEnclosure(e), Some(cab), None, &[]);
    d.app.cabinet.plate_card = true;
    d.app.cabinet.routes = true;
    d.app.cabinet.rails.open = true;
    d.app.sizing.panel_open = true;
    d.frame();
    d.frame();
    for id in [
        "cabinet.canvas",
        "cabinet.unplaced",
        "cabinet.problems",
        "cabinet.inspector",
        "cabinet.door",
        "cabinet.door.apply",
        "cabinet.routes_panel",
        "cabinet.wire_rules",
        "cabinet.sizing",
        "cabinet.rails",
        "cabinet.plate_drawing",
    ] {
        let rect = d
            .app
            .learn_anchor(id)
            .unwrap_or_else(|| panic!("`{id}` is not on screen"));
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{id}: {rect:?}");
    }
}

#[test]
fn the_drawer_keys_work_in_the_cabinet_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    d.key(egui::Key::Num4, egui::Modifiers::COMMAND);
    assert_eq!(d.app.wb.drawer, Some(crate::app::workbench::Drawer::Cables));
    d.key(egui::Key::Num5, egui::Modifiers::COMMAND);
    assert_eq!(
        d.app.wb.drawer,
        Some(crate::app::workbench::Drawer::Devices)
    );
    d.key(egui::Key::Num3, egui::Modifiers::COMMAND);
    assert_eq!(
        d.app.wb.drawer,
        Some(crate::app::workbench::Drawer::Terminals)
    );
}

#[test]
fn picking_a_device_and_leaving_the_table_raise_their_lesson_signals() {
    use novo_learn::Event;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at(&mut d, dir.path(), "cabinet-layout", "accept");
    let seen = |d: &Drive, name: &str| {
        d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .has_seen(&Event::Signal(name.to_owned()))
    };
    assert!(
        !seen(&d, "cabinet_device_picked"),
        "nothing picked on entry"
    );
    let ctx0 = d.ctx.clone();
    d.app.run(&ctx0, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let id = novo_layout::model::candidates(project(&d), cab)[0].id;
    d.app.cabinet_ask(Ask::Select(id), None, None, &[]);
    d.frame();
    assert!(seen(&d, "cabinet_device_picked"), "a new pick raises it");

    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.cabinet_table", None);
    d.frame();
    assert!(
        !seen(&d, "cabinet_table_closed"),
        "opening the table is not closing it"
    );
    d.app.run_command(&ctx, "view.cabinet_table", None);
    d.frame();
    assert!(
        seen(&d, "cabinet_table_closed"),
        "the second press closes it"
    );
}

#[test]
fn undoing_the_drop_raises_unplaced_but_an_undo_that_keeps_the_device_does_not() {
    use novo_learn::Event;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at(&mut d, dir.path(), "cabinet-layout", "drag-first");
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let devices = novo_layout::model::candidates(project(&d), cab);
    let (a, b) = (devices[0].id, devices[1].id);
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(a, 20.0, 20.0), Some(cab), l, &[]);
    d.frame();
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(b, 150.0, 20.0), Some(cab), l, &[]);
    d.frame();
    d.app.learn.run.as_mut().unwrap().skip();
    let seen = |d: &Drive| {
        d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .has_seen(&Event::Signal("cabinet_unplaced".to_owned()))
    };
    // Moving a device and undoing the move leaves both on the plate.
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(b, 150.0, 80.0), Some(cab), l, &[]);
    d.frame();
    d.app.run_command(&ctx, "edit.undo", None);
    d.frame();
    assert!(
        !seen(&d),
        "an undo that keeps every device placed is not a take-back"
    );
    // Undoing the drop of the second device puts it back in the list.
    d.app.run_command(&ctx, "edit.undo", None);
    d.frame();
    d.frame();
    assert!(seen(&d), "the device went back to the Unplaced list");
}

#[test]
fn only_a_drop_inside_the_free_space_raises_the_spacing_signal() {
    // F30-2: the step ticked on any drop, even at a gap that gives no warning.
    use novo_learn::Event;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at(&mut d, dir.path(), "cabinet-layout", "overlap");
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let devices = novo_layout::model::candidates(project(&d), cab);
    let find = |d: &Drive, tag: &str| {
        project(d)
            .devices()
            .find(|x| x.tag.to_string().ends_with(tag))
            .unwrap()
            .id
            .raw()
    };
    let _ = devices;
    let (f1, k1) = (find(&d, "-F1"), find(&d, "-K1"));
    let seen = |d: &Drive| {
        d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .has_seen(&Event::Signal("cabinet_spacing_warned".to_owned()))
    };
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(f1, 20.0, 20.0), Some(cab), l, &[]);
    d.frame();
    // The lesson turns -F1 before this step: it is then 90 mm wide, so x = 113 is a 3 mm gap.
    let l = layout_of(&d, cab);
    d.app.cabinet_ask(Ask::Rotate(vec![f1]), Some(cab), l, &[]);
    d.frame();
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(k1, 200.0, 20.0), Some(cab), l, &[]);
    d.frame();
    d.frame();
    assert!(!seen(&d), "a far drop gives no spacing warning");
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(k1, 113.0, 20.0), Some(cab), l, &[]);
    d.frame();
    d.frame();
    assert!(seen(&d), "a drop inside the free space raises it");
}

#[test]
fn the_plate_lesson_does_not_offer_all_panels_beside_place_all() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at(&mut d, dir.path(), "cabinet-layout", "place-all");
    // +CAB is the only cabinet; the motor in +FLD is a field location.
    assert!(!crate::app::cabinet::offers_all_panels(project(&d), false));
    assert!(crate::app::cabinet::offers_all_panels(project(&d), true));
}
