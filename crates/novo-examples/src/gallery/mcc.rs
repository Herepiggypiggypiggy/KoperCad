//! The motor control centre example: a 400 V incoming switch, three direct-on-line feeders and one
//! star-delta feeder, each with its motor protection breaker, contactor, terminals, motor cable and
//! 24 V DC control circuit, over six pages and a laid-out cabinet. Illustrative: sizes and ratings
//! are planning values, not a verified design.
//!
//! Ported to the spec pipeline: its source is `examples/motor-control-centre/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/motor-control-centre/example.toml`).
pub const MCC_EXAMPLE_NAME: &str = "Motor control centre (example)";

/// Draws the example into a project that has only its empty first page. The example is the spec in
/// `examples/motor-control-centre/`, built by the generic builder; its cabinet is sized from its
/// parts.
pub fn build_mcc_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::motor_control_centre();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Motor control centre example".into(),
            reason: e.to_string(),
        })
}
