//! The conveyor line example. Its source is the spec folder `examples/conveyor-line/`, built by the
//! generic builder; the enclosure is derived from the parts.
//! Illustrative: sizes and ratings are planning values, not a verified design.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name).
pub const CONVEYOR_EXAMPLE_NAME: &str = "Conveyor line (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_conveyor_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::conveyor_line();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Conveyor line example".into(),
            reason: e.to_string(),
        })
}
