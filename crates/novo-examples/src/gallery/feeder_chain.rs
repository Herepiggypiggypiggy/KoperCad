//! The feeder chain example (small): a 63 A main breaker, a 25 A distribution breaker and a motor
//! protection breaker in series ahead of a contactor and a 0.75 kW motor, on one sheet. It is the base
//! of the selectivity, cascading and starter coordination lessons: the Protection window has three
//! devices in a row to compare. Right-angle wiring only. Illustrative: ratings are planning values.
//! Its source is `examples/feeder-chain/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/feeder-chain/example.toml`).
pub const FEEDER_CHAIN_EXAMPLE_NAME: &str = "Feeder chain (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_feeder_chain_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::feeder_chain();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Feeder chain example".into(),
            reason: e.to_string(),
        })
}
