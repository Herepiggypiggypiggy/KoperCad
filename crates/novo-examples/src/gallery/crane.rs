//! The crane example: an overhead crane control cabinet with a two-speed hoist (pole-changing
//! motor, spring brake on a rectifier), bridge and crab travel on frequency drives, a 48 V AC
//! control circuit and a radio receiver with two steps per motion. Drawn from generic, public
//! knowledge of how such cabinets are built; it carries no data from any customer's project.
//! Illustrative: ratings are planning values, not a verified design.
//!
//! Ported to the spec pipeline: its source is `examples/crane-cabinet/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/crane-cabinet/example.toml`).
pub const CRANE_EXAMPLE_NAME: &str = "Overhead crane cabinet (example)";

pub const CAB: &str = "=CRN+CAB";
pub const FLD: &str = "=CRN+FLD";

/// Draws the example into a project that has only its empty first page. The example is the spec in
/// `examples/crane-cabinet/`, built by the generic builder; its cabinet is sized from its parts.
pub fn build_crane_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::crane_cabinet();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Crane example".into(),
            reason: e.to_string(),
        })
}
