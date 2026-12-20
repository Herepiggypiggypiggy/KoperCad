//! The schematic right-click menu only offers commands the app runs, and
//! shows the key the keymap binds.

use novo_workflow::commands;

/// Command ids the editor's context menu pushes that are not in the
/// registry: keys of the drawing and a double-click, handled by the shell.
const SHELL_ONLY: &[&str] = &["tool.place_wheel", "edit.properties"];

/// Every `"a.b"` id after `MenuChoice::Command(` or in a `menu_row` or
/// `(label, id)` pair of the context menu in the editor's source.
fn menu_ids() -> Vec<String> {
    let src = include_str!("../../../novo-editor/src/view/menus.rs");
    let start = src.find("fn context_menu(").expect("context_menu");
    let end = src[start..].find("\nenum MenuChoice").expect("enum") + start;
    let body = &src[start..end];
    let mut ids = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find('"') {
        let tail = &rest[at + 1..];
        let Some(close) = tail.find('"') else { break };
        let lit = &tail[..close];
        let looks_like_id = lit.contains('.')
            && !lit.contains(' ')
            && !lit.ends_with('.')
            && lit
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_' || c == '-');
        if looks_like_id {
            ids.push(lit.to_owned());
        }
        rest = &tail[close + 1..];
    }
    ids.sort();
    ids.dedup();
    ids
}

#[test]
fn every_command_the_context_menu_offers_is_real_and_runs() {
    let ids = menu_ids();
    assert!(ids.len() > 25, "scan found only {} ids", ids.len());
    for id in ids {
        if SHELL_ONLY.contains(&id.as_str()) {
            continue;
        }
        assert!(commands::get(&id).is_some(), "{id} is not a command");
        assert!(
            super::workbench::app_runs(&id),
            "{id} is in the right-click menu but the app answers \"not in the app yet\""
        );
    }
}

#[test]
fn the_keys_the_menu_shows_come_from_the_keymap() {
    for id in novo_editor::view::SchematicView::MENU_COMMANDS {
        assert!(commands::get(id).is_some(), "{id} is not a command");
    }
    let keymap = novo_workflow::keymap::Keymap::default();
    for (id, key) in [
        ("edit.paste", "Ctrl+V"),
        ("edit.cut", "Ctrl+X"),
        ("edit.select_all", "Ctrl+A"),
    ] {
        assert_eq!(keymap.shortcut_text(id).as_deref(), Some(key), "{id}");
    }
}

/// The Draw menu no longer lists the terminal rows: the right-click menu of a
/// selected terminal carries every one (`homes::PANEL_BUTTONS`), and Ctrl+K
/// still runs them.
#[test]
fn the_terminal_right_click_menu_carries_every_terminal_row_that_left_draw() {
    let shown = menu_ids();
    let panel = "Terminal right-click menu";
    let listed = novo_workflow::homes::PANEL_BUTTONS
        .iter()
        .find(|(name, _)| *name == panel)
        .map(|(_, ids)| *ids)
        .expect(panel);
    assert_eq!(listed.len(), 7);
    for id in listed {
        assert!(shown.iter().any(|s| s == id), "{id} is not in the menu");
        assert_eq!(novo_workflow::homes::panel_of(id), Some(panel), "{id}");
    }
}

/// Draw > PLC no longer lists Send signal to PLC: the right-click menu of a
/// selected symbol carries it (`homes::PANEL_BUTTONS`), and Ctrl+K still runs it.
#[test]
fn the_symbol_right_click_menu_carries_send_to_plc() {
    let shown = menu_ids();
    assert!(shown.iter().any(|s| s == "plc.to_plc"));
    assert_eq!(
        novo_workflow::homes::panel_of("plc.to_plc"),
        Some("Symbol right-click menu")
    );
}

/// Draw > Macros no longer lists Save selection as macro: the right-click
/// menu of a selected symbol carries it (`homes::PANEL_BUTTONS`).
#[test]
fn the_symbol_right_click_menu_carries_save_as_macro() {
    assert!(menu_ids().iter().any(|s| s == "macro.save"));
    assert_eq!(
        novo_workflow::homes::panel_of("macro.save"),
        Some("Symbol right-click menu")
    );
}

/// Every `("Label", "command.id")` pair of the context menu, found as two
/// string literals side by side (a `menu_row(ui, shortcuts, "Label", "id")`
/// call or a `("Label", "id", MenuChoice::..)` tuple).
fn labelled_ids() -> Vec<(String, String)> {
    let src = include_str!("../../../novo-editor/src/view/menus.rs");
    let start = src.find("fn context_menu(").expect("context_menu");
    let end = src[start..].find("\nenum MenuChoice").expect("enum") + start;
    let body = &src[start..end];
    // The string literals with where they start and end.
    let mut lits: Vec<(usize, usize, &str)> = Vec::new();
    let mut at = 0;
    while let Some(open) = body[at..].find('"') {
        let open = at + open;
        let Some(close) = body[open + 1..].find('"') else {
            break;
        };
        let close = open + 1 + close;
        lits.push((open, close + 1, &body[open + 1..close]));
        at = close + 1;
    }
    let is_id = |s: &str| {
        s.contains('.')
            && !s.contains(' ')
            && !s.ends_with('.')
            && s.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '-'
            })
    };
    let mut pairs = Vec::new();
    for w in lits.windows(2) {
        let (a, b) = (w[0], w[1]);
        let between = &body[a.1..b.0];
        if is_id(b.2) && !is_id(a.2) && !a.2.is_empty() && between.trim() == "," {
            pairs.push((a.2.to_owned(), b.2.to_owned()));
        }
    }
    pairs
}

/// One command id has one label in the right-click menu, wherever the menu
/// offers it (readiness plan T3, consistent context menus).
#[test]
fn one_command_has_one_label_in_the_context_menu() {
    let pairs = labelled_ids();
    assert!(
        pairs.len() > 15,
        "scan found only {} labelled rows",
        pairs.len()
    );
    let mut labels: std::collections::BTreeMap<&str, std::collections::BTreeSet<&str>> =
        Default::default();
    for (label, id) in &pairs {
        labels.entry(id).or_default().insert(label);
    }
    let split: Vec<_> = labels.iter().filter(|(_, l)| l.len() > 1).collect();
    assert!(split.is_empty(), "one id, two labels: {split:?}");
}

/// A scenario that clicks one of the eight menu words needs the menu words
/// on (they are hidden by default): `@env KOPERCAD_MENU_NAMES=1`. Without
/// it the click finds the workspace button of the same name, or nothing.
#[test]
fn a_scenario_that_clicks_a_menu_word_sets_the_menu_names_env() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/scenarios");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return; // a packaged source tree without qa/
    };
    let words = [
        "File", "Edit", "Draw", "View", "Check", "Reports", "Simulate", "Help",
    ];
    let mut missing = Vec::new();
    let mut seen = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "qa") {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let clicks_a_word = text.lines().any(|line| {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("click_text ") else {
                return false;
            };
            let word = rest.trim_matches('"').split(" #").next().unwrap_or("");
            let word = word.trim_matches('"');
            words.contains(&word)
        });
        if clicks_a_word
            && !text
                .lines()
                .any(|l| l.trim() == "@env KOPERCAD_MENU_NAMES=1")
        {
            missing.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    assert!(seen > 100, "scan found only {seen} scenarios");
    missing.sort();
    assert!(
        missing.is_empty(),
        "these scenarios click a menu word without `@env KOPERCAD_MENU_NAMES=1`: {missing:?}"
    );
}
