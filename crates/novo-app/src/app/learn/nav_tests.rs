//! The navigation of the lessons: one way home in the Learn window, one way
//! off the lesson card, and a list button that leads back to the lessons.
//! Names come from the accessibility tree, icon glyphs dropped.

use crate::app::lesson::verify_cables_tests::Lv;
use eframe::egui;

fn plain(label: &str) -> String {
    label
        .chars()
        .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
        .collect::<String>()
        .trim()
        .to_lowercase()
}

/// The visible names of the last frame: icon glyphs dropped, lower case.
fn names(lv: &mut Lv) -> Vec<String> {
    lv.frames(2);
    lv.widgets().into_iter().map(|(l, _)| plain(&l)).collect()
}

/// Clicks the control with this name, as a mouse would.
fn click(lv: &mut Lv, name: &str) {
    lv.frames(2);
    let rect = lv
        .widgets()
        .into_iter()
        .find(|(l, _)| plain(l) == name)
        .unwrap_or_else(|| panic!("no control named `{name}`"))
        .1;
    lv.click_screen(rect.center());
}

/// Clicks the lowest control with this name: the page's own button, not the
/// top bar's chip of the same name.
fn click_lowest(lv: &mut Lv, name: &str) {
    lv.frames(2);
    let rect = lv
        .widgets()
        .into_iter()
        .filter(|(l, _)| plain(l) == name)
        .map(|(_, r)| r)
        .max_by(|a, b| a.center().y.total_cmp(&b.center().y))
        .unwrap_or_else(|| panic!("no control named `{name}`"));
    lv.click_screen(rect.center());
}

fn count(names: &[String], label: &str) -> usize {
    names.iter().filter(|n| n.as_str() == label).count()
}

fn open_window(lv: &mut Lv, path: Option<String>, track: Option<String>) {
    lv.d.app.learn.window = true;
    lv.d.app.learn.all_lessons = false;
    lv.d.app.learn.only_path = path;
    lv.d.app.learn.only_track = track;
}

#[test]
fn the_learn_space_has_one_way_home_on_the_lists_and_none_on_the_tiles() {
    let mut lv = Lv::start("placing-parts");
    let path = lv.d.app.learn.catalog.paths[0].id.clone();
    let track = lv.d.app.learn.catalog.tracks[0].id.clone();
    // The home page is the four tiles; the course page goes up with its back
    // button; the topic list has the rail's Home, once.
    open_window(&mut lv, None, None);
    let n = names(&mut lv);
    assert_eq!(count(&n, "home"), 0, "the tiles are home: {n:?}");
    for t in ["lead", "tin", "aluminium", "koper"] {
        assert_eq!(count(&n, t), 1, "one tile for {t}: {n:?}");
    }
    open_window(&mut lv, Some(path), None);
    let n = names(&mut lv);
    assert_eq!(count(&n, "home"), 0, "{n:?}");
    open_window(&mut lv, None, Some(track));
    let n = names(&mut lv);
    // The top bar's chip and the page's one way back.
    assert_eq!(count(&n, "learn"), 2, "{n:?}");
    assert!(
        !n.iter().any(|l| l.contains("back to home")),
        "no second way home: {n:?}"
    );
}

#[test]
fn the_lesson_card_has_one_close_one_list_and_a_back() {
    let mut lv = Lv::start("placing-parts");
    let n = names(&mut lv);
    assert_eq!(count(&n, "close"), 1, "{n:?}");
    assert_eq!(count(&n, "all lessons"), 1, "{n:?}");
    assert!(n.iter().any(|l| l == "back"), "{n:?}");
    assert!(n.iter().any(|l| l.starts_with("restart")), "{n:?}");
}

#[test]
fn the_list_button_opens_the_learn_window_at_the_lessons_topic() {
    let mut lv = Lv::start("placing-parts");
    let track =
        lv.d.app
            .learn
            .run
            .as_ref()
            .map(|r| r.lesson().track.clone())
            .unwrap();
    assert!(!lv.d.app.learn.window);
    click(&mut lv, "all lessons");
    assert!(lv.d.app.learn.window, "the window opened");
    assert_eq!(lv.d.app.learn.only_track.as_deref(), Some(track.as_str()));
    assert!(
        lv.d.app.learn.run.is_some(),
        "the lesson itself is untouched"
    );
}

#[test]
fn the_cross_hides_the_card_and_continue_brings_it_back() {
    let mut lv = Lv::start("placing-parts");
    click(&mut lv, "close");
    assert!(!lv.d.app.learn.card_on());
    assert!(lv.d.app.learn.run.is_some(), "the lesson waits");
    lv.d.app.continue_lesson();
    assert!(lv.d.app.learn.card_on());
}

#[test]
fn a_finished_card_ends_in_one_close_and_one_list() {
    let mut lv = Lv::start("placing-parts");
    {
        let run = lv.d.app.learn.run.as_mut().unwrap();
        while run.phase() != novo_learn::Phase::Finished {
            assert!(run.skip(), "skipping reaches the end");
        }
    }
    let n = names(&mut lv);
    assert_eq!(count(&n, "close"), 1, "the cross only: {n:?}");
    assert_eq!(count(&n, "all lessons"), 1, "{n:?}");
}

#[test]
fn the_home_has_four_level_tiles_and_a_level_page_draws_its_courses() {
    let mut lv = Lv::start("placing-parts");
    open_window(&mut lv, None, None);
    let n = names(&mut lv);
    for programme in ["lead", "tin", "aluminium", "koper"] {
        assert!(n.iter().any(|l| l == programme), "{programme}: {n:?}");
    }
    assert!(n.iter().any(|l| l == "all lessons"), "{n:?}");
    assert!(n.iter().any(|l| l.starts_with("continue: ")), "{n:?}");
    click(&mut lv, "koper");
    assert_eq!(lv.d.app.learn.programme.as_deref(), Some("koper"));
    let n = names(&mut lv);
    // The page draws its courses on the path, first one by name.
    assert!(n.iter().any(|l| l == "design review"), "{n:?}");
    // The metal of the level, not a ladder of rungs.
    assert!(!n.iter().any(|l| l == "lead 1xx"), "{n:?}");
}

#[test]
fn all_lessons_opens_the_lists_and_home_returns_to_the_tiles() {
    let mut lv = Lv::start("placing-parts");
    open_window(&mut lv, None, None);
    click(&mut lv, "all lessons");
    assert!(lv.d.app.learn.all_lessons);
    let n = names(&mut lv);
    assert_eq!(count(&n, "learn"), 2, "{n:?}");
    click_lowest(&mut lv, "learn");
    assert!(!lv.d.app.learn.all_lessons);
    assert!(lv.d.app.learn.window);
}

#[test]
fn a_capstone_on_a_clean_project_passes_and_records_its_gates() {
    let mut lv = Lv::start("placing-parts");
    lv.d.app.learn.show_drafts = true;
    lv.d.app.start_lesson("lead-capstone");
    lv.frames(3);
    let lesson = lv.d.app.learn.run.as_ref().expect("the capstone runs");
    assert_eq!(lesson.lesson().kind, novo_learn::Kind::Capstone);
    // Another project that passes the design checks does not count for the learner (CHW-16).
    lv.d.app.open_live_demo_example();
    lv.frames(8);
    assert!(!lv.d.app.learn_on_own_project());
    assert!(
        lv.d.app
            .learn
            .progress()
            .grades
            .get("lead-capstone")
            .is_none_or(|r| r.met.is_empty())
    );
    // The capstone starts on a blank page. Stand in for the drawing the learner would make
    // there: the same content, taken as the lesson's own project.
    lv.d.app.learn_keep_through_open(true);
    lv.d.app.open_live_demo_example();
    lv.d.app.learn_keep_through_open(false);
    lv.d.app.learn_mark_project();
    lv.frames(8);
    // The order is a reading step: Next goes on to the drawing, and the run is recorded.
    lv.d.app.learn_move(crate::app::learn::Move::Next);
    lv.frames(8);
    let record =
        lv.d.app
            .learn
            .progress()
            .grades
            .get("lead-capstone")
            .cloned()
            .expect("the grading is kept");
    assert_eq!(record.missed, Vec::<String>::new(), "{record:?}");
    assert_eq!(record.met, ["checks"]);
}

#[test]
fn a_lesson_starts_on_the_page_list_not_on_the_problems_list() {
    // The Review layout (or an earlier session) leaves the Problems list in the
    // outline; a lesson must not start behind it (SO-44, SO-46, SO-51).
    let mut lv = Lv::start("placing-parts");
    lv.d.app.open_slot(crate::app::layout_presets::Slot::Review);
    lv.frames(2);
    assert_eq!(lv.d.app.outline_mode, crate::app::OutlineMode::Issues);
    lv.d.app.start_lesson("placing-parts");
    lv.frames(3);
    assert_eq!(lv.d.app.outline_mode, crate::app::OutlineMode::Pages);
    assert_eq!(lv.d.app.slot, crate::app::layout_presets::Slot::Draw);
}

#[test]
fn a_finished_lessons_row_offers_do_again() {
    // Walk R2CC-6, RW-77: the Done card showed a lone "?"; walk P2-6, R2-5: the finished
    // lesson's row said Continue because its Done card was still open.
    let mut lv = Lv::start("first-parts");
    {
        let run = lv.d.app.learn.run.as_mut().unwrap();
        while run.phase() != novo_learn::Phase::Finished {
            assert!(run.skip(), "skipping reaches the end");
        }
    }
    lv.frames(3);
    lv.d.app.learn.record();
    lv.d.app.learn.window = true;
    lv.d.app.learn.all_lessons = true;
    lv.d.app.learn.filter = "first parts: a breaker".to_owned();
    lv.frames(3);
    let n = names(&mut lv);
    let lesson =
        lv.d.app
            .learn
            .catalog
            .get("first-parts")
            .unwrap()
            .lesson
            .clone();
    assert_eq!(
        lv.d.app.learn.progress().standing(&lesson),
        novo_learn::Standing::Completed
    );
    assert!(n.iter().any(|l| l == "do again"), "{n:?}");
}

/// T6-7, F14-9: a lesson's sample does not ask the learner to file its pages.
#[test]
fn a_lesson_project_shows_no_filing_banner() {
    for id in [
        "placing-parts",
        "motor-starter",
        "first-supply",
        "time-savers",
    ] {
        let mut lv = Lv::start(id);
        let unfiled = crate::app::outline::tree::suggest_filing(
            lv.d.app.backend.document().unwrap().project(),
        )
        .len();
        lv.frames(3);
        let n = names(&mut lv);
        assert!(
            !n.iter().any(|l| l == "file them"),
            "{id} ({unfiled} unfiled): {n:?}"
        );
    }
}

/// R2CC-2: a new project closes the rows an earlier lesson opened.
#[test]
fn another_project_forgets_which_safety_rows_were_open() {
    let mut lv = Lv::start("placing-parts");
    let before = crate::app::safety::open_epoch();
    lv.d.app.document_replaced();
    assert_ne!(crate::app::safety::open_epoch(), before);
}

/// R2CC-8: the drawer a lesson step had opened closes when the lesson moves on, so the card
/// below keeps its height.
#[test]
fn a_step_with_close_drawer_closes_the_drawer() {
    let mut lv = Lv::start("alu-305-remote-io");
    let ctx = eframe::egui::Context::default();
    lv.d.app.run_command(&ctx, "view.cables_drawer", None);
    lv.frames(2);
    assert!(
        lv.d.app.wb.drawer.is_some(),
        "the lesson's first step leaves it alone"
    );
    let run = lv.d.app.learn.run.as_mut().unwrap();
    // Steps 1 and 2 are skipped; step 3 is the one that closes it.
    assert!(run.skip() && run.skip());
    lv.frames(2);
    assert!(lv.d.app.wb.drawer.is_none());
}

/// B7-07: one click on the wrong answer (a misclick) can be put right.
#[test]
fn a_wrong_prediction_can_be_chosen_again() {
    let mut lv = Lv::start("predict-the-starter");
    let ctx = lv.d.ctx.clone();
    lv.d.app.run_command(&ctx, "sim.live", None);
    lv.frames(5);
    lv.d.app.learn_predict(0).unwrap();
    click(&mut lv, "choose again");
    assert_eq!(lv.d.app.card().unwrap().predict.unwrap().chosen, None);
    let answer = lv.d.app.card().unwrap().predict.unwrap().answer;
    lv.d.app.learn_predict(answer).unwrap();
    // The first answer stays on show, and the step does not count as answered right.
    let predict = lv.d.app.card().unwrap().predict.unwrap();
    assert_eq!(predict.chosen, Some(predict.answer));
    assert_eq!(predict.first, Some(0));
    let line = predict.first_line.expect("the first answer is shown");
    assert!(line.contains(&predict.options[0]), "{line}");
}

#[test]
fn next_on_the_card_does_not_cancel_a_question_the_next_step_answers() {
    let mut lv = Lv::start("tin-doc-handover-set");
    lv.frames(3);
    lv.d.app.ask_handover();
    lv.frames(3);
    assert!(lv.d.app.wb.revisions.handover.is_some(), "asked");
    let card = lv.d.app.learn.card_rect;
    lv.click_screen(card.center());
    lv.frames(2);
    assert!(lv.d.app.wb.revisions.handover.is_some(), "still asked");
    // Anywhere else outside the question still cancels it.
    lv.click_screen(eframe::egui::pos2(8.0, card.center().y));
    lv.frames(2);
    assert!(lv.d.app.wb.revisions.handover.is_none());
}

/// Every quiz in every course behaves the same: after a wrong answer the card stays, says so,
/// offers "Choose again" above the explanation, and the question can be answered anew (B7-07).
#[test]
fn every_quiz_can_be_chosen_again_after_a_wrong_answer() {
    let mut lv = Lv::start("predict-the-starter");
    let again = lv.d.app.learn.say("predict_again").to_lowercase();
    let lessons: Vec<(String, Vec<usize>)> =
        lv.d.app
            .learn
            .catalog
            .entries
            .iter()
            .map(|e| {
                let quizzes = e.lesson.steps.iter().enumerate();
                let quizzes = quizzes.filter(|(_, s)| s.predict.is_some());
                (e.lesson.id.clone(), quizzes.map(|(i, _)| i).collect())
            })
            .filter(|(_, q): &(String, Vec<usize>)| !q.is_empty())
            .collect();
    assert!(lessons.len() > 50, "only {} lessons ask", lessons.len());
    let mut broken = Vec::new();
    for (id, quizzes) in lessons {
        lv.d.app.start_lesson_now(&id);
        lv.frames(2);
        for at in quizzes {
            while lv.d.app.learn.run.as_ref().is_some_and(|r| r.index() < at) {
                lv.d.app.learn_move(crate::app::learn::Move::Skip);
            }
            lv.frames(2);
            let Some(quiz) = lv.d.app.card().and_then(|c| c.predict) else {
                broken.push(format!("{id} step {at}: no question on the card"));
                continue;
            };
            let wrong = usize::from(quiz.answer == 0);
            lv.d.app.learn_predict(wrong).unwrap();
            lv.frames(2);
            let offered = lv
                .widgets()
                .iter()
                .any(|(l, _)| l.to_lowercase().contains(&again));
            lv.d.app.learn.predicted = None;
            lv.frames(1);
            let open = lv.d.app.card().and_then(|c| c.predict);
            if !offered || open.is_none_or(|p| p.chosen.is_some()) {
                broken.push(format!("{id} step {at}: no second try"));
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
}

/// Walk build 8: the Continue beside one row opened another lesson. Each Continue names its
/// lesson, and after the list has scrolled a press opens the lesson that is drawn there.
#[test]
fn every_continue_names_its_lesson_also_after_scrolling() {
    let mut lv = Lv::start("placing-parts");
    let title = |lv: &Lv, id: &str| {
        let lang = lv.d.app.learn.lang;
        lv.d.app
            .learn
            .catalog
            .get(id)
            .unwrap()
            .lesson
            .title(lang)
            .to_lowercase()
    };
    // A second lesson left part way, then back to the first one.
    let other = "first-fault";
    lv.d.app.start_lesson(other);
    assert!(lv.d.app.learn.run.as_mut().unwrap().skip());
    lv.frames(3);
    lv.d.app.start_lesson("placing-parts");
    open_window(&mut lv, None, None);
    lv.d.app.learn.all_lessons = true;
    let wanted = format!("continue: {}", title(&lv, other));
    // Wheel down the list until the other lesson's button is on screen.
    let mut found = None;
    for _ in 0..200 {
        lv.frames(2);
        found = lv
            .widgets()
            .into_iter()
            .find(|(l, r)| plain(l) == wanted && r.center().y > 250.0 && r.center().y < 750.0)
            .map(|(_, r)| r);
        if found.is_some() {
            break;
        }
        lv.d.frame_with(vec![egui::Event::PointerMoved(egui::pos2(800.0, 500.0))]);
        lv.d.frame_with(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    let rect = found.unwrap_or_else(|| panic!("no `{wanted}` in the list"));
    lv.frames(60);
    let rect_now = lv
        .widgets()
        .into_iter()
        .filter(|(l, _)| plain(l) == wanted)
        .map(|(_, r)| r)
        .find(|r| (r.center().y - rect.center().y).abs() < 200.0)
        .expect("still drawn once the scroll settles");
    lv.click_screen(rect_now.center());
    let running = lv.d.app.learn.run.as_ref().map(|r| r.lesson().id.clone());
    assert_eq!(running.as_deref(), Some(other));
}
