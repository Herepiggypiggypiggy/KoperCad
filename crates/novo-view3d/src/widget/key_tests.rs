use super::*;

#[test]
fn every_display_switch_changes_the_frame_key() {
    let scene = Scene::new(crate::scene::PlateFrame {
        width: 100.0,
        height: 100.0,
    });
    let library = MeshLibrary::new();
    let camera = Camera::default();
    let key = |state: &ViewState| {
        frame_key(
            &scene,
            &library,
            &camera,
            state,
            (64, 64),
            (Mode::Settled, None, true),
            0,
        )
    };
    let base = ViewState::default();
    let mut seen = vec![key(&base)];
    for flip in [
        |s: &mut ViewState| s.display.edges = !s.display.edges,
        |s: &mut ViewState| s.display.labels = !s.display.labels,
        |s: &mut ViewState| s.display.shadows = !s.display.shadows,
        |s: &mut ViewState| s.display.finish = !s.display.finish,
    ] {
        let mut s = base.clone();
        flip(&mut s);
        let k = key(&s);
        assert!(!seen.contains(&k), "a switch left the picture key alone");
        seen.push(k);
    }
    // Occlusion is part of the key by what is drawn (switch and governor).
    let without = frame_key(
        &scene,
        &library,
        &camera,
        &base,
        (64, 64),
        (Mode::Settled, None, false),
        0,
    );
    assert!(
        !seen.contains(&without),
        "occlusion left the picture key alone"
    );
}
