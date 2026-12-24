//! The background drawing of a floor plan page prints; on any other page it
//! is for tracing only and stays off the paper.

use novo_core::{Document, Value};
use novo_interop::underlay;
use novo_pdf::{PdfOptions, export_pdf};
use novo_tests::motor_starter;

const DRAWING: &[u8] = include_bytes!("../../../../qa/fixtures/dxf/ground-floor.dxf");

/// The PDF of the motor starter with these properties on its first page.
fn export(properties: &[(&str, Value)]) -> Vec<u8> {
    let mut doc = Document::default();
    motor_starter(&mut doc).expect("fixture builds");
    let page = doc.project().pages_in_order()[0].id;
    doc.transact("Set up the page", |tx| {
        for (key, value) in properties {
            tx.set_property(page, *key, Some(value.clone()))?;
        }
        Ok(())
    })
    .expect("properties are accepted");
    export_pdf(doc.project(), &PdfOptions::default()).expect("exports")
}

#[test]
fn only_a_floor_plan_page_prints_its_drawing() {
    let drawing = underlay::import_underlay(DRAWING, "ground-floor.dxf").expect("reads");
    let background: Vec<(&str, Value)> = drawing.properties;
    let mut plan = background.clone();
    plan.push(("plan.scale", Value::Float(50.0)));

    let bare_plan = export(&[("plan.scale", Value::Float(50.0))]);
    let drawn_plan = export(&plan);
    assert!(drawn_plan.len() > bare_plan.len(), "the plan prints it");

    let ordinary = export(&[]);
    assert_eq!(export(&background), ordinary, "tracing only elsewhere");
}
