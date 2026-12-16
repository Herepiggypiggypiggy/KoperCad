//! The safety machine example (small): a 0.75 kW motor behind a motor protection breaker and two
//! contactors in series, switched by a safety relay on 24 V DC with a two-channel emergency stop,
//! a reset button and a feedback loop through the mirror contacts of both contactors. One stored
//! safety function meets its required level (PL d); lessons can lower it. Illustration only: values are planning
//! values, not a verified safety design. Its source is `examples/estop-machine/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/estop-machine/example.toml`).
pub const ESTOP_MACHINE_EXAMPLE_NAME: &str = "Machine with emergency stop (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_estop_machine_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::estop_machine();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Safety machine example".into(),
            reason: e.to_string(),
        })
}
