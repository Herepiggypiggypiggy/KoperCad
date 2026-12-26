//! Cabinet canvas tests: place all.

use super::*;

#[test]
fn place_all_previews_then_accepts_as_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    assert_eq!(
        d.app.cabinet.location.as_ref().unwrap().to_string(),
        "+CAB1"
    );

    // No plate yet: the first ask sets it.
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    assert!(
        project(&d)
            .get::<novo_core::Structure>(cab)
            .unwrap()
            .plate
            .is_some()
    );

    // Place all only previews.
    let layout = novo_layout::model::load(project(&d), cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.frame();
    assert!(d.app.cabinet.preview.is_some());
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 0);

    // Accepting places all three with rails, in one step.
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 3);
    assert!(project(&d).all::<Rail>().count() >= 1);
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 0);
    assert_eq!(project(&d).all::<Rail>().count(), 0);

    d.app.run(&ctx, Action::ShowSchematic);
    assert_eq!(d.app.workspace(), Workspace::Schematic);
}

/// A terminal strip made as `-X1` has no location; Place all still puts it
/// on the plate of the only cabinet. With a second cabinet it names the
/// strip and says why it is left off.
#[test]
fn place_all_places_a_terminal_strip_without_a_location_and_names_what_it_leaves() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    let strip = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("Strip", |tx| {
            tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())
        })
        .unwrap()
        .0
        .raw();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app
        .cabinet_ask(Ask::PlaceAll, Some(cab), layout_of(&d, cab), &cands);
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();
    let layout = layout_of(&d, cab).unwrap();
    assert!(
        layout.placements.iter().any(|p| p.id == strip),
        "X1 is on the plate"
    );
    assert_eq!(layout.placements.len(), 4);
}

/// With two cabinets a strip without a location belongs to neither: Place all
/// names it and says why instead of leaving it out silently.
#[test]
fn place_all_names_a_device_no_cabinet_takes() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Strip and second cabinet", |tx| {
            tx.add_terminal_strip(DeviceTag::parse("-X1").unwrap())?;
            tx.add_structure(DeviceTag::parse("+CAB2").unwrap(), "Second", true)?;
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d)
        .structures()
        .find(|s| s.enclosure && s.tag.to_string() == "+CAB1")
        .unwrap()
        .id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app
        .cabinet_ask(Ask::PlaceAll, Some(cab), layout_of(&d, cab), &cands);
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("Not placed: -X1") && t.contains("no location")),
        "{texts:?}"
    );
}

#[test]
fn place_all_names_many_left_out_devices_in_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Crowded cabinet", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "Big")?;
            tx.set_property(part, "width_mm", Some(Value::Float(200.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(300.0)))?;
            for n in 1..=30 {
                let tag = DeviceTag::parse(&format!("=A1+CAB1-K{n}")).unwrap();
                let device = tx.add_device(tag, "")?;
                tx.assign_part(device, part)?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d)
        .structures()
        .find(|s| s.enclosure && s.tag.to_string() == "+CAB1")
        .unwrap()
        .id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app
        .cabinet_ask(Ask::PlaceAll, Some(cab), layout_of(&d, cab), &cands);
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    let left_out: Vec<_> = texts
        .iter()
        .filter(|t| t.starts_with("Not placed:"))
        .collect();
    assert_eq!(left_out.len(), 1, "{texts:?}");
    assert!(left_out[0].contains("devices (no room left on the plate), for example"));
    assert!(left_out[0].len() < 200, "{}", left_out[0]);
    assert!(left_out[0].ends_with("Size enclosure picks a box that holds them"));

    // The offered plate is one Place all really fills; none is offered once
    // everything is placed.
    let rules = novo_layout::rules::RuleSet::standard();
    let layout = layout_of(&d, cab).unwrap();
    let plate = crate::app::cabinet::rules::plate_that_holds(project(&d), cab, &layout, &rules)
        .expect("a bigger plate holds all 30");
    assert!(plate.width >= 600.0 && plate.height >= 800.0);
    d.app
        .cabinet_ask(Ask::SetPlateSize(cab, plate), Some(cab), None, &[]);
    d.frame();
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app
        .cabinet_ask(Ask::PlaceAll, Some(cab), layout_of(&d, cab), &cands);
    assert!(
        d.app
            .cabinet
            .preview
            .as_ref()
            .is_some_and(|p| p.unplaced.is_empty()),
        "{plate:?}"
    );
}

#[test]
fn place_every_panel_sets_plates_places_all_and_skips_empty_panels() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Three panels", |tx| {
            for tag in ["+CAB1", "+CAB2", "+CAB3"] {
                tx.add_structure(DeviceTag::parse(tag).unwrap(), "", true)?;
            }
            let big = tx.add_part("ACME", "Big")?;
            tx.set_property(big, "width_mm", Some(Value::Float(200.0)))?;
            tx.set_property(big, "height_mm", Some(Value::Float(300.0)))?;
            let small = tx.add_part("ACME", "Small")?;
            tx.set_property(small, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(small, "height_mm", Some(Value::Float(90.0)))?;
            for n in 1..=30 {
                let device =
                    tx.add_device(DeviceTag::parse(&format!("+CAB1-K{n}")).unwrap(), "")?;
                tx.assign_part(device, big)?;
            }
            for n in 1..=3 {
                let device =
                    tx.add_device(DeviceTag::parse(&format!("+CAB2-Q{n}")).unwrap(), "")?;
                tx.assign_part(device, small)?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();

    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 33);
    let plates: Vec<_> = project(&d)
        .structures()
        .map(|s| (s.tag.to_string(), s.plate.is_some()))
        .collect();
    assert_eq!(
        plates,
        vec![
            ("+CAB1".into(), true),
            ("+CAB2".into(), true),
            ("+CAB3".into(), false)
        ]
    );
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        texts.iter().any(
            |t| t.starts_with("Placed 33 devices on 2 panels. 1 plate enlarged.")
                && t.contains("+CAB3, skipped")
        ),
        "{texts:?}"
    );

    // The view lands on the panel with the most devices, and the result stays
    // on screen as a banner until closed.
    assert_eq!(
        d.app.cabinet.location.as_ref().unwrap().to_string(),
        "+CAB1"
    );
    assert!(
        d.app
            .cabinet
            .result
            .as_ref()
            .is_some_and(|(t, _)| t.starts_with("Placed 33 devices on 2 panels"))
    );

    // One undo step takes all of it back.
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 0);
}

/// Timing of the plate search on a crowded panel, run by hand:
/// `cargo test -p novo-app plate_search_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing probe"]
fn plate_search_timing_on_a_crowded_panel() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Crowded", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "", true)?;
            let part = tx.add_part("ACME", "P")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            for n in 1..=400 {
                let device =
                    tx.add_device(DeviceTag::parse(&format!("+CAB1-K{n}")).unwrap(), "")?;
                tx.assign_part(device, part)?;
            }
            Ok(())
        })
        .unwrap();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let layout = layout_of(&d, cab).unwrap();
    let rules = novo_layout::rules::RuleSet::standard();
    let t = std::time::Instant::now();
    let plate = crate::app::cabinet::rules::plate_that_holds(project(&d), cab, &layout, &rules);
    println!(
        "plate_that_holds, 400 devices: {:?} in {:?}",
        plate,
        t.elapsed()
    );
}

#[test]
fn place_every_panel_says_when_it_used_guessed_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Two panels, no sizes", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "", true)?;
            tx.add_structure(DeviceTag::parse("+CAB2").unwrap(), "", true)?;
            for tag in ["+CAB1-K1", "+CAB2-K1", "+CAB2-K2"] {
                tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();
    let (text, warn) = d.app.cabinet.result.clone().expect("a result banner");
    assert!(warn, "{text}");
    assert_eq!(
        text,
        "Placed 3 devices on 2 panels, 3 at a guessed 45 x 90 mm."
    );
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(
        texts
            .iter()
            .any(|t| t.contains("3 devices have no size in their part")
                && t.contains("guessed 45 x 90 mm")),
        "{texts:?}"
    );
    // The panel with the most devices is shown.
    assert_eq!(
        d.app.cabinet.location.as_ref().unwrap().to_string(),
        "+CAB2"
    );
    // Undo takes the placing back, and the banner with it.
    d.app.undo_redo(false);
    d.frame();
    assert!(d.app.cabinet.result.is_none());
    d.app.undo_redo(true);
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();
    // The banner belongs to the project it was raised on.
    d.app.run(&ctx, Action::NewProject);
    d.app.answer_save_changes(&ctx, Some(false));
    d.frame();
    assert!(d.app.cabinet.result.is_none());
}

#[test]
fn place_all_command_shows_the_preview_from_any_workspace() {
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
    d.app.run(&ctx, Action::ShowSchematic);
    d.frame();
    assert!(d.app.cabinet.preview.is_none());

    // The command (Ctrl+Shift+P) opens the Cabinet and makes the preview on
    // the next frame; nothing is stored until Enter.
    d.app.run_command(&ctx, "cabinet.place-all", None);
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    d.frame();
    d.frame();
    assert!(d.app.cabinet.preview.is_some());
    assert_eq!(project(&d).all::<CabinetPlacement>().count(), 0);
    assert_eq!(
        d.app
            .wb
            .keymap
            .shortcut_text("cabinet.place-all")
            .as_deref(),
        Some("Ctrl+Shift+P")
    );
}

#[test]
fn moving_a_device_during_the_place_all_preview_takes_the_preview_first() {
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
    d.frame();
    assert!(d.app.cabinet.preview.is_some());
    let device = cands[0].id;

    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 300.0, 200.0), Some(cab), l, &[]);
    d.frame();
    assert!(d.app.cabinet.preview.is_none(), "the preview is committed");
    let l = layout_of(&d, cab).unwrap();
    assert_eq!(l.placements.len(), 3);
    let p = l.placements.iter().find(|p| p.id == device).unwrap();
    assert_eq!((p.x, p.y), (300.0, 200.0));
}

#[test]
fn place_all_keeps_the_motor_out_puts_the_button_on_the_door_and_the_sizing_agrees() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let cab = cabinet_with_motor_and_button(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let (k1, m1, s1) = (
        device_named(&d, "K1"),
        device_named(&d, "M1"),
        device_named(&d, "S1"),
    );

    let cands = novo_layout::model::candidates(project(&d), cab);
    assert_eq!(cands.len(), 2, "the motor is not a candidate");
    d.app
        .cabinet_ask(Ask::PlaceAll, Some(cab), layout_of(&d, cab), &cands);
    d.frame();
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();

    let placed: Vec<u64> = project(&d)
        .all::<CabinetPlacement>()
        .map(|p| p.device.raw())
        .collect();
    assert!(placed.contains(&k1) && placed.contains(&s1), "{placed:?}");
    assert!(!placed.contains(&m1), "the motor never goes on the plate");
    assert_eq!(
        crate::app::cabinet::surface_move::surface_of(project(&d), cab, s1),
        "door"
    );
    assert_eq!(
        crate::app::cabinet::surface_move::surface_of(project(&d), cab, k1),
        "plate"
    );

    // The sizing counts what is on the plate (the contactor) and says what
    // it left out, instead of "no devices yet" next to "3 placed".
    assert_eq!(
        novo_layout::sizing_model::sizing_devices(project(&d), cab).len(),
        1
    );
    let left = novo_layout::sizing_model::left_out(project(&d), cab);
    assert_eq!(
        (left.field, left.door),
        (vec!["-M1".to_owned()], vec!["-S1".to_owned()])
    );

    // Saying the motor is in the cabinet makes it a candidate again.
    d.app.cabinet_ask(
        Ask::SetSite(m1, novo_layout::site::Site::Plate),
        Some(cab),
        None,
        &[],
    );
    d.frame();
    assert_eq!(novo_layout::model::candidates(project(&d), cab).len(), 3);
    // And In the field takes a placed device off the plate.
    d.app.cabinet_ask(
        Ask::SetSite(k1, novo_layout::site::Site::Field),
        Some(cab),
        None,
        &[],
    );
    d.frame();
    assert!(
        !project(&d)
            .all::<CabinetPlacement>()
            .any(|p| p.device.raw() == k1)
    );
}
