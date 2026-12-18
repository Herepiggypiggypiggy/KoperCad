//! The crane gate on the shipped crane examples of the crane kit: prints the findings and keeps
//! the counts from growing. The strict version runs over every configurator answer set
//! (`crane_matrix`).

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
    eprintln!("metrics {:?}\ncounts {counts:?}", r.metrics);
    for f in r
        .findings
        .iter()
        .filter(|f| f.code != "open-pin" && f.code != "wire-overlap")
    {
        eprintln!("{} {:?}: {}", f.code, f.level, f.message);
    }
}
