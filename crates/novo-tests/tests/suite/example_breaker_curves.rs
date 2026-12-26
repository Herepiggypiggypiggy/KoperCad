//! A breaker in a shipped example states the curve its description names, so the protection
//! calculations do not fall back to the assumed curve C (PW-B-201).

use novo_core::{Document, Project, Value};

#[test]
fn the_plc_cabinet_incoming_breaker_states_its_b_curve() {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|e| e.id == "plc-cabinet")
        .expect("the PLC cabinet example");
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).expect("the example builds");
    let project = doc.project();
    let curves: Vec<_> = project
        .parts()
        .filter(|p| p.order_number == "MCB-2P-B10")
        .map(|p| p.properties.get("trip_curve").cloned())
        .collect();
    assert_eq!(curves, vec![Some(Value::Text("B".into()))]);
}
