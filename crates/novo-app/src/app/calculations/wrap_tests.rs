//! Electrical inputs docked at 1366x768: nothing in it is wider than its pane,
//! so the line beside "Open the calculations" wraps instead of running off the edge.

use eframe::egui;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::panel_dock;

#[test]
fn electrical_inputs_is_no_wider_than_its_pane_at_1366() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    panel_dock::set_dialogs_dock_by_default(&ctx, true);
    d.app.run_command(&ctx, "check.electrical_inputs", None);
    for _ in 0..12 {
        d.frame_sized(egui::vec2(1366.0, 768.0), vec![]);
    }
    assert!(d.app.wb.engineering.electrical.is_some());
    let slot = panel_dock::Slot::Right;
    let strip = panel_dock::slot_rect(&ctx, slot).expect("the right strip is up");
    let panes: Vec<_> = panel_dock::list(&ctx)
        .into_iter()
        .filter(|(name, _)| panel_dock::slot_of(&ctx, name) == Some(slot))
        .filter_map(|(name, _)| panel_dock::wanted(&ctx, &name).map(|w| (name, w)))
        .collect();
    assert!(!panes.is_empty(), "Electrical inputs is docked right");
    for (name, used) in panes {
        assert!(
            used.x <= strip.width() + 1.0,
            "{name} is {} px wide in a {} px strip: its lines run off the edge",
            used.x,
            strip.width()
        );
    }
}
