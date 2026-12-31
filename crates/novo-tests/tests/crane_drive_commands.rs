//! On the two-crane example each crane's travel button moves its own crane only: both cabinets
//! have a drive `U21` with a terminal `U21.FWD`, and each terminal belongs to its own drive.

use std::path::Path;

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};
use novo_sim::walkthrough::{Verdict, Walkthrough, run};
use serde_json::{Value, json};

#[test]
fn a_travel_button_of_one_crane_does_not_move_the_other() {
    let id = "two-crane-runway";
    let kit = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples")
        .join(id);
    let text = |path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &|_, p: &str| {
        text(p)
    })
    .expect("loads");
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).expect("builds");

    // The example's own walk-through up to crane 1's "bridge forward" button, then the motors.
    let mut walk: Value =
        serde_json::from_str(&text("walkthroughs/anti-collision.json").unwrap()).expect("reads");
    let steps = walk["steps"].as_array_mut().expect("steps");
    steps.retain(|s| s["t"].as_f64().is_some_and(|t| t <= 4.0));
    for (device, is) in [("=CRN+FLD1-M21", "forward"), ("=CRN+FLD2-M21", "stopped")] {
        steps.push(json!({"t": 4.5, "do": "expect",
            "check": {"what": "motor", "device": device, "is": is}}));
    }
    let walk: Walkthrough = serde_json::from_value(walk).expect("a walk-through");
    let report = run(doc.project(), &walk);
    let failed: Vec<_> = report
        .steps
        .iter()
        .filter(|s| s.verdict == Verdict::Fail)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}
