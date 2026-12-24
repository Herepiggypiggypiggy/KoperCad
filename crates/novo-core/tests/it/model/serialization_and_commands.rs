//! Part of the former single-file `model.rs`; no behaviour change.

use super::*;

#[test]
fn commands_round_trip_through_json() {
    let mut doc = Document::default();
    let json = r#"{
        "command": "batch",
        "label": "Add motor",
        "commands": [
            { "command": "add_page", "name": "1", "title": "Motor" },
            { "command": "add_device", "tag": "=A1-M1", "description": "Pump motor" },
            { "command": "add_potential", "name": "24V", "kind": "dc_positive", "voltage": 24.0 }
        ]
    }"#;
    let command: Command = serde_json::from_str(json).unwrap();
    assert_eq!(command.label(), "Add motor");
    let outcome = doc.execute(command.clone()).unwrap();
    assert_eq!(outcome.created.len(), 3);
    let AnyId::Page(page) = outcome.created[0] else {
        panic!()
    };
    let AnyId::Device(m1) = outcome.created[1] else {
        panic!()
    };
    assert_eq!(doc.project().page(page).unwrap().title, "Motor");
    assert_eq!(doc.project().device(m1).unwrap().tag.to_string(), "=A1-M1");
    assert!(outcome.changes.added.contains(&AnyId::Device(m1)));
    assert!(outcome.changes.pages.contains(&page));
    assert_eq!(doc.undo_depth(), 1, "a batch is one undo step");

    let back: Command = serde_json::from_str(&serde_json::to_string(&command).unwrap()).unwrap();
    assert_eq!(back, command);

    // Place a symbol and set a property through commands.
    let outcome = doc
        .execute(Command::PlaceSymbol {
            page,
            symbol: "iec/motor".into(),
            placement: Placement {
                origin: Point::new(50.0, 50.0),
                rotation: Rotation::R90,
                mirrored: false,
            },
            role: SymbolRole::Device {
                device: m1,
                main: true,
            },
            pins: vec![Pin::new("U1", -5.0, 0.0)],
            bridges: vec![],
            pass_through: vec![],
        })
        .unwrap();
    let AnyId::Symbol(motor) = outcome.created[0] else {
        panic!()
    };
    assert_eq!(
        doc.project().endpoint_position(Endpoint::pin(motor, 0)),
        Some(Point::new(50.0, 55.0))
    );
    doc.execute(Command::SetProperty {
        target: m1.into(),
        key: "power_kw".into(),
        value: Some(Value::Float(4.0)),
    })
    .unwrap();
    assert_eq!(
        doc.project().device(m1).unwrap().properties.get("power_kw"),
        Some(&Value::Float(4.0))
    );
    doc.execute(Command::Remove { id: m1.into() }).unwrap();
    assert!(doc.project().symbol(motor).is_none());
    doc.undo().unwrap();
    assert!(doc.project().symbol(motor).is_some());
}

#[test]
fn json_export_round_trips() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    doc.transact("info", |tx| {
        tx.set_info(|i| {
            i.name = "Pump station".into();
            i.properties.insert("customer".into(), "ACME".into());
        })?;
        tx.set_property(s.page1, "drawn_by", Some("TT".into()))
    })
    .unwrap();
    let project = doc.project();
    let json = project.to_json();
    let loaded = Project::from_json(&json).unwrap();
    assert_eq!(loaded.to_json(), json);
    assert_eq!(loaded.next_id(), project.next_id());
    assert_eq!(loaded.info().name, "Pump station");
    // Derived data is rebuilt on load.
    assert_eq!(
        loaded.netlist().potential_of(Endpoint::pin(s.coil, 1)),
        Some(s.n)
    );
    assert_eq!(loaded.symbols_of_device(s.k1).len(), 2);

    // Records round-trip in any order.
    let mut records: Vec<Record> = project.records().collect();
    records.reverse();
    let rebuilt = Project::from_records(project.info().clone(), 0, records).unwrap();
    assert_eq!(rebuilt.to_json(), json);
}

#[test]
fn json_import_rejects_broken_projects() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let json = doc.project().to_json();

    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["format"] = 99.into();
    assert_eq!(
        Project::from_json(&value.to_string()).unwrap_err(),
        ModelError::UnsupportedFormat(99)
    );

    // A wire pointing at a symbol that is not in the file.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    let symbols = value["symbols"].as_array_mut().unwrap();
    symbols.retain(|sym| sym["id"] != s.coil.raw());
    assert_eq!(
        Project::from_json(&value.to_string()).unwrap_err(),
        ModelError::NotFound(s.coil.into())
    );

    assert!(matches!(
        Project::from_json("{ not json"),
        Err(ModelError::Format(_))
    ));
}
