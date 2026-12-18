//! The first view of a project: the drawing is large and whole in view.

use eframe::egui;

use super::gate1_tests::Drive;
use crate::actions::Action;

#[test]
fn the_example_opens_with_the_drawing_large_and_whole_at_1366() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    for _ in 0..4 {
        d.frame_sized(egui::vec2(1366.0, 768.0), Vec::new());
    }
    let view = d.app.canvas.schematic().unwrap();
    let content = view.scene().unwrap().scene().content_bounds();
    let vp = &view.canvas.viewport;
    let (lo, hi) = (
        vp.world_to_screen(content.min),
        vp.world_to_screen(content.max),
    );
    // The drawing is whole in view and fills the canvas, not a sixth of the sheet.
    assert!(
        lo.x >= 0.0 && lo.y >= 0.0 && hi.x <= vp.size.x && hi.y <= vp.size.y,
        "the drawing spans {lo:?}..{hi:?} of {:?}",
        vp.size
    );
    assert!(
        (hi.y - lo.y) > vp.size.y * 0.6 || (hi.x - lo.x) > vp.size.x * 0.6,
        "the drawing spans only {lo:?}..{hi:?} of {:?}",
        vp.size
    );
}

fn esc_key() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: Some(egui::Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

#[test]
fn escape_closes_the_standards_check_and_the_calculations_windows() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run_command(&ctx, "check.standards", None);
    d.app.run_command(&ctx, "check.calculations", None);
    for _ in 0..3 {
        d.frame();
    }
    assert!(d.app.standards_open && d.app.wb.engineering.calculations.is_some());
    // The one on top goes first, then the other: never ten presses.
    for _ in 0..2 {
        d.frame_with(vec![esc_key()]);
        d.frame();
    }
    assert!(!d.app.standards_open, "Standards check closes");
    assert!(
        d.app.wb.engineering.calculations.is_none(),
        "Calculations closes"
    );
}

#[test]
fn escape_closes_three_stacked_windows_one_after_another() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run_command(&ctx, "check.standards", None);
    d.frame();
    d.app.wb.assistant.open = true;
    for _ in 0..2 {
        d.frame();
    }
    d.app.run_command(&ctx, "check.calculations", None);
    for _ in 0..3 {
        d.frame();
    }
    assert!(
        d.app.standards_open
            && d.app.wb.assistant.open
            && d.app.wb.engineering.calculations.is_some()
    );
    // The pointer rests over the drawing, which would take the key first.
    d.frame_with(vec![egui::Event::PointerMoved(egui::pos2(1000.0, 650.0))]);
    for _ in 0..3 {
        d.frame_with(vec![esc_key()]);
        d.frame();
    }
    assert!(
        d.app.wb.engineering.calculations.is_none(),
        "Calculations closes"
    );
    assert!(!d.app.wb.assistant.open, "Ask Claude closes");
    assert!(!d.app.standards_open, "Standards check closes");
}
