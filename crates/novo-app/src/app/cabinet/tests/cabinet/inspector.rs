//! Cabinet canvas tests: inspector.

use super::*;

#[test]

fn inspector_sets_the_plate_size_and_lists_a_device_s_problems() {
    use crate::app::cabinet::inspector::{Facts, gather};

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

    // The plate card is off until asked for, so the plate gets the window.
    assert!(!d.app.cabinet.plate_card);
    d.app
        .cabinet_ask(Ask::TogglePlateCard, Some(cab), None, &[]);
    assert!(d.app.cabinet.plate_card);
    // A second click keeps it open (F31-2).
    d.app
        .cabinet_ask(Ask::TogglePlateCard, Some(cab), None, &[]);
    assert!(d.app.cabinet.plate_card);

    // The plate size comes from the inspector, as one undo step.
    let plate = novo_core::MountingPlate {
        width: 500.0,
        height: 700.0,
        margin: 15.0,
    };
    d.app
        .cabinet_ask(Ask::SetPlateSize(cab, plate), Some(cab), None, &[]);
    let stored = layout_of(&d, cab).unwrap();
    assert_eq!((stored.plate.width, stored.plate.height), (500.0, 700.0));
    d.app.run(&ctx, Action::Undo);
    assert_eq!(layout_of(&d, cab).unwrap().plate.width, 600.0);

    // Two devices on top of each other: each names the other.
    let ids: Vec<u64> = novo_layout::model::candidates(project(&d), cab)
        .iter()
        .map(|c| c.id)
        .collect();
    for id in &ids[..2] {
        let l = layout_of(&d, cab);
        d.app
            .cabinet_ask(Ask::Drop(*id, 100.0, 100.0), Some(cab), l, &[]);
    }
    let stored = layout_of(&d, cab).unwrap();
    let _ = d.app.shown_problems();
    d.app.sync_flags();
    let store = &d.app.wb.flags.store;
    let flags_of = |id: u64| crate::app::cabinet::flags::device_flags(store, &stored, cab, id);
    let Facts::Devices(facts) = gather(project(&d), cab, &stored, &stored, &ids[..1], &flags_of)
    else {
        panic!("a device is selected");
    };
    assert_eq!(facts.len(), 1);
    assert!(
        facts[0]
            .problems
            .iter()
            .any(|p| p.title == "Devices overlap"),
        "{:?}",
        facts[0].problems
    );
    assert!(facts[0].part.as_deref().unwrap().starts_with("ACME"));
    assert!(matches!(
        gather(project(&d), cab, &stored, &stored, &[], &flags_of),
        Facts::Plate { placed: 2, .. }
    ));
}

#[test]
fn a_problem_row_selects_its_device_on_the_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    d.app.cabinet.table = true;
    d.app.cabinet_ask(Ask::Select(7), None, None, &[]);
    assert!(!d.app.cabinet.table);
    assert_eq!(
        d.app
            .cabinet
            .view
            .selection
            .ids()
            .iter()
            .filter_map(|i| novo_canvas::cabinet::box_of(*i))
            .collect::<Vec<_>>(),
        vec![7]
    );
}

#[test]
fn panel_data_edits_are_one_undo_step_and_bad_input_changes_nothing() {
    use crate::app::cabinet::panel::PanelEdit;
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

    let set = |d: &mut Drive, key: &'static str, text: &str| {
        let l = layout_of(d, cab);
        d.app.cabinet_ask(
            Ask::SetPanelValue(PanelEdit {
                device,
                key,
                text: text.into(),
            }),
            Some(cab),
            l,
            &[],
        );
    };
    let margins = |d: &Drive| {
        let l = layout_of(d, cab).unwrap();
        l.placements.first().map(|p| p.margins)
    };
    set(&mut d, "clearance_above_mm", "40");
    assert_eq!(margins(&d).unwrap().above, Some(40.0));
    // A negative number or an unknown mounting type is refused.
    set(&mut d, "clearance_below_mm", "-3");
    assert_eq!(margins(&d).unwrap().below, None);
    set(&mut d, "mounting", "glue");
    let device_id = novo_core::DeviceId::from(device);
    assert!(
        !project(&d)
            .device(device_id)
            .unwrap()
            .properties
            .contains_key("mounting")
    );
    set(&mut d, "mounting", "din_rail");
    set(&mut d, "power_loss_w", "4,5");
    let panel =
        crate::app::cabinet::panel::panel_data(project(&d), project(&d).device(device_id).unwrap());
    assert_eq!(panel.power_loss_w, Some(4.5));
    assert_eq!(panel.mounting, Some(novo_parts::Mounting::DinRail));
    d.app.run(&ctx, Action::Undo);
    let panel =
        crate::app::cabinet::panel::panel_data(project(&d), project(&d).device(device_id).unwrap());
    assert_eq!(panel.power_loss_w, None);
    assert_eq!(panel.mounting, Some(novo_parts::Mounting::DinRail));
}

#[test]
fn the_panel_data_section_draws_and_reads_the_devices_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    let device = project(&d).all::<novo_core::Device>().next().unwrap().id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("loss", |tx| {
            tx.set_property(device, "power_loss_w", Some(Value::Float(7.5)))
        })
        .unwrap();
    let mut fields = crate::app::cabinet::panel::PanelFields::default();
    let egui_ctx = d.ctx.clone();
    let mut edit = None;
    for _ in 0..2 {
        let mut out = egui_ctx.run_ui(Default::default(), |ui| {
            edit = crate::app::cabinet::panel::show(ui, &mut fields, project(&d), device.raw());
        });
        out.textures_delta.clear();
    }
    assert!(edit.is_none(), "drawing alone changes nothing");
}

#[test]
fn the_enclosure_is_set_in_one_undo_step_and_drawn_with_its_checks() {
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
    d.frame();
    assert!(layout_of(&d, cab).unwrap().enclosure.is_none());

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
    // Drawing the card with the form, the checks and the top view works.
    d.app.cabinet.plate_card = true;
    d.frame();
    d.frame();
    let layout = layout_of(&d, cab).unwrap();
    assert_eq!(layout.enclosure, Some(e));
    // 650 mm door at 110 degrees: 650 in front, 400 free is 250 short.
    let report = layout.door_report().unwrap();
    assert!((report.front_short.unwrap() - 250.0).abs() < 1e-6);
    let lines = crate::app::cabinet::door::sentences(&e, &report, &|id| format!("D{id}"));
    assert!(
        lines
            .iter()
            .any(|(bad, t)| *bad && t.contains("250 mm short"))
    );

    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert!(layout_of(&d, cab).unwrap().enclosure.is_none());
}

#[test]
fn door_devices_are_swept_and_named_in_the_door_panel() {
    use novo_layout::enclosure::{Door, Enclosure, Hinge};
    use novo_layout::state::CabinetLayout;
    use novo_layout::swing::DoorDevice;
    use novo_layout::{Plate, Rect};
    let mut layout = CabinetLayout::new(Plate {
        width: 560.0,
        height: 760.0,
        margin: 10.0,
    });
    assert!(layout.swing_report().is_none());
    layout.enclosure = Some(Enclosure {
        width: 600.0,
        height: 800.0,
        depth: 250.0,
        plate_setback: 20.0,
        door: Some(Door {
            hinge: Hinge::Left,
            ..Door::default()
        }),
        front_clearance: None,
        hinge_side_clearance: None,
    });
    let tag = |id: u64| format!("-H{id}");
    let none = layout.swing_report().unwrap();
    assert!(crate::app::cabinet::door::swing_sentences(&none, &tag).is_empty());
    layout.door_devices.push(DoorDevice {
        id: 1,
        rect: Rect {
            x: 560.0,
            y: 300.0,
            w: 39.5,
            h: 40.0,
        },
        depth: 40.0,
        mesh: None,
    });
    let lines = crate::app::cabinet::door::swing_sentences(&layout.swing_report().unwrap(), &tag);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].0 && lines[0].1.contains("-H1"));
    layout.door_devices[0].rect.x = 100.0;
    layout.door_devices[0].rect.w = 20.0;
    assert!(
        crate::app::cabinet::door::swing_sentences(&layout.swing_report().unwrap(), &tag)[0]
            .1
            .contains("clear everything")
    );
    layout.placements.push(novo_layout::Placement {
        id: 9,
        x: 50.0,
        y: 50.0,
        rotated: false,
        size: novo_layout::Size {
            width: 40.0,
            height: 40.0,
            guessed: false,
        },
        clearance: None,
        margins: Default::default(),
        rail: None,
    });
    let lines = crate::app::cabinet::door::swing_sentences(&layout.swing_report().unwrap(), &tag);
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0]
            .1
            .contains("Not checked against the door devices: 1")
    );
    assert!(!lines[0].1.contains("clear everything"));
}

#[test]
fn surface_rules_keep_door_devices_off_the_plate_plan() {
    use novo_core::{DeviceTag, MountingPlate, Project, Value};
    use novo_layout::enclosure::{Door, Enclosure};
    use novo_layout::model::{load, set_enclosure, set_plate};

    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            set_plate(
                tx,
                cab,
                MountingPlate {
                    width: 400.0,
                    height: 400.0,
                    margin: 10.0,
                },
            )?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 450.0,
                    height: 450.0,
                    depth: 200.0,
                    plate_setback: 20.0,
                    door: Some(Door::default()),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            tx.set_property(
                cab,
                "surface_rules",
                Some(Value::Text("door: H\nplate2: Q".into())),
            )?;
            tx.set_property(
                cab,
                "surface.plate2",
                Some(Value::Text("300 400 10".into())),
            )?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(22.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(22.0)))?;
            for tag in ["=A1+CAB1-K1", "=A1+CAB1-H1", "=A1+CAB1-Q1"] {
                let d = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(d, part)?;
            }
            Ok(cab)
        })
        .unwrap();
    let layout = load(&p, cab).unwrap();
    let split = crate::app::cabinet::rules::surface_split(&p, cab, &layout);
    assert_eq!(split.plate.len(), 1);
    assert_eq!(split.plate[0].kind, "K");
    // Q belongs on the extra plate `plate2` from the `surface.plate2`
    // property: known, so no sentence, and not on the main plate plan.
    assert_eq!(split.others.len(), 2);
    assert_eq!(split.others[0].0, "door");
    assert_eq!(split.others[1].0, "plate2");
    assert!(split.problems.is_empty(), "{:?}", split.problems);
    let (plan, _) = crate::app::cabinet::rules::plan(
        &p,
        cab,
        &layout,
        &novo_layout::rules::RuleSet::standard(),
    );
    assert_eq!(plan.placements.len(), 1);
}

#[test]
fn a_non_text_surface_rules_property_is_a_sentence() {
    use novo_core::{DeviceTag, Project, Value};
    let mut p = Project::new("t");
    let (cab, _) = p
        .transact("setup", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            tx.set_property(cab, "surface_rules", Some(Value::Int(3)))?;
            Ok(cab)
        })
        .unwrap();
    let (rules, problems) = novo_layout::rules::model::surface_rules(&p, cab);
    assert!(rules.rules.is_empty());
    assert_eq!(problems.len(), 1);
}

#[test]
fn the_landing_panel_prefers_left_out_devices_then_the_most_placed() {
    use crate::app::cabinet::lands_before;
    assert!(lands_before(None, false, 1));
    assert!(lands_before(Some((false, 5)), true, 1));
    assert!(!lands_before(Some((true, 1)), false, 9));
    assert!(lands_before(Some((false, 2)), false, 3));
    assert!(!lands_before(Some((false, 3)), false, 3));
    assert!(!lands_before(Some((true, 1)), true, 9));
}

#[test]
fn the_inspector_close_button_hides_the_plate_card_and_clears_the_selection() {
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
    d.app
        .cabinet_ask(Ask::TogglePlateCard, Some(cab), None, &[]);
    d.frame();
    d.frame();
    assert!(d.app.cabinet.plate_card);
    assert!(d.app.learn_anchor("cabinet.inspector").is_some());
    d.app.cabinet_ask(Ask::CloseInspector, Some(cab), None, &[]);
    d.frame();
    d.frame();
    assert!(!d.app.cabinet.plate_card);
    assert!(d.app.learn_anchor("cabinet.inspector").is_none());
}

#[test]
fn load_factor_limits_and_the_estimate_flag_are_typed_in_the_inspector() {
    use crate::app::cabinet::panel::PanelEdit;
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
    let set = |d: &mut Drive, key: &'static str, text: &str| {
        let l = layout_of(d, cab);
        d.app.cabinet_ask(
            Ask::SetPanelValue(PanelEdit {
                device,
                key,
                text: text.into(),
            }),
            Some(cab),
            l,
            &[],
        );
    };
    let device_id = novo_core::DeviceId::from(device);
    let panel = |d: &Drive| {
        crate::app::cabinet::panel::panel_data(project(d), project(d).device(device_id).unwrap())
    };
    set(&mut d, "power_loss_w", "12");
    set(&mut d, "load_factor", "0.6");
    set(&mut d, "max_ambient_c", "55");
    set(&mut d, "max_surface_c", "70");
    set(&mut d, "power_loss_source", "estimated");
    let p = panel(&d);
    assert_eq!(p.load_factor, Some(0.6));
    assert_eq!(p.max_ambient_c, Some(55.0));
    assert_eq!(p.max_surface_c, Some(70.0));
    assert!(p.loss_estimated);
    // The heat bridge reads the same values.
    assert!(novo_thermal::bridge::device_loss_estimated(
        project(&d),
        project(&d).device(device_id).unwrap()
    ));
    // More than 1 is refused and leaves the value as it was.
    set(&mut d, "load_factor", "1.5");
    assert_eq!(panel(&d).load_factor, Some(0.6));
    // Clearing the flag and a value takes them away again.
    set(&mut d, "power_loss_source", "");
    set(&mut d, "max_surface_c", "");
    let p = panel(&d);
    assert!(!p.loss_estimated);
    assert_eq!(p.max_surface_c, None);

    // A temperature limit outside -60 to 300 °C is refused with a reason and
    // changes nothing; a cold limit below zero is fine.
    for bad in ["99999", "-5000", "301", "-61"] {
        set(&mut d, "max_ambient_c", bad);
        assert_eq!(panel(&d).max_ambient_c, Some(55.0), "{bad}");
    }
    let refusal = d.app.messages().last().unwrap().text.clone();
    assert!(refusal.contains("from -60 to 300"), "{refusal}");
    assert!(refusal.starts_with("Max ambient cannot be"), "{refusal}");
    assert!(!refusal.contains("part."), "{refusal}");
    set(&mut d, "max_ambient_c", "-20");
    assert_eq!(panel(&d).max_ambient_c, Some(-20.0));
    set(&mut d, "max_ambient_c", "300");
    assert_eq!(panel(&d).max_ambient_c, Some(300.0));

    // The estimate flag belongs to the figure: a new or cleared loss drops it,
    // and it does not come back when a loss is typed later.
    set(&mut d, "power_loss_source", "estimated");
    assert!(panel(&d).loss_estimated);
    set(&mut d, "power_loss_w", "15");
    assert!(
        !panel(&d).loss_estimated,
        "a replaced loss is not an estimate"
    );
    set(&mut d, "power_loss_source", "estimated");
    set(&mut d, "power_loss_w", "");
    set(&mut d, "power_loss_w", "9");
    let p = panel(&d);
    assert_eq!(p.power_loss_w, Some(9.0));
    assert!(
        !p.loss_estimated,
        "the flag does not return with a later loss"
    );
    // One undo takes back the loss and the flag together.
    set(&mut d, "power_loss_source", "estimated");
    set(&mut d, "power_loss_w", "11");
    assert!(!panel(&d).loss_estimated);
    d.app.run(&ctx, Action::Undo);
    let p = panel(&d);
    assert_eq!(p.power_loss_w, Some(9.0));
    assert!(p.loss_estimated, "undo restores both");
}
