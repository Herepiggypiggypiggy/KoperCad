//! A lesson step's jump of the drawing follows the canvas while the panes around it open (F8-3).

use crate::app::gate1_tests::Drive;

#[test]
fn a_jump_measured_on_a_wider_canvas_is_shown_again_when_the_panes_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("first-live");
    d.frame();
    d.frame();
    // The step opens before the lesson pane: the canvas still has the window's width.
    let size = novo_canvas::vec2(1366.0, 645.0);
    d.app.canvas.schematic().unwrap().canvas.viewport.size = size;
    d.app.learn.revealed = None;
    d.app.learn_reveal();
    // Then the pane opens and the canvas narrows.
    let narrow = novo_canvas::vec2(1046.0, 645.0);
    d.app.canvas.schematic().unwrap().canvas.viewport.size = narrow;
    d.app.learn_reveal();
    let viewport = &d.app.canvas.schematic().unwrap().canvas.viewport;
    // The step's area (x 30 to 70 mm) is fully on screen, not cut off past the left edge.
    let left = viewport.world_to_screen(novo_canvas::vec2(30.0, 38.0));
    let right = viewport.world_to_screen(novo_canvas::vec2(70.0, 38.0));
    assert!(
        left.x >= 0.0 && right.x <= narrow.x,
        "area on screen from {} to {}",
        left.x,
        right.x
    );
}
