//! PC2-142: a press held on a symbol in the live view dragged and rewired it.

use crate::app::gate1_tests::Drive;

#[test]
fn a_drag_in_the_live_view_moves_nothing() {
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
    for _ in 0..5 {
        d.frame_with(Vec::new());
    }
    d.app.wb.live.on = true;
    d.frame_with(Vec::new());
    assert!(d.app.canvas.schematic_ref().unwrap().no_drag_edits);
    d.app.wb.live.on = false;
    d.frame_with(Vec::new());
    assert!(!d.app.canvas.schematic_ref().unwrap().no_drag_edits);
}
