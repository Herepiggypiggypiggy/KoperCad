//! 3D workspace tests: camera view.

use super::*;

#[test]
fn the_section_command_cuts_the_picture_and_picking_follows_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(d.app.view3d.view.state.section.is_none());
    d.app.run_command(&ctx, "view.3d_section", None);
    assert!(d.app.view3d.view.state.section.is_some());
    d.frame();
    // The scene itself is whole: only the picture is cut.
    assert!(has(scene(&d), ItemKind::Plate));
    d.app.run_command(&ctx, "view.3d_section", None);
    assert!(d.app.view3d.view.state.section.is_none());
}

#[test]
fn the_save_view_command_keeps_the_camera_in_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    // Headless there is no first-show fit: fit once, as a shown view would.
    let scene = scene(&d).clone();
    d.app.view3d.view.fit(&scene, 0.0, true);
    d.app.view3d.view.camera.yaw = 0.9;
    d.app.run_command(&ctx, "view.3d_save_view", None);
    d.frame();
    let views = &d.app.settings.camera_views;
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].name, "View 1");
    assert!((views[0].yaw - 0.9).abs() < 1e-6);
}

#[test]
fn a_view_saved_before_the_3d_view_was_ever_shown_is_the_fitted_camera() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    // A fresh 3D view: its camera is the unfitted default until it is shown.
    d.app.view3d.view = novo_view3d::widget::View3d::new(1);
    let unfitted = d.app.view3d.view.camera;
    d.app.run_command(&ctx, "view.3d_save_view", None);
    d.frame();
    // Not shown and fitted yet (no graphics adapter here): nothing is saved.
    assert!(d.app.settings.camera_views.is_empty());
    assert!(d.app.view3d.save_view);
    let scene = scene(&d).clone();
    d.app.view3d.view.fit(&scene, 0.0, true);
    d.frame();
    let views = &d.app.settings.camera_views;
    assert_eq!(views.len(), 1);
    assert_ne!(
        views[0].distance, unfitted.distance,
        "the saved camera is the fitted one"
    );
}

#[test]
fn the_hints_command_folds_and_unfolds_the_legend() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!d.app.view3d.hints.open, "starts as the chip");
    d.app.run_command(&ctx, "view.3d_hints", None);
    d.frame();
    assert!(d.app.view3d.hints.open);
    d.app.run_command(&ctx, "view.3d_hints", None);
    assert!(!d.app.view3d.hints.open);
}

#[test]
fn the_stats_command_shows_the_panel_and_spinning_turns_the_view_and_samples_frames() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    assert!(!d.app.view3d.stats.shown);
    d.app.run_command(&ctx, "view.3d_stats", None);
    assert!(d.app.view3d.stats.shown);

    let yaw = d.app.view3d.view.camera.yaw;
    d.app.view3d.stats.spin = true;
    for i in 0..6 {
        frame_at(&mut d, 10.0 + i as f64 * 0.016);
    }
    assert_ne!(d.app.view3d.view.camera.yaw, yaw, "the view turned");
    let samples = d.app.view3d.stats.samples();
    assert!(!samples.is_empty(), "frames were sampled");
    assert!(
        samples.iter().all(|ms| (15.0..17.0).contains(ms)),
        "16 ms frames: {samples:?}"
    );

    // Closing the panel stops the spin and the sampling.
    d.app.run_command(&ctx, "view.3d_stats", None);
    assert!(!d.app.view3d.stats.shown && !d.app.view3d.stats.spin);
    let yaw = d.app.view3d.view.camera.yaw;
    frame_at(&mut d, 11.0);
    frame_at(&mut d, 11.016);
    assert_eq!(d.app.view3d.view.camera.yaw, yaw);
}

#[test]
fn the_stats_command_is_in_the_view_menu_and_works_from_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.cabinet", None);
    d.frame();
    assert_ne!(d.app.workspace(), Workspace::View3d);
    d.app.run_command(&ctx, "view.3d_stats", None);
    d.frame();
    assert_eq!(d.app.workspace(), Workspace::View3d);
    assert!(d.app.view3d.stats.shown);
}

#[test]
fn the_shadows_command_toggles_the_views_shadows() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    assert!(d.app.view3d.view.state.display.shadows, "on by default");
    d.app.run_command(&ctx, "view.3d_shadows", None);
    d.frame();
    assert!(!d.app.view3d.view.state.display.shadows);
    d.app.run_command(&ctx, "view.3d_shadows", None);
    d.frame();
    assert!(d.app.view3d.view.state.display.shadows);
}

#[test]
fn the_metal_finish_command_toggles_the_views_finish() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    assert!(d.app.view3d.view.state.display.finish, "on by default");
    d.app.run_command(&ctx, "view.3d_finish", None);
    d.frame();
    assert!(!d.app.view3d.view.state.display.finish);
    d.app.run_command(&ctx, "view.3d_finish", None);
    d.frame();
    assert!(d.app.view3d.view.state.display.finish);
}

#[test]
fn restore_quality_returns_a_stepped_down_view_to_the_adapters_tier() {
    use novo_view3d::render::Tier;
    use novo_view3d::widget::register_adapter;
    let _guard = crate::app::view3d::move_tests::STATS_GUARD
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    register_adapter("Test GPU", "Vulkan", Tier::Discrete);
    d.frame();
    assert_eq!(d.app.view3d.view.stepped_down(), None);

    // Moving frames at 40 ms for four seconds: the governor steps the
    // quality down. (The window-less test drives the governor itself; the
    // widget calls it every frame.)
    for i in 0..110 {
        let input = egui::RawInput {
            time: Some(20.0 + i as f64 * 0.04),
            ..Default::default()
        };
        let view = &mut d.app.view3d.view;
        let mut out = ctx.run_ui(input, |_| {
            view.govern(&ctx, true);
        });
        out.textures_delta.clear();
    }
    let down = d.app.view3d.view.stepped_down();
    assert_eq!(down, Some(Tier::Integrated), "the floor for hardware");
    frame_at(&mut d, 30.0);
    assert!(
        d.app.view3d.controls.reduced,
        "the toolbar offers to restore"
    );

    d.app.run_command(&ctx, "view.3d_quality", None);
    assert_eq!(
        d.app.view3d.view.stepped_down(),
        None,
        "back at the adapter's tier"
    );
    frame_at(&mut d, 31.0);
    assert!(
        !d.app.view3d.controls.reduced,
        "nothing to restore any more"
    );
}

#[test]
fn the_ambient_occlusion_command_toggles_the_views_occlusion() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    assert!(d.app.view3d.view.state.display.ssao, "on by default");
    d.app.run_command(&ctx, "view.3d_ssao", None);
    d.frame();
    assert!(!d.app.view3d.view.state.display.ssao);
    d.app.run_command(&ctx, "view.3d_ssao", None);
    d.frame();
    assert!(d.app.view3d.view.state.display.ssao);
}

#[test]
fn the_trackpad_choice_in_the_settings_reaches_the_3d_view() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "view.3d", None);
    d.frame();
    assert!(
        !d.app.view3d.view.state.display.trackpad_pans,
        "off at first"
    );
    d.app.settings.trackpad_pans = true;
    d.frame();
    assert!(d.app.view3d.view.state.display.trackpad_pans);
    assert!(d.app.settings.trackpad_pans, "the frame keeps the choice");
}

#[test]
fn the_explode_command_pulls_the_scene_apart_in_z_and_back_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_cabinet(dir.path());
    let ctx = d.ctx.clone();
    d.frame();
    let device_z = |d: &Drive| -> Vec<f32> {
        scene(d)
            .items
            .iter()
            .filter(|i| i.id.kind == ItemKind::Device)
            .map(|i| i.pose.translation.z)
            .collect()
    };
    let before = device_z(&d);
    assert!(!before.is_empty(), "the fixture has devices");
    assert!(d.app.view3d.controls.explode.is_none());
    d.app.run_command(&ctx, "view.3d_explode", None);
    assert!(d.app.view3d.controls.explode.is_some());
    d.frame();
    d.frame();
    let after = device_z(&d);
    assert_eq!(before.len(), after.len());
    assert!(
        before.iter().zip(&after).all(|(b, a)| a > b),
        "every device stands further out: {before:?} to {after:?}"
    );
    // Build order is off, and the parts are still staggered in that order.
    let moved: Vec<f32> = before.iter().zip(&after).map(|(b, a)| a - b).collect();
    assert!(
        moved.iter().any(|d| (d - moved[0]).abs() > 0.1),
        "devices of one layer are staggered: {moved:?}"
    );
    d.app.run_command(&ctx, "view.3d_explode", None);
    assert!(d.app.view3d.controls.explode.is_none());
    d.frame();
    d.frame();
    assert_eq!(
        device_z(&d),
        before,
        "switching it off puts everything back"
    );
    // Pulled apart, the put-together scene is kept for the heat colours and the PDF,
    // and starting to measure puts the cabinet together.
    d.app.run_command(&ctx, "view.3d_explode", None);
    d.frame();
    d.frame();
    let home: Vec<f32> = d
        .app
        .view3d
        .home
        .as_ref()
        .expect("kept while pulled apart")
        .items
        .iter()
        .filter(|i| i.id.kind == ItemKind::Device)
        .map(|i| i.pose.translation.z)
        .collect();
    assert_eq!(home, before);
    d.app.view3d.measure.on = true;
    d.frame();
    d.frame();
    assert!(d.app.view3d.controls.explode.is_none());
    assert!(d.app.view3d.home.is_none());
    assert_eq!(device_z(&d), before);
    d.app.view3d.measure.on = false;

    d.app.run_command(&ctx, "view.3d_explode", None);
    d.app.document_replaced();
    assert!(
        d.app.view3d.controls.explode.is_none(),
        "another project opens put together"
    );
}
