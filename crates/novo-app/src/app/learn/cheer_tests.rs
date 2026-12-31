//! The panel of a finished lesson as a menu: each lesson on it opens by mouse or keyboard.

use crate::app::lesson::verify_cables_tests::Lv;
use eframe::egui;
use novo_learn::Phase;

fn names(lv: &mut Lv) -> Vec<String> {
    lv.widgets().into_iter().map(|(l, _)| l).collect()
}

fn click_starting(lv: &mut Lv, start: &str) {
    let rect = lv
        .widgets()
        .into_iter()
        .find(|(l, _)| l.starts_with(start))
        .unwrap_or_else(|| panic!("no control starting `{start}`"))
        .1;
    lv.click_screen(rect.center());
}

/// The first lesson of the first course, finished, with its panel up and still.
fn finished() -> (Lv, Vec<String>) {
    let mut lv = Lv::start("placing-parts");
    let catalog = &lv.d.app.learn.catalog;
    let path = catalog
        .programmes
        .iter()
        .flat_map(|p| &p.courses)
        .find_map(|c| c.path.as_deref())
        .and_then(|id| catalog.paths.iter().find(|p| p.id == id))
        .expect("a course with a path");
    let ids: Vec<String> = catalog
        .path_lessons(path, false)
        .map(|e| e.lesson.id.clone())
        .collect();
    lv.d.app.start_lesson_now(&ids[0]);
    lv.frames(5);
    lv.d.app.learn.finish_run_for_test();
    lv.d.app.learn_cheer();
    lv.frames(200);
    (lv, ids)
}

fn lesson(lv: &Lv) -> (String, Phase) {
    let run = lv.d.app.learn.run.as_ref().expect("a lesson runs");
    (run.lesson().id.clone(), run.phase())
}

#[test]
fn a_click_on_the_next_lesson_starts_it() {
    let (mut lv, ids) = finished();
    // It waits to be used.
    lv.frames(900);
    let n = names(&mut lv);
    assert!(n.iter().any(|l| l.starts_with("Start: ")), "{n:?}");
    click_starting(&mut lv, "Start: ");
    lv.frames(10);
    assert_eq!(lesson(&lv), (ids[1].clone(), Phase::Active));
    assert!(
        !names(&mut lv)
            .iter()
            .any(|l| l.starts_with("Lesson complete"))
    );
}

#[test]
fn a_finished_lesson_repeats_and_a_later_one_opens() {
    let (mut lv, ids) = finished();
    click_starting(&mut lv, "Repeat: ");
    lv.frames(10);
    assert_eq!(lesson(&lv), (ids[0].clone(), Phase::Active));
    let (mut lv, ids) = finished();
    click_starting(&mut lv, "Open: ");
    lv.frames(10);
    assert_eq!(lesson(&lv), (ids[2].clone(), Phase::Active));
}

#[test]
fn enter_starts_the_next_lesson_and_the_arrows_move() {
    let (mut lv, ids) = finished();
    lv.key(egui::Key::Enter, egui::Modifiers::NONE);
    lv.frames(10);
    assert_eq!(lesson(&lv).0, ids[1]);
    let (mut lv, ids) = finished();
    lv.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
    lv.frames(3);
    lv.key(egui::Key::Enter, egui::Modifiers::NONE);
    lv.frames(10);
    assert_eq!(lesson(&lv).0, ids[2]);
}

#[test]
fn escape_and_a_press_elsewhere_put_it_away() {
    let (mut lv, ids) = finished();
    lv.key(egui::Key::Escape, egui::Modifiers::NONE);
    lv.frames(5);
    assert!(!names(&mut lv).iter().any(|l| l.starts_with("Start: ")));
    assert_eq!(lesson(&lv), (ids[0].clone(), Phase::Finished));
    let (mut lv, _) = finished();
    lv.click_screen(egui::pos2(5.0, 400.0));
    lv.frames(5);
    assert!(!names(&mut lv).iter().any(|l| l.starts_with("Start: ")));
}

/// Finishing the last open lesson of a course, not its last one, offers the next course.
#[test]
fn a_finished_course_offers_the_next_one_and_enter_starts_it() {
    let (mut lv, ids) = finished();
    for id in &ids[1..] {
        lv.d.app.learn.complete_for_test(id);
    }
    lv.d.app.learn_cheer();
    lv.frames(200);
    let n = names(&mut lv);
    assert!(n.iter().any(|l| l.contains("Next course: ")), "{n:?}");
    lv.key(egui::Key::Enter, egui::Modifiers::NONE);
    lv.frames(10);
    let (next, phase) = lesson(&lv);
    assert!(!ids.contains(&next), "{next}");
    assert_eq!(phase, Phase::Active);
}

#[test]
fn space_is_left_to_the_drawing() {
    let (mut lv, ids) = finished();
    lv.key(egui::Key::Space, egui::Modifiers::NONE);
    lv.frames(10);
    assert_eq!(lesson(&lv), (ids[0].clone(), Phase::Finished));
}

#[test]
fn the_next_course_starts_at_its_first_lesson_left_to_do() {
    let (mut lv, ids) = finished();
    for id in &ids[1..] {
        lv.d.app.learn.complete_for_test(id);
    }
    let last = ids.last().unwrap();
    let first = lv.d.app.learn_course_end(last).1.expect("a next course").0;
    lv.d.app.learn.complete_for_test(&first);
    lv.d.app.learn_cheer();
    lv.frames(200);
    lv.key(egui::Key::Enter, egui::Modifiers::NONE);
    lv.frames(10);
    let (next, phase) = lesson(&lv);
    assert!(!ids.contains(&next) && next != first, "{next}");
    assert_eq!(phase, Phase::Active);
}

/// The arrows stay in the menu, however often they are pressed.
#[test]
fn the_arrows_do_not_leave_the_menu() {
    let (mut lv, ids) = finished();
    for _ in 0..30 {
        lv.key(egui::Key::ArrowDown, egui::Modifiers::NONE);
        lv.frames(1);
    }
    for key in [egui::Key::ArrowRight, egui::Key::ArrowLeft] {
        lv.key(key, egui::Modifiers::NONE);
        lv.frames(1);
    }
    lv.key(egui::Key::Enter, egui::Modifiers::NONE);
    lv.frames(10);
    let (open, phase) = lesson(&lv);
    assert_eq!(phase, Phase::Active);
    assert!(ids.contains(&open) && open != ids[0], "{open}");
}
