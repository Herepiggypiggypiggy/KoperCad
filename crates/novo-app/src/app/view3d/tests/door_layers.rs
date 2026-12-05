//! 3D workspace tests: door layers.

use super::*;

#[test]
fn the_enclosure_layer_hides_the_box_but_not_the_door() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(has(scene(&d), ItemKind::Enclosure) && has(scene(&d), ItemKind::Door));
    d.app.run_command(&ctx, "view.3d_shell", None);
    d.frame();
    assert!(!has(scene(&d), ItemKind::Enclosure));
    assert!(has(scene(&d), ItemKind::Door));
}

#[test]
fn the_door_command_opens_the_door_to_its_limit_and_closes_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert_eq!(d.app.view3d.controls.door_deg, 0.0);
    // The door is hinged on the left and the enclosure says 100 degrees.
    assert_eq!(scene(&d).group(DOOR_HINGE).unwrap().angle, 0.0);
    d.app.run_command(&ctx, "view.3d_door", None);
    assert_eq!(d.app.view3d.controls.door_deg, 100.0);
    d.frame();
    d.app.run_command(&ctx, "view.3d_door", None);
    assert_eq!(d.app.view3d.controls.door_deg, 0.0);
}

#[test]
fn hiding_the_door_layer_closes_it_and_a_door_command_brings_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.view3d.controls.layers.door = false;
    d.frame();
    assert!(!has(scene(&d), ItemKind::Door));
    assert!(scene(&d).group(DOOR_HINGE).is_none());
    d.app.run_command(&ctx, "view.3d_door", None);
    d.frame();
    assert!(has(scene(&d), ItemKind::Door));
    assert_eq!(d.app.view3d.controls.door_deg, 100.0);
}

#[test]
fn shift_d_swings_the_door_in_the_3d_workspace_and_only_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    press(&mut d, egui::Key::D, egui::Modifiers::SHIFT);
    assert_eq!(d.app.view3d.controls.door_deg, 100.0, "Shift+D opened it");
    press(&mut d, egui::Key::D, egui::Modifiers::SHIFT);
    assert_eq!(d.app.view3d.controls.door_deg, 0.0, "and closed it");

    // On the Schematic the key does nothing: no door, no workspace switch.
    d.app.switch_workspace(Workspace::Schematic);
    d.frame();
    press(&mut d, egui::Key::D, egui::Modifiers::SHIFT);
    assert_eq!(d.app.workspace(), Workspace::Schematic);
    assert_eq!(d.app.view3d.controls.door_deg, 0.0);
}

#[test]
fn the_position_command_hides_and_shows_the_box() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!d.app.view3d.position.hidden, "shown by default");
    d.app.run_command(&ctx, "view.3d_position", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(d.app.view3d.position.hidden);
    d.app.run_command(&ctx, "view.3d_position", None);
    assert!(!d.app.view3d.position.hidden);
}

#[test]
fn the_surface_panes_land_on_the_real_shell_and_the_door_pane_is_the_door() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    d.app.cabinet.surface = Some("door".to_owned());
    d.frame();
    d.frame();
    let summary = {
        let project = d.app.backend.document().unwrap().project();
        let cab = project.structures().find(|s| s.enclosure).unwrap().id;
        crate::app::cabinet::surfaces::summarize(project, cab).unwrap()
    };
    let names: Vec<&str> = summary
        .rows
        .iter()
        .filter(|r| r.name != "plate")
        .map(|r| r.name.as_str())
        .collect();
    let novo_view3d::Overlay::Mesh(mesh) = &d.app.view3d.surface_panes[0] else {
        panic!("the panes are the first overlay")
    };
    assert_eq!(mesh.positions.len(), names.len() * 4);
    let bounds = |i: usize| {
        let c = &mesh.positions[i * 4..i * 4 + 4];
        (
            c.iter()
                .copied()
                .fold(glam::Vec3::splat(f32::MAX), glam::Vec3::min),
            c.iter()
                .copied()
                .fold(glam::Vec3::splat(f32::MIN), glam::Vec3::max),
        )
    };
    let items = &scene(&d).items;
    // The enclosure shell: every pane lies inside it, and the door pane
    // fills the door ghost's face. The scene's box starts at the plate; the
    // cabinet's walls reach back to the back wall, `plate_setback` behind it.
    let setback = {
        let project = d.app.backend.document().unwrap().project();
        let cab = project.structures().find(|s| s.enclosure).unwrap().id;
        novo_layout::model::enclosure_of(project, cab)
            .unwrap()
            .plate_setback as f32
    };
    let shell = items
        .iter()
        .filter(|i| matches!(i.id.kind, ItemKind::Enclosure | ItemKind::Door))
        .map(world_bounds)
        .fold(
            (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
            |(a, b), (lo, hi)| (a.min(lo), b.max(hi)),
        );
    for (i, name) in names.iter().enumerate() {
        let (lo, hi) = bounds(i);
        assert!(
            lo.cmpge(shell.0 - glam::Vec3::new(1.0, 1.0, setback + 1.0))
                .all()
                && hi.cmple(shell.1 + 1.0).all(),
            "{name} pane {lo:?}..{hi:?} outside the shell {:?}..{:?}",
            shell.0,
            shell.1
        );
    }
    let door = items
        .iter()
        .find(|i| i.id.kind == ItemKind::Door)
        .expect("a door in the scene");
    let (dlo, dhi) = world_bounds(door);
    let i = names
        .iter()
        .position(|n| *n == "door")
        .expect("a door surface");
    let (plo, phi) = bounds(i);
    let tol = 1.5;
    assert!(
        (plo.x - dlo.x).abs() < tol
            && (phi.x - dhi.x).abs() < tol
            && (plo.y - dlo.y).abs() < tol
            && (phi.y - dhi.y).abs() < tol,
        "door pane {plo:?}..{phi:?} vs door {dlo:?}..{dhi:?}"
    );
    assert!(plo.z >= dlo.z - tol && phi.z <= dhi.z + tol);
}
