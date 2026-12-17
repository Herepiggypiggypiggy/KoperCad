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
    lv.click_screen(skip);
    assert_ne!(lv.step(), "breaker", "a fresh click must still work");
}
