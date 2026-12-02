use super::*;
use crate::governor::{FrameGovernor, Step};

fn run(g: &mut FrameGovernor<Level>, ms: f32, secs: f32) -> Vec<Level> {
    let mut seen = Vec::new();
    for _ in 0..((secs * 1000.0 / ms) as usize) {
        seen.extend(g.frame(ms));
    }
    seen
}

#[test]
fn a_discrete_gpu_starts_with_occlusion_the_others_without() {
    assert!(Level::start(Tier::Discrete).ssao);
    assert!(!Level::start(Tier::Integrated).ssao);
    assert!(!Level::start(Tier::Software).ssao);
}

#[test]
fn slow_frames_pause_occlusion_first_then_lower_the_tier_and_stop_there() {
    let mut g = FrameGovernor::new(Level::start(Tier::Discrete), false);
    let seen = run(&mut g, 40.0, 12.0);
    assert_eq!(
        seen,
        vec![
            Level {
                tier: Tier::Discrete,
                ssao: false
            },
            Level {
                tier: Tier::Integrated,
                ssao: false
            },
        ],
        "one rung at a time, and a hardware adapter never reaches Software"
    );
}

#[test]
fn fit_scene_frames_the_whole_scene_even_with_a_device_selected() {
    use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Shape};
    let mut scene = crate::scene::Scene::new(PlateFrame {
        width: 600.0,
        height: 800.0,
    });
    scene.push(Item::new(
        ItemId::new(ItemKind::Plate, 1),
        Shape::Box,
        Pose::at(glam::Vec3::new(300.0, 400.0, -3.0)),
        glam::Vec3::new(600.0, 800.0, 3.0),
    ));
    scene.push(Item::new(
        ItemId::new(ItemKind::Device, 2),
        Shape::Box,
        Pose::at(glam::Vec3::new(100.0, 100.0, 7.5)),
        glam::Vec3::new(45.0, 90.0, 60.0),
    ));
    let mut view = View3d::new(1);
    view.last_aspect = 1.5;
    let mut all = view.camera;
    all.fit_between(&scene.bounds(), 1.5, 0.0, 0.0);
    // A pick (it opens the docked Position panel, which refits the view) must not zoom.
    view.state.selection = [ItemId::new(ItemKind::Device, 2)].into_iter().collect();
    view.fit_scene(&scene, 0.0, true);
    assert!(
        (view.camera.distance - all.distance).abs() < 1e-3,
        "{} vs {}",
        view.camera.distance,
        all.distance
    );
    let mut zoomed = View3d::new(2);
    zoomed.last_aspect = 1.5;
    zoomed.state.selection = [ItemId::new(ItemKind::Device, 2)].into_iter().collect();
    zoomed.fit(&scene, 0.0, true);
    assert!(
        zoomed.camera.distance < all.distance,
        "fit still frames the selection"
    );
}

#[test]
fn fast_frames_keep_everything_and_nothing_steps_up() {
    let mut g = FrameGovernor::new(Level::start(Tier::Discrete), false);
    assert!(run(&mut g, 8.0, 10.0).is_empty());
    let mut low = FrameGovernor::new(Level::start(Tier::Integrated), false);
    assert!(run(&mut low, 4.0, 10.0).is_empty());
    assert_eq!(low.tier, Level::start(Tier::Integrated));
    assert_eq!(Level::start(Tier::Integrated).step_down(), None);
}
