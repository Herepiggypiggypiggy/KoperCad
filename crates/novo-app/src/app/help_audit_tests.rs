//! The help audit: every window the program can open has a "?" and what it
//! says is short. The test runs each command of the command field on the
//! starter example, lets the app draw, and reads which windows were built and
//! what their "?" said (`window_help::built`).

use eframe::egui;

use super::super::gate1_tests::Drive;
use super::super::window_help;
use crate::actions::Action;

const SIZE: egui::Vec2 = egui::vec2(1366.0, 768.0);

/// Longest "?" text, in characters: a few lines, not a manual page.
const LONGEST: usize = 700;

/// Windows that are not asked to carry a "?" and why.
const NO_HELP_NEEDED: &[(&str, &str)] = &[
    (
        "modal:save_changes",
        "a yes/no question that says everything",
    ),
    (
        "modal:about_numbers",
        "is itself the explanation of the numbers",
    ),
    (
        "modal:whats_new",
        "reference content, no controls to explain",
    ),
    (
        "modal:shortcut_sheet",
        "reference content, no controls to explain",
    ),
    (
        "window:Icon gallery",
        "developer gallery, not shown to users",
    ),
    (
        "window:UI kit gallery",
        "developer gallery, not shown to users",
    ),
];

/// Windows whose "?" carries the model's statement of what is exact and what
/// is left out (the honesty rule), or caveats written by an engine from the
/// project's data (Autopilot's "left to you"), so it may be longer.
const LONG_ALLOWED: &[&str] = &[
    "window:Hoist run",
    "window:Hoist in 3D",
    "window:Drive run",
    "window:Autopilot",
];

/// Commands that leave the project or the program; they say nothing about help.
fn skipped(id: &str) -> bool {
    id.starts_with("file.") || id.starts_with("export.") || id == "app.quit"
}

#[test]
fn every_window_has_a_short_help_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    for _ in 0..4 {
        d.frame_sized(SIZE, vec![]);
    }
    for c in novo_workflow::commands::COMMANDS {
        if skipped(c.id) {
            continue;
        }
        d.app.run_command(&ctx, c.id, None);
        for _ in 0..3 {
            d.frame_sized(SIZE, vec![]);
        }
    }
    let built = window_help::built(&ctx);
    let mut missing = Vec::new();
    let mut long = Vec::new();
    for (name, text) in &built {
        if NO_HELP_NEEDED.iter().any(|(n, _)| n == name) {
            continue;
        }
        match text {
            None => missing.push(name.clone()),
            Some(t) if t.chars().count() > LONGEST && !LONG_ALLOWED.contains(&name.as_str()) => {
                long.push(format!("{name} ({})", t.chars().count()))
            }
            Some(_) => {}
        }
    }
    eprintln!(
        "HELP AUDIT built {}: {}",
        built.len(),
        built
            .iter()
            .map(|b| b.0.as_str())
            .collect::<Vec<_>>()
            .join(" | ")
    );
    eprintln!("HELP AUDIT missing: {missing:?}");
    eprintln!("HELP AUDIT long: {long:?}");
    assert!(missing.is_empty(), "windows without a ?: {missing:?}");
    assert!(long.is_empty(), "help texts that are too long: {long:?}");
}
