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
    let breaker = project
        .devices()
        .find(|d| {
            d.parts.iter().any(|p| {
                project
                    .part(*p)
                    .is_some_and(|p| p.order_number == "MCB-2P-B10")
            })
        })
        .expect("the incoming breaker");
    assert_eq!(
        breaker.properties.get("trip_curve"),
        Some(&Value::Text("B".into()))
    );
}
