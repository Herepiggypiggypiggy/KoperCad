//! The fast-keys walk-through (docs/ONBOARDING-DESIGN.md §2 and §5).

use novo_core::DeviceTag;

use super::{PRACTICE_NAME, STEPS};
use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let d = Drive::new(&dir.path().join("untitled"));
    (dir, d)
}

#[test]
fn every_step_names_a_command_with_a_default_key() {
    let (_dir, d) = drive();
    for step in &STEPS {
        assert!(
            d.app.wb.keymap.shortcut_text(step.command).is_some(),
            "{} has no key",
            step.command
        );
        assert!(step.text.contains("{key}"), "{}", step.id);
    }
    let ids: std::collections::HashSet<_> = STEPS.iter().map(|s| s.id).collect();
    assert_eq!(ids.len(), STEPS.len());
}

#[test]
fn the_first_run_points_at_the_walkthrough_until_it_starts() {
    let (_dir, mut d) = drive();
    assert!(d.app.first_run());
    assert!(!d.app.walkthrough_on());
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    d.frame();
    assert!(!d.app.first_run());
    assert!(d.app.walkthrough_on());
}

#[test]
fn the_practice_project_has_a_motor_and_three_terminals_and_is_not_dirty() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    d.frame();
    let project = d.doc().project();
    assert_eq!(project.info().name, PRACTICE_NAME);
    assert_eq!(project.devices_by_tag(&DeviceTag::product("M1")).len(), 1);
    assert_eq!(project.terminals().count(), 3);
    assert!(!d.app.is_dirty());
}

#[test]
fn steps_tick_from_use_and_never_edit_the_project() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    d.frame();
    let revision = d.doc().project().revision();
    d.app.run_command(&ctx, "tool.connect", None);
    d.frame();
    d.app.run_command(&ctx, "tool.cable", None);
    d.frame();
    d.app.run_command(&ctx, "edit.duplicate", None);
    d.app.run(&ctx, Action::CommandPalette);
    d.app.run_command(&ctx, "sim.live", None);
    d.frame();
    let o = &d.app.settings().onboarding;
    for id in ["wire", "cable", "duplicate", "commands", "live"] {
        assert!(o.is_ticked(id), "{id}");
    }
    assert!(!o.is_ticked("place"));
    assert_eq!(d.doc().project().revision(), revision);
}

#[test]
fn skip_stops_the_ticking_and_show_walkthrough_starts_over() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    d.frame();
    d.app.tour_tick("wire");
    d.app.settings.onboarding.dismissed = true;
    assert!(!d.app.walkthrough_on());
    d.app.tour_tick("cable");
    assert!(!d.app.settings().onboarding.is_ticked("cable"));
    d.app.run(&ctx, Action::ShowWalkthrough);
    assert!(d.app.walkthrough_on());
    assert!(d.app.settings().onboarding.ticked.is_empty());
}

#[test]
fn show_walkthrough_works_with_no_project_and_shows_when_one_opens() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::ShowWalkthrough);
    assert!(!d.app.walkthrough_on(), "no project, no card");
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    assert!(d.app.walkthrough_on());
}

/// The walk-through card starts bottom right, fully on the canvas, at the
/// smallest window the app is designed for.
#[test]
fn the_walkthrough_starts_on_the_canvas_at_1366_by_768() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    for _ in 0..12 {
        d.frame_sized(eframe::egui::vec2(1366.0, 768.0), Vec::new());
    }
    let card = ctx
        .memory(|m| m.area_rect(crate::app::panel::id("walkthrough")))
        .expect("the walkthrough is shown");
    let screen = eframe::egui::Rect::from_min_size(
        eframe::egui::Pos2::ZERO,
        eframe::egui::vec2(1366.0, 768.0),
    );
    assert!(screen.contains_rect(card), "{card:?} outside {screen:?}");
    assert!(
        card.center().x > 683.0 && card.center().y > 384.0,
        "{card:?}"
    );
}

/// Under Live the list is a slot of the status bar, not a floating pill.
#[test]
fn under_live_the_walkthrough_is_a_status_bar_slot() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    assert_eq!(d.app.walkthrough_progress(), None);
    d.app.wb.live.on = true;
    let label = d
        .app
        .walkthrough_progress()
        .expect("a slot while Live runs");
    assert!(label.starts_with("Fast keys "), "{label}");
    assert!(d.app.mode_chips().iter().any(|c| c.label == label));
    for _ in 0..6 {
        d.frame_sized(eframe::egui::vec2(1366.0, 768.0), Vec::new());
    }
    assert!(
        ctx.memory(|m| m.area_rect(crate::app::panel::id("walkthrough")))
            .is_none_or(|r| !ctx.memory(|m| {
                m.areas().visible_last_frame(&eframe::egui::LayerId::new(
                    eframe::egui::Order::Middle,
                    crate::app::panel::id("walkthrough"),
                )) && r.width() > 0.0
            })),
        "no floating pill"
    );
}

/// With default docking on (the running app, 1100 wide or more) the Fast keys
/// card opens as a pane of the right strip, not as a floating card.
#[test]
fn the_walkthrough_card_opens_docked() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    crate::app::panel_dock::set_dialogs_dock_by_default(&ctx, true);
    d.app.run(&ctx, Action::TryFastKeys);
    for _ in 0..8 {
        d.frame_sized(eframe::egui::vec2(1366.0, 768.0), Vec::new());
    }
    assert!(
        crate::app::panel_dock::slot_of(&ctx, "walkthrough").is_some(),
        "the Fast keys card is a docked pane"
    );
}

/// Product walk PW-C-001: Enter (or Tab) is taken by the key commands before
/// the card looks at the input, so the Proposals step never ticked.
#[test]
fn accepting_a_proposal_with_enter_ticks_the_proposals_step() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::TryFastKeys);
    d.frame();
    for y in [60.0, 100.0] {
        assert!(
            d.app
                .type_command(&ctx, novo_workflow::palette::Mode::Place, "coil")
        );
        d.click(novo_core::Point::new(200.0, y));
    }
    let view = d.app.canvas.schematic_ref().expect("the editor canvas");
    assert!(
        !view.editor.proposals().is_empty(),
        "two coils face each other"
    );
    assert!(!d.app.settings().onboarding.is_ticked("proposal"));
    // Enter is a canvas key: the pointer is on the drawing, as a person's is.
    let over = eframe::egui::pos2(700.0, 450.0);
    d.frame_with(vec![eframe::egui::Event::PointerMoved(over)]);
    d.key(eframe::egui::Key::Enter, eframe::egui::Modifiers::NONE);
    let view = d.app.canvas.schematic_ref().expect("the editor canvas");
    assert!(view.editor.proposals().is_empty(), "Enter took the wire");
    assert!(d.app.settings().onboarding.is_ticked("proposal"));
}
