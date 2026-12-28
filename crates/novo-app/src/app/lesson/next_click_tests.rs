//! A click whose press began on one step's button must not press the button that takes its place
//! on the next step: Next, "Do it for me" and Skip share one spot on the card (lesson walk H1).
use super::verify_cables_tests::Lv;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2};

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

impl Lv {
    /// The grace after a step change is over (real time, which a test does not wait for).
    fn past_grace(&mut self) {
        self.d.app.learn.card_step_at = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_secs(2))
            .unwrap_or_else(std::time::Instant::now);
        self.frames(2);
    }
}

fn spot(lv: &mut Lv) -> Pos2 {
    lv.widgets()
        .into_iter()
        .find(|w| w.0.starts_with("Next"))
        .expect("a Next button")
        .1
        .center()
}

/// Press on Next, the step changes while the button is held (a step that ticks and moves on by
/// itself does this), release over the same spot, now "Do it for me".
#[test]
fn a_press_on_next_does_not_release_onto_the_next_steps_button() {
    let mut lv = Lv::start("motor-starter");
    assert_eq!(lv.step(), "plan");
    let pos = spot(&mut lv);
    lv.d.frame_with(vec![Event::PointerMoved(pos)]);
    lv.d.frame_with(vec![button(pos, true)]);
    // The lesson moves on while the pointer is down.
    lv.d.app.learn_move(crate::app::learn::Move::Next);
    lv.frames(2);
    assert_eq!(lv.step(), "breaker");
    assert!(
        lv.widgets().iter().any(|w| w.0.contains("Do it for me")),
        "the same spot now holds Do it for me"
    );
    lv.d.frame_with(vec![button(pos, false)]);
    lv.frames(3);
    assert_eq!(
        lv.step(),
        "breaker",
        "the release pressed the next step's button"
    );
}

/// The ordinary click still works: press and release on Next, one step, nothing more.
#[test]
fn an_ordinary_click_on_next_moves_exactly_one_step() {
    let mut lv = Lv::start("motor-starter");
    let pos = spot(&mut lv);
    lv.click_screen(pos);
    assert_eq!(lv.step(), "breaker");
    // And the next, deliberate click on the same spot does press it.
    let skip = lv
        .widgets()
        .into_iter()
        .find(|w| w.0.contains("Do it for me"))
        .expect("Do it for me")
        .1
        .center();
    // A moment later (the grace after a step change has passed).
    lv.past_grace();
    lv.click_screen(skip);
    assert_ne!(lv.step(), "breaker", "a fresh click must still work");
}

/// RW-15: the card advances by itself and "Do it for me" is now where Next was; a click aimed at
/// Next, a moment after the change, must not do the new step for the learner.
#[test]
fn a_click_right_after_a_step_change_does_not_press_do_it_for_me() {
    let mut lv = Lv::start("motor-starter");
    lv.d.app.learn_move(crate::app::learn::Move::Next);
    lv.frames(2);
    assert_eq!(lv.step(), "breaker");
    let pos = lv
        .widgets()
        .into_iter()
        .find(|w| w.0.contains("Do it for me"))
        .expect("Do it for me")
        .1
        .center();
    lv.click_screen(pos);
    assert_eq!(
        lv.step(),
        "breaker",
        "a click on the spot, right after the change, pressed Do it for me"
    );
    // After the grace the same click is deliberate and works.
    lv.past_grace();
    lv.click_screen(pos);
    assert_ne!(lv.step(), "breaker");
}

/// RW-15 root: Next stays at the right end of the Back row on every step (the card itself may sit
/// higher or lower as the other panes change, so the row is compared, not the screen), and "Do it for me" / Skip never sit on it,
/// so a click aimed at Next after the card moved on by itself cannot do the step for the learner.
#[test]
fn next_keeps_one_place_and_nothing_else_sits_on_it() {
    let mut lv = Lv::start("motor-starter");
    let next_rect = |lv: &mut Lv| {
        lv.widgets()
            .into_iter()
            .find(|w| w.0.starts_with("Next"))
            .expect("a Next button")
            .1
    };
    let back = |lv: &mut Lv| {
        lv.widgets()
            .into_iter()
            .find(|w| w.0.contains("Back"))
            .expect("a Back button")
            .1
    };
    let first = next_rect(&mut lv);
    let first_back = back(&mut lv);
    for _ in 0..4 {
        lv.d.app.learn_move(crate::app::learn::Move::Next);
        lv.frames(2);
        let r = next_rect(&mut lv);
        assert_eq!(r.size(), first.size(), "Next changed size on {}", lv.step());
        assert_eq!(r.max.x, first.max.x, "Next moved sideways on {}", lv.step());
        let b = back(&mut lv);
        assert_eq!(
            r.min.y - b.min.y,
            first.min.y - first_back.min.y,
            "Next left the Back row on {}",
            lv.step()
        );
        for w in lv.widgets() {
            if w.0.contains("Do it for me") || w.0.starts_with("Skip") || w.0.contains("Show me") {
                assert!(!w.1.intersects(r), "{} sits on Next", w.0);
            }
        }
    }
}

/// A prediction is a step to read: the card waits for Next there (B5-12, RW-91).
#[test]
fn a_prediction_step_never_moves_on_by_itself() {
    let lesson = novo_learn::Lesson::parse(
        &std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/lessons/alu-302-relay-or-plc/lesson.toml"),
        )
        .unwrap(),
    )
    .unwrap();
    let step = lesson
        .steps
        .iter()
        .find(|s| s.predict.is_some())
        .expect("a prediction");
    assert!(!step.auto_advances());
}

/// B5-68: a tick never moves the card. However long the person looks at it, the card stays, and
/// one click on Next moves exactly one step.
#[test]
fn after_a_tick_the_card_waits_and_one_next_moves_one_step() {
    for seconds in [0.5, 2.0, 5.0, 10.0] {
        let mut lv = Lv::start("fault-half-split");
        // As the product runs: no test driver pressing Next.
        lv.d.app.learn.advance_after = std::time::Duration::MAX;
        assert_eq!(lv.step(), "live");
        let ops =
            lv.d.app
                .learn
                .run
                .as_ref()
                .and_then(|r| r.step())
                .map(|s| s.solve.clone())
                .expect("a step");
        lv.solve(&ops);
        let until = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
        while std::time::Instant::now() < until {
            lv.frames(1);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(lv.step(), "live", "the card moved by itself at {seconds} s");
        let next = spot(&mut lv);
        // A QA walk that asks for it (`@auto_next`) is told where this same button is.
        let told = crate::control::CardTick::read(&lv.d.ctx).map(|t| t.next);
        assert!(told.is_some_and(|at| at.distance(next) < 2.0), "{told:?}");
        lv.click_screen(next);
        assert_eq!(lv.step(), "report", "Next at {seconds} s");
    }
}

/// B7-15: an unanswered quiz offers its answers and no "Skip step".
#[test]
fn a_quiz_step_has_no_skip_button() {
    let mut lv = Lv::start("tin213-wire-number-locks");
    for _ in 0..20 {
        if lv.step() == "predict-renumber" {
            break;
        }
        lv.d.app.learn_move(crate::app::learn::Move::Skip);
        lv.frames(2);
    }
    assert_eq!(lv.step(), "predict-renumber");
    let widgets = lv.widgets();
    assert!(widgets.iter().any(|w| w.0.starts_with("Next")));
    assert!(!widgets.iter().any(|w| w.0.contains("Skip step")));
}

/// "Do it for me" on a step it cannot do stays there and says so; only the next press, on what is
/// then "Skip step", moves on.
#[test]
fn do_it_for_me_never_skips_a_step_in_silence() {
    let known = include_str!("../../../../../assets/lessons/do-it-for-me-stops.txt");
    let (lesson, step) = known.lines().next().unwrap().split_once('/').unwrap();
    let mut lv = Lv::start(lesson);
    while lv.step() != step {
        lv.d.app.learn_move(crate::app::learn::Move::Skip);
    }
    let ctx = lv.d.ctx.clone();
    lv.d.app.learn_skip(&ctx);
    for _ in 0..600 {
        if !lv.d.app.learn_hand_busy() {
            break;
        }
        lv.frames(1);
    }
    lv.frames(3);
    assert_eq!(lv.step(), step, "the card stays on the step");
    let has = |lv: &mut Lv, text: &str| lv.widgets().iter().any(|w| w.0.contains(text));
    assert!(has(&mut lv, "Skip step") && !has(&mut lv, "Do it for me"));
    lv.d.app.learn_skip(&ctx);
    assert_ne!(lv.step(), step);
}
