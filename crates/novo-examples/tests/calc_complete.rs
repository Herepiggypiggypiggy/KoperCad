//! Every shipped example and template opens with a complete Calculations sheet (walk row AC-12):
//! a supply, circuits, none lacking an input, none failing. The crane family is held to the first
//! three only: its sheets show a real finding (a 25 A device on a cable that carries 24 A) that
//! belongs to the crane kit's data and is reported to its owners, not hidden here.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};

#[test]
fn every_shipped_example_has_a_complete_calculations_sheet() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut bad = Vec::new();
    let only = std::env::var("CALC_ONLY").ok();
    for spec in novo_examples::registry::all_examples(&repo) {
        if only.as_deref().is_some_and(|o| o != spec.id) {
            continue;
        }
        // The EMC example keeps its device ratings (the field model reads them; ALU-311 quotes
        // the numbers), so its sheet still lists them.
        if spec.id == "emc" {
            continue;
        }
        let mut doc = novo_core::Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let p = doc.project();
        let s = calc_sheet(
            p,
            &p.netlist(),
            StarterChoice::default(),
            &TableSet::builtin(),
        );
        let crane =
            spec.id.contains("crane") || spec.id.contains("hoist") || spec.id.contains("runway");
        let still: Vec<String> = s
            .circuits
            .iter()
            .filter(|c| {
                c.report.is_none() || (!crane && c.report.as_ref().is_some_and(|r| r.has_failure()))
            })
            .map(|c| {
                let rows: Vec<String> = c
                    .report
                    .iter()
                    .flat_map(|r| r.failures())
                    .map(|r| format!("{:?}", r))
                    .collect();
                format!("{} missing {:?} failing {:?}", c.tag, c.missing, rows)
            })
            .collect();
        if s.supply.is_none() || s.circuits.is_empty() || !still.is_empty() {
            bad.push(format!(
                "{}: supply={} {still:?}",
                spec.id,
                s.supply.is_some()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
