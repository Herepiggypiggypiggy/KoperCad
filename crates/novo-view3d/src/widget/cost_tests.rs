use super::*;
use crate::demo::{self, DemoOptions};
use crate::scene::BOUNDS_CALLS;

/// One headless frame of the widget over `scene`.
fn frame(view: &mut View3d, ctx: &egui::Context, scene: &Arc<Scene>, t: f64) {
    let lib = Arc::new(MeshLibrary::new());
    let input = egui::RawInput {
        time: Some(t),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1366.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| {
        view.show(ui, scene, &lib, &Look::dark(), ViewOptions::default());
    });
    out.textures_delta.clear();
}

/// A swipe reported in wheel lines zooms by default and pans with the
/// Trackpad choice (the Windows case), through a whole frame.
#[test]
fn a_line_swipe_zooms_or_pans_by_the_trackpad_choice() {
    install_headless();
    let (scene, _) = demo::cabinet(&DemoOptions::default());
    let scene = Arc::new(scene);
    let lib = Arc::new(MeshLibrary::new());
    let run = |pans: bool| {
        let ctx = egui::Context::default();
        let mut view = View3d::new(13);
        view.state.display.trackpad_pans = pans;
        let mut t = 0.0;
        let mut step = |view: &mut View3d, events: Vec<egui::Event>| {
            t += 0.02;
            let input = egui::RawInput {
                time: Some(t),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1366.0, 768.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                view.show(ui, &scene, &lib, &Look::dark(), ViewOptions::default());
            });
            out.textures_delta.clear();
        };
        step(&mut view, vec![]);
        let (target, distance) = (view.camera.target, view.camera.distance);
        let swipe = vec![
            egui::Event::PointerMoved(Pos2::new(600.0, 400.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        step(&mut view, swipe);
        for _ in 0..30 {
            step(&mut view, vec![]);
        }
        (
            (view.camera.target - target).length(),
            (view.camera.distance - distance).abs(),
        )
    };
    let (moved, zoomed) = run(false);
    // A wheel zoom goes towards the pointer, so the target may shift too.
    assert!(zoomed > 1.0, "zooms: {moved} {zoomed}");
    let (moved, zoomed) = run(true);
    assert!(moved > 0.0 && zoomed < 1e-3, "pans: {moved} {zoomed}");
}

/// The scene bounds walk every item, so a frame takes them once, not once
/// per label: the label pass once cost 50 ms at 1000 devices.
#[test]
fn a_frame_walks_the_scene_bounds_once_however_many_labels_show() {
    install_headless();
    let calls = |devices: usize| {
        let (scene, _) = demo::cabinet(&DemoOptions {
            devices,
            ..DemoOptions::default()
        });
        let scene = Arc::new(scene);
        let ctx = egui::Context::default();
        let mut view = View3d::new(9);
        // Two frames: the first fits the camera.
        frame(&mut view, &ctx, &scene, 0.0);
        let before = BOUNDS_CALLS.with(|c| c.get());
        frame(&mut view, &ctx, &scene, 0.02);
        BOUNDS_CALLS.with(|c| c.get()) - before
    };
    let (small, large) = (calls(20), calls(600));
    assert_eq!(small, large, "independent of the item count");
    assert!(large <= 1, "{large} walks of the scene per frame");
}

/// Chips for devices too small on screen to ever carry a label are not
/// laid out (a galley each): 3000 devices cost 1.5 ms per frame with them,
/// 0.5 ms without.
#[test]
fn labels_are_only_laid_out_for_devices_that_could_show_one() {
    install_headless();
    let (scene, _) = demo::cabinet(&DemoOptions {
        devices: 600,
        ..DemoOptions::default()
    });
    let labelled = scene.items.iter().filter(|i| i.label.is_some()).count();
    let scene = Arc::new(scene);
    let ctx = egui::Context::default();
    let mut view = View3d::new(11);
    frame(&mut view, &ctx, &scene, 0.0);
    let before = LAID_OUT.with(|c| c.get());
    frame(&mut view, &ctx, &scene, 0.5);
    let chips = LAID_OUT.with(|c| c.get()) - before;
    assert!(chips < labelled / 2, "{chips} chips for {labelled} labels");
    // A selected device still gets its chip, however small.
    let id = scene.items.iter().find(|i| i.label.is_some()).unwrap().id;
    view.state.selection.insert(id);
    let before = LAID_OUT.with(|c| c.get());
    frame(&mut view, &ctx, &scene, 1.0);
    assert!(LAID_OUT.with(|c| c.get()) > before, "the selected chip");
}
