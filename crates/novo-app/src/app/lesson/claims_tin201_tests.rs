//! What the TIN-201 lessons (Elegant design I) say about their sample project and about what the
//! commands do, checked against the engines. Each lesson is replayed from its own solve on a fresh
//! app, every step must tick, and the text's claims are read off the project: the page titles and
//! group the starter has, the full name and description of -K1, the problems the check reports, the
//! snap message and the devices a macro copy adds. A lesson that quotes a name, a count or a
//! message adds its claim here.

use eframe::egui;
use novo_core::Project;

use crate::app::gate1_tests::Drive;

fn replayed(id: &str) -> Drive {
    replayed_with(id, |_, _| ())
}

/// `setup` runs on the fresh app before the lesson starts (it may point the macro library at a
/// temporary folder).
fn replayed_with(id: &str, setup: impl FnOnce(&mut Drive, &std::path::Path)) -> Drive {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    setup(&mut d, dir.path());
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    let outcomes = d.replay_lesson(id);
    assert!(!outcomes.is_empty(), "{id}: the lesson did not start");
    for (step, outcome) in &outcomes {
        let seen = format!("{outcome:?}");
        assert!(
            seen == "Ticked" || seen == "Reading" || seen.starts_with("Manual"),
            "{id}/{step}: {seen}"
        );
    }
    std::mem::forget(dir);
    d
}

/// `WRITE_FINISHED=1 cargo test -p novo-app --lib claims_tin201` rewrites the `finished.json` of
/// the lessons that change the drawing, from the replayed project.
fn keep_finished(id: &str, p: &Project) {
    if std::env::var_os("WRITE_FINISHED").is_some() {
        let path = format!(
            "{}/../../assets/lessons/{id}/finished.json",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(path, p.to_json()).unwrap();
    }
}

fn titles(p: &Project) -> Vec<String> {
    p.pages_in_order().iter().map(|g| g.title.clone()).collect()
}

#[test]
fn clean_schematic_nudges_two_parts_and_snap_puts_them_back() {
    let mut d = replayed("tin201-clean-schematic");
    // "The two nudged parts jump onto the grid and a toast says how many symbols were snapped."
    let said: Vec<&String> = d.app.messages.iter().map(|m| &m.text).collect();
    assert!(
        said.iter().any(|t| t.starts_with("Snapped 2 symbols")),
        "no `Snapped 2 symbols` toast: {said:?}"
    );
    // Nothing is left off the grid: another snap has nothing to do.
    let page = d.app.current_page.unwrap();
    let selection = d.app.selection();
    let again = d
        .app
        .with_editor(|editor, doc| editor.snap_selection_to_grid(doc, page, &selection))
        .unwrap();
    assert!(again.is_empty(), "something is still off the grid");
}

#[test]
fn page_structure_names_the_two_pages_the_group_and_the_new_page() {
    let d = replayed("tin201-page-structure");
    let p = d.doc().project();
    keep_finished("tin201-page-structure", p);
    let t = titles(p);
    // "Main circuit" and "Control circuit" read in this order, then the page the learner adds.
    let at = |name: &str| {
        t.iter()
            .position(|x| x == name)
            .unwrap_or_else(|| panic!("{t:?}"))
    };
    assert!(at("Main circuit") < at("Control circuit"));
    // The practice page is made, named, moved up and down and deleted again: no blank page stays.
    assert!(!t.contains(&"Signal lamps".to_owned()), "{t:?}");
    // "=A1 and +CAB": the pages of the example sit under group =A1+CAB.
    let main = p
        .pages_in_order()
        .into_iter()
        .find(|g| g.title == "Main circuit")
        .unwrap();
    assert_eq!(main.structure.to_string(), "=A1+CAB");
}

#[test]
fn naming_names_the_full_tag_and_description_of_k1() {
    let d = replayed("tin201-naming-and-tags");
    let k1 = d
        .doc()
        .project()
        .devices()
        .find(|x| x.tag.to_string().ends_with("-K1"))
        .expect("the example has -K1");
    // "In this project the full name is =A1+CAB-K1 ... Motor contactor."
    assert_eq!(k1.tag.to_string(), "=A1+CAB-K1");
    assert_eq!(k1.description, "Motor contactor");
}

#[test]
fn reuse_macros_selects_three_parts_and_places_a_copy_with_new_tags() {
    let mut d = replayed_with("tin201-reuse-macros", |d, dir| {
        d.app.wb.macro_windows.place = crate::app::macros::actions::PlaceWindow::new(Some(
            novo_parts::MacroLibrary::new(dir.join("Macros"), "user"),
        ));
    });
    // The step is manual: open the Save window and confirm it as the Save button does, with the three
    // parts still selected on the first page.
    let here = d.app.current_page;
    d.app.solve_page("Main circuit").unwrap();
    d.frame();
    d.app.solve_select("-F1", false).unwrap();
    d.app.solve_select("-K1", true).unwrap();
    d.app.solve_select("-F2", true).unwrap();
    d.frame();
    d.app.open_macro_save(Some("dol-main"));
    d.frame();
    let draft = d
        .app
        .wb
        .macro_windows
        .save
        .take()
        .expect("the Save window is open");
    assert_eq!(draft.name, "dol-main");
    d.app.submit_macro_save(draft);
    assert!(d.app.wb.macro_windows.save.is_none(), "the macro saved");
    d.app.solve_page_id(here.expect("a page is open"));
    // The Place button has no anchor a replay can click: place what the window previews, as the
    // button does, on the page the lesson added.
    d.app.open_macro_place(Some("dol-main"));
    d.frame();
    d.frame();
    d.app.place_picked_macro();
    d.frame();
    let p = d.doc().project();
    keep_finished("tin201-reuse-macros", p);
    let mut tags: Vec<String> = p.devices().map(|x| x.tag.to_string()).collect();
    for want in ["-F1", "-K1", "-F2"] {
        assert!(
            tags.iter().any(|t| t.ends_with(want)),
            "no {want}: {tags:?}"
        );
    }
    // "the copy lands ... new tags": three more devices, no tag twice.
    assert_eq!(p.devices().count(), 9 + 3, "{tags:?}");
    tags.sort();
    tags.dedup();
    assert_eq!(tags.len(), 12, "no two devices share a tag");
}

#[test]
fn review_your_own_names_the_part_information_lines() {
    let d = replayed("tin201-review-your-own");
    // "information lines about parts that are not chosen yet".
    let problems = novo_checks::check(d.doc().project());
    assert!(
        problems
            .iter()
            .any(|x| x.kind.severity() == novo_checks::Severity::Info
                && x.message.contains("has no part")),
        "no part information line"
    );
    // "one warning, a door that needs more room to swing": the starter's own warning.
    assert!(
        problems
            .iter()
            .any(|x| x.kind == novo_checks::ProblemKind::DoorSwing
                && x.kind.severity() == novo_checks::Severity::Warning),
        "no door warning"
    );
    // The Problems list is only shown while a lesson says so; the list is the point of this one.
    let lesson = novo_learn::Lesson::parse(include_str!(
        "../../../../../assets/lessons/tin201-review-your-own/lesson.toml"
    ))
    .expect("parses");
    assert!(lesson.show_problems, "the lesson reads the Problems list");
    // The breaker the learner leaves unconnected on purpose: a warning in the list.
    assert!(
        problems
            .iter()
            .any(|x| x.kind == novo_checks::ProblemKind::UnconnectedPin
                && x.kind.severity() == novo_checks::Severity::Warning),
        "no unconnected pin warning: {:?}",
        problems
            .iter()
            .map(|x| x.message.clone())
            .collect::<Vec<_>>()
    );
}

/// The macro Save window saves by the Save button and by Enter in the name field, as the reuse-macros
/// lesson says ("press Enter, or the Save macro button").
#[test]
fn the_macro_save_window_saves_by_the_button_and_by_enter() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.wb.macro_windows.place = crate::app::macros::actions::PlaceWindow::new(Some(
        novo_parts::MacroLibrary::new(dir.path().join("Macros"), "user"),
    ));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    let breaker = d.place("mcb3", 80.0, 48.0);
    d.frame();
    let select = |d: &mut Drive| {
        d.app
            .canvas
            .schematic()
            .unwrap()
            .select_ids(&[novo_core::AnyId::Symbol(breaker)]);
        d.frame();
    };
    let saved = |name: &str| {
        dir.path()
            .join("Macros")
            .join(format!("{name}.kcmacro"))
            .is_file()
    };

    // The button.
    select(&mut d);
    d.app.run_command(&ctx, "macro.save", Some("by-button"));
    d.frame();
    d.frame();
    let rect = d
        .app
        .learn_anchor("macro.save_confirm")
        .expect("the Save button is anchored");
    d.pointer_click(rect.center(), false);
    assert!(saved("by-button"), "the Save button saves");
    assert!(
        d.app.wb.macro_windows.save.is_none(),
        "and closes the window"
    );

    // Enter in the name field.
    select(&mut d);
    d.app.run_command(&ctx, "macro.save", Some("by-enter"));
    d.frame();
    d.frame();
    d.frame_with(vec![egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    d.frame();
    assert!(saved("by-enter"), "Enter saves");
    assert!(
        d.app.wb.macro_windows.save.is_none(),
        "and closes the window"
    );
}

/// The renumber step: at the Project scope the preview lists -S0 to -S1 and -S1 to -S2.
#[test]
fn naming_quotes_the_two_renumber_changes_of_the_starter() {
    let d = replayed("tin201-naming-and-tags");
    let plan =
        novo_workflow::renumber::plan(d.doc().project(), &novo_workflow::renumber::Scope::Project);
    let pairs: Vec<(String, String)> = plan
        .iter()
        .map(|r| (r.old.to_string(), r.new.to_string()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("=A1+CAB-S0".to_owned(), "=A1+CAB-S1".to_owned()),
            ("=A1+CAB-S1".to_owned(), "=A1+CAB-S2".to_owned())
        ]
    );
}
