//! The macro browser: reached by command, starter set on first open,
//! search, rename, trash and restore, import and export.

use novo_parts::MacroLibrary;

use crate::app::gate1_tests::Drive;
use crate::app::macros::browser::MacroBrowser;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.wb.macro_windows.browser =
        MacroBrowser::with_library(MacroLibrary::new(dir.path().join("Macros"), "user"));
    (dir, d)
}

/// The starters and the standard circuits, as many macros as a fresh library has.
fn total() -> usize {
    novo_parts::starter_macros().len() + novo_parts::circuit_library().unwrap().len()
}

#[test]
fn the_command_opens_the_browser_without_a_project_and_installs_the_starters() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("macro.browser"));
    assert!(crate::app::workbench::app_runs("macro.import"));
    assert!(novo_workflow::commands::get("macro.browser").is_some());
    assert!(d.app.document().is_none());
    d.app.run_command(&ctx, "macro.browser", None);
    assert!(d.app.wb.macro_windows.browser.open);
    d.frame();
    assert_eq!(d.app.wb.macro_windows.browser.entries().len(), total());
    // Opening again does not bring back one the user deleted.
    d.app.wb.macro_windows.browser.selected = Some("Starter/E-stop chain.kcmacro".into());
    d.app.wb.macro_windows.browser.trash_selected();
    d.app.run_command(&ctx, "macro.browser", None);
    d.frame();
    assert_eq!(d.app.wb.macro_windows.browser.entries().len(), total() - 1);
}

#[test]
fn search_rename_trash_restore_export_and_import() {
    let (dir, mut d) = drive();
    let b = &mut d.app.wb.macro_windows.browser;
    b.show();
    b.query = "star-delta".into();
    assert_eq!(b.entries().len(), 1);
    b.query.clear();

    b.selected = Some("Starter/Power supply 24 V.kcmacro".into());
    b.rename_selected("Supply 24 V");
    assert_eq!(b.selected.as_deref(), Some("Starter/Supply 24 V.kcmacro"));
    b.move_selected("");
    assert_eq!(b.selected.as_deref(), Some("Supply 24 V.kcmacro"));

    let out = dir.path().join("share").join("supply.kcmacro");
    b.export_selected(&out);
    assert!(out.exists(), "{}", b.status);

    b.trash_selected();
    assert_eq!(b.entries().len(), total() - 1);
    assert!(b.selected.is_none());
    b.restore(".trash/Supply 24 V.kcmacro");
    assert_eq!(b.entries().len(), total());

    // Importing the exported file keeps both: the name is taken.
    b.import(&out);
    assert_eq!(b.entries().len(), total() + 1, "{}", b.status);
    assert!(b.status.contains("Imported 1"));
}

#[test]
fn the_window_draws_with_a_selection() {
    let (_dir, mut d) = drive();
    d.app.wb.macro_windows.browser.show();
    d.app.wb.macro_windows.browser.selected = Some("Starter/Star-delta starter.kcmacro".into());
    d.frame();
    d.frame();
}

#[test]
fn the_place_button_opens_the_place_window_with_the_macro_name() {
    let (_dir, mut d) = drive();
    d.app.open_macro_place(Some("Motor starter DOL"));
    assert!(d.app.wb.macro_windows.place.open);
}

/// The Draw and File menus no longer list the macro rows: the Macros window
/// has a button for each (`homes::PANEL_BUTTONS`), the Place tool of the rail
/// opens Place macro and the right-click menu has Save as macro. Each row is
/// still found with Ctrl+K and falls back to the Macros row for a lesson.
#[test]
fn the_macros_window_carries_import_export_pack_and_edit_parameters() {
    let src = include_str!("../browser.rs");
    for (id, button) in [
        ("macro.import", "\"Import...\""),
        ("macro.export_pack", "\"Export pack...\""),
        ("macro.edit", "\"Edit parameters...\""),
    ] {
        assert!(src.contains(button), "{button} is not drawn");
        assert_eq!(
            novo_workflow::homes::panel_of(id),
            Some("Macros window"),
            "{id}"
        );
        assert!(crate::app::workbench::app_runs(id), "{id}");
        assert!(novo_workflow::menus::place(novo_workflow::commands::get(id).unwrap()).is_none());
    }
    assert!(novo_workflow::menus::MOVED.contains(&"macro.place"));
    assert_eq!(
        crate::app::learn::labels::anchor_fallback("macros.window").as_deref(),
        Some("cmd.macro.browser")
    );
}

#[test]
fn unreadable_and_newer_macros_get_an_error_row_not_silence() {
    let (dir, mut d) = drive();
    let root = dir.path().join("Macros");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Broken.kcmacro"), "{bad").unwrap();
    std::fs::write(
        root.join("Future.kcmacro"),
        r#"{"format":"kopercad-macro","version":99}"#,
    )
    .unwrap();
    let b = &mut d.app.wb.macro_windows.browser;
    let rows = b.problem_rows();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(
        rows.iter()
            .any(|r| r.starts_with("Broken.kcmacro: not a macro file"))
    );
    assert!(
        rows.iter()
            .any(|r| r.starts_with("Future.kcmacro: made by a newer KoperCAD"))
    );
    // A search shows only what matches.
    b.query = "star".into();
    assert!(b.problem_rows().is_empty());
}

#[test]
fn a_hidden_file_name_is_refused_with_its_reason_when_renaming() {
    let (_dir, mut d) = drive();
    let b = &mut d.app.wb.macro_windows.browser;
    b.show();
    b.selected = Some("Starter/Power supply 24 V.kcmacro".into());
    b.rename_selected("../../evil");
    assert!(b.status.contains("start with a dot"), "{}", b.status);
    assert_eq!(
        b.selected.as_deref(),
        Some("Starter/Power supply 24 V.kcmacro")
    );
}

#[test]
fn a_company_macro_is_read_only_and_copying_makes_an_editable_one() {
    let (dir, mut d) = drive();
    let company = dir.path().join("Company");
    let lib = MacroLibrary::new(&company, "company");
    lib.install_standard().unwrap();
    let b = &mut d.app.wb.macro_windows.browser;
    b.set_company_folder(Some(&company));
    b.show_company(true);
    assert!(b.company);
    b.selected = Some("Starter/E-stop chain.kcmacro".into());
    b.rename_selected("Renamed");
    b.move_selected("");
    b.trash_selected();
    assert!(company.join("Starter/E-stop chain.kcmacro").exists());
    assert!(b.status.contains("read-only"), "{}", b.status);
    b.selected = Some("Starter/E-stop chain.kcmacro".into());
    b.copy_selected_to_user();
    assert_eq!(b.status, "Copied to your macros");
    b.show_company(false);
    b.selected = Some("Starter/E-stop chain.kcmacro".into());
    b.rename_selected("Mine");
    assert!(!b.status.contains("read-only"), "{}", b.status);
}

#[test]
fn a_placed_macro_whose_library_file_is_gone_is_reported() {
    use novo_core::BlockSource;
    let dir = tempfile::tempdir().unwrap();
    let lib = MacroLibrary::new(dir.path().join("Macros"), "user");
    lib.install_standard().unwrap();
    let source = BlockSource {
        library: "user/Gone/Missing.kcmacro".into(),
        version: 1,
    };
    let kept = BlockSource {
        library: "user/Starter/E-stop chain.kcmacro".into(),
        version: 1,
    };
    let miss = novo_parts::macro_missing(&lib, [("Missing", &source), ("Kept", &kept)]);
    assert_eq!(
        miss,
        vec![("Missing".to_string(), "Gone/Missing.kcmacro".to_string())]
    );
}
