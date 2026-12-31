//! What the three ALU-323 conveyor fault lessons say about the plant, run against the simulator:
//! which stuck contact gives which symptom, and that the waits the text asks for are long enough.

use novo_core::Document;
use novo_examples::build::build_spec;
use novo_examples::spec::Spec;
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Check, Walkthrough, run};

fn conveyor() -> Document {
    let mut doc = Document::default();
    let spec = Spec::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/conveyor-line"
    )))
    .unwrap();
    build_spec(&mut doc, &spec).unwrap();
    doc
}

fn press(operated: bool) -> Action {
    Action::Operate {
        device: "-S2".into(),
        pin: None,
        operated,
    }
}

fn coil(device: &str, on: bool) -> Action {
    Action::Expect {
        check: Check::Coil {
            device: device.into(),
            on,
        },
    }
}

fn stuck(device: &str, pin: &str) -> Defect {
    Defect::ContactStuckOpen {
        device: device.into(),
        pin: Some(pin.into()),
    }
}

fn passes(walk: &Walkthrough) {
    let report = run(conveyor().project(), walk);
    assert!(report.ok(), "{}", report.to_markdown());
    assert!(report.passed > 0, "nothing was checked");
}

/// A start with Line start held for one second, then the checks `wait` seconds after the press.
fn started(defect: Option<Defect>) -> Walkthrough {
    let mut walk = Walkthrough::new("start the line");
    if let Some(with) = defect {
        walk = walk.at(0.1, Action::Inject { with });
    }
    walk.at(1.0, press(true)).at(2.0, press(false))
}

#[test]
fn a_healthy_line_has_belt_two_in_after_ten_seconds_and_belt_one_after_fifteen() {
    passes(
        &started(None)
            .at(11.0, coil("-K2", true))
            .at(16.0, coil("-K1", true)),
    );
}

#[test]
fn the_open_hold_contact_drops_the_line_out_when_start_is_let_go() {
    passes(
        &Walkthrough::new("line drops out")
            .at(
                0.1,
                Action::Inject {
                    with: stuck("-K10", "13"),
                },
            )
            .at(1.0, press(true))
            .at(1.5, coil("-K10", true))
            .at(2.0, press(false))
            .at(2.5, coil("-K10", false)),
    );
}

#[test]
fn the_open_timed_contact_leaves_belt_two_and_belt_one_waiting() {
    passes(
        &started(Some(stuck("-K11", "17")))
            .at(11.0, coil("-K3", true))
            .at(11.0, coil("-K2", false))
            .at(16.0, coil("-K1", false)),
    );
}

#[test]
fn the_open_belt_full_contact_holds_back_only_belt_one() {
    passes(
        &started(Some(stuck("-K13", "11")))
            .at(16.0, coil("-K2", true))
            .at(16.0, coil("-K13", false))
            .at(16.0, coil("-K1", false)),
    );
}
