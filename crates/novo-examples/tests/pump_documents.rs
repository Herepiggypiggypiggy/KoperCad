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
    assert_eq!(pump_documents(p).len(), 3);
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
    assert_eq!(pump_documents(doc.project()).len(), 4);
    assert!(pump_documents(Document::default().project()).is_empty());
}

/// Every lamp and trip contact of the station, with what the circuit lets set it off.
#[test]
fn the_alarm_list_reads_its_causes_from_the_circuit() {
    use novo_checks::alarms::{Class, alarm_points};
    let doc = station();
    let points = alarm_points(doc.project());
    let read: Vec<(Class, &str, Vec<&str>, Vec<&str>)> = points
        .iter()
        .map(|p| {
            (
                p.class,
                p.tag.as_str(),
                p.causes.iter().map(|c| c.tag.as_str()).collect(),
                p.through.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    // The start float hangs on the same line and is no cause; the stop float is in series.
    assert_eq!(
        read,
        [
            (
                Class::Alarm,
                "=PS+CAB-H90",
                vec!["=PS+FLD-B3", "=PS+FLD-B4"],
                vec!["=PS+CAB-K92"]
            ),
            (Class::Trip, "=PS+CAB-Q11", vec![], vec![]),
            (Class::Trip, "=PS+CAB-Q12", vec![], vec![]),
            // The lamp of the emergency stop circuit, which every station has.
            (Class::Warning, "=PS+CAB-H60", vec![], vec![]),
        ]
    );
}
