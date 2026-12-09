//! The bottle filling line example. Its source is the spec folder `examples/bottle-filling-line/`, built by the
//! generic builder; the enclosure is derived from the parts.
//! Illustrative: sizes and ratings are planning values, not a verified design.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name).
pub const FILLING_EXAMPLE_NAME: &str = "Bottle filling line (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_filling_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::bottle_filling_line();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Bottle filling line example".into(),
            reason: e.to_string(),
        })
}
