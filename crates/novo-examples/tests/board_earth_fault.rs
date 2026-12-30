//! The earth fault study on generated boards with a TT supply: the group
//! RCDs sit behind potentials, and the study has to follow them.

use novo_checks::protection::earth_fault::study;
use novo_core::{Document, Value};
use novo_examples::board::{Earthing, plan, presets, spec_texts};

#[test]
fn a_tt_board_sees_its_group_rcds() {
    let (mut input, rows) = presets::apartment();
    input.earthing = Earthing::Tt;
    let texts = spec_texts(&plan(&rows, &input).unwrap()).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
    doc.transact("TT", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert("plant.earthing".into(), Value::Text("TT".into()));
            i.properties
                .insert("plant.earth_electrode_ohm".into(), 30.0.into());
        })
    })
    .unwrap();
    let project = doc.project();
    let circuits = study(project, &project.netlist());
    assert!(!circuits.is_empty());
    for c in &circuits {
        assert!(c.protected_by_rcd(30.0), "{}: {}", c.tag, c.text);
    }
}
