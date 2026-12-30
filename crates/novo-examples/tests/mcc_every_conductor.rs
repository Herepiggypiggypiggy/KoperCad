//! The motor control centre's star-delta motor: every conductor is judged on
//! its own section, not only the first wires behind the breaker.

use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{StarterChoice, calc_sheet};
use novo_checks::{ProblemKind, check};
use novo_core::{Document, Wire, WireId};
use novo_examples::all_examples;

fn mcc() -> Document {
    let mut doc = Document::default();
    let e =
        all_examples(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples"))
            .into_iter()
            .find(|e| e.id == "motor-control-centre")
            .expect("the example");
    (e.build)(&mut doc).unwrap();
    doc
}

/// The wires that end on `=MCC+FLD-M4`'s winding ends W2, U2, V2.
fn leads(doc: &Document) -> Vec<WireId> {
    let p = doc.project();
    p.wires()
        .filter(|w| {
            [w.from, w.to].into_iter().any(|e| {
                let novo_core::Endpoint::Pin { symbol, pin } = e else {
                    return false;
                };
                let s = p.symbol(symbol).unwrap();
                s.symbol.0.ends_with("motor_3ph_6t")
                    && ["W2", "U2", "V2"].contains(&s.pins[usize::from(pin)].name.as_str())
            })
        })
        .map(|w| w.id)
        .collect()
}

#[test]
fn the_shipped_leads_are_not_thinner_than_the_table() {
    let doc = mcc();
    for id in leads(&doc) {
        let w = doc.project().wire(id).unwrap();
        assert!(w.cross_section_mm2.is_some_and(|a| a >= 1.5), "{w:?}");
    }
    assert!(
        !check(doc.project())
            .iter()
            .any(|p| p.message.contains("thinner than the rating table"))
    );
}

#[test]
fn a_thin_lead_of_the_star_delta_motor_is_found() {
    let mut doc = mcc();
    let lead = leads(&doc)[0];
    doc.transact("Thin", |tx| {
        tx.update::<Wire>(lead, |w| w.cross_section_mm2 = Some(0.75))
    })
    .unwrap();
    let problems = check(doc.project());
    assert!(
        problems
            .iter()
            .any(|p| p.kind == ProblemKind::CableRating && p.message.contains("0.75")),
        "{problems:?}"
    );
    let sheet = calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    );
    let q4 = sheet
        .circuits
        .iter()
        .find(|c| c.tag == "=MCC+CAB-Q4")
        .expect("Q4");
    assert!(
        q4.unchecked.iter().any(|u| u.contains("0.75"))
            || q4.report.as_ref().is_some_and(|r| r.has_failure()),
        "{q4:?}"
    );
}
