//! The roller door example (small): a 0.75 kW door motor on a reversing
//! starter with two position switches and a safety edge in the field, 24 V
//! DC control, a laid-out cabinet and a parts list, over four pages.
//! Illustrative: sizes and ratings are planning values, not a verified design.
//! First example ported to the spec pipeline (`docs/examples/PIPELINE.md`).

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/door/example.toml`).
pub(crate) const DOOR_EXAMPLE_NAME: &str = "Roller door (example)";

/// Draws the example into a project that has only its empty first page. The example is the spec
/// in `examples/door/`, built by the generic builder; its cabinet is sized from its parts.
pub(crate) fn build_door_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = novo_examples::spec::embedded::door();
    novo_examples::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Roller door example".into(),
            reason: e.to_string(),
        })
}
