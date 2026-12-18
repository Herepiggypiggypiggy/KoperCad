//! What the blocks-and-macros lesson says about its sample project: Motor 2 follows Motor 1 (Page
//! Down from one reaches the other) and the placed macro takes the next free tags (-K2, not -K1
//! again). Both failed on the laptop walk when Motor 2 sat outside the =A1+CAB structure.

use crate::app::gate1_tests::Drive;

fn lesson_project() -> novo_core::Project {
    novo_core::Project::from_json(include_str!(
        "../../../../../assets/lessons/blocks-and-macros/project.json"
    ))
    .expect("the lesson project loads")
}

#[test]
fn motor_2_follows_motor_1_so_page_down_reaches_it() {
    let p = lesson_project();
    let titles: Vec<&str> = p
        .pages_in_order()
        .iter()
        .map(|g| g.title.as_str())
        .collect();
    assert_eq!(titles, ["Motor 1", "Motor 2"]);
}

#[test]
fn the_placed_macro_takes_the_next_free_tags() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.wb.macro_windows.place = crate::app::macros::actions::PlaceWindow::new(Some(
        novo_parts::MacroLibrary::new(dir.path().join("Macros"), "user"),
    ));
    d.app.learn.reload();
    d.app.learn.use_progress_file(dir.path().join("learn.json"));
    d.app.learn.advance_after = std::time::Duration::ZERO;
    d.replay_lesson("blocks-and-macros");
    let here = d.app.current_page;
    d.app.solve_page("Motor 1").unwrap();
    d.frame();
    d.app.solve_select("-Q1", false).unwrap();
    d.app.solve_select("-K1", true).unwrap();
    d.app.solve_select("-F1", true).unwrap();
    d.frame();
    d.app.open_macro_save(Some("dol-starter"));
    d.frame();
    let draft = d.app.wb.macro_windows.save.take().expect("the Save window");
    d.app.submit_macro_save(draft);
    d.app.solve_page("Motor 2").unwrap();
    d.frame();
    d.app.open_macro_place(Some("dol-starter"));
    d.frame();
    d.frame();
    d.app.place_picked_macro();
    d.frame();
    let mut tags: Vec<String> = d
        .doc()
        .project()
        .devices()
        .map(|x| x.tag.to_string())
        .collect();
    tags.sort();
    for want in ["=A1+CAB-F2", "=A1+CAB-K2", "=A1+CAB-Q2"] {
        assert!(
            tags.iter().any(|t| t == want),
            "no {want}: {tags:?} ({here:?})"
        );
    }
}
