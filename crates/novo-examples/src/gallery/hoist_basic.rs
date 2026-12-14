//! The basic hoist example (small): a 1.5 kW hoist motor with a spring holding brake on a reversing
//! starter, an upper and a lower limit switch and an emergency stop, 24 V DC control, a laid-out
//! cabinet and a parts list, over four pages. The motor carries the hoist data, so Simulate > Hoist
//! run and Hoist in 3D run it from the circuit. No travel, no radio, no cogs.
//! Illustrative: sizes and ratings are planning values, not a verified lifting design.
//! Its source is `examples/hoist-basic/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/hoist-basic/example.toml`).
pub const HOIST_BASIC_EXAMPLE_NAME: &str = "Hoist, basic (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_hoist_basic_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::hoist_basic();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Hoist example".into(),
            reason: e.to_string(),
        })
}
