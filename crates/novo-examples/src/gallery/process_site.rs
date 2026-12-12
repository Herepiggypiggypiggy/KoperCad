//! The process site example: a whole small site in one cabinet lineup of eleven sections (the last two with the PLC and the safety relays) of up to eight motors. Its source is
//! the spec folder `examples/process-site/` (made by `scripts/examples/gen_feeder_plant.py`), built by the generic
//! builder; every section's enclosure is derived from its parts.
//! Illustrative: sizes and ratings are planning values, not a verified design.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name).
pub const PROCESS_SITE_EXAMPLE_NAME: &str = "Process site (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_process_site_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::process_site();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Process site example".into(),
            reason: e.to_string(),
        })
}
