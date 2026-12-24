//! The crane gate on the shipped default crane: prints the findings and asserts the counts stay at
//! or below the ceilings below (a ratchet: lower the numbers when a fix lands, never raise them).
//! Running the gate over every configurator answer set is the separate `crane_matrix` test of
//! the option-matrix lane, which is not merged yet.

use novo_core::Document;
use novo_examples::build::build_spec;
use novo_examples::gates::crane::{CraneKind, crane_project_gate};
use novo_examples::spec::Spec;

fn gate(example: &str, kind: CraneKind) -> novo_examples::gates::Report {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples")
        .join(example);
    let spec = Spec::load(&dir).expect("the spec loads");
    let mut doc = Document::default();
    build_spec(&mut doc, &spec).expect("the example builds");
    crane_project_gate(doc.project(), kind)
}

#[test]
fn default_crane_report() {
    let r = gate("default-crane", CraneKind::Single);
    let mut counts = std::collections::BTreeMap::new();
    for f in &r.findings {
        *counts.entry(f.code).or_insert(0usize) += 1;
    }
    // Ceilings measured on 2026-12-18. Lower them as the generator is fixed.
    let ceiling = [
        ("open-pin", 42usize),
        ("wire-overlap", 0),
        ("diagonal-wire", 0),
        ("unfed-circuit", 0),
        ("no-incomer", 0),
        ("outside-frame", 0),
    ];
    for (code, max) in ceiling {
        let n = counts.get(code).copied().unwrap_or(0);
        assert!(n <= max, "{code}: {n} findings, ceiling {max}");
    }
    eprintln!("metrics {:?}\ncounts {counts:?}", r.metrics);
    for f in r
        .findings
        .iter()
        .filter(|f| f.code != "open-pin" && f.code != "wire-overlap")
    {
        eprintln!("{} {:?}: {}", f.code, f.level, f.message);
    }
}
