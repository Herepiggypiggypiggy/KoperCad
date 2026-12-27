//! The add-on manager through the whole window, headless: the command opens a window that fits
//! the screen at both sizes, an installed add-on adds its rows to the command search and takes
//! them away when turned off, and a refused file shows why.

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_workflow::palette::{Mode, Target};

use crate::app::gate1_tests::Drive;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/addons")
        .join(name)
}

fn drive() -> (Drive, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.init_addons_at(dir.path().join("addons"));
    (d, dir)
}

fn rows(d: &mut Drive, query: &str) -> Vec<novo_workflow::palette::Row> {
    d.app.wb.field.open(Mode::All, None);
    d.app.wb.field.type_text(query);
    let rows = d.app.with_field(|field, sources| field.rows(sources));
    d.app.wb.field.close();
    rows
}

#[test]
fn nothing_is_installed_at_first_and_the_command_opens_the_manager() {
    let (mut d, _dir) = drive();
    assert!(!d.app.addon_enabled("demo-tools"));
    assert!(d.app.wb.addons.ext.commands.is_empty());
    let found = rows(&mut d, "add-ons");
    assert!(
        found
            .iter()
            .any(|r| r.target == Target::Command("addons.manage")),
        "Ctrl+K finds Add-ons"
    );
    let ctx = d.ctx.clone();
    assert!(d.app.type_command(&ctx, Mode::All, "add-ons"));
    d.frame();
    assert!(d.app.wb.addons.manager.is_some());
}

#[test]
fn the_manager_fits_the_screen_at_both_sizes() {
    for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        let (mut d, _dir) = drive();
        d.app.open_addons();
        d.frame_sized(egui::vec2(w, h), Vec::new());
        d.frame_sized(egui::vec2(w, h), Vec::new());
        let rect = d
            .ctx
            .memory(|m| m.area_rect(crate::app::panel::id("addons")))
            .expect("the manager is on screen");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        assert!(screen.contains_rect(rect), "{rect:?} inside {screen:?}");
        assert!(rect.width() >= 600.0 && rect.height() >= 400.0, "{rect:?}");
    }
}

#[test]
fn installing_adds_rows_and_turning_off_takes_them_away() {
    let (mut d, dir) = drive();
    d.app.begin_install(fixture("demo-tools-0.1.0.kcaddon"));
    d.frame();
    let prompt = d
        .app
        .wb
        .addons
        .manager
        .as_ref()
        .and_then(|m| m.prompt.as_ref());
    assert!(prompt.is_some(), "the install prompt is shown");
    assert!(prompt.unwrap().inspection.needs_trust_tick());
    // an unsigned file needs the tick: the store itself refuses without it
    let store = d.app.wb.addons.store.clone().unwrap();
    assert!(
        store
            .install_file(&fixture("demo-tools-0.1.0.kcaddon"), Default::default())
            .is_err()
    );
    store
        .install_file(
            &fixture("demo-tools-0.1.0.kcaddon"),
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();

    assert!(d.app.addon_enabled("demo-tools"));
    let found = rows(&mut d, "demo status");
    let hit = found
        .iter()
        .find(|r| r.target == Target::Addon("addon.demo-tools.status".into()))
        .expect("the command search finds the add-on's command");
    assert!(hit.detail.contains("Add-on: Demo tools"), "{}", hit.detail);
    // the palette-only command is found too; the rail one is not a menu row
    assert!(
        rows(&mut d, "search-only")
            .iter()
            .any(|r| r.target == Target::Addon("addon.demo-tools.search-only".into()))
    );
    assert_eq!(d.app.wb.addons.ext.menu_rows("Simulate").len(), 1);

    // running it opens its panel
    let ctx = d.ctx.clone();
    assert!(d.app.type_command(&ctx, Mode::All, "demo status panel"));
    assert!(
        d.app
            .wb
            .addons
            .open_panels
            .contains("addon.demo-tools.status")
    );
    d.frame();
    assert!(
        d.ctx
            .memory(|m| m.area_rect(crate::app::panel::id("addon.demo-tools.status")))
            .is_some(),
        "the panel is drawn"
    );

    // off: the rows and the panel go
    store.set_enabled("demo-tools", false).unwrap();
    d.app.refresh_addons();
    d.frame();
    assert!(!d.app.addon_enabled("demo-tools"));
    assert!(
        !rows(&mut d, "demo status")
            .iter()
            .any(|r| matches!(&r.target, Target::Addon(_)))
    );
    assert!(d.app.wb.addons.ext.commands.is_empty());
    assert!(d.app.wb.addons.open_panels.is_empty());
    drop(dir);
}

#[test]
fn a_file_that_needs_a_newer_program_is_refused_in_words() {
    let (mut d, _dir) = drive();
    d.app.begin_install(fixture("future-addon-1.0.0.kcaddon"));
    let m = d.app.wb.addons.manager.as_ref().unwrap();
    assert!(m.prompt.is_none());
    let (_, text) = m.notice.as_ref().expect("a notice says why");
    assert!(text.contains("needs KoperCAD 9.0.0 or newer"), "{text}");
}

#[test]
fn a_file_that_is_not_an_add_on_is_refused_in_words() {
    let (mut d, dir) = drive();
    let junk = dir.path().join("junk.kcaddon");
    std::fs::write(&junk, b"this is not a zip").unwrap();
    d.app.begin_install(junk);
    let m = d.app.wb.addons.manager.as_ref().unwrap();
    assert!(m.prompt.is_none());
    assert!(
        m.notice
            .as_ref()
            .unwrap()
            .1
            .contains("not a readable add-on")
    );
}

fn install_engine_fixture(d: &mut Drive) {
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &fixture("demo-engine-0.1.0.kcaddon"),
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
}

/// Runs frames until every request to an engine has been answered and applied. Engines answer
/// from their own threads, so one frame is not enough under load.
fn settle(d: &mut Drive) {
    for _ in 0..500 {
        d.frame();
        if d.app.wb.addons.in_flight.is_empty() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("an engine did not answer within five seconds");
}

#[test]
fn an_engine_answers_buttons_and_commands() {
    let (mut d, _dir) = drive();
    install_engine_fixture(&mut d);
    assert!(d.app.addon_enabled("demo-engine"));
    // a button press goes to the engine and its lamp answer is kept
    let reply = d
        .app
        .addon_engine_call(
            "demo-engine",
            "button",
            &serde_json::json!({"panel": "panel", "id": "start"}),
        )
        .expect("it has an engine")
        .expect("the engine answers");
    d.app.apply_engine_reply("demo-engine", &reply);
    let key = ("demo-engine".to_owned(), "power".to_owned());
    assert_eq!(
        d.app.wb.addons.lamps.get(&key).map(|l| l.1),
        Some(Some(true)),
        "the Power lamp is lit"
    );
    // a command without a panel goes to the engine too
    d.app.run_addon_command("addon.demo-engine.ping");
    settle(&mut d);
    assert!(d.app.wb.addons.stopped.is_empty());
    // a request the engine does not know is a refusal in its words, not a stop
    let refused = d
        .app
        .addon_engine_call("demo-engine", "dance", &serde_json::json!({}))
        .unwrap();
    assert_eq!(refused, Err("unknown request".to_owned()));
    assert!(d.app.wb.addons.stopped.is_empty());
}

#[test]
fn details_know_how_much_of_its_step_budget_a_running_engine_uses() {
    let (mut d, _dir) = drive();
    install_engine_fixture(&mut d);
    assert!(
        d.app.engine_load().is_empty(),
        "no engine runs before it is needed"
    );
    d.app
        .addon_engine_call(
            "demo-engine",
            "button",
            &serde_json::json!({"panel": "panel", "id": "start"}),
        )
        .expect("it has an engine")
        .expect("the engine answers");
    let (calls, peak, budget) = d.app.engine_load()["demo-engine"];
    assert_eq!(calls, 2, "hello at start and the button");
    assert!(
        peak > 0 && peak < budget / 100,
        "a small engine uses a sliver: {peak} of {budget}"
    );
    assert_eq!(budget, novo_addons::HostLimits::default().fuel_per_call);
}

#[test]
fn lamps_an_engine_names_but_no_panel_declares_are_not_kept() {
    let (mut d, _dir) = drive();
    install_engine_fixture(&mut d);
    let reply = serde_json::json!({"lamps": {
        "power": {"lit": true},
        "not-in-any-panel": {"lit": true},
        "x2": {"lit": false},
    }});
    d.app.apply_engine_reply("demo-engine", &reply);
    let kept: Vec<_> = d
        .app
        .wb
        .addons
        .lamps
        .keys()
        .map(|(_, lamp)| lamp.as_str())
        .collect();
    assert_eq!(kept, ["power"]);
}

#[test]
fn a_broken_engine_stops_alone_and_takes_its_rows_with_it() {
    let (mut d, _dir) = drive();
    install_engine_fixture(&mut d);
    let store = d.app.wb.addons.store.clone().unwrap();
    store
        .install_file(
            &fixture("demo-tools-0.1.0.kcaddon"),
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    assert!(
        d.app
            .wb
            .addons
            .ext
            .commands
            .iter()
            .any(|c| c.addon_id == "demo-engine")
    );
    d.app.run_addon_command("addon.demo-engine.crash");
    settle(&mut d);
    let why = d
        .app
        .wb
        .addons
        .stopped
        .get("demo-engine")
        .expect("the engine stopped");
    assert!(!why.is_empty());
    // its commands and panels are gone from the tables, the other add-on is untouched
    assert!(
        !d.app
            .wb
            .addons
            .ext
            .commands
            .iter()
            .any(|c| c.addon_id == "demo-engine")
    );
    assert!(
        d.app
            .wb
            .addons
            .ext
            .panel("addon.demo-tools.status")
            .is_some()
    );
    // and it answers nothing more this run
    let again = d
        .app
        .addon_engine_call("demo-engine", "hello", &serde_json::json!({}))
        .unwrap();
    assert!(again.is_err());
}

/// A stand-in for the controller package: only the id matters to the gate.
fn install_controllers_stand_in(d: &mut Drive) {
    let manifest = "[addon]\nid = \"controllers\"\nname = \"Controllers\"\nversion = \"0.1.0\"\npublisher = \"test\"\ndescription = \"stand-in\"\nrequires_app = \">=0.1.0\"\napi_version = 1\npermissions = []\n";
    let bytes = novo_addons::pack::pack_parts(manifest.as_bytes(), &[], None).expect("packs");
    d.app
        .wb
        .addons
        .store
        .clone()
        .unwrap()
        .install_bytes(
            &bytes,
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
    d.frame();
}

#[test]
fn the_controller_import_wizard_needs_the_controllers_add_on() {
    let (mut d, _dir) = drive();
    let ctx = d.ctx.clone();
    let info = novo_workflow::commands::get("file.import_controller").unwrap();
    // without the add-on the menu row is greyed with the reason, and the command (Ctrl+K,
    // scripts) says so instead of opening the wizard
    assert_eq!(
        d.app.command_unavailable(info),
        Some("Needs the Controllers add-on: install and turn it on in File > Add-ons...")
    );
    d.app.run_command(&ctx, "file.import_controller", None);
    d.frame();
    assert!(d.app.wb.interop.controller_wizard.is_none());
    // with it on, the row works and the wizard opens
    install_controllers_stand_in(&mut d);
    assert_eq!(d.app.command_unavailable(info), None);
    d.app.run_command(&ctx, "file.import_controller", None);
    d.frame();
    assert!(d.app.wb.interop.controller_wizard.is_some());
    // turned off again, it is gone
    let store = d.app.wb.addons.store.clone().unwrap();
    store.set_enabled("controllers", false).unwrap();
    d.app.refresh_addons();
    assert!(d.app.command_unavailable(info).is_some());
}

#[test]
fn a_button_press_returns_at_once_and_the_answer_is_applied_on_a_later_frame() {
    use crate::app::addons::Origin;
    let (mut d, _dir) = drive();
    install_engine_fixture(&mut d);
    let sent = d
        .app
        .addon_engine_send(
            "demo-engine",
            "button",
            &serde_json::json!({"panel": "panel", "id": "start"}),
            Origin::Button,
        )
        .expect("it has an engine");
    assert!(sent.is_ok());
    // the answer arrives from the engine's own thread; the frames pick it up
    let key = ("demo-engine".to_owned(), "power".to_owned());
    let mut lit = None;
    for _ in 0..500 {
        d.frame();
        lit = d.app.wb.addons.lamps.get(&key).map(|l| l.1);
        if lit.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        lit,
        Some(Some(true)),
        "the Power lamp is lit by a later frame"
    );
    assert!(d.app.wb.addons.stopped.is_empty());
}

fn new_project(d: &mut Drive) {
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::app::Action::NewProject);
    d.frame();
    assert!(d.app.backend.document().is_some(), "a project is open");
}

fn store_block(d: &mut Drive, addon: &str, text: &str) {
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Store", |tx| {
            tx.set_addon_block(
                addon,
                "state",
                novo_core::AddonBlock {
                    format: 3,
                    text: text.into(),
                },
            )
        })
        .unwrap();
}

fn kept_ids(d: &Drive) -> Vec<String> {
    d.app
        .backend
        .document()
        .unwrap()
        .project()
        .info()
        .addon_data
        .addons()
        .map(str::to_owned)
        .collect()
}

#[test]
fn data_of_an_add_on_that_is_not_installed_is_listed_kept_and_can_be_removed_and_undone() {
    let (mut d, _dir) = drive();
    new_project(&mut d);
    store_block(&mut d, "gone-addon", "{\"a\":1}");
    d.app.open_addons();
    d.frame();
    let set = d.app.wb.addons.set.clone();
    let kept = crate::app::addons::kept_in(d.app.backend.document().unwrap().project(), &set);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].id, "gone-addon");
    assert!(kept[0].installed.is_none(), "not installed, still listed");
    assert_eq!((kept[0].blocks, kept[0].bytes), (1, 7));

    // the window still fits both screens with the section shown
    for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        d.frame_sized(egui::vec2(w, h), Vec::new());
        d.frame_sized(egui::vec2(w, h), Vec::new());
        let rect = d
            .ctx
            .memory(|m| m.area_rect(crate::app::panel::id("addons")))
            .expect("the manager is on screen");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        assert!(screen.contains_rect(rect), "{rect:?} inside {screen:?}");
    }

    // refreshing or removing other add-ons never touches it
    d.app.refresh_addons();
    assert_eq!(kept_ids(&d), ["gone-addon"]);

    d.app.remove_project_data("gone-addon");
    assert!(kept_ids(&d).is_empty());
    assert!(
        d.app
            .wb
            .addons
            .manager
            .as_ref()
            .and_then(|m| m.notice.as_ref())
            .is_some_and(|(_, t)| t.contains("Undo brings it back")),
    );
    d.app.backend.document_mut().unwrap().undo().unwrap();
    assert_eq!(kept_ids(&d), ["gone-addon"]);
}

#[test]
fn controller_data_stays_in_the_project_without_the_add_on_and_old_projects_move_over() {
    let (mut d, _dir) = drive();
    new_project(&mut d);
    assert!(!d.app.addon_enabled("controllers"));
    // a project from before the data block: the text is a property
    let text = "legacy text".to_owned();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Old", |tx| {
            tx.set_info(|i| {
                i.properties.insert(
                    crate::app::controller::live::LEGACY_PROPERTY.into(),
                    novo_core::Value::Text(text.clone()),
                );
            })
        })
        .unwrap();
    let project = d.app.backend.document().unwrap().project();
    assert_eq!(crate::app::controller::live::stored(project), "legacy text");

    // the first write moves it into the block and drops the property
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Controllers", |tx| {
            tx.set_info(|i| {
                i.properties
                    .remove(crate::app::controller::live::LEGACY_PROPERTY);
            })?;
            tx.set_addon_block(
                crate::app::controller::live::ADDON,
                crate::app::controller::live::BLOCK,
                novo_core::AddonBlock {
                    format: crate::app::controller::live::BLOCK_FORMAT,
                    text: "new text".into(),
                },
            )
        })
        .unwrap();
    let info = d.app.backend.document().unwrap().project().info().clone();
    assert!(
        !info
            .properties
            .contains_key(crate::app::controller::live::LEGACY_PROPERTY)
    );
    assert_eq!(
        crate::app::controller::live::stored(d.app.backend.document().unwrap().project()),
        "new text"
    );
    d.frame();
    assert_eq!(
        kept_ids(&d),
        ["controllers"],
        "kept with no add-on installed"
    );
}

#[test]
fn the_available_list_fits_and_fetches_nothing_until_refresh() {
    use crate::app::addons::Shelf;
    use novo_addons::catalogue::Catalogue;
    for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        let (mut d, _dir) = drive();
        d.app.open_addons();
        d.frame_sized(egui::vec2(w, h), Vec::new());
        let m = d.app.wb.addons.manager.as_ref().unwrap();
        assert!(
            matches!(m.catalogue, Shelf::Idle),
            "no request before Refresh"
        );
        let text = r#"{"format":1,"addons":[{"id":"controllers","name":"Controllers","version":"0.2.0",
            "requires_app":">=0.1.0","api_version":2,"requires_addons":["crane-base"],"size":3,
            "sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "url":"https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/c/c.kcaddon"}]}"#;
        d.app.wb.addons.manager.as_mut().unwrap().catalogue =
            Shelf::Ready(Catalogue::parse(text).unwrap());
        d.frame_sized(egui::vec2(w, h), Vec::new());
        d.frame_sized(egui::vec2(w, h), Vec::new());
        let rect = d
            .ctx
            .memory(|m| m.area_rect(crate::app::panel::id("addons")))
            .expect("the manager is on screen");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        assert!(screen.contains_rect(rect), "{rect:?} inside {screen:?}");
    }
}

/// An API 3 add-on with the given `[dependencies]` text, installed through the store.
fn install_with_deps(d: &mut Drive, id: &str, deps: &str) {
    let manifest = format!(
        "[addon]\nid = \"{id}\"\nname = \"Kit {id}\"\nversion = \"0.2.0\"\npublisher = \"Tester\"\n\
         requires_app = \">=0.1.0\"\napi_version = 3\npermissions = []\n\n[[contribute]]\n\
         kind = \"demo-profile\"\nfile = \"data/p.toml\"\n{deps}"
    );
    let bytes = novo_addons::pack::pack_parts(
        manifest.as_bytes(),
        &[("data/p.toml".to_owned(), b"x".to_vec())],
        None,
    )
    .unwrap();
    d.app
        .wb
        .addons
        .store
        .clone()
        .unwrap()
        .install_bytes(
            &bytes,
            novo_addons::InstallOptions {
                accept_unsigned: true,
                enable: true,
            },
        )
        .unwrap();
    d.app.refresh_addons();
}

#[test]
fn an_add_on_without_its_required_companion_is_off_and_says_which_one() {
    for (w, h) in [(1366.0, 768.0), (1920.0, 1080.0)] {
        let (mut d, _dir) = drive();
        install_with_deps(
            &mut d,
            "site-kit",
            "\n[dependencies]\nrequires = [{ id = \"plc-kit\", version = \">=0.2\" }]\nrecommends = [{ id = \"crane-kit\" }]\n",
        );
        assert!(!d.app.addon_enabled("site-kit"));
        let set = d.app.wb.addons.set.clone();
        let status = set.get("site-kit").unwrap().status.clone();
        let novo_addons::Status::Incompatible(why) = status else {
            panic!("off for a missing companion");
        };
        assert!(
            why.contains("needs plc-kit >=0.2, which is not installed"),
            "{why}"
        );
        d.app.open_addons();
        d.app.wb.addons.manager.as_mut().unwrap().selected = Some("site-kit".into());
        d.frame_sized(egui::vec2(w, h), Vec::new());
        d.frame_sized(egui::vec2(w, h), Vec::new());
        let rect = d
            .ctx
            .memory(|m| m.area_rect(crate::app::panel::id("addons")))
            .expect("the manager is on screen");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        assert!(screen.contains_rect(rect), "{rect:?} inside {screen:?}");
        // installing the companion turns it on
        install_with_deps(&mut d, "plc-kit", "");
        assert!(d.app.addon_enabled("site-kit"));
    }
}

#[test]
fn ticking_catalogue_add_ons_keeps_the_choice_and_install_selected_queues_requirements_first() {
    use crate::app::addons::{Act, Shelf};
    use novo_addons::catalogue::Catalogue;
    let (mut d, _dir) = drive();
    d.app.open_addons();
    let row = |id: &str, extra: &str| {
        format!(
            r#"{{"id":"{id}","name":"{id}","version":"0.2.0","api_version":3,"size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","url":"https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/c/{id}.kcaddon"{extra}}}"#
        )
    };
    let text = format!(
        r#"{{"format":1,"addons":[{},{}]}}"#,
        row(
            "factory-builder",
            r#","requires":[{"id":"plc-kit"}],"recommends":[{"id":"crane-kit"}]"#
        ),
        row("plc-kit", "")
    );
    d.app.wb.addons.manager.as_mut().unwrap().catalogue =
        Shelf::Ready(Catalogue::parse(&text).unwrap());
    d.app.addons_act(Act::Tick("factory-builder".into(), true));
    assert!(
        d.app
            .wb
            .addons
            .manager
            .as_ref()
            .unwrap()
            .ticked
            .contains("factory-builder")
    );
    d.app.addons_act(Act::Tick("factory-builder".into(), false));
    assert!(d.app.wb.addons.manager.as_ref().unwrap().ticked.is_empty());
    d.app.addons_act(Act::Tick("factory-builder".into(), true));
    d.app.addons_act(Act::InstallSelected);
    let m = d.app.wb.addons.manager.as_ref().unwrap();
    // the first download (the requirement) is under way; the selected one waits behind it
    assert!(m.downloading.is_some(), "the requirement downloads first");
    let waiting: Vec<&str> = m.queue.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(waiting, ["factory-builder"]);
    assert!(m.ticked.is_empty());
}

/// The add-on catalogue with one kit at `version`.
fn catalogue_of(id: &str, version: &str) -> novo_addons::catalogue::Catalogue {
    let text = format!(
        r#"{{"format":1,"addons":[{{"id":"{id}","name":"{id}","version":"{version}","requires_app":">=0.1.0",
        "api_version":3,"size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        "url":"https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/{id}-{version}/{id}-{version}.kcaddon"}}]}}"#
    );
    novo_addons::catalogue::Catalogue::parse(&text).unwrap()
}

#[test]
fn an_installed_kit_is_offered_the_newer_version_and_updates_from_the_published_package() {
    for id in ["conveyor-kit", "mcc-kit"] {
        let (mut d, _dir) = drive();
        let accept = novo_addons::InstallOptions {
            accept_unsigned: true,
            enable: true,
        };
        d.app
            .wb
            .addons
            .store
            .clone()
            .unwrap()
            .install_file(&fixture(&format!("published/{id}-0.1.0.kcaddon")), accept)
            .unwrap();
        d.app.refresh_addons();
        d.app.open_addons();
        let m = d.app.wb.addons.manager.as_mut().unwrap();
        m.selected = Some(id.into());

        m.catalogue = crate::app::addons::Shelf::Ready(catalogue_of(id, "0.1.0"));
        let same = super::trust::painted_text(&mut d);
        assert!(!same.contains("Update to"), "{id}: nothing newer\n{same}");

        d.app.wb.addons.manager.as_mut().unwrap().catalogue =
            crate::app::addons::Shelf::Ready(catalogue_of(id, "0.2.0"));
        let text = super::trust::painted_text(&mut d);
        assert!(text.contains("Update to 0.2.0"), "{id}: the button\n{text}");
        assert!(
            text.contains("Update 0.2.0 available"),
            "{id}: the list row\n{text}"
        );

        d.app.begin_install(fixture(&format!("{id}-0.2.0.kcaddon")));
        let path = d
            .app
            .wb
            .addons
            .manager
            .as_ref()
            .and_then(|m| m.prompt.as_ref())
            .map(|p| p.path.clone());
        match path {
            Some(path) => d
                .app
                .addons_act(crate::app::addons::Act::Install { path, accept: true }),
            None => panic!("{id}: no install prompt for the update"),
        }
        let entry = d.app.wb.addons.set.get(id).unwrap().clone();
        assert_eq!(entry.active.to_string(), "0.2.0", "{id}");
        assert!(d.app.addon_enabled(id), "{id}: still on after the update");
        let after = super::trust::painted_text(&mut d);
        assert!(!after.contains("Update to"), "{id}: up to date\n{after}");
    }
}
