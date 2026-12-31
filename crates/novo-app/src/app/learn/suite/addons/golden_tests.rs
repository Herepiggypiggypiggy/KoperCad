//! The add-on cards as they are painted, at a narrow, a middle and a wide width, in every
//! state.

use super::*;
use crate::app::learn::suite::golden_tests as golden;
use std::fmt::Write;

fn states() -> Vec<State> {
    let course = |done| State::Course {
        path: "p".to_owned(),
        done,
        total: 3,
    };
    vec![
        State::NotInstalled,
        State::Preparing(Some("t".to_owned())),
        State::Preparing(None),
        course(0),
        course(1),
    ]
}

#[test]
fn the_cards_are_painted_as_designed() {
    let mut now = String::new();
    let cards = [
        (
            "process-pumping",
            "Process and pumping",
            "Not installed yet",
        ),
        (
            "mcc-kit",
            "MCC en schakelmateriaal",
            "Nog niet geïnstalleerd",
        ),
    ];
    for (id, name, line) in cards {
        for width in [184.0, 238.0, 242.0, 268.0, 330.0] {
            for state in states() {
                let card = Card {
                    id: id.to_owned(),
                    name: name.to_owned(),
                    state: state.clone(),
                };
                let action = match state {
                    State::Preparing(None) => None,
                    _ => Some("See lessons"),
                };
                // The pointer only changes the edge: one width shows it.
                for &hovered in if width == 242.0 {
                    &[false, true][..]
                } else {
                    &[false][..]
                } {
                    let mut needed = 0.0;
                    let shapes = golden::painted(|ui| {
                        let words =
                            card_words(ui, (width, 155.0), &card, "Add-on course", line, action);
                        needed = words.needed;
                        let r = egui::Rect::from_min_size(
                            egui::pos2(10.0, 10.0),
                            egui::vec2(width, words.needed.ceil().max(155.0)),
                        );
                        paint_card(ui, r, &card, words, hovered);
                    });
                    writeln!(now, "== {id} {width} {state:?} {hovered} needs {needed:.1}").unwrap();
                    now.push_str(&shapes);
                }
            }
        }
    }
    golden::check(
        "src/app/learn/suite/addons/cards.golden",
        include_str!("cards.golden"),
        &now,
    );
}

#[test]
fn heights_and_rows_follow_the_window() {
    assert_eq!(card_height(300.0), 146.0);
    assert_eq!(card_height(700.0), 182.0);
    assert_eq!(card_height(2000.0), 230.0);
    assert_eq!(band_height(150.0), 182.0);
    assert_eq!(first_screen(340.0, 146.0), (534.0, 320.0));
    assert_eq!(first_screen(700.0, 182.0), (700.0, 450.0));
    assert_eq!(first_screen(1200.0, 230.0), (1200.0, 560.0));
    assert_eq!(extra_height(0, 100.0), 0.0);
    assert_eq!(extra_height(4, 100.0), 0.0);
    assert_eq!(extra_height(5, 100.0), 116.0);
    // A row that ends one point below the window counts as seen.
    assert_eq!(next_row(401.0, 300.0, 101.0, 2), Some(1));
    assert_eq!(next_row(400.0, 300.0, 101.0, 1), None);
    assert_eq!(next_row(399.0, 300.0, 101.0, 1), Some(0));
    assert_eq!(next_row(1000.0, 300.0, 101.0, 0), None);
}
