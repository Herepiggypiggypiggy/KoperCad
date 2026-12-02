use super::*;
use crate::scene::{Item, ItemId, ItemKind, PlateFrame, Pose, Shape};

fn scene() -> Scene {
    let mut s = Scene::new(PlateFrame {
        width: 1000.0,
        height: 1000.0,
    });
    for (raw, x) in [(1, 100.0), (2, 900.0)] {
        s.push(Item::new(
            ItemId::new(ItemKind::Device, raw),
            Shape::Box,
            Pose::at(Vec3::new(x, 500.0, 0.0)),
            Vec3::splat(50.0),
        ));
    }
    s
}

#[test]
fn a_standard_view_frames_the_selection_when_there_is_one() {
    let s = scene();
    let mut v = View3d::new(1);
    v.go_to(ViewPreset::Front, &s, 0.0, true);
    let whole = v.camera.target;
    v.state.selection.insert(ItemId::new(ItemKind::Device, 1));
    v.go_to(ViewPreset::Front, &s, 0.0, true);
    assert!(
        v.camera.target.x < whole.x - 100.0,
        "{:?} {whole:?}",
        v.camera.target
    );
    assert!(v.camera.distance > 0.0);
}
