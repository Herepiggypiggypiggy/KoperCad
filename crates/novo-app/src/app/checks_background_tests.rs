//! The design check on a big project runs on a worker thread, so an edit does
//! not freeze the window (`responsiveness` handoff).

use eframe::egui;

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn big_project() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols(&mut d, 1600);
    (dir, d)
}

fn add_symbols(d: &mut Drive, n: usize) {
    let page = d.app.current_page().expect("a page is shown");
    let doc = d.app.backend.document_mut().unwrap();
    doc.transact("Many symbols", |tx| {
        for i in 0..n {
            tx.place_symbol(
                page,
                "iec/contacts/no",
                novo_core::Placement::at(novo_core::Point::new(10.0 * (i % 100) as f64, 20.0)),
                vec![
                    novo_core::Pin::new("1", 0.0, 0.0),
                    novo_core::Pin::new("2", 0.0, 10.0),
                ],
                novo_core::SymbolRole::Unassigned,
            )?;
        }
        Ok(())
    })
    .unwrap();
}

/// Like [`add_symbols`] but tells the backend, as the app's edit path does, so
/// saves and autosaves include the edit.
fn add_symbols_recorded(d: &mut Drive, n: usize) {
    let page = d.app.current_page().expect("a page is shown");
    let doc = d.app.backend.document_mut().unwrap();
    let (_, changes) = doc
        .transact("Many symbols", |tx| {
            for i in 0..n {
                tx.place_symbol(
                    page,
                    "iec/contacts/no",
                    novo_core::Placement::at(novo_core::Point::new(10.0 * (i % 100) as f64, 60.0)),
                    vec![
                        novo_core::Pin::new("1", 0.0, 0.0),
                        novo_core::Pin::new("2", 0.0, 10.0),
                    ],
                    novo_core::SymbolRole::Unassigned,
                )?;
            }
            Ok(())
        })
        .unwrap();
    d.app.backend.record(&changes);
}

fn wait_for_checks(d: &mut Drive) {
    for _ in 0..400 {
        d.frame();
        if !d.app.checks_pending() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the background check never finished");
}

#[test]
fn a_big_project_is_checked_in_the_background_and_the_old_answer_stays() {
    let (_dir, mut d) = big_project();
    // The first frame after the edit starts a worker; it does not wait.
    assert!(d.app.shown_problems().is_empty());
    assert!(d.app.checks_pending());
    assert!(d.app.wb.issue_ui.check_job.is_some());
    wait_for_checks(&mut d);
    let finished = d.app.wb.issue_ui.problems.as_ref().map(|(r, _)| *r);
    assert_eq!(
        finished,
        d.app.document().map(|doc| doc.project().revision())
    );
    let before = d.app.shown_problems().len();
    assert!(before > 0, "1600 unconnected symbols leave open ends");

    // An edit makes the shown list one revision old until the worker lands;
    // the old list stays visible meanwhile.
    add_symbols(&mut d, 4);
    assert_eq!(d.app.shown_problems().len(), before);
    assert!(d.app.checks_pending());
    wait_for_checks(&mut d);
    assert!(d.app.shown_problems().len() > before);
}

#[test]
fn exports_and_reports_wait_for_the_current_answer() {
    let (_dir, mut d) = big_project();
    let now = d.app.problems().len();
    assert!(now > 0);
    assert!(!d.app.checks_pending());
}

#[test]
fn a_small_project_is_checked_in_the_same_frame() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols(&mut d, 20);
    let _ = d.app.shown_problems();
    assert!(!d.app.checks_pending());
    assert!(d.app.wb.issue_ui.check_job.is_none());
}

/// Not a test: times the frames of a big project file (set `KOPERCAD_SCALE_FILE`)
/// in the egui test harness, no GPU. Run in release:
/// `KOPERCAD_SCALE_FILE=target/scale600.novo cargo test --release -p novo-app --lib frame_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn frame_cost_of_a_big_project() {
    let Some(file) = std::env::var_os("KOPERCAD_SCALE_FILE") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.open_path(std::path::Path::new(&file));
    let frames: usize = std::env::var("KOPERCAD_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    for i in 0..frames {
        let t = std::time::Instant::now();
        d.frame();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        if i < 6 || i + 1 == frames {
            eprintln!("frame {i}: {ms:.1} ms");
        }
        if i == 5 {
            std::thread::sleep(std::time::Duration::from_millis(1500));
        }
    }
}

#[test]
fn a_burst_of_edits_runs_one_check_at_a_time() {
    let (_dir, mut d) = big_project();
    let _ = d.app.shown_problems();
    assert_eq!(d.app.wb.issue_ui.check_started, 1);
    // Three quick edits while that run is in flight start nothing more.
    for _ in 0..3 {
        add_symbols(&mut d, 1);
        let _ = d.app.shown_problems();
    }
    assert!(
        d.app.wb.issue_ui.check_started <= 2,
        "one worker in flight, then at most one for the latest revision, saw {}",
        d.app.wb.issue_ui.check_started
    );
    wait_for_checks(&mut d);
    // Whatever order they landed in, the shown answer is for the last revision
    // and no more than one run per landing was needed.
    assert!(d.app.wb.issue_ui.check_started <= 3);
    assert!(!d.app.checks_pending());
    assert!(d.app.wb.issue_ui.check_job.is_none());
}

#[test]
fn a_dead_worker_falls_back_to_the_foreground_check() {
    let (_dir, mut d) = big_project();
    // Replace the running worker with one that died without an answer.
    let revision = d.app.document().unwrap().project().revision();
    let (tx, rx) = std::sync::mpsc::channel();
    drop(tx);
    d.app.wb.issue_ui.check_job = Some(super::checks::CheckJob { revision, rx });
    let started = d.app.wb.issue_ui.check_started;
    let _ = d.app.shown_problems();
    assert_eq!(d.app.wb.issue_ui.check_failed, Some(revision));
    // The next frame checks in the foreground: nothing keeps pulsing.
    let _ = d.app.shown_problems();
    assert!(!d.app.checks_pending());
    assert!(d.app.wb.issue_ui.check_job.is_none());
    assert_eq!(
        d.app.wb.issue_ui.check_started, started,
        "no new worker for a failed revision"
    );
}

/// The project file as the next start would read it, while the app still has
/// it open: a copy of the bytes (an open project holds the file's lock, and
/// on Windows a locked file cannot be copied, so this is Unix only).
#[cfg(unix)]
fn on_disk_while_open(path: &std::path::Path) -> String {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join("copy.novo");
    std::fs::copy(path, &copy).unwrap();
    novo_storage::ProjectFile::read(&copy).unwrap().to_json()
}

/// Gives the backend its chance to write, as the app loop does each frame.
fn write_tick(d: &mut Drive) {
    d.app.next_tick = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let ctx = d.ctx.clone();
    d.app.tick(&ctx);
}

/// A saved big project can be saved again and again while the design
/// check runs on a worker: the worker reads a snapshot, so it neither holds
/// the file nor sees half an edit, and what lands on disk is the drawing.
#[test]
fn a_saved_big_project_keeps_writing_while_a_check_runs() {
    let (dir, mut d) = big_project();
    let path = dir.path().join("plant.novo");
    assert!(d.app.save_to(&path));

    // A check is in flight for the saved revision.
    add_symbols_recorded(&mut d, 3);
    let _ = d.app.shown_problems();
    assert!(d.app.wb.issue_ui.check_job.is_some(), "a worker is running");

    // Edits and writes alternate while it runs, and after every write the
    // file is the drawing as it stands.
    for round in 0..4 {
        add_symbols_recorded(&mut d, 1);
        let _ = d.app.shown_problems();
        assert!(d.app.is_dirty(), "round {round}: the edit is unsaved");
        assert!(d.app.save_to(&path), "round {round}: the save failed");
        assert!(!d.app.is_dirty(), "round {round}: written, so not unsaved");
        #[cfg(unix)]
        assert_eq!(
            on_disk_while_open(&path),
            d.app.document().unwrap().project().to_json(),
            "round {round}"
        );
    }

    // The checks catch up without having changed the drawing.
    let before = d.app.document().unwrap().project().to_json();
    wait_for_checks(&mut d);
    assert_eq!(d.app.document().unwrap().project().to_json(), before);
    assert!(!d.app.checks_pending());

    // Closed, the file is the drawing, on every platform.
    d.app.backend.close().unwrap();
    assert_eq!(
        novo_storage::ProjectFile::read(&path).unwrap().to_json(),
        before
    );
}

/// An untitled big project autosaves to its recovery file while a check
/// runs, and a crash then offers exactly the drawing as it stood.
#[test]
fn an_untitled_big_project_autosaves_while_a_check_runs() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols_recorded(&mut d, 1600);
    let _ = d.app.shown_problems();
    assert!(d.app.wb.issue_ui.check_job.is_some(), "a worker is running");
    add_symbols_recorded(&mut d, 2);
    let _ = d.app.shown_problems();
    let project_json = d.app.document().unwrap().project().to_json();

    // The autosave interval has passed.
    d.app
        .backend
        .set_autosave_interval(std::time::Duration::ZERO);
    write_tick(&mut d);
    assert!(!d.app.autosave_failing);
    wait_for_checks(&mut d);

    // Closing with work keeps the recovery file; it holds the drawing.
    d.app.backend.close().unwrap();
    let kept = d.app.backend.unsaved_projects();
    assert_eq!(kept.len(), 1, "one project with unsaved work is kept");
    assert_eq!(
        novo_storage::ProjectFile::read(&kept[0].0)
            .unwrap()
            .to_json(),
        project_json
    );
}

#[test]
fn f8_walks_only_what_a_narrowed_problems_list_shows() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    add_symbols(&mut d, 3);
    d.app.wb.issue_ui.search = "no such problem anywhere".into();
    d.app.run_command(&ctx, "check.next_problem", None);
    d.frame();
    assert_eq!(d.app.wb.issue_ui.at, None, "nothing shown, nothing to walk");
    d.app.wb.issue_ui.search.clear();
    d.app.run_command(&ctx, "check.next_problem", None);
    d.frame();
    assert_eq!(d.app.wb.issue_ui.at, Some(0));
}

#[test]
fn enter_in_the_problem_search_walks_the_matches() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols(&mut d, 4);
    d.app.run_command(&ctx, "check.problems", None);
    d.app.wb.issue_ui.this_page = true;
    for _ in 0..3 {
        d.frame();
    }
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    d.ctx
        .memory_mut(|m| m.request_focus(egui::Id::new("problem_search")));
    d.frame();
    d.frame_with(vec![egui::Event::Text("connected".into())]);
    d.frame();
    d.frame_with(vec![key(egui::Key::Enter)]);
    d.frame();
    assert_eq!(d.app.wb.issue_ui.at, Some(0), "went to the first match");
    d.frame_with(vec![key(egui::Key::Enter)]);
    d.frame();
    assert_eq!(d.app.wb.issue_ui.at, Some(1), "and on to the next");
}

#[test]
fn f8_opens_the_folded_group_it_lands_in() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols(&mut d, 6);
    d.app.run_command(&ctx, "check.problems", None);
    d.app.wb.issue_ui.group = super::problem_groups::GroupBy::Kind;
    let keys: Vec<String> = d
        .app
        .shown_problems()
        .iter()
        .map(|p| format!("Kind:{}", p.kind.label()))
        .collect();
    d.app.wb.issue_ui.folded.extend(keys.iter().cloned());
    for _ in 0..3 {
        d.frame();
    }
    d.app.run_command(&ctx, "check.next_problem", None);
    for _ in 0..3 {
        d.frame();
    }
    let at = d.app.wb.issue_ui.flash.expect("went to a problem").0;
    assert!(
        !d.app.wb.issue_ui.folded.contains(&keys[at]),
        "the row F8 went to is shown"
    );
}

fn cabinet_flag(d: &mut Drive, severity: novo_flags::Severity, title: &str) {
    d.app.wb.flags.store.replace_source(
        &novo_flags::Source::Layout,
        vec![novo_flags::FlagDraft {
            severity,
            unchecked: false,
            source: novo_flags::Source::Layout,
            rule: title.to_owned(),
            anchors: vec![novo_flags::Anchor::Project],
            title: title.to_owned(),
            detail: novo_flags::Detail::new(["too hot".to_owned()]),
            actions: Vec::new(),
            waiver_key: None,
            life: novo_flags::Life::Live,
        }],
    );
}

fn list_with(n: usize) -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols(&mut d, n);
    d.app.run_command(&ctx, "check.problems", None);
    for _ in 0..3 {
        d.frame();
    }
    (dir, d)
}

#[test]
fn cabinet_problems_follow_the_search_and_are_in_the_copied_list() {
    let (_dir, mut d) = list_with(6);
    cabinet_flag(&mut d, novo_flags::Severity::Red, "Door hits");
    d.app.wb.issue_ui.search = "door".into();
    assert_eq!(d.app.listed_flags().len(), 1);
    assert!(
        d.app
            .problem_table()
            .contains("Error\tDoor hits: too hot\tCabinet\n")
    );
    d.app.wb.issue_ui.search = "nothing like it".into();
    assert!(d.app.listed_flags().is_empty());
    d.app.wb.issue_ui.search.clear();
    d.app.wb.issue_ui.this_page = true;
    assert!(d.app.listed_flags().is_empty(), "a plate is on no page");
    // The Cabinet's own count asks for them: a ticked "This page" must not empty it.
    let id = d
        .app
        .wb
        .flags
        .store
        .list(false)
        .iter()
        .find(|f| f.title == "Door hits")
        .unwrap()
        .id;
    d.app.wb.issue_ui.plate_only = Some(vec![id]);
    assert_eq!(d.app.listed_flags().len(), 1);
}

#[test]
fn f8_follows_the_severity_chips_and_the_grouping() {
    let (_dir, mut d) = list_with(6);
    let ctx = d.ctx.clone();
    d.app.wb.issue_ui.filter = [true, false, true];
    d.app.run_command(&ctx, "check.next_problem", None);
    d.frame();
    assert!(
        d.app.wb.issue_ui.flash.is_none(),
        "warnings are hidden, and there is nothing else"
    );
    d.app.wb.issue_ui.filter = [true; 3];
    d.app.wb.issue_ui.group = super::problem_groups::GroupBy::Kind;
    d.app.wb.issue_ui.at = None;
    assert!(!d.app.listed_problems().1.is_empty());
    let first = d.app.listed_problems().1[0].1;
    d.app.run_command(&ctx, "check.next_problem", None);
    d.frame();
    assert_eq!(d.app.wb.issue_ui.flash.expect("went").0, first);
}

#[test]
fn a_short_list_has_no_grouping_box_and_no_groups() {
    let (_dir, mut d) = list_with(1);
    d.app.wb.issue_ui.group = super::problem_groups::GroupBy::Kind;
    let (all, rows) = d.app.listed_problems();
    assert!(
        (1..super::problem_groups::TOOLS_FROM).contains(&all),
        "{all}"
    );
    assert!(rows.iter().all(|r| r.0.is_empty()));
}

/// The severity F8 lands on with only one severity switch on, on the starter example.
#[test]
fn f8_lands_only_on_a_severity_that_is_switched_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    add_symbols(&mut d, 3);
    let page = d.app.current_page().expect("a page");
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("loose", |tx| {
            let k = tx.add_device(novo_core::DeviceTag::product("Z9"), "")?;
            tx.place_symbol(
                page,
                "iec/coils/coil",
                novo_core::Placement::at(novo_core::Point::new(200.0, 60.0)),
                vec![
                    novo_core::Pin::new("A1", 0.0, 0.0),
                    novo_core::Pin::new("A2", 0.0, 10.0),
                ],
                novo_core::SymbolRole::Device {
                    device: k,
                    main: true,
                },
            )
        })
        .unwrap();
    d.frame();
    let mut tried = 0;
    for (n, severity) in [
        novo_checks::Severity::Error,
        novo_checks::Severity::Warning,
        novo_checks::Severity::Info,
    ]
    .into_iter()
    .enumerate()
    {
        d.app.wb.issue_ui.filter = [n == 0, n == 1, n == 2];
        d.app.wb.issue_ui.flash = None;
        let any = d.app.listed_problems().0 > 0;
        d.app.run_command(&ctx, "check.next_problem", None);
        d.frame();
        if let Some((at, ..)) = d.app.wb.issue_ui.flash {
            assert_eq!(d.app.shown_problems()[at].severity, severity);
            tried += 1;
        } else {
            assert!(!any || d.app.listed_problems().1.iter().all(|r| r.2.page.is_none()));
        }
    }
    assert!(tried >= 2, "{tried}");
}

#[test]
fn f8_starts_again_when_this_page_changes_what_is_listed() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    add_symbols(&mut d, 2);
    let second = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("page", |tx| tx.add_page("2"))
        .unwrap()
        .0;
    d.app.show_page(second);
    d.frame();
    add_symbols(&mut d, 2);
    d.app.run_command(&ctx, "check.next_problem", None);
    d.frame();
    let shown = d.app.current_page();
    d.app.wb.issue_ui.this_page = true;
    let first = d.app.listed_problems().1[0].1;
    d.app.run_command(&ctx, "check.next_problem", None);
    d.frame();
    assert_eq!(d.app.wb.issue_ui.flash.expect("went").0, first);
    assert_eq!(d.app.shown_problems()[first].page, shown);
}

#[test]
fn show_these_opens_the_list_wide_enough_to_show_them() {
    let (_dir, mut d) = list_with(6);
    d.app.wb.issue_ui.filter = [true, false, false];
    d.app.wb.issue_ui.this_page = true;
    d.app.show_these("connected".into());
    assert_eq!(d.app.wb.issue_ui.filter, [true; 3]);
    assert!(!d.app.wb.issue_ui.this_page);
    assert!(!d.app.listed_problems().1.is_empty());
}

#[test]
fn a_tag_used_on_three_pages_is_on_each_of_them_under_this_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let first = d.app.current_page().expect("a page");
    let pages = d
        .app
        .backend
        .document_mut()
        .unwrap()
        .transact("three pages", |tx| {
            let pages = [first, tx.add_page("2")?, tx.add_page("3")?];
            for page in pages {
                let k = tx.add_device(novo_core::DeviceTag::product("K1"), "")?;
                tx.place_symbol(
                    page,
                    "iec/coils/coil",
                    novo_core::Placement::at(novo_core::Point::new(40.0, 40.0)),
                    vec![
                        novo_core::Pin::new("A1", 0.0, 0.0),
                        novo_core::Pin::new("A2", 0.0, 10.0),
                    ],
                    novo_core::SymbolRole::Device {
                        device: k,
                        main: true,
                    },
                )?;
            }
            Ok(pages)
        })
        .unwrap()
        .0;
    d.frame();
    d.app.wb.issue_ui.this_page = true;
    d.app.wb.issue_ui.search = "used by".into();
    for (n, page) in pages.into_iter().enumerate() {
        d.app.show_page(page);
        d.frame();
        let (_, rows) = d.app.listed_problems();
        assert_eq!(rows.len(), 1, "page {}", n + 1);
        assert!(
            d.app.problem_table().contains(&format!("\tPage {}", n + 1)),
            "{}",
            d.app.problem_table()
        );
        d.app.run_command(&ctx, "check.next_problem", None);
        d.frame();
        assert!(d.app.wb.issue_ui.flash.is_some(), "page {}", n + 1);
        assert_eq!(d.app.current_page(), Some(page), "F8 stays on the page");
    }
    d.app.wb.issue_ui.group = super::problem_groups::GroupBy::Page;
    let headings: Vec<String> = d.app.listed_problems().1.into_iter().map(|r| r.0).collect();
    assert!(
        headings.iter().all(|h| h.starts_with("Page 3")),
        "{headings:?}"
    );
}
