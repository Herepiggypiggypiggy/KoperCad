//! The right bar drags wider and narrower with the Live potentials card docked in it and open,
//! content and all.

use eframe::egui;

use crate::app::gate1_tests::Drive;

fn right_edge(d: &Drive) -> f32 {
    crate::app::panel_dock::slot_rect(&d.ctx, crate::app::panel_dock::Slot::Right)
        .expect("the right slot is shown")
        .left()
}

fn drag_edge(d: &mut Drive, size: egui::Vec2, by: f32) -> (f32, f32) {
    drag_edge_at(d, size, by, 1.0, 0.5)
}

fn drag_edge_at(d: &mut Drive, size: egui::Vec2, by: f32, dx: f32, fy: f32) -> (f32, f32) {
    let settle = |d: &mut Drive| {
        for _ in 0..6 {
            d.frame_sized(size, Vec::new());
        }
    };
    settle(d);
    let before = right_edge(d);
    let from = egui::pos2(before + dx, size.y * fy);
    let press = |at, pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_sized(size, vec![egui::Event::PointerMoved(from)]);
    d.frame_sized(size, vec![press(from, true)]);
    for step in 1..=8 {
        let at = from + egui::vec2(by * step as f32 / 8.0, 0.0);
        d.frame_sized(size, vec![egui::Event::PointerMoved(at)]);
    }
    d.frame_sized(size, vec![press(from + egui::vec2(by, 0.0), false)]);
    settle(d);
    (before, right_edge(d))
}

#[test]
fn the_right_bar_resizes_with_live_potentials_open() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let fixture = dir.path().join("travel-brake-wind.novo");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../qa/fixtures/travel-brake-wind.novo"),
            &fixture,
        )
        .unwrap();
        d.app.open_path(&fixture);
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "sim.live", None);
        crate::app::panel_dock::set(&ctx, "live_card", Some(crate::app::panel_dock::Slot::Right));
        let (before, after) = drag_edge(&mut d, size, 300.0);
        assert!(
            after > before + 80.0,
            "{size:?} narrower: {before} -> {after}"
        );
        let (before, after) = drag_edge(&mut d, size, -60.0);
        assert!(after < before - 30.0, "{size:?} wider: {before} -> {after}");
    }
}
