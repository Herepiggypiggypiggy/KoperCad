//! The lesson shell (docs/design/learning-modules.md): a lesson opens its
//! own project, ticks from what the person does, moves on, keeps progress
//! and ends when another project opens.

use novo_learn::Files;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

const TRACKS: &str = r#"
[[track]]
id = "basics"
title = "Basics"
summary = "The first lessons."
"#;

const LESSON: &str = r#"
format = 1
id = "tiny"
version = 1
title = "Tiny lesson"
summary = "Place a device, then fit the view."
track = "basics"
project = "@blank"

[[step]]
id = "hello"
title = "Read this"
text = "A reading step has a Next button."

[[step]]
id = "place"
title = "Place a device"
text = "Press {key:tool.place} and type a name."
expect = { count = { kind = "symbol", at_least = 1 } }

[[step]]
id = "fit"
title = "Fit the view"
text = "Press {key:view.fit}."
expect = { command = "view.fit" }

[[step]]
id = "pause"
title = "Look"
text = "Read, then press Next."
expect = { command = "view.fit" }
pause = true
"#;

fn files() -> Files {
    let mut files = Files::new();
    files.insert("tracks.toml".into(), TRACKS.into());
    files.insert("tiny/lesson.toml".into(), LESSON.into());
    files
}

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.use_files(files());
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    (dir, d)
}

fn step(d: &Drive) -> String {
    d.app
        .learn
        .run
        .as_ref()
        .and_then(|r| r.step())
        .map(|s| s.id.clone())
        .unwrap_or_default()
}

#[test]
fn an_old_refusal_leaves_when_the_next_lesson_starts() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app
        .message(crate::app::Level::Error, "Could not rename: already used");
    d.app.start_lesson("tiny");
    d.app.answer_save_changes(&d.ctx.clone(), Some(false));
    d.frame();
    assert!(d.app.learn_active());
    let shown = d
        .app
        .messages()
        .iter()
        .any(|m| !m.dismissed && m.text.contains("Could not rename"));
    assert!(!shown, "the old refusal is still on screen");
}

/// B7-18: the refusal was about the project it was made in.
#[test]
fn an_old_refusal_does_not_follow_into_another_project() {
    let (dir, mut d) = drive();
    let ctx = d.ctx.clone();
    let shown = |d: &Drive| {
        d.app
            .messages()
            .iter()
            .any(|m| !m.dismissed && m.text.contains("Could not rename"))
    };
    let other = dir.path().join("other.kopercad");
    d.app.new_project();
    assert!(d.app.save_to(&other));
    d.app.new_project();
    d.frame();
    for open_another in [true, false] {
        d.app
            .message(crate::app::Level::Error, "Could not rename: already used");
        assert!(shown(&d));
        if open_another {
            d.app.open_path(&other);
        } else {
            d.app.new_project();
        }
        d.app.answer_save_changes(&ctx, Some(false));
        d.frame();
        assert!(!shown(&d), "open_another: {open_another}");
    }
}

#[test]
fn a_lesson_opens_its_own_project_marked_saved() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    assert_eq!(d.doc().project().info().name, "Lesson: Tiny lesson");
    assert!(!d.app.is_dirty(), "closing it untouched keeps nothing");
    assert_eq!(step(&d), "hello");
    assert!(d.app.learn_active());
}

fn said(d: &Drive, words: &str) -> bool {
    d.app.messages().iter().any(|m| m.text.contains(words))
}

#[test]
fn opening_a_lesson_over_edited_work_asks_first() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    assert!(d.app.is_dirty());
    d.app.start_lesson("tiny");
    assert!(d.app.modal_open(), "the question comes before the lesson");
    assert!(!d.app.learn_active());
    d.app.answer_save_changes(&ctx, None);
    assert!(d.app.is_dirty() && !d.app.learn_active(), "Cancel stays");

    d.app.start_lesson("tiny");
    d.app.answer_save_changes(&ctx, Some(false));
    d.frame();
    assert!(d.app.learn_active());
    assert_eq!(d.doc().project().info().name, "Lesson: Tiny lesson");
}

#[test]
fn a_saved_project_with_changes_is_saved_before_a_lesson_replaces_it() {
    let (dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let file = dir.path().join("plant.kopercad");
    assert!(d.app.save_to(&file));
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    let saved = std::fs::read(&file).unwrap();
    d.app.start_lesson("tiny");
    assert!(d.app.modal_open());
    assert_eq!(std::fs::read(&file).unwrap(), saved, "nothing written yet");
    d.app.answer_save_changes(&ctx, Some(true));
    d.frame();
    assert!(d.app.learn_active());
    assert_ne!(std::fs::read(&file).unwrap(), saved, "Save wrote the edit");
    assert!(said(&d, "is saved"), "{:?}", d.app.messages());
}

#[test]
fn opening_a_lesson_over_an_empty_project_says_nothing_extra() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    assert!(!said(&d, "is kept") && !said(&d, "is saved"));
}

#[test]
fn the_fast_keys_card_steps_aside_while_a_lesson_runs() {
    let (_dir, mut d) = drive();
    d.app.settings.onboarding.started = true;
    d.app.settings.onboarding.dismissed = false;
    d.app.start_lesson("tiny");
    d.frame();
    assert!(!d.app.walkthrough_on());
}

#[test]
fn steps_tick_from_the_drawing_and_from_commands_then_advance() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.start_lesson("tiny");
    d.frame();
    // A reading step waits for Next.
    d.frame();
    assert_eq!(step(&d), "hello");
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    assert_eq!(step(&d), "place");
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "fit");
    d.app.run(&ctx, Action::ZoomToFit);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "pause", "the fit command ticked the step");
    d.app.run(&ctx, Action::ZoomToFit);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "pause", "a pause step waits for Next");
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    let run = d.app.learn.run.as_ref().unwrap();
    assert_eq!(run.phase(), novo_learn::Phase::Finished);
}

#[test]
fn a_step_does_not_tick_from_a_command_before_it_opened() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.start_lesson("tiny");
    d.app.run(&ctx, Action::ZoomToFit);
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "fit", "the earlier fit does not count");
}

#[test]
fn skip_back_and_restart_move_the_run() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.app.learn_move(crate::app::learn::Move::Skip);
    assert_eq!(step(&d), "fit");
    d.app.learn_move(crate::app::learn::Move::Back);
    assert_eq!(step(&d), "place");
    d.app.learn_restart();
    d.frame();
    assert_eq!(step(&d), "hello");
    assert_eq!(d.doc().project().info().name, "Lesson: Tiny lesson");
}

#[test]
fn restart_on_a_finished_card_restarts_at_once() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    for _ in 0..3 {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    d.frame();
    assert!(
        d.app
            .learn
            .run
            .as_ref()
            .is_some_and(|r| r.phase() == novo_learn::Phase::Finished),
        "the tiny lesson should be finished"
    );
    d.app.learn_restart_pressed();
    d.frame();
    assert!(
        !d.app.learn.confirm_restart,
        "no question on a finished card"
    );
    assert_eq!(step(&d), "hello", "Restart lesson starts the lesson again");
}

#[test]
fn restart_on_an_unfinished_card_asks_first() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_restart_pressed();
    assert!(d.app.learn.confirm_restart);
}

#[test]
fn progress_is_saved_and_survives_a_new_session() {
    let (dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    let file = dir.path().join("learn.json");
    assert!(file.exists());
    let loaded = novo_learn::Progress::load(&file);
    let saved = loaded.of("tiny").unwrap();
    assert_eq!(saved.done, ["hello"]);
    assert_eq!(saved.current.as_deref(), Some("place"));
}

#[test]
fn opening_another_project_keeps_the_lesson_and_its_progress() {
    let (dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert_eq!(step(&d), "place", "the card stays");
    assert!(
        !d.app.in_lesson_sandbox(),
        "the new project is the person's own"
    );
    let loaded = novo_learn::Progress::load(&dir.path().join("learn.json"));
    assert!(loaded.of("tiny").is_some());
}

#[test]
fn the_commands_drive_the_card() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.learn", Some("tiny"));
    d.frame();
    assert_eq!(step(&d), "hello", "help.learn with words starts the match");
    d.app.run_command(&ctx, "learn.next", None);
    assert_eq!(step(&d), "place");
    d.app.run_command(&ctx, "learn.back", None);
    assert_eq!(step(&d), "hello");
    d.app.run_command(&ctx, "learn.close", None);
    assert!(!d.app.learn.card_on());
    d.app.continue_lesson();
    assert!(d.app.learn.card_on());
}

#[test]
fn help_learn_without_words_opens_the_window() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Learn);
    d.frame();
    assert!(d.app.learn.window);
    d.app.run(&ctx, Action::Learn);
    assert!(!d.app.learn.window);
}

#[test]
fn a_lesson_whose_project_is_missing_says_so_and_changes_nothing() {
    let (_dir, mut d) = drive();
    let mut files = files();
    files.insert(
        "tiny/lesson.toml".into(),
        LESSON.replace("project = \"@blank\"", "project = \"project.json\""),
    );
    d.app.learn.use_files(files);
    d.app.start_lesson("tiny");
    d.frame();
    assert!(d.app.learn.run.is_none());
    assert!(d.app.document().is_none());
}

fn open_shard(shard: usize, shards: usize) {
    // Every lesson in assets/lessons starts: its project loads and the
    // first step is there. (The per-step replay is a separate test.)
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let ids: Vec<String> = d
        .app
        .learn
        .catalog
        .entries
        .iter()
        .map(|e| e.lesson.id.clone())
        .enumerate()
        .filter(|(i, _)| i % shards == shard)
        .map(|(_, id)| id)
        .collect();
    for id in ids {
        // A lesson that fails to open leaves the run of the one before it, so clear it first.
        d.app.learn.run = None;
        d.app.start_lesson(&id);
        d.frame();
        assert!(d.app.learn.run.is_some(), "lesson {id} did not start");
    }
}

/// Four shards (lesson number modulo four) so the test runner opens them side by side.
macro_rules! open_shards {
    ($($name:ident = $n:literal),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                open_shard($n, 4);
            }
        )+
    };
}

open_shards! {
    the_shipped_lessons_all_open_shard_0 = 0,
    the_shipped_lessons_all_open_shard_1 = 1,
    the_shipped_lessons_all_open_shard_2 = 2,
    the_shipped_lessons_all_open_shard_3 = 3,
}

const POINTING: &str = r#"
format = 1
id = "pointing"
version = 1
title = "Pointing"
summary = "Where the pointer goes."
track = "basics"
project = "@example"

[[step]]
id = "dock"
title = "The dock"
text = "Look at {ui:dock.place}."
point = { ui = "dock.place" }

[[step]]
id = "pin"
title = "A pin"
text = "Look at the pin."
point = { at = { device = "-K1", pin = "A1" } }

[[step]]
id = "device"
title = "A device"
text = "Look at the device."
point = { at = { device = "-F2" } }

[[step]]
id = "area"
title = "An area"
text = "Look at the area."
point = { area = { page = "1", x = 10.0, y = 10.0, w = 50.0, h = 40.0 } }
"#;

fn pointing() -> (tempfile::TempDir, Drive) {
    let (dir, mut d) = drive();
    let mut files = files();
    files.insert("pointing/lesson.toml".into(), POINTING.into());
    d.app.learn.use_files(files);
    (dir, d)
}

#[test]
fn controls_register_where_they_are_and_the_start_panel_offers_learn() {
    let (_dir, mut d) = drive();
    d.frame();
    d.frame();
    assert!(d.app.learn_anchor("start.learn").is_some());
    assert!(d.app.learn_anchor("menu.project").is_some());
    assert!(d.app.learn_anchor("palette.button").is_some());
    d.app.start_lesson("tiny");
    d.frame();
    d.frame();
    for id in [
        "dock.select",
        "dock.place",
        "dock.connect",
        "dock.corners",
        "dock.cable",
        "dock.undo",
        "dock.redo",
    ] {
        let rect = d.app.learn_anchor(id).unwrap_or_else(|| panic!("{id}"));
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{id}");
    }
}

#[test]
fn a_pointer_resolves_to_a_control_a_pin_a_device_and_an_area() {
    let (_dir, mut d) = pointing();
    d.app.start_lesson("pointing");
    d.frame();
    d.frame();
    let canvas = d.app.wb.pointer.canvas_area.unwrap().1;
    let steps: Vec<novo_learn::Target> = d
        .app
        .learn
        .run
        .as_ref()
        .unwrap()
        .lesson()
        .steps
        .iter()
        .filter_map(|s| s.point.clone())
        .collect();
    assert_eq!(steps.len(), 4);
    let dock = d.app.target_rect(&steps[0], canvas).expect("dock.place");
    assert_eq!(Some(dock), d.app.learn_anchor("dock.place"));
    assert!(d.app.learn_canvas_spot(&steps[1]).is_some(), "pin -K1:A1");
    assert!(d.app.learn_canvas_spot(&steps[2]).is_some(), "device -F2");
    let area = d.app.learn_canvas_spot(&steps[3]).expect("area on page 1");
    assert_eq!(area.max, (60.0, 50.0));
}

#[test]
fn the_card_words_come_from_the_ui_file_and_fall_back_to_the_key() {
    let (_dir, d) = drive();
    // ui.toml ships with the program.
    assert_eq!(d.app.learn.say("skip_step"), "Skip step");
    assert_eq!(
        d.app
            .learn
            .say_with("step_of", &[("n", "2"), ("total", "9")]),
        "2 of 9"
    );
    assert_eq!(d.app.learn.say("no_such_word"), "no_such_word");
}

/// `docs/design/lesson-anchors.md`, generated from the shell's lists so a
/// lesson author can see what exists. Run with `UPDATE_ANCHORS_DOC=1` to
/// rewrite it.
fn anchors_doc() -> String {
    let mut out = String::from(
        "# Lesson anchors and signals\n\n\
         Generated by `cargo test -p novo-app anchors_doc` from `ANCHORS` and `SIGNALS` in\n\
         `crates/novo-app/src/app/learn.rs`. Do not edit by hand: run the test with\n\
         `UPDATE_ANCHORS_DOC=1` after adding one.\n\n\
         A control a lesson may point at (`point = { ui = \"id\" }`, `{ui:id}` in text, `clicked` and\n\
         `opened` checks) is an anchor. Its owner registers it every frame it is on screen with\n\
         `NovoApp::anchor` or `anchor_response`. Ids keep their name when a panel moves.\n\n\
         ## Anchors\n\n",
    );
    for id in crate::app::learn::ANCHORS {
        let name = crate::app::learn::labels::anchor_label(id).unwrap_or("?");
        out.push_str(&format!("- `{id}`: {{ui:{id}}} shows **{name}**\n"));
    }
    out.push_str(
        "\n## Menus and their commands\n\n\
         Every menu of the bar and every command row in it is an anchor too, with no list to keep:\n\
         `{ui:menu.File}` is the menu in the bar and `{ui:cmd.export.sheets}` is the row of the command\n\
         with that id (`cmd.` + the command id). The card shows the row's own label. While the menu is\n\
         closed the ring points at the menu that holds the row.\n\n\
         ## Folded controls\n\n\
         A cabinet bar button that has folded into **More** (a narrow window) points at\n\
         `cabinet.more` while it is not on screen.\n",
    );
    out.push_str("\n## Signals\n\nFor `expect = { signal = \"name\" }`; raised where a key does not pass through a command.\n\n");
    for name in crate::app::learn::SIGNALS {
        out.push_str(&format!("- `{name}`\n"));
    }
    out
}

#[test]
fn anchors_doc_is_current() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/design/lesson-anchors.md");
    let want = anchors_doc();
    if std::env::var_os("UPDATE_ANCHORS_DOC").is_some() {
        std::fs::write(&path, &want).unwrap();
    }
    // A Windows checkout may turn the file's line endings into CRLF.
    let have = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert_eq!(
        have, want,
        "docs/design/lesson-anchors.md is out of date: run `UPDATE_ANCHORS_DOC=1 cargo test -p novo-app anchors_doc`"
    );
}

#[test]
fn the_lesson_registry_file_is_current() {
    // `kopercad-cli lesson lint` reads this file instead of the running program, so it must
    // list exactly what this build offers. Rewrite it with `UPDATE_LESSON_REGISTRY=1`.
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons/registry.json");
    let want = crate::app::lesson_registry();
    if std::env::var_os("UPDATE_LESSON_REGISTRY").is_some() {
        std::fs::write(&path, want.to_json()).unwrap();
    }
    let text = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let have = novo_learn::Registry::from_json(&text).unwrap_or_default();
    assert_eq!(
        have, want,
        "assets/lessons/registry.json is out of date: run `UPDATE_LESSON_REGISTRY=1 cargo test -p novo-app the_lesson_registry_file_is_current`"
    );
    assert_eq!(
        text,
        want.to_json(),
        "registry.json is not in the written form"
    );
}

#[test]
fn the_shipped_lessons_lint_without_errors_against_this_build() {
    // Ready lessons may only name commands, anchors and signals this build
    // has; drafts may be ahead of it and only warn.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let report = d.app.learn.lint_report();
    let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn the_cli_lint_finds_what_the_apps_lint_finds() {
    // `kopercad-cli lesson lint` reads the registry file; with that file the lint must say
    // the same as the running program's own.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons/registry.json"),
    )
    .unwrap();
    let registry = novo_learn::Registry::from_json(&text).unwrap();
    let app = d.app.learn.lint_report();
    let cli = novo_learn::lint(&d.app.learn.catalog, &d.app.learn.files, &registry, None);
    // The CLI builds the same example; compare the findings that do not read it.
    let strip = |r: &novo_learn::Report| -> Vec<String> {
        r.findings.iter().map(ToString::to_string).collect()
    };
    let (a, c) = (strip(&app), strip(&cli));
    assert!(
        c.iter().all(|f| a.contains(f)),
        "the file's lint found what the app did not:\n{}",
        c.iter()
            .filter(|f| !a.contains(f))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert_eq!(app.errors().count(), 0);
}

#[test]
fn no_shipped_lesson_names_a_control_this_build_does_not_register() {
    // The lint only warns for a lesson that is still early access, and a step
    // waiting for a control that never comes cannot be finished (Drawing
    // standard once waited for two).
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let report = d.app.learn.lint_report();
    let missing: Vec<String> = report
        .findings
        .iter()
        .filter(|f| f.message.contains("anchor") && f.message.contains("is not in this build"))
        .map(ToString::to_string)
        .collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn a_ready_lesson_naming_a_missing_anchor_is_coming_soon() {
    let (_dir, mut d) = drive();
    let mut files = files();
    files.insert(
        "tiny/lesson.toml".into(),
        LESSON.replace(
            "text = \"A reading step has a Next button.\"",
            "text = \"Look.\"\npoint = { ui = \"nowhere.at.all\" }",
        ),
    );
    d.app.learn.use_files(files);
    assert!(d.app.learn.is_coming_soon("tiny"));
}

#[test]
fn early_access_lessons_are_listed_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let d = Drive::new(&dir.path().join("untitled"));
    assert!(!d.app.learn.show_drafts);
    assert!(
        d.app.learn.catalog.visible(false).count() > 0,
        "the build ships lessons"
    );
}

const DEMOING: &str = r#"
format = 1
id = "demoing"
version = 1
title = "Demoing"
summary = "Show me how."
track = "basics"
project = "@example"

[[step]]
id = "typed"
title = "Ask by name"
text = "Ask for a breaker."
point = { ui = "dock.place" }
demo = [
  { press = "tool.place" },
  { type = "mcb" },
  { key = "Enter" },
  { move = { ui = "dock.place" } },
  { click = true },
]

[[step]]
id = "derived"
title = "Place a relay"
text = "Place a relay."
expect = { count = { kind = "symbol", at_least = 999 } }
solve = [ { place = { symbol = "iec/coils/relay", page = "1", x = 80, y = 104 } } ]

[[step]]
id = "reading"
title = "Read"
text = "Nothing to show."
"#;

fn demoing() -> (tempfile::TempDir, Drive) {
    let (dir, mut d) = drive();
    let mut files = files();
    files.insert("demoing/lesson.toml".into(), DEMOING.into());
    d.app.learn.use_files(files);
    (dir, d)
}

#[test]
fn show_me_how_plays_the_steps_demonstration_and_the_card_lists_it() {
    let (_dir, mut d) = demoing();
    d.app.start_lesson("demoing");
    d.frame();
    d.frame();
    assert!(d.app.learn.demo.is_none(), "nothing plays until asked");
    assert!(d.app.learn_how_lines().is_empty());
    d.app.learn_show_me();
    d.frame();
    d.frame();
    assert!(d.app.learn.demo.is_some());
    let lines = d.app.learn_how_lines();
    // Press, type, key and click are lines; the move is not.
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(lines[0].0.starts_with("1. Press "), "{lines:?}");
    assert!(lines[1].0.contains("Type mcb"), "{lines:?}");
    assert!(lines[2].0.contains("Press Enter"), "{lines:?}");
    // The step changing ends it.
    d.app.learn_move(crate::app::learn::Move::Skip);
    d.frame();
    d.frame();
    assert!(d.app.learn.demo.is_none());
}

#[test]
fn the_pointer_and_ghost_of_a_demonstration_land_on_screen() {
    let (_dir, mut d) = demoing();
    d.app.start_lesson("demoing");
    d.frame();
    d.frame();
    let canvas = d.app.wb.pointer.canvas_area.unwrap().1;
    let start = canvas.center();

    // The authored step: at its end the pointer is on the dock control.
    let step = d.app.learn.run.as_ref().unwrap().step().unwrap().clone();
    let demo = novo_learn::Demo::for_step(&step);
    let end = demo.frame(demo.duration() + 0.1);
    let scene = d.app.demo_scene(&end, canvas, start);
    let dock = d.app.learn_anchor("dock.place").unwrap();
    assert_eq!(scene.cursor, Some(dock.center()));

    // The derived step: a ghost on the page where the relay lands.
    d.app.learn_move(crate::app::learn::Move::Skip);
    d.frame();
    d.frame();
    let step = d.app.learn.run.as_ref().unwrap().step().unwrap().clone();
    assert_eq!(step.id, "derived");
    let demo = novo_learn::Demo::for_step(&step);
    let end = demo.frame(demo.duration() + 0.1);
    let scene = d.app.demo_scene(&end, canvas, start);
    let (at, place, alpha) = scene.ghost.expect("a ghost");
    assert_eq!(place.symbol, "iec/coils/relay");
    assert_eq!(alpha, 1.0);
    assert!(at.x.is_finite() && at.y.is_finite());
    assert!(scene.cursor.is_some());
}

#[test]
fn a_reading_step_has_no_demonstration_to_start() {
    let (_dir, mut d) = demoing();
    d.app.start_lesson("demoing");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Skip);
    d.app.learn_move(crate::app::learn::Move::Skip);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "reading");
    assert!(!d.app.learn_start_demo());
}

#[test]
fn a_feed_target_follows_the_feed_wherever_the_person_dropped_it() {
    let (_dir, mut d) = pointing();
    d.app.start_lesson("pointing");
    d.frame();
    d.frame();
    let canvas = d.app.wb.pointer.canvas_area.unwrap().1;
    // Find a feed the sample drawing has, by its own data.
    let (name, origin, page) = {
        let project = d.doc().project();
        let symbol = project
            .symbols()
            .find(|s| matches!(s.role, novo_core::SymbolRole::PotentialFeed { .. }))
            .expect("the example has a feed");
        let novo_core::SymbolRole::PotentialFeed { potential } = &symbol.role else {
            unreachable!()
        };
        let name = project.potential(*potential).unwrap().name.clone();
        (name, symbol.placement.origin, symbol.page)
    };
    d.app.show_page(page);
    d.frame();
    d.frame();
    let target = novo_learn::Target {
        at: Some(novo_learn::lesson::At {
            feed: Some(name),
            ..Default::default()
        }),
        ..Default::default()
    };
    let rect = d
        .app
        .target_rect(&target, canvas)
        .expect("the feed is on screen");
    // The box is the feed's own place on screen: its origin (the triangle)
    // is inside it, by the same mapping the canvas draws with.
    let viewport = d.app.canvas.schematic_ref().unwrap().canvas.viewport;
    let s = viewport.world_to_screen(novo_canvas::vec2(origin.x as f32, origin.y as f32));
    let at = canvas.min + eframe::egui::vec2(s.x, s.y);
    assert!(rect.contains(at), "{rect:?} should hold the feed at {at:?}");
    // And it moves with the feed: pan the view and the box follows.
    d.app.canvas.schematic().unwrap().canvas.viewport.center += novo_canvas::vec2(10.0, 0.0);
    d.frame();
    let moved = d.app.target_rect(&target, canvas).expect("still on screen");
    assert!(
        moved.center().x < rect.center().x,
        "panning right moves it left"
    );
}

#[test]
fn a_lesson_stays_whole_when_the_live_view_goes_on_and_off() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.frame();
    let card = crate::app::panel::id("lesson_card");
    let height = |d: &Drive| d.ctx.memory(|m| m.area_rect(card)).unwrap().height();
    let before = height(&d);
    assert!(before > 60.0, "the full card has a step text: {before}");
    d.app.run_command(&d.ctx.clone(), "sim.live", None);
    d.frame();
    d.frame();
    assert!(d.app.wb.live.on);
    assert!(
        d.app.learn.card_on(),
        "the lesson is still running and shown"
    );
    assert_eq!(step(&d), "hello");
    assert!(
        (height(&d) - before).abs() < 1.0,
        "the card is not folded away"
    );
    d.app.run_command(&d.ctx.clone(), "sim.live", None);
    d.frame();
    assert!(!d.app.wb.live.on && d.app.learn.card_on());
}

#[test]
fn a_wire_demonstration_marks_where_the_wire_starts_and_ends() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.start_lesson("wiring-modes");
    d.frame();
    d.frame();
    if step(&d) == "intro" {
        let ctx = d.ctx.clone();
        d.app.run_command(&ctx, "learn.next", None);
        d.frame();
    }
    assert_eq!(step(&d), "pin-drag");
    let canvas = d.app.wb.pointer.canvas_area.unwrap().1;
    assert!(d.app.learn_start_demo());
    let step = d.app.learn.run.as_ref().unwrap().step().unwrap().clone();
    let demo = novo_learn::Demo::for_step(&step);
    // Before the drag begins and after it ends, both ends are marked.
    for t in [0.0, demo.duration() + 0.1] {
        let scene = d.app.demo_scene(&demo.frame(t), canvas, canvas.center());
        let numbers: Vec<_> = scene.markers.iter().map(|m| (m.1, m.2)).collect();
        assert_eq!(numbers, [(1, false), (2, true)], "at {t}");
    }
    let scene = d
        .app
        .demo_scene(&demo.frame(demo.duration() + 0.1), canvas, canvas.center());
    // The markers sit on the pins named: -F1:2 and -S1:13.
    let pin = |device: &str, pin: &str| {
        let target = novo_learn::Target {
            at: Some(novo_learn::lesson::At {
                device: Some(device.into()),
                pin: Some(pin.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        d.app.target_rect(&target, canvas).unwrap().center()
    };
    assert_eq!(scene.markers[0].0, pin("-F1", "2"));
    assert_eq!(scene.markers[1].0, pin("-S1", "13"));
    assert_ne!(scene.markers[0].0, scene.markers[1].0);
    // The ghost wire joins them, in full.
    assert_eq!(scene.drag, Some((scene.markers[0].0, scene.markers[1].0)));
    // After the plays it settles on the markers and the wire, until Stop.
    d.app.learn.demo.as_mut().unwrap().started = Some(-1000.0);
    d.frame();
    d.frame();
    assert!(d.app.learn.demo.is_some(), "the markers stay");
    d.app.learn_stop_demo();
    assert!(d.app.learn.demo.is_none());
}

#[test]
fn every_anchor_has_a_name_for_ui_markup_and_no_name_is_orphaned() {
    use crate::app::learn::ANCHORS;
    use crate::app::learn::labels::{ANCHOR_LABELS, anchor_label};
    for id in ANCHORS {
        assert!(
            anchor_label(id).is_some(),
            "anchor `{id}` has no name in learn/labels.rs (what `{{ui:{id}}}` shows)"
        );
    }
    for (id, _) in ANCHOR_LABELS {
        assert!(
            ANCHORS.contains(id),
            "learn/labels.rs names `{id}`, which is not in ANCHORS"
        );
    }
}

/// `docs/design/lesson-ui-names.md`: control names lessons still write as
/// plain bold text. The list may only shrink: a lesson writes a control with
/// `{ui:anchor.id}` so the name is the one on screen and the highlight can
/// point at it. Run with `UPDATE_UI_NAMES=1` to rewrite it after fixing some.
fn ui_names_now() -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let mut lines = Vec::new();
    for entry in &d.app.learn.catalog.entries {
        for name in
            novo_learn::lint::ui_names(&entry.lesson, crate::app::learn::labels::ANCHOR_LABELS)
        {
            let hint = name
                .anchor
                .map(|a| format!(" (write {{ui:{a}}})"))
                .unwrap_or_default();
            lines.push(format!(
                "- {}/{}: `{}`{hint}",
                name.lesson, name.step, name.phrase
            ));
        }
    }
    lines.sort();
    lines
}

#[test]
fn lessons_name_no_new_control_as_plain_text() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/design/lesson-ui-names.md");
    let now = ui_names_now();
    if std::env::var_os("UPDATE_UI_NAMES").is_some() {
        let mut out = String::from(
            "# Control names written as plain text\n\n\
             Generated by `UPDATE_UI_NAMES=1 cargo test -p novo-app lessons_name_no_new_control`.\n\
             A step names a button, menu or panel with `{ui:anchor.id}` (the id from\n\
             `lesson-anchors.md`; register one with `NovoApp::anchor` and a line in\n\
             `learn/labels.rs`), not as `**bold**` text, so the name is the one on screen.\n\
             These steps still do; the test fails when a step adds one that is not listed.\n\
             Fix a step, then regenerate to shrink the list.\n\n",
        );
        for line in &now {
            out.push_str(line);
            out.push('\n');
        }
        std::fs::write(&path, out).unwrap();
    }
    let have = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let listed: std::collections::BTreeSet<&str> = have.lines().collect();
    let new: Vec<&String> = now
        .iter()
        .filter(|l| !listed.contains(l.as_str()))
        .collect();
    assert!(
        new.is_empty(),
        "control names written as plain text; use {{ui:id}} (register an anchor if there is none):\n{}",
        new.iter()
            .map(|l| l.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn menu_rows_are_anchors_that_fall_back_to_their_menu() {
    use crate::app::learn::labels::{anchor_fallback, any_anchor_label, menu_anchors};
    let rows: Vec<_> = menu_anchors()
        .iter()
        .filter(|m| m.id.starts_with("cmd.") && m.parent.is_some())
        .collect();
    assert!(rows.len() > 20, "{} command rows", rows.len());
    // A row that moved to a rail has no menu to fall back to: the rail draws it, and while that
    // rail is not showing the search is where the command is.
    let search = Some("palette.button".to_owned());
    for id in novo_workflow::menus::MOVED {
        assert_eq!(
            crate::app::learn::labels::moved_anchor(id),
            Some(format!("cmd.{id}").as_str())
        );
        assert_eq!(anchor_fallback(&format!("cmd.{id}")), search);
    }
    for row in rows {
        // A row points at its menu; a format of the Export centre points at
        // the row that opens the centre, which points at its menu.
        let mut parent = anchor_fallback(&row.id).expect("a row points at its menu");
        // A drawer's rail button has no menu either.
        let on_drawer =
            novo_workflow::homes::drawer_of(row.id.trim_start_matches("cmd.")).is_some();
        if parent.starts_with("cmd.") && on_drawer {
            assert_eq!(anchor_fallback(&parent), search, "{} -> {parent}", row.id);
            assert_eq!(any_anchor_label(&row.id), Some(row.label.clone()));
            continue;
        }
        // A page command points at the Pages list, a macro command at the
        // Macros window; both have their own fallback.
        if let Some(panel) = novo_workflow::homes::panel_of(row.id.trim_start_matches("cmd.")) {
            let window = if panel == "Macros window" {
                "macros.window"
            } else {
                "outline.pages"
            };
            assert_eq!(parent, window, "{}", row.id);
            assert_eq!(any_anchor_label(&row.id), Some(row.label.clone()));
            continue;
        }
        if parent.starts_with("cmd.") {
            parent = anchor_fallback(&parent).expect("the opener points at its menu");
        }
        assert!(parent.starts_with("menu."), "{} -> {parent}", row.id);
        assert_eq!(anchor_fallback(&parent).as_deref(), Some("menu.project"));
        assert_eq!(any_anchor_label(&row.id), Some(row.label.clone()));
    }
    assert_eq!(
        anchor_fallback("cabinet.heat").as_deref(),
        Some("cabinet.more")
    );
    assert!(anchor_fallback("cabinet.more").is_none());
    // The lint knows them: a lesson may write {ui:cmd.file.save}.
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let known = |id: &str| d.app.learn.lint_registry().anchors.contains(id);
    assert!(known("menu.File"));
    assert!(known(&format!(
        "cmd.{}",
        novo_workflow::menus::layout("File")
            .iter()
            .find_map(|i| match i {
                novo_workflow::menus::MenuItem::Command(c) => Some(c.id),
                _ => None,
            })
            .unwrap()
    )));
}

#[test]
fn help_next_lesson_names_and_starts_the_lesson_on_offer() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    let info = novo_workflow::commands::get("help.next_lesson").expect("registered");
    assert_eq!(d.app.command_label(info), "Next lesson: Tiny lesson");
    assert!(crate::app::app_runs("help.next_lesson"));
    d.app.run_command(&ctx, "help.next_lesson", None);
    d.frame();
    assert_eq!(step(&d), "hello", "it starts the lesson");
    assert_eq!(d.app.command_label(info), "Continue lesson: Tiny lesson");
    d.app.run_command(&ctx, "learn.close", None);
    d.app.run_command(&ctx, "help.next_lesson", None);
    assert!(d.app.learn.card_on(), "it brings the card back");
    assert_eq!(step(&d), "hello", "and does not start over");
}

#[test]
fn the_command_field_finds_and_starts_a_lesson() {
    let (_dir, mut d) = drive();
    let entries = d.app.learn.palette_entries();
    assert_eq!(entries[0].id, "tiny");
    assert_eq!(entries[0].title, "Tiny lesson");
    let ctx = d.ctx.clone();
    d.app
        .run_target(&ctx, novo_workflow::palette::Target::Lesson("tiny".into()));
    d.frame();
    assert_eq!(step(&d), "hello", "picking the row starts the lesson");
    d.app
        .run_target(&ctx, novo_workflow::palette::Target::Lesson("tiny".into()));
    assert_eq!(step(&d), "hello", "picking it again resumes, not restarts");
}

#[test]
fn the_command_field_finds_a_lesson_by_its_course_code() {
    let (_dir, mut d) = drive();
    let mut files = files();
    files.insert(
        "tiny/lesson.toml".into(),
        LESSON.replace(
            "project = \"@blank\"",
            "project = \"@blank\"\npaths = [{ id = \"xyz-404\", order = 1 }]",
        ),
    );
    d.app.learn.use_files(files);
    let words = d.app.learn.palette_entries()[0].words.clone();
    for code in ["xyz-404", "xyz404"] {
        assert!(words.contains(code), "{code} in {words}");
    }
}

#[test]
fn a_step_that_opens_while_the_mouse_is_held_moves_the_drawing_on_release() {
    use eframe::egui;
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app
        .run_target(&ctx, novo_workflow::palette::Target::Lesson("tiny".into()));
    d.frame();
    d.frame();
    let shown = d.app.learn.revealed.clone();
    let at = egui::pos2(5.0, 5.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    d.frame_with(vec![egui::Event::PointerMoved(at), button(true)]);
    d.app.run_command(&ctx, "learn.next", None);
    d.frame_with(Vec::new());
    assert_eq!(step(&d), "place");
    assert_eq!(d.app.learn.revealed, shown, "not while held");
    d.frame_with(vec![button(false)]);
    d.frame_with(Vec::new());
    assert_ne!(d.app.learn.revealed, shown, "after the release");
}

#[test]
fn a_panel_chip_names_the_lesson_for_its_topic_and_steps_aside_when_it_runs() {
    let (_dir, mut d) = drive();
    let mut files = files();
    files.insert(
        "tiny/lesson.toml".into(),
        LESSON.replace(
            "project = \"@blank\"",
            "project = \"@blank\"\ntopics = [\"terminals\"]",
        ),
    );
    d.app.learn.use_files(files);
    assert!(d.app.learn.chip("cables").is_none(), "no lesson for it");
    let (id, label) = d.app.learn.chip("terminals").expect("a chip");
    assert_eq!(
        (id.as_str(), label.as_str()),
        ("tiny", "Lesson: Tiny lesson")
    );
    d.app.learn_run_command_lesson(&id);
    d.frame();
    assert!(d.app.learn.chip("terminals").is_none(), "the card is on it");
}

/// FW-59: a chip for another lesson would offer to leave the one being done.
#[test]
fn no_panel_chip_shows_while_any_lesson_runs() {
    let (_dir, mut d) = drive();
    let mut files = files();
    let topic = "project = \"@blank\"\ntopics = [\"terminals\"]";
    files.insert(
        "tiny/lesson.toml".into(),
        LESSON.replace("project = \"@blank\"", topic),
    );
    files.insert(
        "other/lesson.toml".into(),
        LESSON.replace("id = \"tiny\"", "id = \"other\""),
    );
    d.app.learn.use_files(files);
    assert!(d.app.learn.chip("terminals").is_some(), "no lesson runs");
    d.app.start_lesson("other");
    d.frame();
    assert_eq!(d.app.learn.running(), Some("other"));
    assert!(
        d.app.learn.chip("terminals").is_none(),
        "another lesson runs"
    );
}

#[test]
fn reset_progress_waits_for_the_second_click() {
    let (_dir, mut d) = drive();
    d.app.learn.window = true;
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.app.learn.confirm_reset = true;
    for _ in 0..3 {
        d.frame();
    }
    assert!(
        d.app.learn.progress().of("tiny").is_some(),
        "drawing the question changes nothing"
    );
    d.app.learn.reset_progress();
    assert!(d.app.learn.progress().of("tiny").is_none());
    assert!(!d.app.learn.confirm_reset, "the question closes");
}

#[test]
fn open_finished_version_opens_the_finished_drawing_on_the_last_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("placing-parts");
    d.frame();
    assert!(
        !d.app.card().unwrap().can_open_finished,
        "not offered on the first step"
    );
    let steps = d.app.learn.run.as_ref().unwrap().progress().1;
    for _ in 1..steps {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    d.frame();
    assert!(
        d.app.card().unwrap().can_open_finished,
        "offered at the end"
    );
    assert!(d.app.learn_open_finished());
    d.frame();
    // The last step was behind the person, so the lesson is done and recorded (B7-494).
    let progress = d.app.learn.progress().of("placing-parts").unwrap();
    assert!(progress.completed.is_some(), "{progress:?}");
    assert!(d.app.learn.run.is_some(), "the lesson stays open");
    let name = d.doc().project().info().name.clone();
    assert!(name.starts_with("Finished:"), "{name}");
    assert!(d.doc().project().symbols().count() > 0);
    // The card leads back to the learner's own drawing, and the lesson is still open.
    assert!(d.app.card().unwrap().viewing_finished);
    assert!(d.app.learn_back_to_my_work());
    d.frame();
    assert!(d.app.learn.run.is_some(), "the lesson stays open");
    let mine = d.doc().project().info().name.clone();
    assert!(!mine.starts_with("Finished:"), "{mine}");
    assert!(!d.app.card().unwrap().viewing_finished);
    // The card's two new words are translated (the Learn window has no language switch yet).
    d.app.learn.lang = novo_learn::Lang::Nl;
    assert_eq!(d.app.learn.say("back_to_mine"), "Terug naar mijn werk");
    assert_eq!(d.app.learn.say("open_finished"), "Afgeronde versie openen");
}

/// Guard (lesson walk L3-09, L3-10): the drawing kept for "Back to my work" must not follow the
/// learner into the next lesson, and the lesson's own scratch drawing is never asked about.
#[test]
fn a_lessons_scratch_drawing_is_never_asked_about_and_back_to_my_work_does_not_outlive_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("placing-parts");
    d.frame();
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    assert!(d.app.is_dirty(), "the learner changed the lesson's drawing");
    let steps = d.app.learn.run.as_ref().unwrap().progress().1;
    for _ in 1..steps {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    d.frame();
    // L3-10: no "Save changes?" for the lesson's own drawing.
    d.app.learn_open_finished_asking();
    d.frame();
    assert!(!d.app.modal_open(), "no Save changes? question");
    assert!(
        d.app.card().unwrap().viewing_finished,
        "the finished drawing opened"
    );
    // L3-09: starting the next lesson ends "Back to my work".
    d.app.start_lesson("placing-parts");
    d.frame();
    assert!(
        !d.app.modal_open(),
        "no question after the finished version either"
    );
    assert!(
        !d.app.card().unwrap().viewing_finished,
        "a stale Back to my work shows on the new lesson"
    );
    assert!(d.app.learn.my_work.is_none());
}

/// Guard (lesson walk L8-09): the wire tool the last step left on ends with the lesson.
#[test]
fn the_wire_tool_does_not_outlive_the_lesson() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.canvas.schematic().unwrap().editor.begin_wire();
    let steps = d.app.learn.run.as_ref().unwrap().progress().1;
    for _ in 0..steps {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    d.frame();
    d.frame();
    assert_eq!(
        d.app.learn.run.as_ref().unwrap().phase(),
        novo_learn::Phase::Finished
    );
    assert!(
        !d.app.canvas.schematic().unwrap().editor.tool_active(),
        "the wire tool is still on under the Done card"
    );
}

#[test]
fn the_inspector_keeps_above_the_lesson_card_at_1366() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    let size = eframe::egui::vec2(1366.0, 768.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let k = d.place("km3", 80.0, 96.0);
    d.editor_leave();
    // In a lesson the Inspector waits after a placement: selecting it again is what opens it.
    if let Some(view) = d.app.canvas.schematic() {
        view.canvas.selection.clear();
    }
    d.frame_sized(size, Vec::new());
    d.select(k);
    for _ in 0..6 {
        d.frame_sized(size, Vec::new());
    }
    let rect = |name: &str| {
        d.ctx
            .memory(|m| m.area_rect(crate::app::panel::id(name)))
            .unwrap_or_else(|| panic!("{name} is not shown"))
    };
    let (card, inspector) = (rect("lesson_card"), rect("inspector"));
    assert!(
        inspector.max.y <= card.min.y || inspector.max.x <= card.min.x,
        "the inspector {inspector:?} covers the lesson card {card:?}"
    );
}

#[test]
fn starting_a_lesson_clears_the_search_so_learn_reopens_on_its_home_page() {
    let (_dir, mut d) = drive();
    d.app.learn.filter = "wheel".into();
    d.app.start_lesson("tiny");
    assert!(d.app.learn.filter.is_empty());
}

#[test]
fn page_down_changes_the_page_with_the_pointer_on_the_lesson_card() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    let size = eframe::egui::vec2(1366.0, 768.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "page.new", None);
    d.app.run_command(&ctx, "nav.previous_page", None);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    let first = d.app.current_page().expect("a page");
    let card = d
        .ctx
        .memory(|m| m.area_rect(crate::app::panel::id("lesson_card")))
        .expect("the card is shown");
    let key = |pressed| eframe::egui::Event::Key {
        key: eframe::egui::Key::PageDown,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: eframe::egui::Modifiers::NONE,
    };
    d.frame_sized(size, vec![eframe::egui::Event::PointerMoved(card.center())]);
    d.frame_sized(size, vec![key(true), key(false)]);
    d.frame_sized(size, Vec::new());
    assert_ne!(
        d.app.current_page(),
        Some(first),
        "Page Down is taken with the pointer on the card"
    );
}

/// The Delete key goes straight to the editor, which a lesson did not hear: "select it and press
/// Delete" never ticked.
#[test]
fn the_delete_key_on_the_drawing_ticks_a_delete_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let mut lesson = files();
    lesson.insert(
        "tiny/lesson.toml".into(),
        LESSON.replace("command = \"view.fit\"", "command = \"edit.delete\""),
    );
    d.app.learn.use_files(lesson);
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("tiny");
    let size = eframe::egui::vec2(1366.0, 768.0);
    d.frame_sized(size, Vec::new());
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame_sized(size, Vec::new());
    d.place("mcb3", 60.0, 60.0);
    for _ in 0..3 {
        d.frame_sized(size, Vec::new());
    }
    assert_eq!(step(&d), "fit");
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "edit.select_all", None);
    let over = eframe::egui::Event::PointerMoved(eframe::egui::pos2(500.0, 400.0));
    d.frame_sized(size, vec![over]);
    let key = |pressed| eframe::egui::Event::Key {
        key: eframe::egui::Key::Delete,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: eframe::egui::Modifiers::NONE,
    };
    d.frame_sized(size, vec![key(true), key(false)]);
    for _ in 0..2 {
        d.frame_sized(size, Vec::new());
    }
    assert_eq!(d.doc().project().symbols().count(), 0, "deleted");
    assert_eq!(step(&d), "pause", "the delete ticked the step");
}

#[test]
fn skip_does_the_step_so_the_steps_after_it_find_their_parts() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("placing-parts");
    d.frame();
    let ctx = d.ctx.clone();
    let placed = |d: &Drive| d.doc().project().symbols().count();
    let before = placed(&d);
    // Skip each step in turn: the ones with a solve place the parts the
    // later steps point at.
    for _ in 0..12 {
        if d.app.learn.run.is_none() {
            break;
        }
        d.app.learn_skip(&ctx);
        d.frame();
    }
    assert!(
        placed(&d) > before,
        "skipping did the steps: {before} -> {}",
        placed(&d)
    );
}

#[test]
fn a_challenge_gives_its_hints_one_at_a_time_and_is_solved_by_the_fix() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("motor-wont-hold");
    d.frame();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.live", None);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "hold", "the goal step is open");
    let card = d.app.card().unwrap();
    assert!(card.challenge);
    assert_eq!((card.hints_open.len(), card.hints_total), (0, 3));
    d.app.learn_open_hint();
    d.app.learn_open_hint();
    let card = d.app.card().unwrap();
    assert_eq!(card.hints_open.len(), 2, "two of three hints are open");
    for _ in 0..5 {
        d.app.learn_open_hint();
    }
    assert_eq!(d.app.card().unwrap().hints_open.len(), 3);
    // The fault is real: pressing start without repairing anything does not
    // satisfy the goal; with the repair (the step's whole solve) it does.
    let solve = d
        .app
        .learn
        .run
        .as_ref()
        .unwrap()
        .step()
        .unwrap()
        .solve
        .clone();
    // The last op presses start; the ones before it rewire the holding contact.
    let press = solve.last().unwrap().clone();
    d.replay_op(&press).unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "hold", "start alone drops out again");
    for op in &solve {
        d.replay_op(op).unwrap();
    }
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "stop", "the repaired holding contact holds");
}

#[test]
fn the_broken_contactor_challenge_only_ticks_after_the_wire_is_drawn() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("coil-wont-pull-in");
    d.frame();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.live", None);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "pull-in");
    let solve = d
        .app
        .learn
        .run
        .as_ref()
        .unwrap()
        .step()
        .unwrap()
        .solve
        .clone();
    d.replay_op(&solve[1]).unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(
        step(&d),
        "pull-in",
        "start does nothing while the wire is missing"
    );
    d.replay_op(&solve[0]).unwrap();
    d.replay_op(&solve[1]).unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "stop-first", "with the wire the coil pulls in");
    // F17-1: the press that passed the goal must not also pass the hold step.
    let ops = |d: &Drive| {
        d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .step()
            .unwrap()
            .solve
            .clone()
    };
    let stop = ops(&d);
    d.replay_op(&stop[0]).unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "hold");
    let ticked = |d: &Drive| d.app.learn.run.as_ref().unwrap().phase() == novo_learn::Phase::Ticked;
    assert!(!ticked(&d), "the hold step waits for a new press of start");
    let start = ops(&d);
    d.replay_op(&start[0]).unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert!(ticked(&d), "the contactor holds after start is released");
}

#[test]
fn a_lesson_about_something_else_keeps_the_design_checks_quiet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("motor-starter");
    d.frame();
    assert!(
        d.app.shown_problems().is_empty(),
        "the motor starter's sample warnings are not shown"
    );
    d.app.start_lesson("design-checks");
    d.frame();
    assert!(
        !d.app.shown_problems().is_empty(),
        "the lesson about the checks shows them"
    );
}

#[test]
fn a_challenge_keeps_its_ring_back_until_the_hints_are_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("motor-wont-hold");
    d.frame();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.live", None);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "hold");
    assert!(d.app.learn_point_hidden(), "no ring before any hint");
    d.app.learn_open_hint();
    assert!(
        d.app.learn_point_hidden(),
        "one hint of three is not enough"
    );
    d.app.learn_show_me();
    assert!(!d.app.learn_point_hidden(), "Show me asks for the ring");
    d.app.learn_restart();
    d.frame();
    assert!(!d.app.learn_point_hidden(), "the live step has no hints");
}

#[test]
fn doing_a_challenge_for_the_learner_ends_with_shown_not_solved() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("motor-wont-hold");
    d.frame();
    let ctx = d.ctx.clone();
    assert!(!d.app.learn.helped);
    for _ in 0..6 {
        d.app.learn_skip(&ctx);
        // A step the button does with the pointer takes frames.
        for _ in 0..600 {
            if !d.app.learn_hand_busy() {
                break;
            }
            d.frame();
        }
        for _ in 0..3 {
            d.frame();
        }
        if d.app.card().is_some_and(|c| c.finished) {
            break;
        }
    }
    let card = d.app.card().unwrap();
    assert!(card.finished, "the lesson ran to its end");
    assert!(card.helped, "the card knows the repair was shown");
    assert!(card.explain.contains("holding contact"), "{}", card.explain);
    assert_eq!(card.next_lessons.len(), 1, "a next challenge is offered");
}

#[test]
fn a_lesson_already_done_is_not_offered_as_next() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    let finish = |d: &mut Drive, id: &str| {
        d.app.start_lesson(id);
        d.frame();
        let ctx = d.ctx.clone();
        for _ in 0..40 {
            d.app.learn_skip(&ctx);
            for _ in 0..3 {
                d.frame();
            }
            if d.app.card().is_some_and(|c| c.finished) {
                return;
            }
        }
        panic!("{id} did not end");
    };
    finish(&mut d, "motor-wont-hold");
    let next = d.app.card().unwrap().next_lessons[0].0.clone();
    finish(&mut d, &next);
    finish(&mut d, "motor-wont-hold");
    let offered = d.app.card().unwrap().next_lessons;
    assert!(offered.iter().all(|(id, _)| *id != next), "{offered:?}");
}

#[test]
fn the_done_card_offers_no_draft_lesson() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("alu-305-io-list-spares");
    d.frame();
    let ctx = d.ctx.clone();
    for _ in 0..40 {
        if d.app.card().is_some_and(|c| c.finished) {
            break;
        }
        d.app.learn_skip(&ctx);
        for _ in 0..3 {
            d.frame();
        }
    }
    let card = d.app.card().unwrap();
    assert!(card.finished, "the lesson ran to its end");
    for (id, _) in &card.next_lessons {
        assert!(
            d.app
                .learn
                .catalog
                .visible(false)
                .any(|e| &e.lesson.id == id),
            "{id} is a draft, the picker does not list it"
        );
    }
}

#[test]
fn a_challenge_that_was_shown_or_skipped_never_ends_on_solved() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("motor-wont-hold");
    d.frame();
    assert!(!d.app.card().unwrap().helped);
    d.app.learn_show_me();
    assert!(d.app.card().unwrap().helped, "Show me counts as shown");
    d.app.start_lesson("motor-wont-hold");
    d.frame();
    assert!(!d.app.card().unwrap().helped, "a new run starts clean");
    d.app.learn_move(crate::app::learn::Move::Skip);
    assert!(d.app.card().unwrap().helped, "a plain skip counts as shown");
}

#[test]
fn the_bypassed_stop_button_only_stops_the_motor_once_the_contact_is_rewired() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("motor-wont-stop");
    d.frame();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.live", None);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "run");
    let solve = |d: &Drive| {
        d.app
            .learn
            .run
            .as_ref()
            .unwrap()
            .step()
            .unwrap()
            .solve
            .clone()
    };
    d.replay_op(&solve(&d)[0]).unwrap();
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "stop", "start holds the contactor in");
    let ops = solve(&d);
    // Stop with the contact still above it: the coil stays on, the step stays open.
    let press = ops.last().unwrap();
    d.replay_op(press).unwrap();
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "stop", "a bypassed stop button stops nothing");
    // Delete the wrong wire, draw the right one and press stop again.
    for op in &ops {
        d.replay_op(op).unwrap();
    }
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "fixed-reading", "the repaired circuit stops");
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    assert!(
        d.app.card().is_some_and(|c| c.finished),
        "the reading step ends the lesson"
    );
}

#[test]
fn a_prediction_step_waits_for_an_answer_and_says_whether_it_was_right() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.app.start_lesson("predict-the-starter");
    d.frame();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "sim.live", None);
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(step(&d), "guess-hold", "the question is open");
    for _ in 0..3 {
        d.frame();
    }
    assert_eq!(step(&d), "guess-hold", "nothing ticks it but an answer");
    let card = d.app.card().unwrap();
    let predict = card.predict.as_ref().expect("the card shows the question");
    assert_eq!(predict.options.len(), 3);
    assert_eq!(predict.chosen, None);
    // A wrong guess still moves on, and the card says so.
    d.app.learn_predict(0).unwrap();
    let card = d.app.card().unwrap();
    let predict = card.predict.as_ref().unwrap();
    assert_eq!(predict.chosen, Some(0));
    assert_ne!(predict.chosen, Some(predict.answer), "that guess was wrong");
    for _ in 0..4 {
        d.frame();
    }
    assert_eq!(
        step(&d),
        "guess-hold",
        "the answer stays on show until Next"
    );
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    assert_eq!(step(&d), "guess-lamp", "an answer ticks the question");
    // The lamp question comes before the pump runs: answer it too.
    assert!(d.app.card().unwrap().predict.is_some(), "the lamp question");
    d.app.learn_predict(0).unwrap();
    for _ in 0..4 {
        d.frame();
    }
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    assert_eq!(
        step(&d),
        "see-hold",
        "the second answer ticks the lamp question"
    );
    assert!(d.app.card().unwrap().predict.is_none(), "no question here");
    assert!(d.app.learn_predict(1).is_err(), "no question to answer");
}

/// A debug build panics on an anchor the shell draws but `ANCHORS` lacks
/// (`whats_new.pill` did, and crashed every debug start-up). Scan the
/// sources so the next one fails here, with its name.
#[test]
fn every_anchor_the_shell_registers_is_in_the_list() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut missing = Vec::new();
    let mut dirs = vec![src];
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || name.contains("_tests") || name == "tests.rs" {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for call in ["anchor(\"", "anchor_response(\""] {
                for (at, _) in text.match_indices(call) {
                    let rest = &text[at + call.len()..];
                    let id = &rest[..rest.find('"').unwrap()];
                    if !crate::app::learn::ANCHORS.contains(&id) {
                        missing.push(format!("{id} ({name})"));
                    }
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "anchors drawn but not in ANCHORS: {missing:?}"
    );
}

#[test]
fn the_suite_draws_with_every_real_lesson_at_both_sizes_and_a_small_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.window = true;
    let paths: Vec<String> = d
        .app
        .learn
        .catalog
        .paths
        .iter()
        .map(|p| p.id.clone())
        .collect();
    let tracks: Vec<String> = d
        .app
        .learn
        .catalog
        .tracks
        .iter()
        .map(|t| t.id.clone())
        .collect();
    assert!(!paths.is_empty() && !tracks.is_empty());
    for size in [
        eframe::egui::vec2(1366.0, 768.0),
        eframe::egui::vec2(1920.0, 1080.0),
        eframe::egui::vec2(640.0, 480.0),
    ] {
        d.app.learn.only_path = None;
        d.app.learn.only_track = None;
        d.frame_sized(size, vec![]);
        for p in &paths {
            d.app.learn.only_path = Some(p.clone());
            d.frame_sized(size, vec![]);
        }
        d.app.learn.only_path = None;
        for t in &tracks {
            d.app.learn.only_track = Some(t.clone());
            d.frame_sized(size, vec![]);
        }
        d.app.learn.only_track = None;
        d.app.learn.level = Some(novo_learn::lesson::Level::Advanced);
        d.app.learn.filter = "cab".into();
        d.frame_sized(size, vec![]);
        d.app.learn.level = None;
        d.app.learn.filter.clear();
    }
    assert!(d.app.learn.window, "drawing never closes it");
}

#[test]
fn the_level_chip_narrows_the_lessons_and_a_prerequisite_never_blocks() {
    let (_dir, mut d) = drive();
    let home = crate::app::learn::suite::Section::Home;
    assert_eq!(d.app.suite_matches(&home, &[]).len(), 1);
    d.app.learn.level = Some(novo_learn::lesson::Level::Advanced);
    assert!(d.app.suite_matches(&home, &[]).is_empty());
    d.app.learn.level = None;
    assert_eq!(d.app.suite_matches(&home, &["tiny".to_owned()]).len(), 1);
    assert!(d.app.suite_matches(&home, &["zzz".to_owned()]).is_empty());
}

#[test]
fn skip_runs_a_cabinet_step_in_the_live_app() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("cabinet-layout");
    d.frame();
    let ctx = d.ctx.clone();
    let placements = |d: &Drive| {
        let project = d.doc().project();
        project
            .structures()
            .find(|s| s.enclosure)
            .and_then(|s| novo_layout::model::load(project, s.id))
            .map_or(0, |l| l.placements.len())
    };
    // Open the Cabinet, read the screen, then the drag step: the solve places -F1.
    for _ in 0..3 {
        d.app.learn_skip(&ctx);
        d.frame();
    }
    assert_eq!(placements(&d), 1, "Do it for me placed -F1 on the plate");
}

#[test]
fn the_place_all_shortcut_ticks_the_click_step_like_the_button() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("cabinet-layout");
    d.frame();
    let ctx = d.ctx.clone();
    for _ in 0..30 {
        let at_place_all = d
            .app
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .is_some_and(|s| s.id == "place-all");
        if at_place_all {
            break;
        }
        d.app.learn_skip(&ctx);
        d.frame();
    }
    d.frame();
    d.app.run_command(&ctx, "cabinet.place-all", None);
    d.frame();
    d.frame();
    let phase = d.app.learn.run.as_ref().map(|r| r.phase());
    assert_eq!(phase, Some(novo_learn::Phase::Ticked), "the step is ticked");
}

#[test]
fn the_command_field_row_for_the_lesson_names_the_lesson_like_the_help_menu() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "help.next_lesson", None);
    d.frame();
    d.app.wb.field.open(novo_workflow::palette::Mode::All, None);
    d.app.wb.field.type_text("continue lesson");
    d.frame();
    let rows = d.app.with_field(|field, sources| field.rows(sources));
    let row = rows
        .iter()
        .find(|r| {
            matches!(
                r.target,
                novo_workflow::palette::Target::Command("help.next_lesson")
            )
        })
        .expect("`continue lesson` finds the lesson command");
    assert_eq!(row.label, "Continue lesson: Tiny lesson");
}

/// Runs the lesson `lesson` to the step `step` (skipping what comes before).
fn lesson_at_step(d: &mut Drive, dir: &std::path::Path, lesson: &str, step: &str) {
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.join("learn.json"));
    d.app.start_lesson(lesson);
    d.frame();
    let ctx = d.ctx.clone();
    for _ in 0..30 {
        let here = d
            .app
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .is_some_and(|s| s.id == step);
        if here {
            break;
        }
        d.app.learn_skip(&ctx);
        d.frame();
    }
    d.frame();
}

#[test]
fn a_rail_click_on_the_test_tab_ticks_the_click_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at_step(&mut d, dir.path(), "wire-test", "tab");
    let ctx = d.ctx.clone();
    d.app.workspace_rail_click(&ctx, "rail.cm_test");
    d.frame();
    d.frame();
    let phase = d.app.learn.run.as_ref().map(|r| r.phase());
    assert_eq!(phase, Some(novo_learn::Phase::Ticked));
}

#[test]
fn a_rail_click_on_plate_setup_ticks_the_click_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    lesson_at_step(&mut d, dir.path(), "enclosure-door-and-depth", "open-panel");
    let ctx = d.ctx.clone();
    d.app.rail_cabinet_click(&ctx, "cabinet.plate");
    d.frame();
    d.frame();
    let phase = d.app.learn.run.as_ref().map(|r| r.phase());
    assert_eq!(phase, Some(novo_learn::Phase::Ticked));
}

/// With default docking on, the lesson card is a pane of the right strip and
/// reserves no corner for the other panels.
#[test]
fn the_lesson_card_opens_docked_and_reserves_no_corner() {
    let (_dir, mut d) = drive();
    crate::app::panel_dock::set_dialogs_dock_by_default(&d.ctx, true);
    d.app.start_lesson("tiny");
    let size = eframe::egui::vec2(1366.0, 768.0);
    for _ in 0..8 {
        d.frame_sized(size, Vec::new());
    }
    assert!(
        crate::app::panel_dock::slot_of(&d.ctx, "lesson_card").is_some(),
        "the lesson card is a docked pane"
    );
    assert_eq!(crate::app::panel::reserved_bottom_right(&d.ctx), 0.0);
    assert!(
        d.app.learn.card_pos.is_some(),
        "the pointer still has a card to start from"
    );
}

/// Walk R6-2: the "Lesson: next step" command (Ctrl+K) moves the card one step, not two.
#[test]
fn the_next_step_command_moves_one_step() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.frame();
    assert_eq!(step(&d), "hello");
    d.app.wb.queued.push("learn.next");
    d.frame();
    d.frame();
    assert_eq!(step(&d), "place", "one press, one step");
}

/// B5-42: the last lesson of a course says the course is finished; other lessons do not.
#[test]
fn the_last_lesson_of_a_course_says_so() {
    let lv = crate::app::lesson::verify_cables_tests::Lv::start("placing-parts");
    let learn = &lv.d.app.learn;
    let course = learn
        .catalog
        .programmes
        .iter()
        .flat_map(|p| p.courses.iter())
        .find_map(|c| {
            let path = learn
                .catalog
                .paths
                .iter()
                .find(|p| Some(&p.id) == c.path.as_ref())?;
            let ids: Vec<String> = learn
                .catalog
                .path_lessons(path, learn.show_drafts)
                .map(|e| e.lesson.id.clone())
                .collect();
            (ids.len() > 1).then_some(ids)
        });
    let ids = course.expect("a shipped course has two lessons");
    let mut lv = lv;
    let last = ids.last().unwrap();
    // Nothing of the course is done yet: its last lesson does not finish it (B7-492).
    assert!(lv.d.app.learn_course_end(last).0.is_none());
    assert_eq!(
        lv.d.app.learn_next_in_course(&ids[0]).as_ref(),
        Some(&ids[1])
    );
    for id in &ids {
        let version = lv.d.app.learn.catalog.get(id).unwrap().lesson.version;
        lv.d.app.learn.progress.lessons.insert(
            id.clone(),
            novo_learn::progress::LessonProgress {
                version,
                completed: Some("2026-01-01".into()),
                ..Default::default()
            },
        );
    }
    assert!(lv.d.app.learn_course_end(last).0.is_some());
    assert!(lv.d.app.learn_course_end(&ids[0]).0.is_none());
    assert_eq!(lv.d.app.learn_next_in_course(&ids[0]), None);
}

/// B5-42: a skipped step can be reached again from the Done card.
#[test]
fn the_done_card_goes_back_to_a_skipped_step() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.app.learn_move(crate::app::learn::Move::Skip);
    d.app.learn_back_to(1);
    assert_eq!(step(&d), "place");
}

#[test]
fn a_lesson_start_closes_the_windows_left_open() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.run_command(&ctx, "wires.numbering", None);
    d.frame();
    assert!(d.app.wb.engineering.numbering.is_some());
    d.app.start_lesson("tiny");
    d.app.answer_save_changes(&ctx, Some(false));
    d.frame();
    assert!(d.app.wb.engineering.numbering.is_none());
}

/// Walk rows R2B51-7, R2B54-6 and SO-08: a lesson never opened is offered as Start, one left
/// part way as Continue, and the line under Learn says what it is.
#[test]
fn the_learn_home_says_start_until_the_offered_lesson_is_begun() {
    let (_dir, mut d) = drive();
    let entry = d.app.learn.level_offer().expect("a lesson is offered");
    assert_eq!(d.app.learn.offer_word(&entry), "Start");
    assert!(d.app.learn.offer_line(&entry).starts_with("Next lesson: "));
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    let entry = d.app.learn.level_offer().expect("a lesson is offered");
    assert_eq!(d.app.learn.offer_word(&entry), "Continue");
    assert_eq!(d.app.learn.offer_line(&entry), "You were on: Tiny lesson");
}

/// Walk batches 51 and 61: a lesson left part way comes back after a restart at its step with the
/// learner's own drawing, and opening another file keeps the lesson and its card.
#[test]
fn a_lesson_resumes_after_a_restart_with_the_learners_drawing() {
    let (dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "fit");
    let drawn = d.doc().project().symbols().count();
    assert!(drawn > 0);
    drop(d);

    let mut d = Drive::new(&dir.path().join("untitled2"));
    d.app.learn.use_files(files());
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    assert_eq!(
        d.app.learn.level_offer().map(|e| e.lesson.id.clone()),
        Some("tiny".to_owned()),
        "Continue offers the lesson left part way"
    );
    d.app.start_lesson("tiny");
    d.frame();
    assert_eq!(step(&d), "fit", "the step it was left at");
    assert_eq!(
        d.doc().project().symbols().count(),
        drawn,
        "the own drawing"
    );

    // Another file opened mid-lesson keeps the lesson, and does not overwrite the kept drawing.
    d.app.backend.new_project("Someone else's").unwrap();
    d.app.document_replaced();
    d.frame();
    d.frame();
    assert_eq!(step(&d), "fit", "the card stays");
    d.app.learn_restart();
    d.frame();
    assert_eq!(step(&d), "hello", "Restart is fresh");
    assert_eq!(d.doc().project().symbols().count(), 0);
}

/// A finished lesson restarted and left part way comes back at its step with the drawing.
#[test]
fn a_finished_lesson_left_after_restart_resumes_with_the_drawing() {
    let (dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    for _ in 0..3 {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    d.frame();
    d.app.learn_restart_pressed();
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    d.frame();
    d.place("mcb3", 60.0, 60.0);
    d.frame();
    d.frame();
    assert_eq!(step(&d), "fit");
    let drawn = d.doc().project().symbols().count();
    assert!(drawn > 0);
    drop(d);

    let mut d = Drive::new(&dir.path().join("untitled2"));
    d.app.learn.use_files(files());
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    let entry = d.app.learn.level_offer().expect("a lesson is offered");
    assert_eq!(entry.lesson.id, "tiny");
    assert_eq!(d.app.learn.offer_word(&entry), "Continue");
    d.app.start_lesson("tiny");
    d.frame();
    assert_eq!(step(&d), "fit", "the step it was left at");
    assert_eq!(d.doc().project().symbols().count(), drawn, "the drawing");
}

/// "Do again" on a finished lesson that was stepped back starts over, in a fresh copy.
#[test]
fn a_finished_lesson_stepped_back_starts_over() {
    let (_dir, mut d) = drive();
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Next);
    for _ in 0..3 {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    d.frame();
    d.app.learn_move(crate::app::learn::Move::Back);
    d.frame();
    let entry = d.app.learn.level_offer().expect("a lesson is offered");
    assert!(!d.app.learn.progress().part_way(&entry.lesson));
    d.app.start_lesson("tiny");
    d.frame();
    assert_eq!(step(&d), "hello");
}

/// A course an add-on brings stands in no level: its finished lesson leads to the course page.
#[test]
fn an_add_on_course_has_its_own_overview() {
    let (_dir, mut d) = drive();
    let mut files = files();
    let lesson = LESSON.replace(
        "track = \"basics\"",
        "track = \"basics\"\npaths = [{ id = \"kit\", order = 1 }]",
    );
    files.insert("tiny/lesson.toml".into(), lesson);
    files.insert(
        "paths/kit.toml".into(),
        "id = \"kit\"\norder = 1\ntitle = \"Kit course\"\nsummary = \"From a kit.\"\n".into(),
    );
    d.app.learn.use_files(files);
    d.app.start_lesson("tiny");
    d.frame();
    d.app.learn_overview();
    d.frame();
    assert_eq!(d.app.learn.only_path.as_deref(), Some("kit"));
    assert!(d.app.learn.window);
}

/// The lists stay sorted, so that two pull requests adding entries touch different lines.
#[test]
fn anchor_signal_and_label_lists_are_sorted() {
    use crate::app::learn::labels::ANCHOR_LABELS;
    use crate::app::learn::{ANCHORS, SIGNALS};
    let labels: Vec<&str> = ANCHOR_LABELS.iter().map(|(id, _)| *id).collect();
    for (name, list) in [
        ("ANCHORS", ANCHORS),
        ("SIGNALS", SIGNALS),
        ("ANCHOR_LABELS", &labels[..]),
    ] {
        for pair in list.windows(2) {
            assert!(
                pair[0] < pair[1],
                "{name}: keep the list sorted, `{}` goes before `{}`",
                pair[1],
                pair[0]
            );
        }
    }
}

/// "Do it for me" leaves the app as the learner would: the steps that put a
/// part on the pointer still have it there, and the next click places it.
#[test]
fn do_it_for_me_leaves_the_part_on_the_pointer() {
    for (lesson, step) in [
        ("first-parts", "name-breaker"),
        ("first-supply", "feed-by-name"),
        ("interruption-points", "pick-second"),
        ("placing-parts", "type-mcb"),
        ("potentials", "feed-from-wheel"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        d.app.learn.reload();
        d.app.learn.use_progress_file(dir.path().join("learn.json"));
        d.app.start_lesson(lesson);
        d.frame();
        d.frame();
        let ctx = d.ctx.clone();
        let open = |d: &Drive| {
            d.app
                .learn
                .run
                .as_ref()
                .and_then(|r| r.step())
                .map(|s| s.id.clone())
                .unwrap_or_default()
        };
        for _ in 0..12 {
            if open(&d) == step {
                break;
            }
            d.app.learn_skip(&ctx);
            d.frame();
        }
        assert_eq!(open(&d), step, "{lesson}");
        d.app.learn_skip(&ctx);
        d.frame();
        d.frame();
        let armed = d
            .app
            .canvas
            .schematic()
            .is_some_and(|view| matches!(view.editor.tool(), novo_editor::Tool::Place(_)));
        assert!(armed, "{lesson}: nothing on the pointer after step {step}");
        let before = d.doc().project().symbols().count();
        d.click(novo_core::Point::new(300.0, 200.0));
        d.frame();
        assert_eq!(
            d.doc().project().symbols().count(),
            before + 1,
            "{lesson}: the next click places the part"
        );
    }
}

#[test]
fn every_key_in_a_lesson_names_a_command() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/lessons");
    let keymap = novo_workflow::keymap::Keymap::workflow();
    let mut unknown = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let Ok(text) = std::fs::read_to_string(entry.path().join("lesson.toml")) else {
            continue;
        };
        // Comment lines may write the markup without an id.
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        for part in lines.join("\n").split("{key:").skip(1) {
            let id = part.split('}').next().unwrap_or_default();
            if keymap.shortcut_text(id).is_none()
                && !novo_workflow::commands::COMMANDS.iter().any(|c| c.id == id)
            {
                unknown.push(format!("{}: {id}", entry.file_name().to_string_lossy()));
            }
        }
    }
    assert!(unknown.is_empty(), "unknown {{key:}} ids: {unknown:#?}");
}

/// "Do it for me" on a step whose solve starts with Escape does the rest of the step (it used to
/// stop at the key and only skip the step).
#[test]
fn do_it_for_me_does_a_step_that_starts_with_escape() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.start_lesson("calc-load-from-power");
    d.frame();
    while d
        .app
        .learn
        .run
        .as_ref()
        .and_then(|r| r.step())
        .is_some_and(|s| s.id != "bigger")
    {
        d.app.learn_move(crate::app::learn::Move::Skip);
    }
    let ctx = d.ctx.clone();
    d.app.learn_skip(&ctx);
    let project = d.app.backend.document().unwrap().project();
    let loads: Vec<_> = project
        .wires()
        .filter_map(|w| w.properties.get("load_current_a"))
        .collect();
    assert_eq!(loads, [&novo_core::Value::Float(8.1)]);
}

/// The menus one line names, as a `{ui:menu.X}` token or in plain words ("the Check menu",
/// "het menu Check").
fn menus_named(line: &str) -> Vec<&'static str> {
    novo_workflow::menus::MENUS
        .into_iter()
        .filter(|m| {
            [
                format!("{{ui:menu.{m}}}"),
                format!("{m} menu"),
                format!("menu {m}"),
            ]
            .iter()
            .any(|p| line.contains(p.as_str()))
        })
        .collect()
}

/// The commands one line names with a `{ui:cmd.Y}` token.
fn commands_named(line: &str) -> Vec<&str> {
    line.split("{ui:cmd.")
        .skip(1)
        .filter_map(|p| p.split('}').next())
        .collect()
}

/// Whether a learner who opens `menu` finds `id` there, or finds the centre the line names.
fn menu_leads_to(menu: &str, id: &str, line: &str) -> bool {
    use novo_workflow::{centres::Centre, commands, menus};
    let holds = |id: &str| commands::get(id).and_then(menus::place).map(|p| p.menu) == Some(menu);
    holds(id)
        || Centre::of(id).is_some_and(|c| {
            // The centre is named by its title or by the command that opens it.
            holds(c.opener())
                && (line.contains(c.title())
                    || line.contains(&format!("{{ui:cmd.{}}}", c.opener())))
        })
}

/// A How line or hint that says "open this menu and choose that" must be true: commands move
/// to centres, rails and drawers, and the lesson text does not follow by itself.
#[test]
fn lessons_name_only_menus_that_hold_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    let mut wrong = Vec::new();
    for entry in &d.app.learn.catalog.entries {
        for step in &entry.lesson.steps {
            let lines = [&step.how, &step.how_nl, &step.hints, &step.hints_nl];
            for line in lines.into_iter().flatten() {
                let named = menus_named(line);
                if named.is_empty() {
                    continue;
                }
                for id in commands_named(line) {
                    if !named.iter().any(|menu| menu_leads_to(menu, id, line)) {
                        wrong.push(format!(
                            "{}/{}: the {} menu does not hold {id}",
                            entry.lesson.id,
                            step.id,
                            named.join(" or ")
                        ));
                    }
                }
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A control a step points at is off screen while its window is closed; the ring then goes to
/// what opens it.
#[test]
fn every_control_the_macro_products_lesson_points_at_is_ringed_on_a_closed_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.start_lesson("kop409-macros-as-products");
    d.frame();
    d.frame();
    let entry = d.app.learn.catalog.get("kop409-macros-as-products");
    let ids: Vec<String> = entry
        .expect("shipped")
        .lesson
        .steps
        .iter()
        .filter_map(|s| s.point.as_ref()?.ui.as_ref())
        .flat_map(|u| u.ids().into_iter().map(str::to_owned))
        .collect();
    assert!(ids.iter().any(|id| id == "macros.editor_list"));
    for id in ids {
        assert!(
            d.app.learn_anchor(&id).is_some(),
            "{id} has nothing to ring"
        );
    }
}
