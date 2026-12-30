//! The shortcut sheet (docs/design/discoverability.md, layer 1).

use novo_workflow::commands::COMMANDS;
use novo_workflow::keymap::{Chord, Key, Keymap, Scope};

use super::sections;
use crate::app::gate1_tests::Drive;

fn all_rows(keymap: &Keymap, filter: &str) -> Vec<super::Row> {
    sections(keymap, filter)
        .into_iter()
        .flat_map(|s| s.rows)
        .collect()
}

#[test]
fn every_command_is_listed_once() {
    let rows = all_rows(&Keymap::workflow(), "");
    for info in COMMANDS {
        let n = rows.iter().filter(|r| r.command == Some(info.id)).count();
        assert_eq!(n, 1, "{}", info.id);
    }
}

#[test]
fn a_command_that_does_not_run_is_listed_greyed_comes_later() {
    let rows = all_rows(&Keymap::workflow(), "");
    let later: Vec<_> = rows.iter().filter(|r| r.unavailable.is_some()).collect();
    assert!(
        !later.is_empty()
            || COMMANDS
                .iter()
                .all(|c| crate::app::workbench::app_runs(c.id))
    );
    for r in later {
        assert_eq!(r.unavailable, Some("Comes later"));
        assert!(!crate::app::workbench::app_runs(r.command.unwrap()));
    }
    // The sheet itself now runs.
    let row = rows
        .iter()
        .find(|r| r.command == Some("view.shortcuts"))
        .unwrap();
    assert_eq!(row.unavailable, None);
    assert_eq!(row.keys, vec!["?".to_owned()]);
}

#[test]
fn a_remapped_key_shows_its_real_key() {
    let mut keymap = Keymap::workflow();
    keymap.rebind("edit.rotate", Chord::plain(Key::letter('t')), Scope::Canvas);
    let rows = all_rows(&keymap, "rotate");
    let row = rows
        .iter()
        .find(|r| r.command == Some("edit.rotate"))
        .unwrap();
    assert_eq!(row.keys, vec!["T".to_owned()]);
    assert_eq!(row.scope, Some("on the drawing"));
}

#[test]
fn the_filter_matches_english_and_dutch_words() {
    let keymap = Keymap::workflow();
    let rows = all_rows(&keymap, "sneltoetsen");
    assert!(rows.iter().any(|r| r.command == Some("view.shortcuts")));
    let rows = all_rows(&keymap, "keyboard");
    assert!(rows.iter().any(|r| r.command == Some("view.shortcuts")));
    assert!(all_rows(&keymap, "zzzzqq").is_empty());
}

#[test]
fn hold_and_tap_behaviours_are_text_rows() {
    let sections = sections(&Keymap::workflow(), "wheel");
    let hold = sections
        .iter()
        .find(|s| s.heading == "Hold and tap")
        .expect("a Hold and tap section");
    assert!(hold.rows.iter().any(|r| r.label.starts_with("Q (hold)")
        && r.command.is_none()
        && r.note.is_some_and(|n| n.contains("place wheel"))));
}

#[test]
fn the_command_opens_and_closes_the_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.wb.queued.push("view.shortcuts");
    d.frame();
    d.frame();
    assert!(d.app.wb.shell.shortcuts.open);
    d.app.wb.queued.push("view.shortcuts");
    d.frame();
    assert!(!d.app.wb.shell.shortcuts.open);
}

/// A command with a key in the default keymap works, so it must never be
/// listed or greyed as "Comes later" (command field, `?` sheet, menus).
#[test]
fn a_command_with_a_key_is_never_comes_later() {
    let dead: Vec<_> = Keymap::workflow()
        .bindings()
        .iter()
        .map(|b| b.command)
        .filter(|c| !crate::app::workbench::app_runs(c))
        .collect();
    assert_eq!(dead, Vec::<&str>::new(), "keys that only toast");
}

#[test]
fn ctrl_a_selects_everything_on_the_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    d.place("mcb3", 80.0, 48.0);
    d.place("mcb3", 120.0, 48.0);
    d.frame();
    d.app.run_command(&ctx, "edit.select_all", None);
    d.frame();
    assert_eq!(d.app.selection().len(), 2);
}

#[test]
fn the_favourite_digits_are_listed_with_their_keys_and_found_by_search() {
    let keymap = Keymap::workflow();
    let rows = all_rows(&keymap, "");
    let row = rows
        .iter()
        .find(|r| r.label == "Place favourite 1 to 9")
        .expect("the favourites row");
    assert_eq!(row.keys, ["1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    assert_eq!(row.scope, Some("in the empty place field"));
    assert!(
        all_rows(&keymap, "favourite")
            .iter()
            .any(|r| r.label == "Place favourite 1 to 9")
    );
    assert!(
        all_rows(&keymap, "zzzz")
            .iter()
            .all(|r| r.label != "Place favourite 1 to 9")
    );
}

/// Walk R6-1 and R6-4: the "?" key opens the sheet, and Esc closes it again.
#[test]
fn the_question_mark_key_opens_the_sheet_and_escape_closes_it() {
    use crate::app::lesson::verify_cables_tests::Lv;
    use eframe::egui;
    let mut lv = Lv::start("placing-parts");
    assert!(!lv.d.app.wb.shell.shortcuts.open);
    // The app docks the sheet; the bare harness would leave it floating.
    crate::app::panel_dock::set_dialogs_dock_by_default(&lv.d.ctx, true);
    lv.key(egui::Key::Questionmark, egui::Modifiers::SHIFT);
    assert!(lv.d.app.wb.shell.shortcuts.open, "? opens the sheet");
    for _ in 0..4 {
        lv.d.frame();
    }
    lv.key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!lv.d.app.wb.shell.shortcuts.open, "one Esc closes it");
}

/// With something typed in the docked sheet, Esc empties the filter first and
/// the next Esc closes it.
#[test]
fn escape_clears_the_filter_then_closes_the_docked_sheet() {
    use crate::app::lesson::verify_cables_tests::Lv;
    use eframe::egui;
    let mut lv = Lv::start("placing-parts");
    crate::app::panel_dock::set_dialogs_dock_by_default(&lv.d.ctx, true);
    lv.key(egui::Key::Questionmark, egui::Modifiers::SHIFT);
    for _ in 0..4 {
        lv.d.frame();
    }
    assert!(lv.d.ctx.egui_wants_keyboard_input(), "the filter is ready");
    lv.d.app.wb.shell.shortcuts.filter = "rotate".to_owned();
    lv.d.frame();
    lv.key(egui::Key::Escape, egui::Modifiers::NONE);
    lv.d.frame();
    assert!(lv.d.app.wb.shell.shortcuts.open);
    assert_eq!(lv.d.app.wb.shell.shortcuts.filter, "");
    lv.key(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!lv.d.app.wb.shell.shortcuts.open);
}

/// A command that does not run yet has its name greyed out, not just a note
/// beside it. No command is in that state today, so the row is made here.
#[test]
fn the_name_of_a_command_that_comes_later_is_greyed() {
    use eframe::egui;
    let row = |unavailable| super::Row {
        command: Some("edit.rotate"),
        label: "Turn the part",
        keys: Vec::new(),
        scope: None,
        unavailable,
        note: None,
    };
    let greyed = |row: &super::Row| {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut update = None;
        for _ in 0..3 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                super::row_ui(ui, row);
            });
            out.textures_delta.clear();
            update = out.platform_output.accesskit_update.or(update);
        }
        update
            .expect("accesskit")
            .nodes
            .iter()
            .find(|(_, n)| n.value() == Some(row.label) || n.label() == Some(row.label))
            .map(|(_, n)| n.is_disabled())
            .expect("the name is drawn")
    };
    assert!(greyed(&row(Some("Comes later"))));
    assert!(!greyed(&row(None)));
}
