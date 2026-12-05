//! 3D workspace tests: heat sim build.

use super::*;

#[test]
fn the_build_order_steps_through_the_cabinet_and_highlights_what_a_step_adds() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    assert_eq!(d.app.view3d.controls.assembly, None, "off by default");
    let kinds = |d: &Drive| {
        d.app
            .view3d
            .built
            .as_ref()
            .map(|(_, _, s)| s.items.iter().map(|i| i.id.kind).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let full = kinds(&d).len();
    d.app.run_command(&ctx, "view.3d_assembly", None);
    d.frame();
    d.frame();
    assert_eq!(d.app.view3d.controls.assembly, Some(0));
    let steps = d.app.view3d.assembly_steps.len();
    assert!(steps >= 2, "the cabinet has a build order: {steps}");
    assert!(kinds(&d).len() < full, "the start shows less than all");
    assert!(!kinds(&d).contains(&ItemKind::Device), "no devices yet");
    assert!(
        !d.app.view3d.view.state.related.is_empty()
            && d.app
                .view3d
                .view
                .state
                .related
                .iter()
                .all(|i| i.kind == ItemKind::Plate),
        "the start lights the plate"
    );
    assert!(
        d.app.view3d.view.bottom_inset > 0.0,
        "the fit leaves room for the strip"
    );

    d.app.run_command(&ctx, "view.3d_assembly_next", None);
    d.frame();
    d.frame();
    assert_eq!(d.app.view3d.controls.assembly, Some(1));
    assert_eq!(d.app.view3d.view.state.related.len(), 1, "one part added");

    for _ in 0..steps {
        d.app.run_command(&ctx, "view.3d_assembly_next", None);
    }
    d.frame();
    d.frame();
    assert_eq!(
        d.app.view3d.controls.assembly,
        Some(steps),
        "stops at the end"
    );
    assert_eq!(kinds(&d).len(), full, "the last step is the whole cabinet");

    d.app.run_command(&ctx, "view.3d_assembly_previous", None);
    d.frame();
    assert_eq!(d.app.view3d.controls.assembly, Some(steps - 1));
    d.app.run_command(&ctx, "view.3d_assembly", None);
    d.frame();
    d.frame();
    assert_eq!(d.app.view3d.controls.assembly, None);
    assert!(d.app.view3d.view.state.related.is_empty());
    assert_eq!(kinds(&d).len(), full);
    assert_eq!(
        d.app.view3d.view.bottom_inset, 0.0,
        "the room is given back"
    );

    // A new or opened project does not inherit the build order.
    d.app.run_command(&ctx, "view.3d_assembly", None);
    d.frame();
    assert_eq!(d.app.view3d.controls.assembly, Some(0));
    d.app.document_replaced();
    assert_eq!(d.app.view3d.controls.assembly, None);
}

#[test]
fn simulate_runs_from_the_3d_view_without_leaving_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(d.app.cabinet.heat.solution().is_none());
    d.app.run_command(&ctx, "heat.simulate", None);
    assert_eq!(d.app.workspace(), Workspace::View3d, "Simulate stays here");
    assert!(
        d.app.cabinet.heat.on,
        "the panel with progress and stop opens with the run"
    );
    for _ in crate::app::test_wait::patient() {
        d.frame();
        if d.app.cabinet.heat.solution().is_some() && !d.app.cabinet.heat.running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        d.app.cabinet.heat.solution().is_some(),
        "the run published a result to the 3D view"
    );
}

/// The Heat panel is open before the first result; when the result adds the
/// Heat strip above the view, the panel moves down with the view cube instead
/// of staying where it was (egui keeps the position of a window that exists).
#[test]
fn an_open_heat_panel_follows_the_view_cube_down_when_the_heat_strip_appears() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.3d", None);
    d.app.cabinet.heat.on = true;
    let size = egui::vec2(1366.0, 768.0);
    for _ in 0..4 {
        d.frame_sized(size, Vec::new());
    }
    d.app.run_command(&ctx, "heat.simulate", None);
    let mut strip_seen = false;
    for frame in crate::app::test_wait::patient() {
        d.frame_sized(size, Vec::new());
        let (Some(heat), Some(canvas)) = (
            ctx.memory(|m| m.area_rect(crate::app::panel::id("view3d_heat_panel"))),
            d.app.learn_anchor("workspace.view3d"),
        ) else {
            continue;
        };
        // The canvas starts lower than the panel's first position once the strip shows.
        strip_seen |= canvas.top() > 100.0;
        let cube = egui::Rect::from_min_size(
            egui::pos2(canvas.right() - 12.0 - 88.0, canvas.top() + 12.0),
            egui::Vec2::splat(88.0),
        );
        assert!(
            !heat.intersects(cube),
            "frame {frame}: heat panel {heat:?} covers the view cube {cube:?} (canvas {canvas:?})"
        );
        if strip_seen && frame > 30 && !d.app.cabinet.heat.running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(strip_seen, "needs the Heat strip above the view");
}

/// With a heat result the Heat strip sits above the view; the Heat panel must
/// still start under the view cube, which is drawn in the corner of the
/// canvas below that strip (creative audit i01, 1366 wide).
#[test]
fn the_heat_panel_starts_under_the_view_cube_when_a_result_shows_the_heat_strip() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "heat.simulate", None);
    let size = egui::vec2(1366.0, 768.0);
    let mut seen_result = false;
    for frame in crate::app::test_wait::patient() {
        d.frame_sized(size, Vec::new());
        seen_result |= d.app.cabinet.heat.solution().is_some();
        // Every frame, while the run is still improving as well as after it.
        if let (Some(heat), Some(canvas)) = (
            ctx.memory(|m| m.area_rect(crate::app::panel::id("view3d_heat_panel"))),
            d.app.learn_anchor("workspace.view3d"),
        ) {
            let cube = egui::Rect::from_min_size(
                egui::pos2(canvas.right() - 12.0 - 88.0, canvas.top() + 12.0),
                egui::Vec2::splat(88.0),
            );
            assert!(
                !heat.intersects(cube),
                "frame {frame}: heat panel {heat:?} covers the view cube {cube:?} (canvas {canvas:?})"
            );
        }
        if seen_result && !d.app.cabinet.heat.running() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(seen_result, "needs a result");
}

#[test]
fn the_measure_command_switches_the_tool_and_it_forgets_its_points_when_left() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!d.app.view3d.measure.on);
    d.app.run_command(&ctx, "view.3d_measure", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(d.app.view3d.measure.on);
    d.app
        .view3d
        .measure
        .click(glam::Vec3::new(10.0, 10.0, 0.0), None);
    assert!(d.app.view3d.measure.has_pins());
    d.app.run_command(&ctx, "view.3d_measure", None);
    d.frame();
    assert!(!d.app.view3d.measure.on && !d.app.view3d.measure.has_pins());
}

#[test]
fn dimensions_toggle_by_command_and_measure_the_selected_part_from_the_cabinet() {
    use novo_view3d::ItemKind;
    use novo_view3d::dimension::{Role, dimensions, format_mm};
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    assert!(
        !d.app.view3d.view.state.display.dimensions,
        "off by default"
    );
    d.app.run_command(&ctx, "view.3d_dimensions", None);
    d.frame();
    assert!(d.app.view3d.view.state.display.dimensions);

    let scene = d.app.view3d.built.as_ref().expect("scene built").2.clone();
    let device = scene
        .items
        .iter()
        .find(|i| i.id.kind == ItemKind::Device)
        .expect("a device on the plate");
    let none = dimensions(&scene, &Default::default());
    assert!(
        none.iter().all(|m| m.role == Role::Overall) && none.len() >= 2,
        "overall size only: {none:?}"
    );
    let one = dimensions(&scene, &std::iter::once(device.id).collect());
    let w = format!("W {}", format_mm(device.size.x));
    let h = format!("H {}", format_mm(device.size.y));
    assert!(
        one.iter().any(|m| m.role == Role::Size && m.text == w),
        "{w}: {one:?}"
    );
    assert!(
        one.iter().any(|m| m.role == Role::Size && m.text == h),
        "{h}: {one:?}"
    );
    assert!(
        one.iter().any(|m| matches!(m.role, Role::Gap | Role::Edge)),
        "distances to the plate edge or a neighbour: {one:?}"
    );
    assert!(one.iter().all(|m| m.mm.is_finite() && m.mm >= 0.0));

    // Painting the lines for a selected part runs without trouble.
    d.app.view3d.view.state.selection = std::iter::once(device.id).collect();
    d.frame();
    d.frame();

    d.app.run_command(&ctx, "view.3d_dimensions", None);
    d.frame();
    assert!(!d.app.view3d.view.state.display.dimensions);
}
