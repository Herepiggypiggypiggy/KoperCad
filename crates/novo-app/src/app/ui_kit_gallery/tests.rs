//! The UI kit gallery opens from the command field and draws every tab in
//! both themes.

use crate::app::gate1_tests::Drive;

#[test]
fn the_command_opens_and_closes_the_gallery() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    assert!(!d.app.wb.shell.ui_kit_gallery.open);
    d.app.wb.queued.push("view.ui_kit_gallery");
    d.frame();
    d.frame();
    assert!(d.app.wb.shell.ui_kit_gallery.open);
    d.app.wb.queued.push("view.ui_kit_gallery");
    d.frame();
    assert!(!d.app.wb.shell.ui_kit_gallery.open);
}

#[test]
fn the_command_runs_in_the_app() {
    assert!(crate::app::workbench::app_runs("view.ui_kit_gallery"));
}

#[test]
fn every_tab_draws_in_both_themes() {
    for dark in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        novo_theme::set_dark(dark);
        d.app.wb.queued.push("view.ui_kit_gallery");
        d.frame();
        for tab in 0..4 {
            d.app.wb.shell.ui_kit_gallery.set_tab(tab);
            d.frame();
            d.frame();
            assert!(d.app.wb.shell.ui_kit_gallery.open, "dark {dark}, tab {tab}");
        }
    }
    novo_theme::set_dark(true);
}
