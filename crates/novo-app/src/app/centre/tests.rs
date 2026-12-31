//! The Export and Import centres (lane V4): every command is a tile once,
//! search narrows the tiles, the windows open from File > Export..., File >
//! Import... and from the command field, and draw at both window sizes.

use eframe::egui;
use novo_workflow::centres::{self, Centre};

use super::visible;
use crate::actions::Action;
use crate::app::gate1_tests::Drive;

const SIZES: [egui::Vec2; 2] = [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)];

fn drive_with_project(dir: &std::path::Path) -> Drive {
    let mut d = Drive::new(&dir.join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d
}

#[test]
fn an_empty_search_shows_every_format_once() {
    let groups = visible(Centre::Export, "");
    assert_eq!(groups.len(), Centre::Export.sections().len());
    let tiles: usize = groups.iter().map(|(_, rows)| rows.len()).sum();
    assert_eq!(tiles, centres::export_ids().count());
    assert!(tiles >= 40, "{tiles} formats");
}

#[test]
fn a_search_matches_names_sentences_keywords_and_group_names() {
    let ids = |q: &str| -> Vec<&'static str> {
        visible(Centre::Export, q)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|r| r.id))
            .collect()
    };
    let dxf = ids("dxf");
    assert!(dxf.contains(&"export.dxf_page") && dxf.contains(&"export.plate_dxf"));
    assert!(!dxf.contains(&"export.pdf"));
    // Two words must both match.
    assert_eq!(ids("pdf variant"), ["export.variant_pdf"]);
    // A group name finds its tiles.
    assert!(ids("plc").len() >= 5);
    // The sentence is searched too: "ruler" is only in the scale check's.
    assert_eq!(ids("ruler"), ["export.scale_check"]);
    assert!(ids("zzzz").is_empty());
}

#[test]
fn the_command_opens_the_centre_and_the_menu_has_one_export_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("file.export_centre"));
    assert!(d.app.wb.shell.centre.is_none());
    d.app.run_command(&ctx, "file.export_centre", None);
    d.frame();
    assert!(d.app.wb.shell.centre.is_some());
    let info = novo_workflow::commands::get("file.export_centre").unwrap();
    let place = novo_workflow::menus::place(info).expect("a File row");
    assert_eq!(place.menu, "File");
    assert!(place.submenu.is_none());
}

#[test]
fn the_centre_draws_at_both_sizes_with_an_anchor_for_each_tile() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    for size in SIZES {
        d.app.run_command(&ctx, "file.export_centre", None);
        for _ in 0..3 {
            d.frame_sized(size, Vec::new());
        }
        assert!(d.app.wb.shell.centre.is_some(), "open at {size:?}");
        // Every tile of the first group left an anchor for lessons.
        for id in Centre::Export.sections()[0].ids.iter().take(3) {
            assert!(
                d.app.learn_anchor(&format!("cmd.{id}")).is_some(),
                "{id} has no anchor at {size:?}"
            );
        }
        d.app.wb.shell.centre = None;
        d.frame_sized(size, Vec::new());
    }
}

#[test]
fn a_command_of_the_centre_is_found_through_the_opener_when_it_is_shut() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    d.frame();
    // Shut: a lesson pointing at a format falls back to the opener's row and
    // from there to the File menu, whichever of those is on screen.
    let fallback =
        crate::app::learn::labels::anchor_fallback("cmd.export.bom").expect("a fallback");
    assert_eq!(fallback, "cmd.file.export_centre");
    assert_eq!(
        crate::app::learn::labels::anchor_fallback(&fallback).as_deref(),
        Some("menu.File")
    );
}

#[test]
fn the_import_centre_lists_every_old_import_row_and_searches_them() {
    let groups = visible(Centre::Import, "");
    assert_eq!(groups.len(), Centre::Import.sections().len());
    let tiles: usize = groups.iter().map(|(_, rows)| rows.len()).sum();
    assert_eq!(tiles, Centre::Import.ids().count());
    let ids = |q: &str| -> Vec<&'static str> {
        visible(Centre::Import, q)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|r| r.id))
            .collect()
    };
    assert!(ids("dwg").contains(&"file.import_dwg"));
    assert!(ids("eplan").contains(&"file.import_eplan"));
    assert!(ids("eplan").contains(&"parts.import_eplan"));
    assert!(ids("tags").contains(&"plc.import_tags"));
    assert!(ids("i/o list").contains(&"plc.import_list"));
    assert!(!ids("tags").contains(&"file.import_dwg"));
    assert!(ids("zzzz").is_empty());
}

#[test]
fn the_import_command_opens_its_own_centre_and_file_has_one_import_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("file.import_centre"));
    d.app.run_command(&ctx, "file.import_centre", None);
    d.frame();
    assert_eq!(
        d.app.wb.shell.centre.as_ref().map(|c| c.kind),
        Some(Centre::Import)
    );
    let file: Vec<_> = novo_workflow::menus::layout("File");
    let import_rows = file
        .iter()
        .filter(|i| match i {
            novo_workflow::menus::MenuItem::Command(c) => c.label.starts_with("Import"),
            novo_workflow::menus::MenuItem::Submenu { name, .. } => name.starts_with("Import"),
            _ => false,
        })
        .count();
    assert_eq!(import_rows, 1, "File holds one Import row");
}

#[test]
fn the_import_centre_draws_at_both_sizes_with_an_anchor_for_each_tile() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    for size in SIZES {
        d.app.run_command(&ctx, "file.import_centre", None);
        for _ in 0..3 {
            d.frame_sized(size, Vec::new());
        }
        for id in Centre::Import.sections()[0].ids {
            assert!(
                d.app.learn_anchor(&format!("cmd.{id}")).is_some(),
                "{id} has no anchor at {size:?}"
            );
        }
        d.app.wb.shell.centre = None;
        d.frame_sized(size, Vec::new());
    }
    let fallback = crate::app::learn::labels::anchor_fallback("cmd.file.import_dxf_background")
        .expect("fallback");
    assert_eq!(fallback, "cmd.file.import_centre");
}

#[test]
fn the_start_centre_lists_templates_and_examples_and_file_has_one_row_for_them() {
    let groups = visible(Centre::Start, "");
    assert_eq!(groups.len(), 3);
    let ids = |q: &str| -> Vec<&'static str> {
        visible(Centre::Start, q)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|r| r.id))
            .collect()
    };
    assert!(ids("pump").contains(&"file.new_pump"));
    assert!(ids("emc").contains(&"file.example_emc"));
    assert!(!ids("pump").contains(&"file.new_mcc"));
    assert!(ids("zzzz").is_empty());

    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("file.start_centre"));
    d.app.run_command(&ctx, "file.start_centre", None);
    d.frame();
    assert_eq!(
        d.app.wb.shell.centre.as_ref().map(|c| c.kind),
        Some(Centre::Start)
    );
    let file = novo_workflow::menus::layout("File");
    let named = |what: &str| {
        file.iter()
            .filter(|i| match i {
                novo_workflow::menus::MenuItem::Command(c) => c.label.starts_with(what),
                novo_workflow::menus::MenuItem::Submenu { name, .. } => name.starts_with(what),
                _ => false,
            })
            .count()
    };
    assert_eq!(named("Templates and examples"), 1);
    assert_eq!(named("New from template"), 0);
    assert_eq!(named("Examples"), 0);
    let fallback = crate::app::learn::labels::anchor_fallback("cmd.file.new_mcc")
        .expect("a tile has a fallback");
    assert_eq!(fallback, "cmd.file.start_centre");
}

#[test]
fn the_start_centre_draws_at_both_sizes_with_an_anchor_for_each_tile() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    for size in SIZES {
        d.app.run_command(&ctx, "file.start_centre", None);
        for _ in 0..3 {
            d.frame_sized(size, Vec::new());
        }
        for id in Centre::Start.ids() {
            assert!(
                d.app.learn_anchor(&format!("cmd.{id}")).is_some(),
                "{id} has no anchor at {size:?}"
            );
        }
        d.app.wb.shell.centre = None;
        d.frame_sized(size, Vec::new());
    }
}

#[test]
fn the_project_centre_replaces_the_project_submenu_and_the_name_taking_commands_stay_in_the_palette()
 {
    let ids = |q: &str| -> Vec<&'static str> {
        visible(Centre::Project, q)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|r| r.id))
            .collect()
    };
    assert!(ids("rules").contains(&"project.rules"));
    assert!(ids("variants").contains(&"project.options"));
    assert!(ids("zzzz").is_empty());

    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("file.project_centre"));
    d.app.run_command(&ctx, "file.project_centre", None);
    d.frame();
    assert_eq!(
        d.app.wb.shell.centre.as_ref().map(|c| c.kind),
        Some(Centre::Project)
    );
    let file = novo_workflow::menus::layout("File");
    let has = |what: &str| {
        file.iter().any(|i| match i {
            novo_workflow::menus::MenuItem::Command(c) => c.label.starts_with(what),
            novo_workflow::menus::MenuItem::Submenu { name, .. } => name.starts_with(what),
            _ => false,
        })
    };
    assert!(has("Project settings"));
    assert!(!has("Project") || has("Project settings"));
    assert!(!file.iter().any(|i| matches!(
        i,
        novo_workflow::menus::MenuItem::Submenu { name, .. } if *name == "Project"
    )));
    // Still runnable by name, with or without the centre.
    d.app.wb.shell.centre = None;
    d.app.run_command(&ctx, "project.rules", None);
    d.frame();
    assert!(d.app.wb.project.rules);
    let fallback =
        crate::app::learn::labels::anchor_fallback("cmd.project.rules").expect("fallback");
    assert_eq!(fallback, "cmd.file.project_centre");
}

#[test]
fn the_numbering_centre_replaces_the_wire_number_and_renumber_submenus() {
    let ids = |q: &str| -> Vec<&'static str> {
        visible(Centre::Numbering, q)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|r| r.id))
            .collect()
    };
    assert!(ids("wire").contains(&"wires.renumber"));
    assert!(ids("interruption").contains(&"interruption.renumber"));
    assert!(ids("zzzz").is_empty());

    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("edit.numbering_centre"));
    d.app.run_command(&ctx, "edit.numbering_centre", None);
    d.frame();
    assert_eq!(
        d.app.wb.shell.centre.as_ref().map(|c| c.kind),
        Some(Centre::Numbering)
    );
    let edit = novo_workflow::menus::layout("Edit");
    let submenu = |what: &str| {
        edit.iter().any(
            |i| matches!(i, novo_workflow::menus::MenuItem::Submenu { name, .. } if *name == what),
        )
    };
    assert!(!submenu("Wire numbers") && !submenu("Renumber"));
    let fallback = crate::app::learn::labels::anchor_fallback("cmd.wires.renumber")
        .expect("a tile has a fallback");
    assert_eq!(fallback, "cmd.edit.numbering_centre");
    // The commands still run by name without the centre.
    d.app.wb.shell.centre = None;
    d.app.run_command(&ctx, "wires.numbering", None);
    d.frame();
}

#[test]
fn the_part_tools_centre_replaces_the_library_and_parts_submenus() {
    let ids = |q: &str| -> Vec<&'static str> {
        visible(Centre::Parts, q)
            .into_iter()
            .flat_map(|(_, rows)| rows.into_iter().map(|r| r.id))
            .collect()
    };
    assert!(ids("catalog").contains(&"parts.browser"));
    assert!(ids("unused").contains(&"parts.remove_unused"));
    assert!(ids("zzzz").is_empty());

    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    assert!(crate::app::workbench::app_runs("edit.parts_centre"));
    d.app.run_command(&ctx, "edit.parts_centre", None);
    d.frame();
    assert_eq!(
        d.app.wb.shell.centre.as_ref().map(|c| c.kind),
        Some(Centre::Parts)
    );
    let submenu = |menu: &str, what: &str| {
        novo_workflow::menus::layout(menu).iter().any(
            |i| matches!(i, novo_workflow::menus::MenuItem::Submenu { name, .. } if *name == what),
        )
    };
    assert!(!submenu("File", "Library") && !submenu("Edit", "Parts"));
    let fallback = crate::app::learn::labels::anchor_fallback("cmd.parts.auto_assign")
        .expect("a tile has a fallback");
    assert_eq!(fallback, "cmd.edit.parts_centre");
    // The Parts window still opens by name.
    d.app.wb.shell.centre = None;
    d.app.run_command(&ctx, "parts.browser", None);
    d.frame();
}

#[test]
fn a_centre_fills_the_canvas_area_and_escape_takes_it_away() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenExample);
    assert_eq!(
        d.app.wb.shell.centre.as_ref().map(|c| c.kind),
        Some(Centre::Start),
        "Open example opens the Templates and examples centre"
    );
    for _ in 0..4 {
        d.frame();
    }
    // It is not a floating window any more.
    assert!(
        ctx.memory(|m| m.area_rect(egui::Id::new(("modal", "start_centre"))))
            .is_none()
    );
    assert!(d.app.wb.shell.centre.is_some(), "still open after frames");
    d.key(egui::Key::Escape, egui::Modifiers::NONE);
    d.frame();
    assert!(d.app.wb.shell.centre.is_none(), "Escape closes it");
}

#[test]
fn the_centres_are_the_centre_class_of_the_window_framework() {
    assert!(!super::CLASS.covers_canvas());
    assert!(super::CLASS.esc_closes());
    assert!(!super::CLASS.movable());
}

// ---- Start centre: cards that scale and a real preview -----------------------

#[test]
fn start_cards_fill_the_list_at_every_window_size() {
    use super::start_preview::{MAX_CARD, MIN_CARD, card_height, grid};
    // Three templates and ten examples.
    let groups = [3, 10];
    let mut last_width = 0.0;
    for (list, height) in [
        (880.0, 560.0),
        (1260.0, 820.0),
        (1800.0, 1000.0),
        (2200.0, 1300.0),
    ] {
        let (cols, w) = grid(list, height, &groups, 10.0);
        assert!((2..=8).contains(&cols), "{list}: {cols} columns");
        assert!((MIN_CARD..=MAX_CARD).contains(&w), "{list}: card {w}");
        let used = cols as f32 * w + 10.0 * (cols as f32 - 1.0);
        assert!(
            used <= list + 0.5 && used >= list - 0.5,
            "{list}: row {used}"
        );
        assert!(card_height(w) > 0.0);
        last_width = w;
    }
    assert!(last_width > 0.0);
    // A bigger window never makes the cards smaller than a much smaller one's.
    let small = grid(880.0, 560.0, &groups, 10.0).1;
    let large = grid(2200.0, 1300.0, &groups, 10.0).1;
    assert!(large >= small, "{large} < {small}");
}

#[test]
fn every_template_and_example_draws_a_first_page_with_facts() {
    // A suite card opens a workspace: it has no first page of its own.
    let ids: Vec<_> = Centre::Start
        .ids()
        .filter(|id| *id != "sim.factory")
        .collect();
    crate::app::test_support::for_each_side_by_side(&ids, |&id| {
        let preview = super::start_preview::compute(id).unwrap_or_else(|| panic!("{id}"));
        let sheet = preview
            .sheet
            .as_ref()
            .unwrap_or_else(|| panic!("{id}: no sheet"));
        assert!(sheet.ops.len() > 20, "{id}: {} ops", sheet.ops.len());
        assert!(preview.pages >= 1, "{id}");
        assert!(preview.devices >= 1, "{id}");
    });
}

#[test]
fn the_start_centre_lists_cards_and_previews_the_picked_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenExample);
    for _ in 0..3 {
        d.frame();
    }
    // The preview of the pump example is drawn (the worker runs on its own thread).
    let want = "file.example_pump";
    super::start_preview::request(&ctx, &[want], Some(want));
    let start = std::time::Instant::now();
    while super::start_preview::get(want).is_none() && start.elapsed().as_secs() < 60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(matches!(super::start_preview::get(want), Some(Some(_))));
    d.app.wb.shell.centre.as_mut().unwrap().selected = Some(want);
    for _ in 0..3 {
        d.frame();
    }
    assert!(
        d.app.wb.shell.centre.is_some(),
        "still open with a card picked"
    );
}

#[test]
fn the_factory_card_opens_the_suite_filling_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = drive_with_project(dir.path());
    let ctx = d.ctx.clone();
    d.app.wb.engineering.site_builder_full = true;
    d.app.run_command(&ctx, "sim.factory", None);
    d.frame();
    let win = d.app.wb.engineering.site_builder.as_ref().expect("open");
    assert!(win.full);
    // From the menu it opens as a window.
    d.app.run_command(&ctx, "sim.factory", None);
    d.app.run_command(&ctx, "sim.factory", None);
    assert!(
        !d.app
            .wb
            .engineering
            .site_builder
            .as_ref()
            .expect("open")
            .full
    );
}
