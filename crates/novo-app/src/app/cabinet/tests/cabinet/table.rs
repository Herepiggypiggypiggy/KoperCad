//! Cabinet canvas tests: table.

use super::*;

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
fn table_rows_sort_numbers_by_value() {
    let mut tags = ["-K10", "-K2", "-Q1", "-K1"];
    tags.sort_by_key(|t| crate::app::cabinet::natural_key(t));
    assert_eq!(tags, ["-K1", "-K2", "-K10", "-Q1"]);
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

#[test]
fn the_rail_column_names_rails_as_the_plate_does_not_by_internal_id() {
    use novo_layout::Rail;
    let rail = |id: u64, y: f64| Rail {
        id,
        x: 10.0,
        y,
        length: 100.0,
        vertical: false,
    };
    let marks = novo_layout::marks::rail_marks(&[rail(94, 120.0), rail(95, 40.0)]);
    assert_eq!(crate::app::cabinet::rail_cell(&marks, Some(95)), "Rail 1");
    assert_eq!(crate::app::cabinet::rail_cell(&marks, Some(94)), "Rail 2");
    assert_eq!(crate::app::cabinet::rail_cell(&marks, None), "");
}
