//! The Vents and fans panel of the 3D view and the openings it draws.

use eframe::egui;

use crate::app::heat::settings::{Kind, VentSpec};
use crate::app::test_support::drive_with_cabinet;

fn enclosure(d: &crate::app::gate1_tests::Drive) -> novo_thermal::model::Enclosure {
    let project = d.app.backend.document().unwrap().project();
    let id = project
        .structures()
        .find(|s| s.enclosure && s.plate.is_some())
        .map(|s| s.id)
        .expect("a cabinet");
    novo_thermal::bridge::scenario_from_project(project, id, &Default::default())
        .expect("scenario")
        .scenario
        .enclosure
}

fn area(ctx: &egui::Context, name: &str) -> Option<egui::Rect> {
    ctx.memory(|m| m.area_rect(crate::app::panel::id(name)))
}

/// An opening shows on its wall as soon as it is added, before any run, and
/// the selected one is marked; the panel keeps its width with the editor open
/// and does not cover the Heat panel.
#[test]
fn an_added_opening_is_drawn_at_once_and_the_panel_keeps_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(d.app.view3d.vent_markers.is_empty());
    let e = enclosure(&d);
    let presets = VentSpec::presets(&e);
    d.app.cabinet.heat.settings.add(presets[2].spec);
    d.app.cabinet.heat.settings.add(presets[1].spec);
    for _ in 0..6 {
        d.frame_sized(size, Vec::new());
    }
    let markers = &d.app.view3d.vent_markers;
    assert_eq!(markers.len(), 2);
    assert!(!markers[0].selected && markers[1].selected);
    assert!(!d.app.view3d.vent_marks.is_empty());
    let ctx = d.ctx.clone();
    // One panel: the openings are its Setup section, not a window of their own.
    assert!(
        area(&ctx, "view3d_vents").is_none(),
        "no separate Vents window"
    );
    let heat = area(&ctx, "view3d_heat_panel").expect("the Heat panel is open");
    assert!(heat.width() <= 380.0, "panel grew to {heat:?}");
    assert!(heat.bottom() <= size.y, "{heat:?}");
    // It starts at the top of the view beside the view cube and uses the room down to the bottom.
    assert!(heat.height() > 440.0, "the panel is short: {heat:?}");
}

/// With openings in the cabinet a run switches the airflow on, the fan's
/// flow is read from the result and the streamlines include the air coming
/// in at it.
#[test]
fn a_run_with_a_filter_fan_shows_the_airflow_and_reads_its_flow() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    d.frame_sized(size, Vec::new());
    let e = enclosure(&d);
    let fan = VentSpec::presets(&e)[2].spec;
    assert_eq!(fan.kind, Kind::FilterFan);
    d.app.cabinet.heat.settings.add(fan);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[1].spec);
    assert!(!d.app.view3d.heat.lines);
    d.app.run_command(&ctx, "heat.simulate", None);
    for _ in crate::app::test_wait::patient() {
        d.frame_sized(size, Vec::new());
        if d.app.cabinet.heat.solution().is_some() && !d.app.cabinet.heat.running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(d.app.cabinet.heat.solution().is_some(), "the run finishes");
    assert!(
        d.app.view3d.heat.lines,
        "airflow switched on for a cabinet with openings"
    );
    let m = &d.app.view3d.vent_markers;
    assert_eq!(m.len(), 2);
    assert!(
        m.iter().all(|m| m.measured_m3h.is_some()),
        "each opening reads its flow from the result: {m:?}"
    );
    assert_eq!(m[0].role, crate::app::heat::openings::Role::In);
}

/// A fan's editor notes wrap inside the panel instead of widening it (a grid
/// cell does not wrap; the panel grew to 640 points with a filter fan open).
#[test]
fn a_filter_fan_open_in_the_editor_keeps_the_panel_narrow() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    d.frame_sized(size, Vec::new());
    let e = enclosure(&d);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[2].spec);
    for _ in 0..6 {
        d.frame_sized(size, Vec::new());
    }
    let heat = area(&d.ctx.clone(), "view3d_heat_panel").expect("panel");
    assert!(heat.width() <= 380.0, "panel grew to {heat:?}");
}

fn stored(d: &crate::app::gate1_tests::Drive) -> String {
    let project = d.app.backend.document().unwrap().project();
    let id = project
        .structures()
        .find(|s| s.enclosure && s.plate.is_some())
        .map(|s| s.id)
        .unwrap();
    crate::app::heat::openings_store::stored_text(project, id)
}

/// The openings are part of the project: written when the edit ends, read
/// back when the project changes under the panel (opened, undone), and a
/// damaged text does not stop anything.
#[test]
fn openings_are_saved_in_the_project_and_follow_its_undo() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    assert_eq!(stored(&d), "");
    let e = enclosure(&d);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[2].spec);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    let text = stored(&d);
    assert!(text.contains("FilterFan"), "{text}");
    // A drag in progress is not written until it ends.
    d.app.cabinet.heat.settings.begin_edit();
    d.app.cabinet.heat.settings.vents[0].u_mm = 111.0;
    let corner = egui::pos2(1300.0, 700.0);
    let press = |down| egui::Event::PointerButton {
        pos: corner,
        button: egui::PointerButton::Primary,
        pressed: down,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(size, vec![egui::Event::PointerMoved(corner), press(true)]);
    d.frame_sized(size, Vec::new());
    assert_eq!(stored(&d), text, "held while the gesture goes on");
    d.frame_sized(size, vec![press(false)]);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    assert!(stored(&d).contains("111"), "{}", stored(&d));
    // The project's own undo takes the last change back, and the panel follows.
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::Undo);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert_eq!(stored(&d), text);
    assert_ne!(d.app.cabinet.heat.settings.vents[0].u_mm, 111.0);
    // Undo again: no openings at all.
    d.app.run(&ctx, crate::actions::Action::Undo);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert_eq!(stored(&d), "");
    assert!(d.app.cabinet.heat.settings.vents.is_empty());
}

/// Dragging an opening's label slides it along its wall, in one undo step.
#[test]
fn dragging_a_label_slides_the_opening_and_is_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let e = enclosure(&d);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[2].spec);
    for _ in 0..6 {
        d.frame_sized(size, Vec::new());
    }
    let before = d.app.cabinet.heat.settings.vents[0];
    // The label chip: find it from the registered interaction rectangle.
    let chip = d
        .ctx
        .read_response(egui::Id::new(("heat_opening_label", 0usize)))
        .expect("the label is on screen")
        .rect;
    let from = chip.center();
    let to = from + egui::vec2(-60.0, 0.0);
    let button = |down| egui::Event::PointerButton {
        pos: if down { from } else { to },
        button: egui::PointerButton::Primary,
        pressed: down,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(size, vec![egui::Event::PointerMoved(from), button(true)]);
    for step in 1..=6 {
        let at = from + (to - from) * (step as f32 / 6.0);
        d.frame_sized(size, vec![egui::Event::PointerMoved(at)]);
    }
    d.frame_sized(size, vec![egui::Event::PointerMoved(to), button(false)]);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    let after = d.app.cabinet.heat.settings.vents[0];
    assert!(
        (after.u_mm, after.v_mm) != (before.u_mm, before.v_mm),
        "it moved: {before:?} {after:?}"
    );
    assert_eq!(after.wall, before.wall, "it stays on its wall");
    assert_eq!(after.width_mm, before.width_mm);
    // The project's own undo takes the move back; there is no second stack.
    d.app.undo_redo(false);
    d.app.sync_openings_now();
    let back = d.app.cabinet.heat.settings.vents[0];
    assert_eq!((back.u_mm, back.v_mm), (before.u_mm, before.v_mm));
}

/// The Ctrl+K commands open the panel in the 3D view and add the opening.
#[test]
fn the_vent_commands_open_the_panel_and_add_the_opening() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let size = egui::vec2(1366.0, 768.0);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "heat.add_filter_fan", None);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(d.app.cabinet.heat.on, "the panel is open");
    let vents = &d.app.cabinet.heat.settings.vents;
    assert_eq!(vents.len(), 1);
    assert_eq!(vents[0].kind, crate::app::heat::settings::Kind::FilterFan);
    d.app.run_command(&ctx, "heat.add_exhaust_fan", None);
    d.app.run_command(&ctx, "heat.vents", None);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert_eq!(d.app.cabinet.heat.settings.vents.len(), 2);
}

/// The list on the panel belongs to the enclosure it was read from: another
/// enclosure (a second cabinet, another project) must not receive it.
#[test]
fn another_enclosure_never_receives_the_openings_of_the_last_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let e = enclosure(&d);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[2].spec);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(stored(&d).contains("FilterFan"));
    // The panel last read another enclosure, and the project's has no openings.
    let real = d.app.cabinet.heat.settings.stored.clone().unwrap().0;
    let other = novo_core::StructureId::from(real.raw() + 1000);
    {
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("clear", |tx| {
            crate::app::heat::openings_store::write(tx, real, "")
        })
        .unwrap();
    }
    d.app.cabinet.heat.settings.stored = Some((other, "[stale]".into()));
    let steps = d.app.backend.document().unwrap().undo_depth();
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(
        d.app.cabinet.heat.settings.vents.is_empty(),
        "the list resets"
    );
    assert_eq!(stored(&d), "", "nothing is written to the project");
    assert_eq!(d.app.backend.document().unwrap().undo_depth(), steps);

    // A replaced document starts from its own project, not the old list.
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[2].spec);
    d.app.cabinet.heat.settings.stored = None;
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(d.app.cabinet.heat.settings.vents.is_empty());
    assert_eq!(stored(&d), "");
}

/// The row the pointer is on shows its wall in the cabinet, and lets go when
/// the pointer leaves.
#[test]
fn hovering_a_row_marks_its_opening_in_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let e = enclosure(&d);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[0].spec);
    d.app
        .cabinet
        .heat
        .settings
        .add(VentSpec::presets(&e)[1].spec);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    let marked = |d: &crate::app::gate1_tests::Drive| {
        d.app
            .view3d
            .vent_markers
            .iter()
            .map(|m| m.selected)
            .collect::<Vec<_>>()
    };
    d.app.cabinet.heat.settings.selected = None;
    d.frame_sized(size, Vec::new());
    assert_eq!(marked(&d), vec![false, false]);
    d.app.cabinet.heat.settings.hovered = Some(1);
    d.frame_sized(size, Vec::new());
    assert_eq!(marked(&d), vec![false, true], "the hovered row is marked");
    d.frame_sized(size, Vec::new());
    d.frame_sized(size, Vec::new());
    assert_eq!(marked(&d), vec![false, false], "and let go again");
    // Closing the panel while a row is under the pointer leaves nothing marked.
    d.app.cabinet.heat.settings.hovered = Some(1);
    d.app.cabinet.heat.on = false;
    d.frame_sized(size, Vec::new());
    assert_eq!(d.app.cabinet.heat.settings.hovered, None);
}

/// Guard for the Cabinet Heat run: the openings stored in the project reach the Heat panel when the
/// Cabinet is drawn with Heat on, also when the 3D view has never been drawn. (The Cabinet used to
/// read them only after the 3D view had synced them, so a stored fan and grille were ignored and the
/// verdict said "Too hot" in the Cabinet and "Fine" in 3D.)
#[test]
fn the_cabinet_heat_reads_the_stored_openings_before_the_3d_view_is_drawn() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let size = egui::vec2(1366.0, 768.0);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.cabinet", None);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    // The project holds a filter fan and a grille; the panel has not read them.
    let e = enclosure(&d);
    let spec = VentSpec::presets(&e)[2].spec;
    let held = crate::app::heat::openings_store::text(&[spec], None);
    let id = {
        let project = d.app.backend.document().unwrap().project();
        project
            .structures()
            .find(|s| s.enclosure && s.plate.is_some())
            .map(|s| s.id)
            .unwrap()
    };
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Vents and fans", |tx| {
            crate::app::heat::openings_store::write(tx, id, &held)
        })
        .unwrap();
    d.app.cabinet.heat.settings.stored = None;
    assert!(d.app.cabinet.heat.settings.vents.is_empty());
    d.app.cabinet.heat.on = true;
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    assert!(
        d.app.view3d.vent_markers.is_empty(),
        "the 3D view was never drawn"
    );
    assert_eq!(
        d.app.cabinet.heat.settings.vents.len(),
        1,
        "the Cabinet Heat panel holds the stored opening"
    );
}
