//! The Cabinet canvas: plate, place all as one undo step.

use eframe::egui;
use novo_core::{CabinetPlacement, DeviceTag, Project, Rail, Value};

use crate::actions::Action;
use crate::app::cabinet::Ask;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

pub(in crate::app) fn add_cabinet(d: &mut Drive) {
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Cabinet", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            for tag in ["=A1+CAB1-K1", "=A1+CAB1-K2", "=A1+CAB1-Q1"] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(device, part)?;
            }
            Ok(())
        })
        .unwrap();
}

fn layout_of(d: &Drive, cab: novo_core::StructureId) -> Option<novo_layout::state::CabinetLayout> {
    novo_layout::model::load(project(d), cab)
}

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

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
fn picking_a_page_leaves_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.app.current_page.expect("a page is shown");
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
    d.app.show_page(page);
    assert_eq!(d.app.workspace(), Workspace::Schematic);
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
fn the_table_face_toggles_and_keys_go_to_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app.run_command(&ctx, "view.cabinet_table", None);
    assert!(d.app.workspace() == Workspace::Cabinet && d.app.cabinet.table);
    d.frame();
    d.app.run_command(&ctx, "view.cabinet_table", None);
    assert!(d.app.workspace() == Workspace::Cabinet && !d.app.cabinet.table);
    d.frame();

    // Rotate and delete from the palette go to the Cabinet, not the page.
    d.app.run_command(&ctx, "edit.delete", None);
    assert_eq!(d.app.cabinet.keys, vec!["edit.delete".to_owned()]);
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
fn keys_pressed_in_the_table_do_not_wait_for_the_plate() {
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
    d.app.run_command(&ctx, "view.cabinet_table", None);
    d.frame();
    d.app.run_command(&ctx, "edit.delete", None);
    assert_eq!(d.app.cabinet.keys.len(), 1);
    d.frame();
    assert!(d.app.cabinet.keys.is_empty(), "the table drops the key");
    // Back on the plate, nothing is deleted by the stale key.
    d.app.run_command(&ctx, "view.cabinet_table", None);
    d.frame();
    assert!(!d.app.cabinet.table);
    assert!(d.app.cabinet.keys.is_empty());
}

#[test]
fn the_table_lists_every_device_and_reports_no_click_when_none_is_made() {
    use eframe::egui;
    use novo_layout::plan::Candidate;
    use novo_layout::state::CabinetLayout;
    use novo_layout::{Plate, Size};

    let mut l = CabinetLayout::new(Plate {
        width: 200.0,
        height: 200.0,
        margin: 10.0,
    });
    let size = Size::from_part(Some(45.0), Some(90.0));
    l.drop_device(1, size, 50.0, 50.0);
    let cands: Vec<Candidate> = (1..=2)
        .map(|id| Candidate {
            id,
            size,
            sort_key: String::new(),
        })
        .collect();
    let name = |id: u64| format!("-K{id}");
    let ctx = egui::Context::default();
    let mut clicked = Some(0);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        clicked =
            crate::app::cabinet::cabinet_table(ui, &l, &cands, &name, &[1], &|_| Vec::new()).0;
    });
    out.textures_delta.clear();
    assert_eq!(clicked, None);
}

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
fn table_rows_sort_numbers_by_value() {
    let mut tags = ["-K10", "-K2", "-Q1", "-K1"];
    tags.sort_by_key(|t| crate::app::cabinet::natural_key(t));
    assert_eq!(tags, ["-K1", "-K2", "-K10", "-Q1"]);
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
fn heat_commands_open_the_cabinet_and_toggle_the_layers() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(!d.app.cabinet.heat.on);
    d.app.run_command(&ctx, "heat.toggle", None);
    assert!(d.app.workspace() == Workspace::Cabinet && d.app.cabinet.heat.on);
    d.frame();
    d.app.run_command(&ctx, "heat.airflow", None);
    assert!(d.app.cabinet.heat.airflow);
    d.frame();
    d.app.run_command(&ctx, "heat.toggle", None);
    assert!(!d.app.cabinet.heat.on);
}

#[test]
fn show_heat_only_ever_switches_heat_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(!d.app.cabinet.heat.on);
    for _ in 0..2 {
        d.app.run_command(&ctx, "heat.show", None);
        d.frame();
        assert!(d.app.cabinet.heat.on, "on, whatever it was before");
    }
    // The toggle still flips it, and Show heat brings it back.
    d.app.run_command(&ctx, "heat.toggle", None);
    assert!(!d.app.cabinet.heat.on);
    d.app.run_command(&ctx, "heat.show", None);
    assert!(d.app.cabinet.heat.on);
}

#[test]
fn plate_export_says_why_when_the_enclosure_has_no_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(d.app.export_plate_pdf().is_none());
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("no mounting plate"), "{}", last.text);
    assert!(crate::app::app_runs("export.plate"));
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
fn plate_export_before_the_cabinet_was_opened_says_what_to_do() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.export_plate_pdf().is_none());
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("Open the Cabinet"), "{}", last.text);
}

#[test]
fn space_held_and_dragged_pans_the_cabinet_not_the_hidden_schematic() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let space = |pressed| egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let at = egui::Event::PointerMoved(egui::pos2(700.0, 400.0));
    let cabinet_before = d.app.cabinet.view.viewport;
    let schematic_before = d.app.canvas.schematic_ref().unwrap().canvas.viewport;
    d.frame_with(vec![at, space(true)]);
    d.frame_with(vec![egui::Event::PointerMoved(egui::pos2(760.0, 430.0))]);
    d.frame_with(vec![egui::Event::PointerMoved(egui::pos2(780.0, 440.0))]);
    d.frame_with(vec![space(false)]);
    d.frame();
    assert_ne!(d.app.cabinet.view.viewport.center, cabinet_before.center);
    assert_eq!(
        d.app.canvas.schematic_ref().unwrap().canvas.viewport.center,
        schematic_before.center
    );
    assert!(!d.app.wb.field.is_open(), "a pan opens no field");
}

#[test]
fn the_3d_workspace_opens_once_the_cabinet_has_a_plate() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    // 3D opens without a plate too: it shows the empty state with its button.
    assert!(d.app.workspace_unavailable(Workspace::View3d).is_none());
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    assert!(d.app.workspace_unavailable(Workspace::View3d).is_none());
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(d.app.view3d.built.is_some(), "the scene was built");
}

#[test]
fn a_new_project_stays_on_3d_and_shows_the_empty_state() {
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
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    // Ctrl+N: the new project has no plate; 3D stays and shows the empty state.
    d.app.run(&ctx, Action::NewProject);
    d.app.answer_save_changes(&ctx, Some(false));
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(!d.app.view3d_has_cabinet());
}

#[test]
fn space_in_the_3d_workspace_leaves_the_hidden_schematic_alone_and_taps_open_the_field() {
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
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    let space = |pressed| egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let at = egui::Event::PointerMoved(egui::pos2(700.0, 400.0));
    let before = d.app.canvas.schematic_ref().unwrap().canvas.viewport.center;
    d.frame_with(vec![at.clone(), space(true)]);
    d.frame_with(vec![egui::Event::PointerMoved(egui::pos2(780.0, 440.0))]);
    d.frame_with(vec![space(false)]);
    d.frame();
    let after = d.app.canvas.schematic_ref().unwrap().canvas.viewport.center;
    assert_eq!(after, before);
    d.frame_with(vec![at, space(true)]);
    d.frame_with(vec![space(false)]);
    d.frame();
    assert!(d.app.wb.field.is_open(), "a tap opens the field");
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

/// Cabinet with one placed, selected device and the plate on screen.
fn selected_on_plate(d: &mut Drive) -> (novo_core::StructureId, u64) {
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let device = novo_layout::model::candidates(project(d), cab)[0].id;
    let l = layout_of(d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    d.frame();
    d.app.cabinet_ask(Ask::Select(device), Some(cab), None, &[]);
    d.frame();
    (cab, device)
}

fn press(d: &mut Drive, key: egui::Key) {
    d.frame_with(vec![egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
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
fn the_table_face_can_be_left_by_key_and_by_button() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (_, _) = selected_on_plate(&mut d);
    let ctrl_t = |d: &mut Drive| {
        d.frame_with(vec![egui::Event::Key {
            key: egui::Key::T,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }]);
        d.frame();
    };
    for _ in 0..2 {
        ctrl_t(&mut d);
        assert!(d.app.cabinet.table, "Ctrl+T shows the table");
        ctrl_t(&mut d);
        assert!(!d.app.cabinet.table, "Ctrl+T returns to the plate");
    }
    // The header button and a selected row also lead back.
    d.app.cabinet_ask(Ask::ToggleTable, None, None, &[]);
    assert!(d.app.cabinet.table);
    d.app.cabinet_ask(Ask::ToggleTable, None, None, &[]);
    assert!(!d.app.cabinet.table);
    // Leaving the Cabinet and coming back never strands the table face.
    d.app.cabinet_ask(Ask::ToggleTable, None, None, &[]);
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::ShowSchematic);
    d.frame();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    ctrl_t(&mut d);
    assert!(
        !d.app.cabinet.table || {
            ctrl_t(&mut d);
            !d.app.cabinet.table
        }
    );
}

#[test]
fn escape_and_the_cabinet_tab_also_leave_the_table() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let (_, _) = selected_on_plate(&mut d);
    let ctx = d.ctx.clone();
    d.app.cabinet_ask(Ask::ToggleTable, None, None, &[]);
    d.frame();
    press(&mut d, egui::Key::Escape);
    d.frame();
    assert!(!d.app.cabinet.table, "Escape returns to the plate");
    d.app.cabinet_ask(Ask::ToggleTable, None, None, &[]);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(!d.app.cabinet.table, "the Cabinet tab returns to the plate");
    assert_eq!(d.app.workspace(), Workspace::Cabinet);
}

/// Starts the lesson `id` and skips to the step `step`.
pub(in crate::app) fn lesson_at(d: &mut Drive, dir: &std::path::Path, id: &str, step: &str) {
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.join("learn.json"));
    d.app.start_lesson(id);
    d.frame();
    while d
        .app
        .learn
        .run
        .as_ref()
        .and_then(|r| r.step())
        .is_some_and(|s| s.id != step)
    {
        assert!(d.app.learn.run.as_mut().unwrap().skip());
    }
}

pub(in crate::app) fn step_done(d: &mut Drive, step: &str) -> bool {
    d.frame();
    d.app.learn.run.as_ref().unwrap().is_done(step)
}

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
fn the_selection_travels_between_the_cabinet_and_3d_and_view_commands_run() {
    use novo_view3d::scene::{ItemId, ItemKind};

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

    // Selected in the Cabinet, selected in 3D.
    d.app.cabinet_ask(Ask::Select(device), None, None, &[]);
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    assert_eq!(
        d.app
            .view3d
            .view
            .state
            .selection
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![ItemId::new(ItemKind::Device, device)]
    );

    // The view commands switch to 3D and are spent by the next frame.
    d.app.run_command(&ctx, "view.schematic", None);
    d.frame();
    d.app.run_command(&ctx, "view.iso", None);
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(d.app.view3d.pending.is_some());
    d.frame();
    assert!(d.app.view3d.pending.is_none());
}

#[test]
fn plate_dxf_has_a_command_and_a_cabinet_button_and_writes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(crate::app::app_runs("export.plate_dxf"));
    // No plate yet: says why, writes nothing.
    assert!(d.app.export_plate_dxf().is_none());
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    // The Cabinet toolbar button asks the same thing as the command.
    d.app.cabinet_ask(Ask::ExportPlateDxf, Some(cab), None, &[]);
    let dxf: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "dxf"))
        .collect();
    assert!(
        !dxf.is_empty(),
        "a plate DXF is written next to the project"
    );
    let text = std::fs::read_to_string(&dxf[0]).unwrap();
    assert!(text.contains("SECTION"), "it is a DXF");
    // The command line (queued, as a menu row does) writes it again.
    d.app.wb.queued.push("export.plate_dxf");
    d.frame();
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("plate"), "{}", last.text);
}

/// The hand drilling plan: says why when there is nothing to drill, and
/// writes the A4 PDF next to the project once a device with a hole pattern
/// stands on the plate. The Cabinet export menu asks the same as the command.
#[test]
fn the_drill_plan_is_exported_from_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    assert!(crate::app::app_runs("export.drill_plan"));
    assert!(d.app.export_drill_plan_pdf().is_none(), "no plate yet");
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    assert!(d.app.export_drill_plan_pdf().is_none(), "nothing to drill");
    let last = d.app.messages().last().unwrap();
    assert!(last.text.contains("Nothing to drill"), "{}", last.text);

    let part = project(&d).parts().next().unwrap().id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Holes", |tx| {
            tx.set_property(
                part,
                "hole_pattern",
                Some(Value::Text("4,4,4.2;41,86,4.2".into())),
            )
        })
        .unwrap();
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    d.app
        .cabinet_ask(Ask::ExportDrillPlan, Some(cab), None, &[]);
    let pdf: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with("drill plan.pdf"))
        .collect();
    assert_eq!(pdf.len(), 1, "a drill plan is written next to the project");
    let bytes = std::fs::read(&pdf[0]).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
}

/// One rule for every workshop file of a cabinet: exporting again replaces the
/// earlier file of the same project and cabinet (the message says "Replaced"),
/// whatever the format. A file the user changed or another program wrote
/// under that name is never replaced.
#[test]
fn exporting_a_plate_file_again_replaces_it_for_pdf_dxf_and_the_drill_plan() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&dir.path().join("Plant.novo")));
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    let part = project(&d).parts().next().unwrap().id;
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Holes", |tx| {
            tx.set_property(part, "hole_pattern", Some(Value::Text("4,4,4.2".into())))
        })
        .unwrap();
    let device = novo_layout::model::candidates(project(&d), cab)[0].id;
    let l = layout_of(&d, cab);
    d.app
        .cabinet_ask(Ask::Drop(device, 100.0, 120.0), Some(cab), l, &[]);
    let files = |dir: &std::path::Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".pdf") || n.ends_with(".dxf"))
            .collect();
        names.sort();
        names
    };
    let asks = || [Ask::ExportPlate, Ask::ExportPlateDxf, Ask::ExportDrillPlan];
    for ask in asks() {
        d.app.cabinet_ask(ask, Some(cab), None, &[]);
    }
    let first = files(dir.path());
    assert_eq!(first.len(), 3, "{first:?}");
    for ask in asks() {
        d.app.cabinet_ask(ask, Some(cab), None, &[]);
        let last = d.app.messages().last().unwrap();
        assert!(last.text.starts_with("Replaced"), "{}", last.text);
    }
    assert_eq!(files(dir.path()), first, "no numbered copies");
    // The DXF says so too, and keeps a file a CAD program saved since.
    d.app.export_plate_dxf().unwrap();
    let last = d.app.messages().last().unwrap();
    assert!(last.text.starts_with("Replaced"), "{}", last.text);
    let dxf = dir.path().join("Plant +CAB1 plate.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nHEADER\n0\nENDSEC\n0\nEOF\n").unwrap();
    let copy = d.app.export_plate_dxf().unwrap();
    assert_eq!(copy, dir.path().join("Plant +CAB1 plate (2).dxf"));
    assert!(
        std::fs::read_to_string(&dxf)
            .unwrap()
            .starts_with("0\nSECTION")
    );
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
fn a_heat_run_reports_in_a_narrow_window_where_the_heat_toggle_is_in_more() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = crate::app::test_support::drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::ShowCabinet);
    let narrow = eframe::egui::vec2(1366.0, 768.0);
    d.frame_sized(narrow, Vec::new());
    d.app.run_command(&ctx, "heat.simulate", None);
    for _ in crate::app::test_wait::patient() {
        d.frame_sized(narrow, Vec::new());
        if d.app.cabinet.heat.solution().is_some() && !d.app.cabinet.heat.running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        d.app.cabinet.heat.solution().is_some(),
        "the run published its result although the Heat toggle was not drawn"
    );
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

#[test]
fn a_cooler_layout_asked_before_the_plate_exists_is_dropped_not_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    // No plate yet: the Cabinet shows its empty state.
    d.app.run_command(&ctx, "heat.cooler_layout", None);
    assert!(d.app.cabinet.heat.layout.pending());
    d.frame();
    d.frame();
    assert!(
        !d.app.cabinet.heat.layout.pending(),
        "the request is taken up, or the 3D view would bounce the person out on every visit"
    );
    assert!(
        d.app.cabinet.heat.layout.needs_plate(),
        "the empty state keeps saying why, frame after frame"
    );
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

/// The cooling tower report: a contactor, a motor and a push button with no
/// location in their tags, in the project's only cabinet, which has a door.
fn cabinet_with_motor_and_button(d: &mut Drive) -> novo_core::StructureId {
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
            let part = tx.add_part("ACME", "C1")?;
            tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
            tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
            for tag in ["-K1", "-M1", "-S1"] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.assign_part(device, part)?;
            }
            novo_layout::model::set_plate(
                tx,
                cab,
                novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                },
            )?;
            novo_layout::model::set_enclosure(
                tx,
                cab,
                &novo_layout::enclosure::Enclosure {
                    width: 650.0,
                    height: 850.0,
                    depth: 300.0,
                    plate_setback: 20.0,
                    door: Some(novo_layout::enclosure::Door::default()),
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            Ok(cab)
        })
        .unwrap()
        .0
}

fn device_named(d: &Drive, code: &str) -> u64 {
    project(d)
        .all::<novo_core::Device>()
        .find(|dev| dev.tag.device_code() == Some(code))
        .unwrap()
        .id
        .raw()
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

/// Where the QA fixture of the cabinet sites scenarios lives.
fn sites_fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/cabinet-sites.novo")
}

/// A cooling tower style cabinet: contactor, 4 kW drive, push button and
/// lamp not placed yet; a motor already (wrongly) on the plate.
fn build_sites_fixture(doc: &mut novo_core::Document) {
    doc.transact("Cabinet sites", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
        let part = tx.add_part("ACME", "C1")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
        tx.set_property(part, "depth_mm", Some(Value::Float(70.0)))?;
        let mut ids = Vec::new();
        for tag in ["-K1", "-T1", "-S1", "-H1", "-M1"] {
            let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            if tag != "-T1" {
                tx.assign_part(device, part)?;
            } else {
                tx.set_property(device, "power_kw", Some(Value::Float(4.0)))?;
            }
            ids.push(device);
        }
        novo_layout::model::set_plate(
            tx,
            cab,
            novo_core::MountingPlate {
                width: 750.0,
                height: 950.0,
                margin: 10.0,
            },
        )?;
        novo_layout::model::set_enclosure(
            tx,
            cab,
            &novo_layout::enclosure::Enclosure {
                width: 800.0,
                height: 1000.0,
                depth: 300.0,
                plate_setback: 20.0,
                door: Some(novo_layout::enclosure::Door::default()),
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        // The motor was put on the plate by hand, before it was a field device.
        let motor = ids[4];
        tx.place_device(motor, cab, novo_core::Point::new(660.0, 30.0), false, None)?;
        Ok(())
    })
    .unwrap();
}

/// Rewrites the fixture: `cargo test -p novo-app write_sites_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/cabinet-sites.novo"]
fn write_sites_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Cabinet sites (QA)").unwrap();
    build_sites_fixture(backend.document_mut().unwrap());
    let path = sites_fixture_path();
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}

#[test]
fn the_committed_sites_fixture_has_a_motor_on_the_plate_and_four_devices_to_place() {
    use crate::backend::ProjectBackend;
    let path = sites_fixture_path();
    assert!(path.exists(), "run write_sites_fixture");
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("fixture.novo");
    std::fs::copy(&path, &copy).unwrap();
    let mut backend = crate::backend::StorageBackend::default();
    backend.open(&copy).unwrap();
    let project = backend.document().unwrap().project();
    let cab = project.structures().find(|s| s.enclosure).unwrap().id;
    assert_eq!(novo_layout::model::candidates(project, cab).len(), 4);
    let layout = novo_layout::model::load(project, cab).unwrap();
    assert_eq!(layout.placements.len(), 1);
    let problems = novo_checks::check(project);
    assert!(
        problems
            .iter()
            .any(|p| p.kind == novo_checks::ProblemKind::FieldDeviceInCabinet)
    );
}

#[test]
fn the_table_toggle_without_a_plate_stays_on_the_plate_view_and_the_toggle_works_with_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app.cabinet_ask(Ask::ToggleTable, Some(cab), None, &[]);
    assert!(!d.app.cabinet.table, "no plate, no table");
    d.app.cabinet_ask(Ask::SetPlate(cab), Some(cab), None, &[]);
    d.frame();
    d.app
        .cabinet_ask(Ask::ToggleTable, Some(cab), layout_of(&d, cab), &[]);
    assert!(d.app.cabinet.table);
}

#[test]
fn ctrl_t_without_a_plate_says_why_and_leaves_the_table_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_cabinet(&mut d);
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    d.app.run_command(&ctx, "view.cabinet_table", None);
    d.frame();
    d.frame();
    assert!(!d.app.cabinet.table, "no plate, no table");
    assert!(
        d.app
            .messages()
            .iter()
            .any(|m| m.text.contains("Set the plate first")),
        "{:?}",
        d.app.messages()
    );
}

/// Where the QA fixtures of the plate follow scenario live.
fn plate_follow_fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures")
        .join(name)
}

/// A cabinet with devices and no mounting plate, and one with a 600 x 800
/// plate that has two full width rails and a full height duct.
fn build_plate_follow_fixture(doc: &mut novo_core::Document, with_plate: bool) {
    doc.transact("Plate follow", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
        let part = tx.add_part("ACME", "C1")?;
        tx.set_property(part, "width_mm", Some(Value::Float(45.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(90.0)))?;
        for tag in ["-K1", "-K2", "-Q1"] {
            let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
            tx.assign_part(device, part)?;
        }
        if with_plate {
            novo_layout::model::set_plate(
                tx,
                cab,
                novo_core::MountingPlate {
                    width: 600.0,
                    height: 800.0,
                    margin: 10.0,
                },
            )?;
            for (x, y, length, vertical, kind, width, height) in [
                (
                    10.0,
                    300.0,
                    580.0,
                    false,
                    novo_core::RailKind::DinRail,
                    0.0,
                    0.0,
                ),
                (
                    10.0,
                    550.0,
                    580.0,
                    false,
                    novo_core::RailKind::DinRail,
                    0.0,
                    0.0,
                ),
                (
                    300.0,
                    10.0,
                    780.0,
                    true,
                    novo_core::RailKind::Duct,
                    25.0,
                    60.0,
                ),
            ] {
                tx.execute(novo_core::Command::AddRail {
                    structure: cab,
                    x,
                    y,
                    length,
                    kind,
                    vertical,
                    width,
                    height,
                })?;
            }
        }
        Ok(())
    })
    .unwrap();
}

/// Rewrites the fixtures: `cargo test -p novo-app write_plate_follow_fixtures -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/plate-follow-*.novo"]
fn write_plate_follow_fixtures() {
    use crate::backend::ProjectBackend;
    for (name, title, with_plate) in [
        (
            "plate-follow-none.novo",
            "Cabinet without plate (QA)",
            false,
        ),
        (
            "plate-follow-rail.novo",
            "Cabinet with rail and duct (QA)",
            true,
        ),
    ] {
        let mut backend = crate::backend::StorageBackend::default();
        backend.new_project(title).unwrap();
        build_plate_follow_fixture(backend.document_mut().unwrap(), with_plate);
        let path = plate_follow_fixture_path(name);
        let _ = std::fs::remove_file(&path);
        backend.save(&path).unwrap();
    }
}

#[test]
fn the_committed_plate_follow_fixtures_have_no_plate_and_a_full_width_rail() {
    use crate::backend::ProjectBackend;
    for (name, with_plate) in [
        ("plate-follow-none.novo", false),
        ("plate-follow-rail.novo", true),
    ] {
        let path = plate_follow_fixture_path(name);
        assert!(path.exists(), "run write_plate_follow_fixtures");
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("fixture.novo");
        std::fs::copy(&path, &copy).unwrap();
        let mut backend = crate::backend::StorageBackend::default();
        backend.open(&copy).unwrap();
        let project = backend.document().unwrap().project();
        let cab = project.structures().find(|s| s.enclosure).unwrap().id;
        let layout = novo_layout::model::load(project, cab);
        assert_eq!(layout.is_some(), with_plate, "{name}");
        if let Some(layout) = layout {
            assert!(layout.rails.iter().any(|r| (r.length - 580.0).abs() < 0.5));
        }
    }
}

#[test]
fn the_devices_left_out_of_the_sizing_are_listed_in_natural_order() {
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
        .transact("Field motors", |tx| {
            for tag in ["=A1+CAB1-M10", "=A1+CAB1-M2", "=A1+CAB1-M1"] {
                let device = tx.add_device(DeviceTag::parse(tag).unwrap(), "")?;
                tx.set_property(
                    device,
                    novo_layout::site::SITE_KEY,
                    Some(Value::Text("field".to_owned())),
                )?;
            }
            Ok(())
        })
        .unwrap();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let left = novo_layout::sizing_model::left_out(project(&d), cab);
    assert_eq!(left.field, ["-M1", "-M2", "-M10"], "-M2 before -M10");
}

fn overflow_fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures/cabinet-overflow.novo")
}

/// A cabinet whose 800 x 1000 mm inside cannot hold its 40 devices of
/// 200 x 200 mm on any plate: Place all offers a new cabinet, not a plate.
fn build_overflow_fixture(doc: &mut novo_core::Document) {
    doc.transact("Cabinet overflow", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CP1").unwrap(), "Cabinet", true)?;
        let part = tx.add_part("ACME", "BIG")?;
        tx.set_property(part, "width_mm", Some(Value::Float(200.0)))?;
        tx.set_property(part, "height_mm", Some(Value::Float(200.0)))?;
        for n in 1..=40 {
            let device = tx.add_device(DeviceTag::parse(&format!("-K{n}")).unwrap(), "")?;
            tx.assign_part(device, part)?;
        }
        novo_layout::model::set_plate(
            tx,
            cab,
            novo_core::MountingPlate {
                width: 750.0,
                height: 950.0,
                margin: 10.0,
            },
        )?;
        novo_layout::model::set_enclosure(
            tx,
            cab,
            &novo_layout::enclosure::Enclosure {
                width: 800.0,
                height: 1000.0,
                depth: 300.0,
                plate_setback: 20.0,
                door: Some(novo_layout::enclosure::Door::default()),
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        Ok(())
    })
    .unwrap();
}

/// Rewrites the fixture: `cargo test -p novo-app write_overflow_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/cabinet-overflow.novo"]
fn write_overflow_fixture() {
    use crate::backend::ProjectBackend;
    let mut backend = crate::backend::StorageBackend::default();
    backend.new_project("Cabinet overflow (QA)").unwrap();
    build_overflow_fixture(backend.document_mut().unwrap());
    let path = overflow_fixture_path();
    let _ = std::fs::remove_file(&path);
    backend.save(&path).unwrap();
}

#[test]
fn the_overflow_fixture_does_not_fit_and_moves_to_a_new_cabinet() {
    let mut doc = novo_core::Document::new(novo_core::Project::new("t"));
    build_overflow_fixture(&mut doc);
    let cab = doc.project().structures().find(|s| s.enclosure).unwrap().id;
    let layout = novo_layout::model::load(doc.project(), cab).unwrap();
    let plan = crate::app::cabinet::rules::plan(
        doc.project(),
        cab,
        &layout,
        &novo_layout::rules::RuleSet::standard(),
    )
    .0;
    assert!(!plan.unplaced.is_empty());
    let ids = plan.unplaced.clone();
    let mut made = None;
    doc.transact("move", |tx| {
        made = novo_layout::model::move_to_new_cabinet(tx, cab, &ids)?;
        Ok(())
    })
    .unwrap();
    let (_, tag, moved) = made.unwrap();
    assert_eq!((tag.location, moved), (vec!["CP1_2".to_owned()], ids.len()));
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
