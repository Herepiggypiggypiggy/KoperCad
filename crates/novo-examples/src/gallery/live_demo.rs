//! The live demo example (small): a 0.75 kW motor on a direct-on-line starter with start and stop
//! buttons, a self-holding contact and a run lamp, all on one sheet. Drawn for the live view and for
//! clips and screenshots: right-angle wiring only, clear margins, no crowded labels.
//! Illustrative: ratings are planning values, not a verified design.
//! Its source is `examples/motor-starter-live/`. The teaching motor starter keeps its flaws.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/motor-starter-live/example.toml`).
pub const LIVE_DEMO_EXAMPLE_NAME: &str = "Motor starter, live demo (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_live_demo_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::motor_starter_live();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Live demo example".into(),
            reason: e.to_string(),
        })
}
