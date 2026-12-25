//! The pump documents read a generated station: every pump in the schedule, every field sensor in
//! the instrument list, and the duty point when the project holds it.

use novo_core::{Document, Value};
use novo_examples::lineup::{PumpStationInput, pump_station};
use novo_reports::pump_docs::{duty_point, instruments, pump_documents, pumps};

fn station() -> Document {
    let got = pump_station(&PumpStationInput::default()).unwrap();
    let spec = got.texts.parse().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    doc
}

#[test]
fn lists_the_pumps_and_the_sensors() {
    let doc = station();
    let p = doc.project();
    assert_eq!(pumps(p).len(), 2);
    let tags: Vec<String> = instruments(p).into_iter().map(|i| i.tag).collect();
    assert_eq!(
        tags,
        ["=PS+FLD-B1", "=PS+FLD-B2", "=PS+FLD-B3", "=PS+FLD-B4"]
    );
    assert_eq!(pump_documents(p).len(), 2);
    assert!(duty_point(p).is_none(), "nothing was configured");
}

#[test]
fn a_configured_station_has_a_duty_point_and_an_empty_project_nothing() {
    let mut doc = station();
    doc.transact("Duty", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("pump.config.head_m".into(), Value::Text("14.6".into()));
        })
    })
    .unwrap();
    assert_eq!(pump_documents(doc.project()).len(), 3);
    assert!(pump_documents(Document::default().project()).is_empty());
}
