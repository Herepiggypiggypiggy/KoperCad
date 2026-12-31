//! The crane checks over the real crane examples of the kit: the adapter reads each built project,
//! every group runs, the result is deterministic, and no check reports an engine error.

use std::path::{Path, PathBuf};

use novo_checks::crane::adapter::{Extras, from_project_with};
use novo_checks::crane::{Settings, Severity, run};
use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};

const IDS: [&str; 8] = [
    "default-crane",
    "crane-cabinet",
    "crane-cabinet-vfd-hoist",
    "crane-simulation",
    "gantry-crane",
    "jib-crane",
    "monorail-hoist",
    "two-crane-runway",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn build(id: &str) -> Project {
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    doc.project().clone()
}

#[test]
fn every_kit_example_runs_through_all_groups_deterministically() {
    let extras = Extras {
        documentation: Some((true, true)),
        ..Extras::default()
    };
    for id in IDS {
        let p = build(id);
        let m = from_project_with(&p, &extras);
        assert!(!m.pages.is_empty(), "{id}: no pages read");
        assert!(!m.facing_points.is_empty(), "{id}: no geometry read");
        let a = run(&m, &Settings::default());
        let b = run(&from_project_with(&p, &extras), &Settings::default());
        assert_eq!(a, b, "{id}: findings differ between runs");
        // Every finding names a catalogue check and a subject.
        for f in &a {
            assert!(
                novo_checks::crane::CATALOGUE
                    .iter()
                    .any(|c| c.id == f.check),
                "{id}: {} is not in the catalogue",
                f.check
            );
            assert!(
                !f.subject.is_empty() && !f.message.is_empty(),
                "{id}: {f:?}"
            );
        }
        // Facts the examples do not state stay unknown: no sizing error from a missing property.
        assert!(
            !a.iter()
                .any(|f| f.check.starts_with('D') && f.severity == Severity::Error),
            "{id}: sizing error without facts"
        );
    }
}

#[test]
fn the_default_cranes_incoming_cable_and_earth_carry_the_supply_section() {
    let project = build("default-crane");
    let supply: Vec<Option<f64>> = project
        .wires()
        .filter(|w| {
            [w.from, w.to].iter().any(|end| {
                end.as_pin()
                    .and_then(|p| project.symbol(p.symbol))
                    .is_some_and(|s| s.symbol.0.ends_with("socket_box_4"))
            })
        })
        .map(|w| w.cross_section_mm2)
        .collect();
    assert_eq!(
        supply,
        [Some(16.0); 4],
        "L1, L2, L3 and PE of the incoming cable"
    );
    let cable = project
        .cables()
        .find(|c| c.tag.to_string().ends_with("WS01"))
        .unwrap();
    assert!(
        cable
            .cores
            .iter()
            .all(|c| c.cross_section_mm2 == Some(16.0))
    );
}
