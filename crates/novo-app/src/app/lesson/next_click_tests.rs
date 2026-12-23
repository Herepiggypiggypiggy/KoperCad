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

/// The same press, but the step moves on by itself while the button is held: the step ticks
/// (its work is done) and, once the tick has shown, the card advances on its own, so the spot
/// the pointer is on changes under it (lesson walk F28-3).
#[test]
fn a_press_on_next_while_the_card_advances_by_itself_stays_on_the_step_it_advanced_to() {
    let mut lv = Lv::start("motor-starter");
    lv.d.app.learn.advance_after = std::time::Duration::from_secs(3600);
    lv.d.app.learn_move(crate::app::learn::Move::Next); // to the breaker step
    lv.frames(2);
    assert_eq!(lv.step(), "breaker");
    let ops =
        lv.d.app
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .map(|s| s.solve.clone())
            .expect("a step");
    lv.solve(&ops);
    lv.frames(3);
    assert_eq!(lv.step(), "breaker", "the tick waits to be shown");
    assert!(lv.d.app.learn.run.as_ref().unwrap().is_done("breaker"));
    let pos = spot(&mut lv);
    lv.d.frame_with(vec![Event::PointerMoved(pos)]);
    lv.d.frame_with(vec![button(pos, true)]);
    // The tick has shown long enough: the card moves on by itself under the held button.
    lv.d.app.learn.advance_after = std::time::Duration::ZERO;
    lv.frames(3);
    let landed = lv.step();
    assert_ne!(landed, "breaker", "the card should have advanced by itself");
    lv.d.frame_with(vec![button(pos, false)]);
    lv.frames(3);
    assert_eq!(
        lv.step(),
        landed,
        "the release pressed the button of the step it advanced to"
    );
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

/// B5-12: the card moves on by itself and a Next aimed at the step that went away must not skip
/// the new one unseen; a deliberate press a moment later works.
#[test]
fn a_next_right_after_an_automatic_advance_is_ignored_until_the_grace_is_over() {
    let mut lv = Lv::start("fault-half-split");
    assert_eq!(lv.step(), "live");
    lv.d.app.learn.advance_after = std::time::Duration::ZERO;
    let ops =
        lv.d.app
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .map(|s| s.solve.clone())
            .expect("a step");
    lv.solve(&ops);
    lv.frames(4);
    assert_eq!(
        lv.step(),
        "report",
        "the card should have advanced by itself"
    );
    assert!(lv.d.app.learn.auto_advanced_at.is_some());
    lv.d.app.learn.advance_after = std::time::Duration::from_secs(3600);
    let next = spot(&mut lv);
    lv.click_screen(next);
    assert_eq!(
        lv.step(),
        "report",
        "a Next just after the advance skipped a step"
    );
    lv.d.app.learn.auto_advanced_at =
        std::time::Instant::now().checked_sub(std::time::Duration::from_secs(2));
    lv.past_grace();
    lv.click_screen(next);
    assert_eq!(lv.step(), "list", "a deliberate Next must work");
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

/// Tick, then Next on the very frame the pending automatic advance is due: exactly one step, and
/// the reading step stays on screen afterwards (no second move from the same tick).
#[test]
fn a_next_on_the_frame_the_advance_is_due_moves_exactly_one_step() {
    let mut lv = Lv::start("fault-half-split");
    assert_eq!(lv.step(), "live");
    lv.d.app.learn.advance_after = std::time::Duration::from_secs(3600);
    let ops =
        lv.d.app
            .learn
            .run
            .as_ref()
            .and_then(|r| r.step())
            .map(|s| s.solve.clone())
            .expect("a step");
    lv.solve(&ops);
    lv.frames(4);
    assert_eq!(lv.step(), "live", "the tick waits to be shown");
    let next = spot(&mut lv);
    // The tick has been shown long enough: the advance is due now, with the click in the same frame.
    lv.d.app.learn.advance_after = std::time::Duration::ZERO;
    lv.click_screen(next);
    let after_click = lv.step();
    lv.past_grace();
    lv.frames(30);
    assert_eq!(after_click, "report", "one click, one step");
    assert_eq!(lv.step(), "report", "and the reading step stays");
}
