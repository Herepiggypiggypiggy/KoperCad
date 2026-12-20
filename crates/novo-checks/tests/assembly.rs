//! The IEC 61439 assembly study read from a real project (Gate 1 motor
//! starter): ratings against the prospective current, device ratings,
//! records and the plate.

use novo_checks::Severity;
use novo_checks::assembly::analysis::{analyse, routine_rows};
use novo_checks::assembly::store::{self, record_value};
use novo_checks::assembly::verification::{Outcome, Record, Route, Status};
use novo_core::{Device, Document, Value};
use novo_tests::motor_starter;

fn info(doc: &mut Document, props: &[(&str, Value)]) {
    doc.transact("info", |tx| {
        tx.set_info(|i| {
            for (k, v) in props {
                i.properties.insert((*k).to_string(), v.clone());
            }
        })
    })
    .unwrap();
}

fn text(s: &str) -> Value {
    Value::Text(s.into())
}

fn starter(supply_ka: f64, fuse_icu_ka: f64) -> Document {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("f1", |tx| {
        tx.update::<Device>(ms.f1, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(25.0));
            d.properties
                .insert("breaking_capacity_ka".into(), Value::Float(fuse_icu_ka));
            d.properties
                .insert("power_loss_w".into(), Value::Float(6.0));
        })
    })
    .unwrap();
    info(
        &mut doc,
        &[("supply.short_circuit_ka", Value::Float(supply_ka))],
    );
    doc
}

fn status_of(a: &novo_checks::assembly::analysis::Analysis, id: &str) -> Status {
    a.design.iter().find(|r| r.item.id == id).unwrap().status
}

#[test]
fn rating_below_the_prospective_current_fails_10_11() {
    let mut doc = starter(25.0, 100.0);
    info(&mut doc, &[("assembly.icw", text("20"))]);
    let a = analyse(doc.project(), None);
    assert_eq!(status_of(&a, "short_circuit"), Status::Failed);
    assert!(a.short_circuit.findings[0].1.contains("25 kA"));

    info(&mut doc, &[("assembly.icw", text("30"))]);
    let a = analyse(doc.project(), None);
    assert_eq!(status_of(&a, "short_circuit"), Status::Calculated);
    // 25 kA is in the 20 to 50 kA band: n is 2.1, peak 52.5 kA.
    assert_eq!(a.short_circuit.peak_ka, Some(52.5));
    assert_eq!(a.short_circuit.rated_peak_ka, Some(63.0));
}

#[test]
fn a_device_below_the_current_fails_10_6_and_a_record_does_not_outvote_it() {
    let mut doc = starter(25.0, 10.0);
    let a = analyse(doc.project(), None);
    assert_eq!(status_of(&a, "devices"), Status::Failed);
    assert!(
        a.breaker_findings
            .iter()
            .any(|f| f.severity == Severity::Error)
    );
    let rec = Record {
        route: Some(Route::Assessment),
        by: "A. Operator".into(),
        date: "2026-12-07".into(),
        reference: "calc 1".into(),
        result: Outcome::Pass,
        value: String::new(),
        note: String::new(),
    };
    info(
        &mut doc,
        &[("assembly.design.devices", Value::Text(rec.to_text()))],
    );
    let a = analyse(doc.project(), None);
    assert_eq!(status_of(&a, "devices"), Status::Failed);
}

#[test]
fn records_round_trip_through_the_project_and_complete_an_item() {
    let mut doc = starter(6.0, 100.0);
    assert_eq!(
        status_of(&analyse(doc.project(), None), "protection"),
        Status::Open
    );
    let rec = Record {
        route: Some(Route::Test),
        by: "A. B.".into(),
        date: "2026-12-07".into(),
        reference: "IP test 12".into(),
        result: Outcome::Pass,
        value: String::new(),
        note: String::new(),
    };
    let v = record_value(Some(&rec)).unwrap();
    info(&mut doc, &[("assembly.design.protection", v)]);
    assert_eq!(
        store::read_design(doc.project(), "protection").as_ref(),
        Some(&rec)
    );
    assert_eq!(
        status_of(&analyse(doc.project(), None), "protection"),
        Status::Recorded
    );
}

#[test]
fn temperature_evidence_comes_from_the_stored_heat_result() {
    let mut doc = starter(6.0, 100.0);
    let a = analyse(doc.project(), None);
    assert_eq!(status_of(&a, "temperature"), Status::Open);
    assert_eq!(a.loss_w, 6.0);
    let stored = |v: &str, hash: &str| format!("{v}|412|18|9|{hash}|=A+K1|ambient=35");
    let now = Some("h1");
    info(&mut doc, &[("assembly.heat", text(&stored("fails", "h1")))]);
    assert_eq!(
        status_of(&analyse(doc.project(), now), "temperature"),
        Status::Failed
    );
    info(
        &mut doc,
        &[("assembly.heat", text(&stored("within", "h1")))],
    );
    assert_eq!(
        status_of(&analyse(doc.project(), now), "temperature"),
        Status::Calculated
    );
    info(
        &mut doc,
        &[("assembly.heat", text(&stored("incomplete", "h1")))],
    );
    assert_eq!(
        status_of(&analyse(doc.project(), now), "temperature"),
        Status::Open
    );
    // A pass computed for another input, or when no input can be built now,
    // is out of date, not a pass.
    info(
        &mut doc,
        &[("assembly.heat", text(&stored("within", "h1")))],
    );
    for other in [Some("h2"), None] {
        let a = analyse(doc.project(), other);
        assert_eq!(status_of(&a, "temperature"), Status::Open);
        let text = &a
            .design
            .iter()
            .find(|r| r.item.id == "temperature")
            .unwrap()
            .evidence
            .as_ref()
            .unwrap()
            .text;
        assert!(text.contains("out of date"), "{text}");
    }
}

#[test]
fn routine_units_are_found_and_the_plate_reports_what_is_missing() {
    let mut doc = starter(6.0, 100.0);
    let rec = Record {
        route: None,
        by: "J".into(),
        date: "2026-12-07".into(),
        reference: String::new(),
        result: Outcome::Pass,
        value: "1.2 MΩ".into(),
        note: String::new(),
    };
    info(
        &mut doc,
        &[(
            store::routine_key("0001", "dielectric").as_str(),
            Value::Text(rec.to_text()),
        )],
    );
    assert_eq!(store::routine_units(doc.project()), vec!["0001"]);
    let rows = routine_rows(doc.project(), "0001");
    assert!(
        rows.iter()
            .any(|(i, r)| i.id == "dielectric" && r.is_some())
    );
    let a = analyse(doc.project(), None);
    assert!(!a.plate.complete());
    assert!(a.plate.missing.contains(&"Serial number"));
}
