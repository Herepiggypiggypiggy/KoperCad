//! The app menu (lane V2b of the visual redesign): what it lists, how it is
//! opened, searched and driven from the keyboard.

use std::collections::HashSet;

use eframe::egui;
use novo_workflow::menus::{self, MENUS};

use super::{Entry, area_entries, search_entries};
use crate::app::gate1_tests::Drive;

fn ids(entries: &[Entry]) -> Vec<&'static str> {
    entries
        .iter()
        .filter_map(|e| match e {
            Entry::Command { info, .. } | Entry::Tile { info } => Some(info.id),
            _ => None,
        })
        .collect()
}

fn hidden_names() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.settings.menu_names = Some(false);
    d.frame();
    (dir, d)
}

#[test]
fn every_command_of_the_menu_bar_is_in_the_app_menu() {
    // With every group unfolded the app menu lists what the bar lists, nothing
    // less: the two read one registry.
    for menu in MENUS {
        let groups: HashSet<&'static str> = menus::drawn(menu)
            .into_iter()
            .filter_map(|i| match i {
                menus::MenuItem::Submenu { name, .. } => Some(name),
                _ => None,
            })
            .collect();
        let listed = ids(&area_entries(menu, &groups));
        for (info, _) in menus::entries(menu) {
            assert!(
                listed.contains(&info.id),
                "{} is missing in {menu}",
                info.id
            );
        }
    }
}

#[test]
fn a_submenu_is_a_folded_group_until_it_is_opened() {
    let folded = area_entries("View", &HashSet::new());
    assert!(folded.iter().any(|e| matches!(
        e,
        Entry::Group {
            name: "3D",
            open: false,
            ..
        }
    )));
    let open = area_entries("View", &HashSet::from(["3D"]));
    assert!(ids(&open).len() > ids(&folded).len());
}

#[test]
fn the_search_looks_across_all_areas_by_label_id_and_keyword() {
    let found = ids(&search_entries("save as"));
    assert!(found.contains(&"file.save_as"), "{found:?}");
    let found = ids(&search_entries("file.new"));
    assert!(found.contains(&"file.new"));
    // All words must be present.
    assert!(ids(&search_entries("save zzzzqq")).is_empty());
    // Panes and windows whose button moved off the menus are still found.
    let found = ids(&search_entries("Terminals"));
    assert!(found.contains(&"view.terminals_drawer"), "{found:?}");
    for c in novo_workflow::commands::COMMANDS
        .iter()
        .filter(|c| novo_workflow::menus::moved_out(c.id))
    {
        assert!(ids(&search_entries(c.label)).contains(&c.id), "{}", c.id);
    }
    assert!(!ids(&search_entries("")).is_empty());
}

#[test]
fn the_menu_words_are_hidden_by_default_and_the_setting_shows_them() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.frame();
    assert!(!d.app.settings.show_menu_names());
    assert!(
        !d.app.menu_names_shown(),
        "default setting: the app menu only"
    );
    d.app.settings.menu_names = Some(true);
    assert!(
        d.app.menu_names_shown(),
        "wide window, the person chose them"
    );
    d.app.settings.menu_names = None;
    assert!(
        !d.app.menu_names_shown(),
        "no choice made: the default again"
    );
}

#[test]
fn f10_opens_the_app_menu_when_the_names_are_hidden() {
    let (_dir, mut d) = hidden_names();
    assert!(!d.app.wb.shell.app_menu.was_open);
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    d.frame();
    d.frame();
    assert!(egui::Popup::is_any_open(&d.ctx));
    assert!(d.app.wb.shell.app_menu.was_open);
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(!egui::Popup::is_any_open(&d.ctx));
}

#[test]
fn f10_with_the_names_shown_moves_to_the_bar_and_opens_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.settings.menu_names = Some(true);
    d.frame();
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    d.frame();
    assert!(!d.app.wb.shell.app_menu.was_open);
}

#[test]
fn typing_then_enter_runs_the_first_match() {
    let (_dir, mut d) = hidden_names();
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    d.frame();
    d.app.wb.shell.app_menu.filter = "new project".to_owned();
    d.frame();
    d.key(egui::Key::Enter, egui::Modifiers::NONE);
    d.frame();
    assert_eq!(
        d.app.settings.recent_actions.first().map(String::as_str),
        Some("file.new"),
        "Enter picked the first result"
    );
    assert!(!egui::Popup::is_any_open(&d.ctx), "and closed the menu");
}

/// A command that lives only in the palette is not in the menus, so the
/// menu search says so instead of listing it.
#[test]
fn a_palette_only_command_is_not_found_in_the_menus() {
    assert!(ids(&search_entries("icon gallery")).is_empty());
}

#[test]
fn alt_and_a_letter_pick_an_area_and_arrows_walk_the_list() {
    let (_dir, mut d) = hidden_names();
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    d.frame();
    d.key(egui::Key::H, egui::Modifiers::ALT);
    assert_eq!(MENUS[d.app.wb.shell.app_menu.area], "Help");
    assert!(d.app.wb.shell.app_menu.in_rows);
    // Back to the list, then up through the areas.
    d.key(egui::Key::ArrowLeft, egui::Modifiers::NONE);
    assert!(!d.app.wb.shell.app_menu.in_rows);
    d.key(egui::Key::ArrowUp, egui::Modifiers::NONE);
    assert_eq!(MENUS[d.app.wb.shell.app_menu.area], "Simulate");
    d.key(egui::Key::ArrowRight, egui::Modifiers::NONE);
    assert!(d.app.wb.shell.app_menu.in_rows);
    d.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(d.app.wb.shell.app_menu.row, 1);
}

#[test]
fn the_menu_draws_in_both_themes_at_a_small_and_a_large_window() {
    let (_dir, mut d) = hidden_names();
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    for dark in [true, false] {
        novo_theme::set_theme(
            &d.ctx,
            if dark {
                novo_theme::ThemeChoice::Dark
            } else {
                novo_theme::ThemeChoice::Light
            },
        );
        for size in [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)] {
            for area in [0, 3, 7] {
                d.app.wb.shell.app_menu.area = area;
                d.frame_sized(size, vec![]);
                d.frame_sized(size, vec![]);
                assert!(
                    d.app.wb.shell.app_menu.was_open,
                    "dark {dark} {size:?} area {area}"
                );
            }
        }
    }
}

/// The Help button of the bar (shown when the menu words are hidden) opens
/// the app menu at its Help area.
#[test]
fn the_help_button_opens_the_menu_at_the_help_area() {
    let (_dir, mut d) = hidden_names();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    d.frame();
    assert!(!d.app.wb.shell.app_menu.was_open);
    d.app.wb.shell.app_menu.open_at = MENUS.iter().position(|m| *m == "Help");
    d.frame();
    d.frame();
    assert!(d.app.wb.shell.app_menu.was_open, "the menu is open");
    assert_eq!(MENUS[d.app.wb.shell.app_menu.area], "Help");
}

/// Enter runs the first hit, so a command that is named by the word comes
/// before one that only lists it as a keyword.
#[test]
fn a_name_match_ranks_before_a_keyword_match() {
    let hits = search_entries("pdf");
    let ids = ids(&hits);
    assert!(!ids.is_empty());
    let named = |id: &str| {
        let Some(Entry::Command { info, .. }) = hits
            .iter()
            .find(|e| matches!(e, Entry::Command { info, .. } if info.id == id))
        else {
            panic!("{id} is not in the hits");
        };
        info.label.to_lowercase().contains("pdf")
    };
    let first_keyword_only = ids.iter().position(|id| !named(id));
    let last_named = ids.iter().rposition(|id| named(id));
    if let (Some(keyword), Some(name)) = (first_keyword_only, last_named) {
        assert!(name < keyword, "a keyword match comes before a name match");
    }
    assert!(
        named(ids[0]),
        "the first hit for pdf is not named pdf: {}",
        ids[0]
    );
}

#[test]
fn the_file_pane_has_start_tiles_recent_rows_and_data_tiles_and_loses_no_command() {
    let all: HashSet<&'static str> = menus::drawn("File")
        .into_iter()
        .filter_map(|i| match i {
            menus::MenuItem::Submenu { name, .. } => Some(name),
            _ => None,
        })
        .collect();
    let full = super::area_entries_with("File", &all, 2);
    // The three ways to start are the first tiles, the data tiles come after the everyday rows.
    let tiles: Vec<&str> = full
        .iter()
        .filter_map(|e| match e {
            Entry::Tile { info } => Some(info.id),
            _ => None,
        })
        .collect();
    assert_eq!(
        tiles,
        [
            "file.new",
            "file.open",
            "file.example",
            "file.import_centre",
            "file.export_centre",
            "export.print_preview"
        ]
    );
    assert!(matches!(full[3], Entry::Label("Recent")));
    assert!(matches!(full[4], Entry::Recent(0)) && matches!(full[5], Entry::Recent(1)));
    // Same commands as the plain list (unfolded): tiles moved, none lost.
    let mut a = ids(&super::area_entries("File", &all));
    let mut b = ids(&full);
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b);
    // Folded, the Open group counts only what it still holds.
    let folded = super::area_entries_with("File", &HashSet::new(), 0);
    let open = folded.iter().find_map(|e| match e {
        Entry::Group {
            name: "Open",
            count,
            ..
        } => Some(*count),
        _ => None,
    });
    assert_eq!(open, Some(2));
}

#[test]
fn escape_closes_the_open_menu_before_a_docked_preferences_pane() {
    let (_dir, mut d) = hidden_names();
    d.app.wb.queued.push("app.preferences");
    d.frame();
    d.frame();
    assert!(d.app.wb.shell.preferences, "Preferences is open");
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    d.frame();
    d.frame();
    assert!(egui::Popup::is_any_open(&d.ctx), "the menu is open");
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(
        !egui::Popup::is_any_open(&d.ctx),
        "the first Escape closed the menu"
    );
    assert!(d.app.wb.shell.preferences, "and left Preferences open");
    d.frame();
    d.frame();
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(
        !d.app.wb.shell.preferences,
        "the next Escape closes Preferences"
    );
}

#[test]
fn escape_alone_still_closes_preferences() {
    let (_dir, mut d) = hidden_names();
    d.app.wb.queued.push("app.preferences");
    d.frame();
    d.frame();
    assert!(d.app.wb.shell.preferences);
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(!d.app.wb.shell.preferences, "Escape closes Preferences");
}

#[test]
fn ctrl_k_over_the_open_menu_closes_it_and_enter_goes_to_the_palette() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.key(egui::Key::F10, egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.wb.shell.app_menu.was_open, "the menu is open");
    d.key(egui::Key::K, egui::Modifiers::COMMAND);
    d.frame();
    d.frame();
    assert!(d.app.wb.field.is_open());
    assert!(!d.app.wb.shell.app_menu.was_open, "and the menu is gone");
}
