//! A lesson starts with a clean workspace: every window group is closed (build 8: Preferences,
//! Changes, Project options, the EMC view and the Terminals drawer of the lesson before crowded
//! the new Learn card).

use crate::app::gate1_tests::Drive;

#[test]
fn a_lesson_starts_with_every_window_group_closed() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.advance_after = std::time::Duration::from_secs(3600);
    d.app.wb.shell.preferences = true;
    d.app.wb.shell.shortcuts.open = true;
    d.app.wb.project.settings = true;
    d.app.wb.project.rules = true;
    d.app.wb.changes_ui.closed = true;
    d.app.wb.drawer = Some(crate::app::workbench::Drawer::Terminals);
    d.app.wb.floor_plan = true;
    d.app.wb.assistant.open = true;
    d.app.sizing.editor_open = true;
    d.app.sizing.panel_open = true;
    d.app.start_lesson_now("first-live");
    d.frame();
    d.frame();
    let wb = &d.app.wb;
    assert!(!wb.shell.preferences && !wb.shell.shortcuts.open);
    assert!(!wb.project.settings && !wb.project.rules);
    assert!(!wb.changes_ui.closed);
    assert!(wb.drawer.is_none() && !wb.floor_plan);
    assert!(!wb.assistant.open);
    assert!(!d.app.sizing.editor_open && !d.app.sizing.panel_open);
}

/// A window group added to the workbench later must be closed at the start of a lesson too: every
/// field of `Workbench` whose type is a `...Windows` group or the changes state is reset by
/// `reset_workspace_for_lesson`.
#[test]
fn every_window_group_of_the_workbench_is_reset_at_lesson_start() {
    let wb = include_str!("../workbench.rs");
    let learn = include_str!("mod.rs");
    let reset = learn
        .split("fn reset_workspace_for_lesson")
        .nth(1)
        .and_then(|r| r.split("\n    }\n").next())
        .expect("the reset function");
    let mut checked = 0;
    for line in wb.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("pub(super) ") else {
            continue;
        };
        let Some((name, ty)) = rest.split_once(": ") else {
            continue;
        };
        let ty = ty.trim_end_matches(',');
        if ty.ends_with("Windows") || ty == "ChangesState" {
            checked += 1;
            // Not reset on purpose: the plugin and engineering windows keep their own lesson-aware
            // reset (engineering holds review scores the lesson claims read).
            if matches!(name, "engineering") {
                continue;
            }
            assert!(
                reset.contains(&format!("self.wb.{name} ="))
                    || reset.contains(&format!("self.wb.{name}.")),
                "`{name}` ({ty}) is not reset at lesson start: add it to reset_workspace_for_lesson"
            );
        }
    }
    assert!(checked >= 8, "found only {checked} window groups");
}
