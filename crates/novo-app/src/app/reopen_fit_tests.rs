//! Acceptance A-07 (changed for T6): a project opened from its file, and Home,
//! show the drawing large and whole (a page whose drawing nearly fills the
//! sheet still shows the whole sheet; see `FIT_SHEET_ALWAYS`).

use novo_canvas::Vec2;

use super::gate1_tests::Drive;
use crate::actions::Action;

/// Screen corners of the drawing on the shown page, and the canvas size.
fn drawing_on_screen(d: &mut Drive) -> ([Vec2; 2], Vec2) {
    let view = d.app.canvas.schematic().expect("a schematic canvas");
    let rect = view
        .scene()
        .map(|s| s.scene().content_bounds())
        .expect("the page has a scene");
    let vp = &view.canvas.viewport;
    (
        [vp.world_to_screen(rect.min), vp.world_to_screen(rect.max)],
        vp.size,
    )
}

fn assert_drawing_fills_view(d: &mut Drive, what: &str) {
    let ([lo, hi], size) = drawing_on_screen(d);
    assert!(
        lo.x >= 0.0 && lo.y >= 0.0 && hi.x <= size.x && hi.y <= size.y + 1.0,
        "{what}: drawing {lo:?}..{hi:?} in a canvas of {size:?}"
    );
    // The drawing, not the empty sheet, fills the view (T6 canvas legibility).
    assert!(
        (hi.x - lo.x) > size.x * 0.5 || (hi.y - lo.y) > size.y * 0.5,
        "{what}: drawing only {lo:?}..{hi:?} in {size:?}"
    );
}

#[test]
fn a_reopened_project_and_home_show_the_drawing_large() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    for _ in 0..4 {
        d.frame();
    }
    let file = dir.path().join("Example.novo");
    assert!(d.app.save_to(&file));
    d.frame();
    d.app.run(&ctx, Action::CloseProject);
    d.frame();

    d.app.open_path(&file);
    for _ in 0..6 {
        d.frame();
    }
    assert_drawing_fills_view(&mut d, "after reopening");

    // Zoom in and away, then Home.
    d.app.canvas.schematic().unwrap().canvas.viewport.zoom *= 4.0;
    d.app.canvas.schematic().unwrap().canvas.viewport.center = Vec2::new(10.0, 10.0);
    d.frame();
    d.app.run(&ctx, Action::ZoomToFit);
    for _ in 0..6 {
        d.frame();
    }
    assert_drawing_fills_view(&mut d, "after Home");
}
