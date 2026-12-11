//! Gate 1 window tests: settings parts.

use super::*;

#[test]
fn the_preferences_window_sets_the_auto_connection_mode() {
    use novo_editor::tool::ConnectMode;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert_eq!(
        d.app.canvas.schematic().unwrap().editor.connect_mode(),
        ConnectMode::Ask,
        "proposed by default, never drawn silently"
    );
    assert!(super::super::workbench::app_runs("app.preferences"));
    d.app.run_command(&ctx, "app.preferences", None);
    d.frame();
    assert!(d.app.wb.shell.preferences, "the window opens");
    d.frame();
    d.app.settings.set_connect_mode(ConnectMode::Ask);
    d.frame();
    assert_eq!(
        d.app.canvas.schematic().unwrap().editor.connect_mode(),
        ConnectMode::Ask
    );
    d.app.settings.set_connect_mode(ConnectMode::Never);
    d.frame();
    assert_eq!(
        d.app.canvas.schematic().unwrap().editor.connect_mode(),
        ConnectMode::Never
    );
    frame_at(&mut d, 90.0, vec![key_event(egui::Key::Escape, true)]);
    assert!(!d.app.wb.shell.preferences, "Esc closes it");
}

#[test]
fn the_command_list_and_the_part_search_show_many_rows() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let height = |d: &Drive, id: &str| {
        d.ctx
            .memory(|m| m.area_rect(egui::Id::new(id)))
            .map_or(0.0, |r| r.height())
    };

    // Near the bottom of the window the lists still open with room.
    let low = egui::pos2(400.0, 860.0);
    d.app.wb.field.open(Mode::All, Some(low));
    d.frame();
    d.frame();
    assert!(
        height(&d, "command_field") > 250.0,
        "the command list shows more than a couple of rows, got {}",
        height(&d, "command_field")
    );
    d.app.wb.field.close();
    d.frame();

    d.app.wb.field.open(Mode::Place, Some(low));
    d.frame();
    d.frame();
    assert!(height(&d, "command_field") > 250.0);
}

#[test]
fn the_part_search_opens_with_room_near_the_bottom_of_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let low = egui::pos2(800.0, 880.0);
    frame_at(&mut d, 10.0, vec![egui::Event::PointerMoved(low)]);
    d.app.canvas.schematic().unwrap().open_insert_at(low);
    frame_at(&mut d, 10.1, vec![]);
    frame_at(&mut d, 10.2, vec![]);
    let area = ctx
        .memory(|m| m.area_rect(egui::Id::new("novo-editor-insert")))
        .expect("the search is open");
    assert!(area.height() > 250.0, "got {}", area.height());
    assert!(area.bottom() <= ctx.content_rect().bottom());
}

#[test]
fn the_project_standard_defaults_to_iec_and_shows_in_the_title() {
    use novo_symbols::Pack;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert_eq!(d.app.standard(), Pack::Iec);
    assert_eq!(d.app.standard_suffix(), "");
    assert!(d.doc().project().info().rules.standard.is_empty());

    // The command opens the Project settings window.
    assert!(super::super::workbench::app_runs("project.standard"));
    d.app.run_command(&ctx, "project.standard", None);
    assert!(d.app.wb.project.settings);
    d.frame();

    // Choosing NFPA is saved in the project, shown beside the name, and
    // one undo step takes it back.
    d.app.set_standard(Pack::Nfpa);
    d.frame();
    assert_eq!(d.doc().project().info().rules.standard, "nfpa");
    assert_eq!(d.app.standard(), Pack::Nfpa);
    assert!(
        d.app.window_title.contains("NFPA"),
        "{}",
        d.app.window_title
    );
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(d.app.standard(), Pack::Iec);
    assert!(!d.app.window_title.contains("NFPA"));

    // The opt-in design checks are switches in the same window: each is a
    // project property, one undo step, and off by default.
    assert!(!d.app.project_property_is("tag.rule", "page-column"));
    d.app.set_project_property("tag.rule", "page-column", true);
    d.app
        .set_project_property("structure.list", "complete", true);
    assert!(d.app.project_property_is("tag.rule", "page-column"));
    assert!(d.app.project_property_is("structure.list", "complete"));
    d.app.set_project_property("tag.rule", "page-column", false);
    assert!(!d.app.project_property_is("tag.rule", "page-column"));
    assert!(d.app.project_property_is("structure.list", "complete"));
    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert!(d.app.project_property_is("tag.rule", "page-column"));
    assert!(
        !d.app
            .project_property_is("neutral.rule", "supply-and-external")
    );
    d.app
        .set_project_property("neutral.rule", "supply-and-external", true);
    assert!(
        d.app
            .project_property_is("neutral.rule", "supply-and-external")
    );
}

#[test]
fn the_parts_command_opens_and_closes_the_parts_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    assert!(super::super::workbench::app_runs("parts.browser"));
    d.app.run_command(&ctx, "parts.browser", None);
    d.frame();
    d.frame();
    assert!(d.app.wb.parts_ui.window.is_some(), "the window opens");
    d.app.wb.parts_ui.window = None;
    d.frame();
    assert!(d.app.wb.parts_ui.window.is_none());
}

#[test]
fn the_editor_catalog_follows_the_project_standard_and_the_wheel_hides_missing_twins() {
    use novo_symbols::Pack;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let pack = |d: &mut Drive| {
        d.app
            .canvas
            .schematic()
            .unwrap()
            .editor
            .catalog
            .library()
            .pack()
    };
    assert_eq!(pack(&mut d), Some(Pack::Iec));
    // A wheel item with no twin in the NFPA pack, if the packs still have one.
    let nfpa = novo_symbols::Library::builtin_pack(Pack::Nfpa).unwrap();
    let no_twin = (0..5).find_map(|sector| {
        d.app
            .wheel_items(sector)
            .into_iter()
            // "Custom" opens the configurator and is in every pack.
            .filter(|(k, _)| !k.starts_with('@'))
            .map(|(k, _)| (sector, k))
            .find(|(_, k)| Pack::counterpart(k, Pack::Nfpa).is_none_or(|t| nfpa.get(&t).is_none()))
    });
    d.app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .catalog
        .used("iec/contacts/no");

    // A reordered favourites row survives the switch and the undo.
    let mut order: Vec<String> = d
        .app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .catalog
        .favourites()
        .to_vec();
    order.reverse();
    d.app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .catalog
        .set_favourites(order.clone());

    d.app.set_standard(Pack::Nfpa);
    d.frame();
    assert_eq!(pack(&mut d), Some(Pack::Nfpa));
    // The favourites keep their order in the new pack, and still place.
    let favs = d
        .app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .catalog
        .favourites()
        .to_vec();
    assert!(
        !favs.is_empty() && favs.iter().all(|f| f.starts_with("nfpa/")),
        "{favs:?}"
    );
    let expected: Vec<String> = order
        .iter()
        .map(|f| Pack::counterpart(f, Pack::Nfpa).unwrap())
        .filter(|f| nfpa.get(f).is_some())
        .collect();
    assert_eq!(favs, expected);
    let view = d.app.canvas.schematic().unwrap();
    assert!(
        view.editor.begin_place(&favs[0], None),
        "a favourite places"
    );
    view.editor.leave_tool();
    // A recently used symbol follows to the new pack.
    let catalog = &d.app.canvas.schematic().unwrap().editor.catalog;
    assert_eq!(
        catalog.recent().first().map(String::as_str),
        Some("nfpa/contacts/no")
    );
    // Items without a twin in the pack are hidden; the rest stay.
    if let Some((sector, key)) = no_twin {
        let items = d.app.wheel_items(sector);
        assert!(!items.is_empty());
        assert!(items.iter().all(|(k, _)| *k != key), "{items:?}");
    }

    d.app.run(&ctx, Action::Undo);
    d.frame();
    assert_eq!(pack(&mut d), Some(Pack::Iec));
    let back = d
        .app
        .canvas
        .schematic()
        .unwrap()
        .editor
        .catalog
        .favourites()
        .to_vec();
    assert_eq!(back, order, "the reordered row comes back");
}
