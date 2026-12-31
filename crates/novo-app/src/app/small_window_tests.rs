//! What the app lays out in the smallest windows: nothing may reach beyond
//! the window (a status bar or pill half off screen is unreadable).

use super::gate1_tests::Drive;
use super::workspace::Workspace;
use crate::actions::Action;
use eframe::egui;

/// One frame; returns the area the frame used.
fn frame(d: &mut Drive, w: f32, h: f32) -> egui::Rect {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w, h),
        )),
        ..Default::default()
    };
    let app = &mut d.app;
    let mut used = egui::Rect::NOTHING;
    let mut out = d.ctx.run_ui(input, |ui| {
        app.show(ui);
        used = ui.ctx().globally_used_rect();
    });
    out.textures_delta.clear();
    used
}

#[test]
fn the_layout_stays_inside_a_683_by_384_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    for workspace in [
        Workspace::Schematic,
        Workspace::Cabinet,
        Workspace::View3d,
        Workspace::Reports,
        Workspace::Commissioning,
    ] {
        d.app.switch_workspace(workspace);
        let mut used = egui::Rect::NOTHING;
        for _ in 0..3 {
            used = frame(&mut d, 683.0, 384.0);
        }
        assert!(
            used.right() <= 683.5 && used.bottom() <= 384.5,
            "{workspace:?}: the layout reaches {used:?}"
        );
    }
}

#[test]
fn preferences_fits_a_683_by_384_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.wb.shell.preferences = true;
    for _ in 0..4 {
        frame(&mut d, 683.0, 384.0);
    }
    let ids = d.ctx.memory(|m| m.areas().visible_layer_ids());
    let layer = ids
        .into_iter()
        .find(|l| format!("{l:?}").contains("preferences"))
        .expect("the dialog is shown");
    let rect = d
        .ctx
        .memory(|m| m.area_rect(layer.id))
        .expect("the dialog has a rect");
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(683.0, 384.0));
    assert!(screen.contains_rect(rect), "{rect:?}");
}

#[test]
fn preferences_stays_usable_after_the_window_shrinks() {
    // A change of Interface size shrinks the screen in points at once.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.wb.shell.preferences = true;
    for _ in 0..3 {
        frame(&mut d, 1366.0, 768.0);
    }
    for _ in 0..6 {
        frame(&mut d, 683.0, 384.0);
    }
    let ids = d.ctx.memory(|m| m.areas().visible_layer_ids());
    let layer = ids
        .into_iter()
        .find(|l| format!("{l:?}").contains("preferences"))
        .expect("the dialog is shown");
    let rect = d.ctx.memory(|m| m.area_rect(layer.id)).unwrap();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(683.0, 384.0));
    assert!(screen.contains_rect(rect), "{rect:?} outside {screen:?}");
}

#[test]
fn the_start_screen_scrolls_when_the_recent_list_does_not_fit() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.settings.recent_projects = (0..10)
        .map(|n| std::path::PathBuf::from(format!("/work/project-{n}.novo")))
        .collect();
    let mut used = egui::Rect::NOTHING;
    for _ in 0..4 {
        used = frame(&mut d, 683.0, 384.0);
    }
    assert!(
        used.right() <= 683.5 && used.bottom() <= 384.5,
        "the start screen reaches {used:?}"
    );
}

#[test]
fn clicking_a_recent_card_whose_file_is_gone_removes_it_from_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let gone = dir.path().join("old-project.novo");
    let ctx = d.ctx.clone();
    d.app.settings.recent_projects = vec![gone.clone()];
    d.app.open_recent(&ctx, gone.clone());
    assert!(
        d.app.settings.recent_projects.is_empty(),
        "{:?}",
        d.app.settings.recent_projects
    );
}

#[test]
fn the_learn_space_draws_at_every_size() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.learn.window = true;
    for (w, h) in [
        (1366.0, 768.0),
        (683.0, 384.0),
        (1920.0, 1080.0),
        (1366.0, 768.0),
    ] {
        for _ in 0..4 {
            frame(&mut d, w, h);
        }
        assert!(d.app.learn.window, "still open at {w}x{h}");
    }
    d.app.learn.programme = Some("koper".to_owned());
    for (w, h) in [(1366.0, 768.0), (683.0, 384.0)] {
        for _ in 0..4 {
            frame(&mut d, w, h);
        }
    }
}

/// The words painted in one frame of a 1366x768 window.
fn words(d: &mut Drive) -> String {
    fn gather(shape: &egui::Shape, into: &mut String) {
        match shape {
            egui::Shape::Text(t) => {
                into.push_str(t.galley.text());
                into.push('\n');
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| gather(s, into)),
            _ => {}
        }
    }
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1366.0, 768.0),
        )),
        ..Default::default()
    };
    let app = &mut d.app;
    let mut out = d.ctx.run_ui(input, |ui| app.show(ui));
    out.textures_delta.clear();
    let mut into = String::new();
    out.shapes.iter().for_each(|s| gather(&s.shape, &mut into));
    into
}

/// B7-1143: the last step of the hoist self-check says the Programme page lists the gates.
#[test]
fn the_programme_page_lists_the_self_checks_and_their_gates() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.window = true;
    d.app.learn.programme = Some("aluminium".to_owned());
    let mut shown = String::new();
    for _ in 0..4 {
        shown = words(&mut d);
    }
    assert!(shown.contains("Aluminium self-check: the hoist"), "{shown}");
    assert!(
        shown.contains("Aluminium self-check: two faults"),
        "{shown}"
    );
    // The capstone's line and one for each of the two self-checks.
    assert_eq!(shown.matches("Gates met: ").count(), 3, "{shown}");
}
