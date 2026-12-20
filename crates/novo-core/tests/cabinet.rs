//! Mounting plates, rails and placed devices (cabinet layout).

use novo_core::*;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

fn created(doc: &mut Document, command: Command) -> AnyId {
    doc.execute(command).unwrap().created[0]
}

struct Cabinet {
    doc: Document,
    cab: StructureId,
    q1: DeviceId,
    q2: DeviceId,
}

fn cabinet() -> Cabinet {
    let mut doc = Document::default();
    let AnyId::Structure(cab) = created(
        &mut doc,
        Command::AddStructure {
            tag: tag("+K1"),
            description: String::new(),
            enclosure: true,
        },
    ) else {
        unreachable!()
    };
    let mut device = |t: &str| match created(
        &mut doc,
        Command::AddDevice {
            tag: tag(t),
            description: String::new(),
            kind: Default::default(),
        },
    ) {
        AnyId::Device(d) => d,
        other => panic!("{other:?}"),
    };
    let (q1, q2) = (device("-Q1"), device("-Q2"));
    doc.execute(Command::SetPlateSize {
        structure: cab,
        plate: Some(MountingPlate {
            width: 600.0,
            height: 800.0,
            margin: 20.0,
        }),
    })
    .unwrap();
    Cabinet { doc, cab, q1, q2 }
}

fn rail(c: &mut Cabinet) -> RailId {
    match created(
        &mut c.doc,
        Command::AddRail {
            structure: c.cab,
            x: 20.0,
            y: 100.0,
            length: 560.0,
            kind: RailKind::DinRail,
            vertical: false,
            width: 0.0,
            height: 0.0,
        },
    ) {
        AnyId::Rail(r) => r,
        other => panic!("{other:?}"),
    }
}

fn place(c: &mut Cabinet, device: DeviceId, x: f64, rail: Option<(RailId, f64)>) -> Outcome {
    c.doc
        .execute(Command::PlaceDevice {
            device,
            structure: c.cab,
            x,
            y: 90.0,
            rotated: false,
            rail,
        })
        .unwrap()
}

fn placements(doc: &Document) -> Vec<CabinetPlacement> {
    doc.project().all::<CabinetPlacement>().cloned().collect()
}

#[test]
fn a_device_is_placed_moved_rotated_and_removed() {
    let mut c = cabinet();
    let q1 = c.q1;
    let rail = rail(&mut c);
    let out = place(&mut c, q1, 30.0, Some((rail, 10.0)));
    let AnyId::CabinetPlacement(id) = out.created[0] else {
        panic!("{out:?}")
    };
    assert_eq!(placements(&c.doc)[0].rail_offset, Some(10.0));

    // Placing again moves it: no second placement, nothing created.
    let moved = place(&mut c, q1, 80.0, None);
    assert!(moved.created.is_empty());
    let all = placements(&c.doc);
    assert_eq!((all.len(), all[0].x, all[0].rail), (1, 80.0, None));
    assert_eq!(all[0].rail_offset, None);

    c.doc
        .execute(Command::RotatePlacement {
            placement: id,
            rotated: true,
        })
        .unwrap();
    assert!(placements(&c.doc)[0].rotated);
    c.doc.undo().unwrap();
    assert!(!placements(&c.doc)[0].rotated);

    c.doc
        .execute(Command::RemovePlacement { placement: id })
        .unwrap();
    assert!(placements(&c.doc).is_empty());
    c.doc.undo().unwrap();
    assert_eq!(placements(&c.doc).len(), 1);
}

#[test]
fn place_all_is_one_undo_step() {
    let mut c = cabinet();
    let rail = rail(&mut c);
    let command = |device, x| Command::PlaceDevice {
        device,
        structure: c.cab,
        x,
        y: 90.0,
        rotated: false,
        rail: Some((rail, x - 20.0)),
    };
    let batch = Command::Batch {
        label: "Place all".into(),
        commands: vec![command(c.q1, 20.0), command(c.q2, 60.0)],
    };
    c.doc.execute(batch).unwrap();
    assert_eq!(placements(&c.doc).len(), 2);
    c.doc.undo().unwrap();
    assert!(placements(&c.doc).is_empty());
}

#[test]
fn deleting_things_cleans_up_placements() {
    let mut c = cabinet();
    let (q1, q2) = (c.q1, c.q2);
    let rail = rail(&mut c);
    place(&mut c, q1, 30.0, Some((rail, 10.0)));
    place(&mut c, q2, 100.0, None);

    // The device stays on the plate, off the rail.
    c.doc.execute(Command::Remove { id: rail.into() }).unwrap();
    let all = placements(&c.doc);
    assert_eq!(all.len(), 2);
    assert!(
        all.iter()
            .all(|p| p.rail.is_none() && p.rail_offset.is_none())
    );

    // The placement goes with its device and with its enclosure.
    c.doc.execute(Command::Remove { id: c.q1.into() }).unwrap();
    assert_eq!(placements(&c.doc).len(), 1);
    c.doc.execute(Command::Remove { id: c.cab.into() }).unwrap();
    assert!(placements(&c.doc).is_empty());
    c.doc.undo().unwrap();
    assert_eq!(placements(&c.doc).len(), 1);
}

#[test]
fn the_model_refuses_what_cannot_be_placed() {
    let mut c = cabinet();
    let rail = rail(&mut c);
    let plate = |w, h, m| Command::SetPlateSize {
        structure: c.cab,
        plate: Some(MountingPlate {
            width: w,
            height: h,
            margin: m,
        }),
    };
    for bad in [
        plate(0.0, 800.0, 0.0),
        plate(600.0, 800.0, -1.0),
        plate(100.0, 800.0, 50.0),
    ] {
        assert!(c.doc.execute(bad).is_err());
    }
    assert!(
        c.doc
            .execute(Command::AddRail {
                structure: c.cab,
                x: 0.0,
                y: 0.0,
                length: f64::NAN,
                kind: RailKind::Duct,
                vertical: false,
                width: 0.0,
                height: 0.0,
            })
            .is_err()
    );
    let at = |x: f64, rail| Command::PlaceDevice {
        device: c.q1,
        structure: c.cab,
        x,
        y: 0.0,
        rotated: false,
        rail,
    };
    assert!(c.doc.execute(at(f64::INFINITY, None)).is_err());
    assert!(c.doc.execute(at(0.0, Some((RailId(9999), 0.0)))).is_err());
    assert!(c.doc.execute(at(0.0, Some((rail, f64::NAN)))).is_err());

    // Not an enclosure with a plate: no rails, no placed devices.
    let AnyId::Structure(plain) = created(
        &mut c.doc,
        Command::AddStructure {
            tag: tag("+K2"),
            description: String::new(),
            enclosure: false,
        },
    ) else {
        unreachable!()
    };
    assert!(
        c.doc
            .execute(Command::SetPlateSize {
                structure: plain,
                plate: Some(MountingPlate {
                    width: 100.0,
                    height: 100.0,
                    margin: 0.0
                })
            })
            .is_err()
    );
    // The plate cannot go while a rail is on it.
    assert!(
        c.doc
            .execute(Command::SetPlateSize {
                structure: c.cab,
                plate: None
            })
            .is_err()
    );
    assert_eq!(c.doc.project().all::<Rail>().count(), 1);
}

#[test]
fn placements_survive_json_and_old_files_load() {
    let mut c = cabinet();
    let q1 = c.q1;
    let rail = rail(&mut c);
    place(&mut c, q1, 30.0, Some((rail, 10.0)));
    let json = c.doc.project().to_json();
    let back = Project::from_json(&json).unwrap();
    assert_eq!(back.all::<CabinetPlacement>().count(), 1);
    assert_eq!(back.all::<Rail>().count(), 1);
    assert_eq!(back.to_json(), json);

    let plain = Project::default().to_json();
    assert!(!plain.contains("rails") && !plain.contains("cabinet_placements"));
    assert!(!plain.contains("plate"));
}

fn duct(c: &mut Cabinet, x: f64, y: f64, vertical: bool) -> RailId {
    match created(
        &mut c.doc,
        Command::AddRail {
            structure: c.cab,
            x,
            y,
            length: 300.0,
            kind: RailKind::Duct,
            vertical,
            width: 40.0,
            height: 60.0,
        },
    ) {
        AnyId::Rail(r) => r,
        other => panic!("{other:?}"),
    }
}

fn rails(doc: &Document) -> Vec<Rail> {
    doc.project().all::<Rail>().cloned().collect()
}

#[test]
fn a_duct_has_a_direction_and_a_cross_section() {
    let mut c = cabinet();
    let id = duct(&mut c, 50.0, 200.0, true);
    let d = &rails(&c.doc)[0];
    assert_eq!(
        (d.id, d.vertical, d.width, d.height),
        (id, true, 40.0, 60.0)
    );

    c.doc
        .execute(Command::SetRailSize {
            rail: id,
            length: 250.0,
            width: 30.0,
            height: 50.0,
        })
        .unwrap();
    let d = &rails(&c.doc)[0];
    assert_eq!((d.length, d.width, d.height), (250.0, 30.0, 50.0));
    c.doc.undo().unwrap();
    assert_eq!(rails(&c.doc)[0].length, 300.0);

    for bad in [(0.0, 1.0, 1.0), (100.0, -1.0, 1.0), (100.0, 1.0, f64::NAN)] {
        let command = Command::SetRailSize {
            rail: id,
            length: bad.0,
            width: bad.1,
            height: bad.2,
        };
        assert!(c.doc.execute(command).is_err());
    }
    assert_eq!(rails(&c.doc)[0].width, 40.0);

    // Plain rails and old files leave the fields out of the JSON.
    let mut plain = cabinet();
    rail(&mut plain);
    let json = plain.doc.project().to_json();
    // Only the plate has a width.
    assert!(!json.contains("vertical"));
    assert_eq!(json.matches("\"width\"").count(), 1);
    let json = c.doc.project().to_json();
    assert_eq!(Project::from_json(&json).unwrap().to_json(), json);
}

#[test]
fn moving_a_duct_moves_the_devices_on_it_and_deleting_it_leaves_them() {
    let mut c = cabinet();
    let (q1, q2) = (c.q1, c.q2);
    let id = duct(&mut c, 20.0, 100.0, false);
    place(&mut c, q1, 30.0, Some((id, 10.0)));
    place(&mut c, q2, 400.0, None);

    c.doc
        .execute(Command::MoveRail {
            rail: id,
            x: 50.0,
            y: 140.0,
        })
        .unwrap();
    let d = &rails(&c.doc)[0];
    assert_eq!((d.x, d.y), (50.0, 140.0));
    let all = placements(&c.doc);
    let on = all.iter().find(|p| p.device == q1).unwrap();
    let off = all.iter().find(|p| p.device == q2).unwrap();
    assert_eq!((on.x, on.y, on.rail_offset), (60.0, 130.0, Some(10.0)));
    assert_eq!((off.x, off.y), (400.0, 90.0));
    c.doc.undo().unwrap();
    let all = placements(&c.doc);
    assert_eq!(all.iter().find(|p| p.device == q1).unwrap().x, 30.0);
    assert_eq!(rails(&c.doc)[0].x, 20.0);

    let nan = Command::MoveRail {
        rail: id,
        x: f64::NAN,
        y: 0.0,
    };
    assert!(c.doc.execute(nan).is_err());

    c.doc.execute(Command::DeleteRail { rail: id }).unwrap();
    assert!(rails(&c.doc).is_empty());
    assert!(placements(&c.doc).iter().all(|p| p.rail.is_none()));
    assert_eq!(placements(&c.doc).len(), 2);
}

#[test]
fn heat_setup_is_model_data_with_undo_and_the_old_properties_migrate() {
    let mut doc = Document::default();
    doc.execute(Command::AddStructure {
        tag: DeviceTag::parse("+CAB1").unwrap(),
        description: String::new(),
        enclosure: true,
    })
    .unwrap();
    let id = doc.project().structures().next().unwrap().id;
    let heat = HeatSetup {
        openings: vec![Opening {
            kind: OpeningKind::FilterFan,
            wall: HeatWall::Door,
            u_mm: f64::NAN,
            ..Opening::default()
        }],
        seal: Some(HeatSeal {
            ip: SealClass::Ip65,
            glands: 3,
        }),
        ..HeatSetup::default()
    };
    doc.execute(Command::SetHeatSetup {
        structure: id,
        heat: heat.clone(),
    })
    .unwrap();
    let got = doc.project().get::<Structure>(id).unwrap().heat_setup();
    assert_eq!(got.openings[0].u_mm, 0.0, "NaN is replaced");
    assert_eq!(got.seal, heat.seal);
    // One ordinary undo step, and it survives a JSON round trip.
    let again = Project::from_json(&doc.project().to_json()).unwrap();
    assert_eq!(again.get::<Structure>(id).unwrap().heat, got);
    doc.undo().unwrap();
    assert!(doc.project().get::<Structure>(id).unwrap().heat.is_empty());

    // A structure that holds only the old text reads the same and migrates.
    let mut s = doc.project().get::<Structure>(id).unwrap().clone();
    s.properties.insert(
        LEGACY_OPENINGS_KEY.into(),
        Value::Text(r#"[{"kind":"Fan","wall":"Top"}]"#.into()),
    );
    assert_eq!(s.heat_setup().openings[0].kind, OpeningKind::Fan);
    assert!(s.migrate_legacy_heat());
    assert!(s.properties.is_empty() && s.heat.openings.len() == 1);
    assert!(!s.migrate_legacy_heat());

    // Not an enclosure: refused.
    doc.execute(Command::AddStructure {
        tag: DeviceTag::parse("=A1").unwrap(),
        description: String::new(),
        enclosure: false,
    })
    .unwrap();
    let plain = doc
        .project()
        .structures()
        .find(|s| !s.enclosure)
        .unwrap()
        .id;
    assert!(
        doc.execute(Command::SetHeatSetup {
            structure: plain,
            heat
        })
        .is_err()
    );
}

/// Projects saved before the busbar kind existed: a rail or duct record reads back as it was,
/// a record without a kind is a DIN rail, and a busbar record round-trips.
#[test]
fn old_rail_records_read_back_unchanged_and_a_busbar_round_trips() {
    use novo_core::RailKind;
    let old_din = r#"{"id":1,"structure":2,"x":10.0,"y":20.0,"length":300.0}"#;
    let old_duct = r#"{"id":3,"structure":2,"x":0.0,"y":0.0,"length":500.0,"kind":"duct","width":45.0,"height":60.0}"#;
    let din: Rail = serde_json::from_str(old_din).unwrap();
    assert_eq!(
        (din.kind, din.length, din.width),
        (RailKind::DinRail, 300.0, 0.0)
    );
    let duct: Rail = serde_json::from_str(old_duct).unwrap();
    assert_eq!(
        (duct.kind, duct.width, duct.height),
        (RailKind::Duct, 45.0, 60.0)
    );
    let mut bar = din.clone();
    bar.kind = RailKind::Busbar;
    bar.width = 30.0;
    bar.height = 10.0;
    let text = serde_json::to_string(&bar).unwrap();
    assert!(text.contains("\"busbar\""), "{text}");
    assert_eq!(serde_json::from_str::<Rail>(&text).unwrap(), bar);
    // The old kinds still serialise as before.
    assert!(
        !serde_json::to_string(&din)
            .unwrap()
            .contains("kind\":\"busbar")
    );
}
