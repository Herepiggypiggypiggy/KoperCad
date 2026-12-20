//! The pump station example: two variable-speed pumps, each with its motor protection breaker, line
//! contactor, frequency drive, screened motor cable and motor, a pressure transmitter and a dry-run
//! float switch in the field, 24 V DC control and a laid-out cabinet, over five pages.
//! Illustrative: sizes and ratings are planning values, not a verified design.
//!
//! Ported to the spec pipeline: its source is `examples/pump-station/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/pump-station/example.toml`).
pub const PUMP_EXAMPLE_NAME: &str = "Pump station (example)";

/// Draws the example into a project that has only its empty first page. The example is the spec in
/// `examples/pump-station/`, built by the generic builder; its cabinet is sized from its parts.
pub fn build_pump_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::pump_station();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Pump station example".into(),
            reason: e.to_string(),
        })
}
