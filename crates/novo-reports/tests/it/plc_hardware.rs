//! The PLC hardware list: cards by station and slot with articles and address ranges.

use novo_core::{DeviceKind, DeviceTag, Document, Value};
use novo_plc::card::{CHANNELS, SLOT, START_INPUT, STATION};
use novo_reports::{PlcHardware, Report, generate_all};

fn card(doc: &mut Document, tag: &str, station: &str, slot: i64, layout: &str, start: i64) {
    doc.transact("card", |tx| {
        let card = tx.add_device_of_kind(DeviceTag::parse(tag)?, "", DeviceKind::Plc)?;
        let part = tx.add_part("Acme", format!("IO-{tag}"))?;
        tx.set_property(part, CHANNELS, Some(Value::from(layout)))?;
        tx.assign_part(card, part)?;
        tx.set_property(card, STATION, Some(Value::from(station)))?;
        tx.set_property(card, SLOT, Some(Value::Int(slot)))?;
        tx.set_property(card, START_INPUT, Some(Value::Int(start)))?;
        Ok(card)
    })
    .expect("card");
}

#[test]
fn cards_are_listed_by_station_and_slot_with_their_addresses() {
    let mut doc = Document::default();
    card(&mut doc, "-K2", "ET1", 2, "DI16", 2);
    card(&mut doc, "-K1", "ET1", 1, "DI8", 0);
    card(&mut doc, "-K3", "ET2", 1, "DI1", 10);
    let out = PlcHardware.generate(doc.project());
    assert_eq!(out.sections.len(), 2);
    let section = &out.sections[0];
    let col = |key: &str| section.column(key).expect(key);
    let rows = section.text_rows();
    assert_eq!(rows[0][col("card")], "-K1");
    assert_eq!(rows[0][col("maker")], "Acme");
    assert_eq!(rows[0][col("order")], "IO--K1");
    assert_eq!(rows[0][col("channels")], "DI8");
    assert_eq!(rows[0][col("inputs")], "%IX0.0 to %IX0.7");
    assert_eq!(rows[1][col("inputs")], "%IX2.0 to %IX3.7");
    assert_eq!(rows[1][col("spare")], "16 of 16");
    assert!(section.column("safety").is_none());
    assert_eq!(out.sections[1].text_rows()[0][col("inputs")], "%IX10.0");
}

/// A compact CPU's card: its analog channels start at their own address.
#[test]
fn digital_and_analog_channels_get_a_range_each() {
    let mut doc = Document::default();
    card(&mut doc, "-A1", "ET1", 1, "DI14 DQ10 AI2", 0);
    let out = PlcHardware.generate(doc.project());
    let section = &out.sections[0];
    let inputs = section.column("inputs").expect("inputs");
    assert_eq!(
        section.text_rows()[0][inputs],
        "%IX0.0 to %IX1.5, %IW2 to %IW4"
    );
}

#[test]
fn an_export_of_a_project_without_cards_has_no_hardware_list() {
    let doc = Document::default();
    assert!(
        generate_all(doc.project())
            .iter()
            .all(|r| r.report != PlcHardware::ID)
    );
}
