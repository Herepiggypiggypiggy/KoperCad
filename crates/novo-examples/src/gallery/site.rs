//! The site cabinet example: a whole small site in one cabinet lineup of seven sections. Its source is
//! the spec folder `examples/site-plant/` (made by `tools/gen_site_example.py`), built by the generic
//! builder; every section's enclosure is derived from its parts.
//! Illustrative: sizes and ratings are planning values, not a verified design.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name).
pub const SITE_EXAMPLE_NAME: &str = "Site cabinet (example)";

/// Draws the example into a project that has only its empty first page.
pub fn build_site_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::site_plant();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "Site cabinet example".into(),
            reason: e.to_string(),
        })
}
