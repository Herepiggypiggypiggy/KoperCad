//! Operating devices show the operator position and emergency stop devices
//! the label symbol in the property sheet even before they are set, so the
//! standards checks (ISO 13850 4.4.2, 4.4.6) have a visible place to read
//! them from.

use novo_core::{AnyId, DeviceId, DeviceTag, Document, Pin, Placement, Point, SymbolRole, Value};
use novo_parts::{PropertySheet, RowKey, RowValue};

fn device_with_symbol(doc: &mut Document, tag: &str, key: &str) -> DeviceId {
    doc.transact("add", |tx| {
        let existing = tx.project().pages().next().map(|p| p.id);
        let page = match existing {
            Some(p) => p,
            None => tx.add_page("1")?,
        };
        let d = tx.add_device(DeviceTag::parse(tag).unwrap(), "device")?;
        tx.place_symbol(
            page,
            key,
            Placement::at(Point::new(10.0, 10.0)),
            vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 8.0, 0.0)],
            SymbolRole::Device {
                device: d,
                main: true,
            },
        )?;
        Ok(d)
    })
    .unwrap()
    .0
}

fn has(sheet: &PropertySheet, key: &str) -> bool {
    sheet.row(&RowKey::Property(key.into())).is_some()
}

#[test]
fn operating_devices_show_station_and_emergency_stops_also_the_label_symbol() {
    let mut doc = Document::default();
    let estop = device_with_symbol(&mut doc, "=A1+CAB-S0", "iec/operators/emergency_stop");
    let start = device_with_symbol(&mut doc, "=A1+CAB-S1", "iec/operators/pushbutton_no");
    let fuse = device_with_symbol(&mut doc, "=A1+CAB-F1", "iec/protection/mcb_1p");

    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(estop)]);
    assert!(has(&sheet, "station"));
    assert!(has(&sheet, "label_symbol"));

    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(start)]);
    assert!(has(&sheet, "station"));
    assert!(!has(&sheet, "label_symbol"));

    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(fuse)]);
    assert!(!has(&sheet, "station"));

    // Setting the station through the row writes the property the check reads.
    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(start)]);
    let row = sheet.row(&RowKey::Property("station".into())).unwrap();
    assert_eq!(row.value, RowValue::Same(String::new()));
    let command = sheet
        .edit(doc.project(), &row.key, "Pendant")
        .expect("editable");
    doc.execute(command.expect("a change")).unwrap();
    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(start)]);
    assert_eq!(
        sheet
            .row(&RowKey::Property("station".into()))
            .unwrap()
            .value,
        RowValue::Same("Pendant".into())
    );

    // A selection with a fuse among the operating devices adds neither row.
    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(estop), AnyId::from(fuse)]);
    assert!(!has(&sheet, "station"));
}

#[test]
fn a_basis_note_is_not_a_field_and_a_typed_value_drops_it() {
    let mut doc = Document::default();
    let fuse = device_with_symbol(&mut doc, "=A1+CAB-F1", "iec/protection/mcb_1p");
    doc.transact("values", |tx| {
        tx.set_property(fuse, "rated_current_a", Some(Value::from(6.0)))?;
        tx.set_property(
            fuse,
            "rated_current_a_basis",
            Some(Value::from("estimated")),
        )?;
        Ok(())
    })
    .unwrap();

    let sheet = PropertySheet::build(doc.project(), &[AnyId::from(fuse)]);
    assert!(has(&sheet, "rated_current_a"));
    assert!(!has(&sheet, "rated_current_a_basis"));

    let command = sheet
        .edit(
            doc.project(),
            &RowKey::Property("rated_current_a".into()),
            "10",
        )
        .expect("editable");
    doc.execute(command.expect("a change")).unwrap();
    let properties = &doc.project().device(fuse).unwrap().properties;
    assert!(!properties.contains_key("rated_current_a_basis"));
}
