//! What ALU-323 "Catch a fault that comes and goes" says the replay report shows: the step where
//! the faulted plant starts to differ from a healthy one, and the defect in that step.

use novo_core::Document;
use novo_examples::gallery::build_example;
use novo_sim::inject::Defect;
use novo_sim::walkthrough::{Action, Walkthrough, run};

#[test]
fn the_report_names_the_defect_at_the_step_where_the_plants_start_to_differ() {
    let mut doc = Document::default();
    build_example(&mut doc).unwrap();
    let press = |operated| Action::Operate {
        device: "-S1".into(),
        pin: None,
        operated,
    };
    let defect = Defect::ContactStuckOpen {
        device: "-K1".into(),
        pin: Some("13".into()),
    };
    let walk = Walkthrough::new("comes and goes")
        .at(0.0, press(true))
        .at(1.0, press(false))
        .at(
            5.0,
            Action::Inject {
                with: defect.clone(),
            },
        )
        .at(9.0, Action::Repair { with: defect });
    let report = run(doc.project(), &walk);
    let first = report
        .steps
        .iter()
        .find(|s| !s.appeared.is_empty())
        .expect("the two plants differ somewhere");
    assert!(first.label.starts_with("Inject"), "{}", first.label);
    assert!(
        first
            .appeared
            .iter()
            .any(|a| a.contains("coil") && a.contains("is off")),
        "{:?}",
        first.appeared
    );
}
