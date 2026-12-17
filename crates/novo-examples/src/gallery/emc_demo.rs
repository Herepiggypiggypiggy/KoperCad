//! The EMC example (View > EMC view, "Open EMC example"): the motor starter plus a page with a
//! frequency converter, an unshielded motor cable, a PLC with an analog input and a 24 V supply, so
//! every layer of the EMC view has something to show. Illustrative: the layout is a typical bad
//! first draft on purpose (signal wires beside the motor output), not a recommendation.
//!
//! Ported to the spec pipeline: its source is `examples/emc/`.

use novo_core::{Document, Result as ModelResult};

/// What the project is called (the spec's name, `examples/emc/example.toml`).
pub const EMC_EXAMPLE_NAME: &str = "Drive and signals (EMC example)";

/// Draws the EMC example into a project that has only its empty first page. The example is the spec
/// in `examples/emc/`, built by the generic builder; its cabinet is sized from its parts.
pub fn build_emc_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let spec = crate::spec::embedded::emc();
    crate::build::build_spec(doc, &spec)
        .map(|built| built.changes)
        .map_err(|e| novo_core::ModelError::Refused {
            what: "EMC example".into(),
            reason: e.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The net classes lesson starts from the EMC example; `UPDATE_LESSONS=1`
    /// rewrites its `project.json`.
    #[test]
    fn the_emc_net_classes_lesson_project_is_the_emc_example() {
        let mut doc = Document::default();
        build_emc_example(&mut doc).unwrap();
        let json = format!("{}\n", doc.project().to_json());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/lessons/emc-net-classes/project.json");
        if std::env::var_os("UPDATE_LESSONS").is_some() {
            std::fs::write(&path, &json).unwrap();
            return;
        }
        let on_disk = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}. Run with UPDATE_LESSONS=1", path.display()));
        assert!(
            on_disk == json,
            "{} is out of date. Run: UPDATE_LESSONS=1 cargo test -p novo-app --lib emc::demo",
            path.display()
        );
        assert!(json.len() < 400 * 1024, "{} bytes", json.len());
    }

    #[test]
    fn the_emc_example_builds_and_has_a_drive_a_plc_and_wires() {
        let mut doc = Document::default();
        build_emc_example(&mut doc).unwrap();
        let project = doc.project();
        for t in ["-U1", "-A1", "-A2", "-G1"] {
            assert!(
                project.devices().any(|d| d.tag.to_string().ends_with(t)),
                "no device {t}"
            );
        }
        assert!(
            project.wires().count() >= 12,
            "{} wires",
            project.wires().count()
        );
    }
}
