//! A lesson step that waits for a command ticks from the button that does the same, not only from
//! the command field (PC2-27).

use super::super::gate1_tests::Drive;
use crate::actions::Action;

/// The commands any shipped lesson step waits for: every `command = ".."` outside `solve`.
fn awaited() -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    for lesson in std::fs::read_dir(root).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(lesson.path().join("lesson.toml")) else {
            continue;
        };
        let mut solving = false;
        for line in text.lines() {
            solving = line.starts_with("solve") || (solving && !line.starts_with(']'));
            if solving {
                solving = !line.trim_end().ends_with(']');
                continue;
            }
            for part in line.split("command = \"").skip(1) {
                if let Some(id) = part.split('"').next() {
                    out.insert(id.to_owned());
                }
            }
        }
    }
    out
}

fn sources(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if !name.ends_with("tests") {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") && !name.contains("test") {
            out.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
}

/// Calls of a command's method that are not a person running that command.
const NOT_A_BUTTON: &[(&str, &str)] = &[
    // A waiver opens the list to ask for its reason.
    ("show_issues", "flags/mod.rs"),
    // Cut and the touch bar's Finish share the key handler with Delete; neither is Delete.
    ("editor_key", "clipboard/mod.rs"),
    ("editor_key", "touch_bar.rs"),
    // Project options and Variants typed without an argument, inside their own command.
    ("open_options", "machine/mod.rs"),
    ("open_options", "variants/mod.rs"),
    // Applying redlines issues the revision itself.
    ("open_issue_revision", "commissioning/redlines.rs"),
    // The open comparison follows the base picked inside it.
    ("open_compare", "compare/mod.rs"),
    ("toggle_changes", "changes/mod.rs"),
    // "Off" in the EMC colours note closes what the command opened.
    ("toggle_emc_nets", "emc/schematic.rs"),
    // Installing an add-on opens the manager.
    ("open_addons", "addons/mod.rs"),
    // The preview opened on one tab, from the command that asks for that tab.
    ("open_print_preview", "print_preview.rs"),
    // The lineup's plate and drawer buttons.
    ("toggle_drawer", "cabinet/mod.rs"),
    // The first-run card opens the Start centre, not Import or Export.
    ("open_centre", "onboarding/mod.rs"),
];

#[test]
fn every_button_that_runs_an_awaited_command_reports_it() {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
    let mut files = Vec::new();
    sources(&app, &mut files);
    let table = std::fs::read_to_string(app.join("workbench/run_command.rs")).unwrap();
    let mut missing = Vec::new();
    let mut checked = 0;
    for command in awaited() {
        // The method a one-line arm of `run_command` calls for this command.
        let arm = format!("\"{command}\" => self.");
        let Some(at) = table.find(&arm) else {
            continue;
        };
        let rest = &table[at + arm.len()..];
        let Some(method) = rest.split('(').next() else {
            continue;
        };
        // Shared helpers that many commands go through say nothing about one command.
        if method.contains('.') || method.contains(' ') || method == "switch_workspace" {
            continue;
        }
        checked += 1;
        let call = format!("self.{method}(");
        for (name, text) in &files {
            if name.ends_with("run_command.rs") || name.ends_with("queries.rs") {
                continue;
            }
            let lines: Vec<&str> = text.lines().collect();
            for (n, line) in lines.iter().enumerate() {
                if !line.contains(&call) {
                    continue;
                }
                let near = lines[n.saturating_sub(8)..n].join("\n");
                let reported = near.contains("learn_command(");
                let allowed = NOT_A_BUTTON
                    .iter()
                    .any(|(m, file)| *m == method && name.ends_with(file));
                if !reported && !allowed {
                    missing.push(format!("{name}:{}: {method} ({command})", n + 1));
                }
            }
        }
    }
    assert!(
        checked > 40,
        "the command table is no longer read: {checked}"
    );
    assert!(
        missing.is_empty(),
        "a button runs a command a lesson waits for without reporting it; call \
         `self.learn_command(..)` there, or list it in NOT_A_BUTTON with why:\n{}",
        missing.join("\n")
    );
}

#[test]
fn the_cabinet_bar_buttons_tick_the_command_steps() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    for (anchor, command) in [
        ("cabinet.sizing", "cabinet.size-enclosure"),
        ("cabinet.heat", "heat.toggle"),
        ("cabinet.emc", "cabinet.emc"),
        ("cabinet.rails", "cabinet.rails"),
    ] {
        d.app.start_lesson_now("kop405-margin-vs-availability");
        d.frame();
        d.app.sizing.panel_open = true;
        d.app.learn_bar_button(anchor);
        let run = d.app.learn.run.as_ref().expect("a lesson runs");
        assert!(
            run.has_seen(&novo_learn::Event::Command(command.to_owned())),
            "{anchor} does not report {command}"
        );
    }
}

/// Places that do a command's work without going through its method: the source line that does
/// it, the command a lesson waits for, and how close above it the report has to be.
const DIRECT: &[(&str, &str, &str)] = &[
    // The Table and Plate buttons of the cabinet bar (PC2-51).
    (
        "cabinet/mod.rs",
        "self.cabinet.table = !showing;",
        "view.cabinet_table",
    ),
    ("heat/mod.rs", "if whatif.clicked()", "heat.cooling_whatif"),
    (
        "live/mod.rs",
        "self.wb.live.plc.window = true;",
        "sim.plc_program",
    ),
    (
        "drawers.rs",
        "self.restore_declined(&wires);",
        "terminal.restore_declined",
    ),
    ("outline/mod.rs", ".edit(\"Delete page\"", "page.delete"),
    ("outline/mod.rs", ".edit(\"Delete pages\"", "page.delete"),
];

#[test]
fn work_done_without_the_command_is_reported_as_the_command() {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
    for (file, line, command) in DIRECT {
        let text = std::fs::read_to_string(app.join(file)).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.contains(line))
            .unwrap_or_else(|| panic!("{file} no longer has `{line}`"));
        let near = lines[at.saturating_sub(8)..(at + 8).min(lines.len())].join("\n");
        assert!(
            near.contains(&format!("\"{command}\""))
                && (near.contains("learn_command(") || near.contains("ran.push(")),
            "{file}: `{line}` does the work of {command} without reporting it"
        );
    }
}
