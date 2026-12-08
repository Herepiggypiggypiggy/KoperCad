//! The Standards check wraps its lines at the width the pane has: nothing in it
//! is wider than the pane, so no line runs off the right edge at 1366x768.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::panel_dock;
use eframe::egui;
use novo_checks::standards::{self, StandardSet};

#[test]
fn the_standards_check_is_no_wider_than_its_pane_at_1366() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(d.app.edit_project("Select standards", |tx| {
        standards::select(tx, &[StandardSet::Iec60204])
    }));
    panel_dock::set_dialogs_dock_by_default(&ctx, true);
    d.app.run_command(&ctx, "check.standards", None);
    for _ in 0..12 {
        d.frame_sized(egui::vec2(1366.0, 768.0), vec![]);
    }
    assert!(d.app.standards_open);
    let slot = panel_dock::Slot::Right;
    let strip = panel_dock::slot_rect(&ctx, slot).expect("the right strip is up");
    let panes: Vec<_> = panel_dock::list(&ctx)
        .into_iter()
        .filter_map(|(name, _)| {
            (panel_dock::slot_of(&ctx, &name) == Some(slot))
                .then(|| panel_dock::wanted(&ctx, &name).map(|w| (name, w)))
                .flatten()
        })
        .collect();
    assert!(!panes.is_empty(), "the Standards check is docked right");
    for (name, used) in panes {
        assert!(
            used.x <= strip.width() + 1.0,
            "{name} is {} px wide in a {} px strip: its lines run off the edge",
            used.x,
            strip.width()
        );
    }
}
