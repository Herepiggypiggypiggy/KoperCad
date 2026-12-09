//! Cabinet canvas tests: workspace heat.

use super::*;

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
fn heat_in_the_cabinet_is_one_panel_and_its_commands_stay_in_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = crate::app::test_support::drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::ShowCabinet);
    let narrow = eframe::egui::vec2(1366.0, 768.0);
    d.frame_sized(narrow, Vec::new());
    d.app.run_command(&ctx, "heat.toggle", None);
    d.app.run_command(&ctx, "heat.vents", None);
    for _ in 0..4 {
        d.frame_sized(narrow, Vec::new());
    }
    assert_eq!(
        d.app.workspace(),
        Workspace::Cabinet,
        "Vents and fans stays in the Cabinet"
    );
    let panel = ctx
        .memory(|m| m.area_rect(crate::app::panel::id("cabinet_heat_panel")))
        .expect("the heat panel is drawn over the plate");
    let screen = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, narrow);
    assert!(
        screen.contains_rect(panel.shrink(1.0)),
        "panel {panel:?} fits 1366x768"
    );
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
