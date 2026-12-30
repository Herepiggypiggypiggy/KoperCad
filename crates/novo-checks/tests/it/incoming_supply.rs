//! PW-B-077 and PW-B-152: the incoming switch or main fuse against the demand and the fault
//! current, just below and just above both limits, and "not known" for a missing figure.

use novo_checks::{Problem, ProblemKind, Severity, check};
use novo_core::{DeviceTag, Document, Value};

fn project(props: &[(&str, Value)]) -> Document {
    let mut doc = Document::default();
    doc.transact("Incoming", |tx| {
        tx.set_info(|i| {
            for (k, v) in props {
                i.properties.insert((*k).into(), v.clone());
            }
        })?;
        tx.add_page("1")?;
        tx.add_device(DeviceTag::product("Q1"), "Main switch")?;
        Ok(())
    })
    .unwrap();
    doc
}

fn found(doc: &Document) -> Vec<Problem> {
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::IncomingSupply)
        .collect()
}

fn f(v: f64) -> Value {
    Value::Float(v)
}

fn full(demand: f64, fault_ka: f64) -> Vec<(&'static str, Value)> {
    vec![
        ("incoming.rated_a", f(400.0)),
        ("incoming.demand_a", f(demand)),
        ("incoming.rating_ka", f(12.0)),
        ("incoming.rating_basis", Value::Text("Icw, 1 s".into())),
        ("incoming.device", Value::Text("Q1".into())),
        ("supply.short_circuit_ka", f(fault_ka)),
    ]
}

#[test]
fn demand_at_the_rating_passes_and_just_above_warns() {
    assert!(found(&project(&full(400.0, 12.0))).is_empty());
    let above = found(&project(&full(400.1, 12.0)));
    assert_eq!(above.len(), 1, "{above:?}");
    assert_eq!(above[0].severity, Severity::Warning);
    assert!(above[0].message.contains("above the 400 A"));
    assert!(above[0].message.contains("estimate"));
    assert!(found(&project(&full(399.9, 12.0))).is_empty());
}

#[test]
fn fault_current_at_the_rating_passes_and_just_above_is_an_error() {
    assert!(found(&project(&full(100.0, 12.0))).is_empty());
    let above = found(&project(&full(100.0, 12.1)));
    assert_eq!(above.len(), 1, "{above:?}");
    assert_eq!(above[0].severity, Severity::Error);
    assert!(above[0].message.contains("Icw, 1 s"));
    assert!(!above[0].at.is_empty());
}

#[test]
fn both_limits_exceeded_gives_both_findings() {
    assert_eq!(found(&project(&full(500.0, 25.0))).len(), 2);
}

#[test]
fn a_missing_figure_is_said_not_to_be_known() {
    let mut p = full(100.0, 12.0);
    p.retain(|(k, _)| *k != "incoming.demand_a");
    let got = found(&project(&p));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].severity, Severity::Info);
    assert!(got[0].message.starts_with("Demand not known"));

    let mut p = full(100.0, 12.0);
    p.retain(|(k, _)| *k != "incoming.rating_ka");
    let got = found(&project(&p));
    assert_eq!(got.len(), 1);
    assert!(
        got[0]
            .message
            .starts_with("Short-circuit rating not stated")
    );

    let mut p = full(100.0, 12.0);
    p.retain(|(k, _)| *k != "supply.short_circuit_ka");
    let got = found(&project(&p));
    assert_eq!(got.len(), 1);
    assert!(got[0].message.starts_with("Fault current not known"));
}

#[test]
fn a_project_without_an_incoming_device_is_left_alone() {
    assert!(found(&project(&[("supply.short_circuit_ka", f(50.0))])).is_empty());
}

#[test]
fn the_board_properties_are_read_when_the_incoming_ones_are_absent() {
    let doc = project(&[
        ("board.main_a", f(35.0)),
        ("board.demand_a", f(36.0)),
        ("supply.short_circuit_ka", f(6.0)),
    ]);
    let got = found(&doc);
    assert!(
        got.iter().any(|p| p.severity == Severity::Warning),
        "{got:?}"
    );
}

/// RR-4329-2: a typed figure that is a minimum fault current does not hide the maximum the
/// transformer can deliver.
#[test]
fn the_larger_of_the_typed_and_the_derived_fault_current_is_compared() {
    let mut p = full(100.0, 3.0);
    p.push(("supply.transformer_kva", f(630.0)));
    p.push(("supply.uk_percent", f(4.0)));
    let got = found(&project(&p));
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].severity, Severity::Error);
}

/// RR-4329-1: a device with no stated rating is reported as "not stated" with the reason, not
/// passed.
#[test]
fn a_device_with_no_stated_rating_says_why() {
    let mut p = full(100.0, 5.0);
    p.retain(|(k, _)| *k != "incoming.rating_ka");
    p.retain(|(k, _)| *k != "incoming.rating_basis");
    p.push((
        "incoming.rating_basis",
        Value::Text("the switch article states no withstand".into()),
    ));
    let got = found(&project(&p));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0]
            .message
            .starts_with("Short-circuit rating not stated")
    );
    assert!(got[0].message.contains("states no withstand"));
}

/// With only one of the transformer figures the derived maximum is not used: a typed current equal
/// to the rating stays a pass (the derived value of a typed current alone is above it by the
/// voltage factor).
#[test]
fn one_transformer_figure_alone_does_not_change_the_typed_fault_current() {
    for key in ["supply.transformer_kva", "supply.uk_percent"] {
        let mut p = full(100.0, 12.0);
        p.push((
            key,
            f(if key == "supply.uk_percent" {
                4.0
            } else {
                630.0
            }),
        ));
        let got = found(&project(&p));
        assert!(got.is_empty(), "{key}: {got:?}");
    }
}
