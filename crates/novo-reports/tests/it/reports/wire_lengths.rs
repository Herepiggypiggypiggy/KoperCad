//! Part of the former single-file `reports.rs`; no behaviour change.

use super::*;

pub(super) fn wire_row(wires: &ReportOutput, from: &str, to: &str) -> Vec<String> {
    rows(wires, "wires")
        .into_iter()
        .find(|r| r[1] == from && r[2] == to)
        .unwrap_or_else(|| panic!("no wire {from} to {to}"))
}

#[test]
fn wire_list_estimates_lengths_until_devices_are_placed() {
    let (doc, _) = starter();
    let wires = report(&doc, "wires");
    let headers: Vec<&str> = wires.section("wires").unwrap().columns[8..]
        .iter()
        .map(|c| c.header.as_str())
        .collect();
    assert_eq!(
        headers,
        [
            "Route length mm",
            "Length basis",
            "Needs mm²",
            "Sizing",
            "Torque"
        ]
    );
    for row in rows(&wires, "wires") {
        if row[6].starts_with("=A1-W1") {
            // The motor cable states 12 m: its cores run the whole cable.
            assert_eq!(row[9], "cable length", "{row:?}");
            assert_eq!(row[8], "12000", "{row:?}");
            continue;
        }
        assert_eq!(row[9], "~ estimate", "{row:?}");
        // At least the minimum run plus a service loop at each end.
        assert!(row[8].parse::<f64>().unwrap() >= 200.0, "{row:?}");
    }
    let cell = &wires.section("wires").unwrap().rows[0].cells[8];
    assert!(matches!(cell, Cell::Number(_)), "stays a number for Excel");
}

#[test]
fn wire_list_routes_lengths_through_the_ducts_of_the_plate() {
    let (mut doc, h) = starter();
    let (cab, duct) = doc
        .transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 800.0,
                    height: 600.0,
                    margin: 10.0,
                }),
            )?;
            tx.place_device(h.f1, cab, Point::new(100.0, 100.0), false, None)?;
            tx.place_device(h.k1, cab, Point::new(400.0, 100.0), false, None)?;
            let duct = tx.add_rail(cab, 50.0, 250.0, 700.0, RailKind::Duct)?;
            tx.set_rail_size(duct, 700.0, 50.0, 60.0)?;
            Ok((cab, duct))
        })
        .expect("layout")
        .0;
    let wires = report(&doc, "wires");
    // Both footprints are the default 45 x 90 mm. The pins of a device are
    // spread along its edge in marking order, F1:2 is the first of three
    // below F1 (x 107.5), K1:1 the first of three above K1 (x 413.5). F1:2 leaves the bottom edge
    // (y 190), 60 mm above the duct at y 250. K1:1 is on the top edge (y 100),
    // 150 mm above the duct, facing away from it: the wire leaves 10 mm up,
    // goes 23.5 mm along the top to 10 mm clear of K1's left side (x 390) and
    // down 160 mm to the duct, 282.5 mm along the duct to x 107.5, then 60 mm
    // 60 mm up to F1:2's bottom edge: 536 mm in all. Plus 50 mm slack per end, and 30 mm
    // per end from the plate to the middle of the 60 mm duct: the parts have
    // no depth yet, so the list says it measured from the plate.
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(
        (row[8].as_str(), row[9].as_str()),
        ("696", "routed, no depth")
    );
    // With a depth the terminals stand 80 mm off the plate: 50 mm to the duct.
    let parts: Vec<_> = [h.f1, h.k1]
        .iter()
        .flat_map(|d| doc.project().device(*d).unwrap().parts.clone())
        .collect();
    assert!(!parts.is_empty(), "the starter's devices have parts");
    doc.transact("Depth", |tx| {
        for part in &parts {
            tx.set_property(*part, "depth_mm", Some(novo_core::Value::Float(80.0)))?;
        }
        Ok(())
    })
    .expect("depth");
    let wires = report(&doc, "wires");
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!((row[8].as_str(), row[9].as_str()), ("736", "routed"));
    // F2 is not placed: that wire stays an estimate.
    let row = wire_row(&wires, "=A1+CAB-K1:2", "=A1+CAB-F2:1");
    assert_eq!(row[9], "~ estimate");

    // Without the duct the same wire runs in free air: Manhattan + slack.
    doc.transact("Remove duct", |tx| tx.remove(duct))
        .expect("delete");
    let wires = report(&doc, "wires");
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!((row[8].as_str(), row[9].as_str()), ("496", "~ free air"));

    // The enclosure's spec brings the duct back at delivery: catalogue
    // position is an estimate (~, and the sheet says so); read from the
    // STEP the same duct is not.
    use novo_layout::spec::{EnclosureSpec, FactoryPart, PartKind, Source};
    let factory = |source: Source| EnclosureSpec {
        article: "T1".into(),
        parts: vec![FactoryPart {
            kind: PartKind::Duct,
            x: 50.0,
            y: 250.0,
            length: 700.0,
            vertical: false,
            width: 50.0,
            height: 60.0,
            source,
        }],
        ..EnclosureSpec::default()
    };
    let set = |doc: &mut Document, spec: &EnclosureSpec| {
        doc.transact("spec", |tx| {
            let mut props = novo_core::Properties::default();
            spec.write(&mut props);
            for (k, v) in props {
                tx.set_property(cab, &k, Some(v))?;
            }
            Ok(())
        })
        .expect("spec");
    };
    set(&mut doc, &factory(Source::Catalogue));
    let wires = report(&doc, "wires");
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[9], "~ routed (catalogue)", "{row:?}");
    assert_eq!(row[8], "736");
    assert!(
        wires.sections[0]
            .title
            .contains(novo_layout::spec::ESTIMATE_NOTICE)
    );
    // The factory duct has a real name on the cut sheets, not "duct ?".
    let jobs = novo_reports::wire_cut_jobs(doc.project());
    assert!(
        jobs.iter().any(|j| j.track == "Factory duct 1"),
        "{:?}",
        jobs.iter().map(|j| j.track.clone()).collect::<Vec<_>>()
    );
    assert!(jobs.iter().all(|j| !j.track.contains('?')));
    let cut = report(&doc, "wirecut");
    let ducts = cut.section("ducts").expect("duct summary").text_rows();
    assert!(
        ducts
            .iter()
            .any(|r| r[0].starts_with("Factory duct 1 = +CAB factory duct at 50, 250")),
        "{ducts:?}"
    );
    assert_eq!(
        novo_reports::duct_names(doc.project())
            .values()
            .collect::<Vec<_>>(),
        ["Factory duct 1"]
    );
    set(&mut doc, &factory(Source::Step));
    let row = wire_row(&report(&doc, "wires"), "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!((row[8].as_str(), row[9].as_str()), ("736", "routed"));
    doc.transact("Clear spec", |tx| {
        let keys: Vec<String> = tx
            .project()
            .get::<novo_core::Structure>(cab)
            .unwrap()
            .properties
            .keys()
            .filter(|k| k.starts_with("encl."))
            .cloned()
            .collect();
        for k in keys {
            tx.set_property(cab, &k, None)?;
        }
        Ok(())
    })
    .expect("clear");

    // Moving a device changes the length with no extra edit.
    doc.transact("Move", |tx| {
        tx.place_device(h.k1, cab, Point::new(500.0, 100.0), false, None)
    })
    .expect("move");
    let wires = report(&doc, "wires");
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[8], "596");
}

/// Gives the cabinet an enclosure spec (`None` setback leaves the number out).
pub(super) fn set_spec(
    doc: &mut Document,
    depth: f64,
    setback: Option<f64>,
    source: novo_layout::spec::Source,
) {
    use novo_layout::spec::{EnclosureSpec, Field};
    doc.transact("spec", |tx| {
        let cab = tx.project().structures().find(|s| s.enclosure).unwrap().id;
        let f = |v: f64| Some(Field::new(v, source));
        let spec = EnclosureSpec {
            article: "T1".into(),
            width: f(450.0),
            height: f(450.0),
            depth: f(depth),
            wall: f(2.0),
            plate_setback: setback.and_then(f),
            ..EnclosureSpec::default()
        };
        let mut props = novo_core::Properties::default();
        spec.write(&mut props);
        let old: Vec<String> = tx
            .project()
            .get::<novo_core::Structure>(cab)
            .unwrap()
            .properties
            .keys()
            .filter(|k| k.starts_with("encl."))
            .cloned()
            .collect();
        for k in old {
            tx.set_property(cab, &k, None)?;
        }
        for (k, v) in props {
            tx.set_property(cab, &k, Some(v))?;
        }
        Ok(())
    })
    .expect("spec");
}

/// The starter in a cabinet with F1 on the plate and K1 on the door.
pub(super) fn door_doc() -> Document {
    use novo_layout::enclosure::{Door, Enclosure, Hinge};
    let (mut doc, h) = starter();
    doc.transact("Cabinet", |tx| {
        let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(MountingPlate {
                width: 400.0,
                height: 400.0,
                margin: 10.0,
            }),
        )?;
        novo_layout::model::set_enclosure(
            tx,
            cab,
            &Enclosure {
                width: 450.0,
                height: 450.0,
                depth: 200.0,
                plate_setback: 20.0,
                door: Some(Door {
                    hinge: Hinge::Left,
                    ..Door::default()
                }),
                front_clearance: None,
                hinge_side_clearance: None,
            },
        )?;
        tx.set_property(
            cab,
            "opening.gland",
            Some(novo_core::Value::Text(
                "plate round 25 150 300 to door 200 150".into(),
            )),
        )?;
        tx.place_device(h.f1, cab, Point::new(50.0, 50.0), false, None)?;
        tx.place_device(h.k1, cab, Point::new(100.0, 100.0), false, None)?;
        let id = tx
            .project()
            .all::<novo_core::CabinetPlacement>()
            .find(|c| c.device == h.k1)
            .expect("placed")
            .id;
        tx.set_property(id, "surface", Some(novo_core::Value::Text("door".into())))?;
        Ok(())
    })
    .expect("layout");
    doc
}

#[test]
fn a_wire_to_the_door_is_a_model_and_says_so() {
    use novo_layout::spec::Source;
    let mut doc = door_doc();
    let wires = report(&doc, "wires");
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[9], "door, no gap", "{row:?}");
    assert!(novo_reports::is_estimate(&row[9]), "marked ~ on the bench");
    assert!(
        wires.sections[0]
            .title
            .contains("add the plate-to-door distance"),
        "{}",
        wires.sections[0].title
    );
    // The exported file keeps its title whatever the cabinet holds: the advice is for reading.
    let csv = novo_reports::to_csv(&wires, &Default::default());
    assert!(csv.contains("see Wire production"), "{csv}");
    assert!(!csv.contains("add the plate-to-door distance"), "{csv}");

    // A chosen enclosure with catalogue numbers: the depth is in, marked ~,
    // and the sheet carries the shared estimate notice.
    set_spec(&mut doc, 300.0, Some(20.0), Source::Catalogue);
    let wires = report(&doc, "wires");
    let row = wire_row(&wires, "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[9], "~ door + depth (catalogue)", "{row:?}");
    let short: f64 = row[8].parse().unwrap();
    assert!(
        wires.sections[0]
            .title
            .contains(novo_layout::spec::ESTIMATE_NOTICE)
    );
    let cut = report(&doc, "wirecut");
    assert!(
        cut.sections[0]
            .title
            .contains(novo_layout::spec::ESTIMATE_NOTICE)
    );
    // Another depth: another length (spec B is 200 mm deeper).
    set_spec(&mut doc, 500.0, Some(20.0), Source::Catalogue);
    let row = wire_row(&report(&doc, "wires"), "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[8].parse::<f64>().unwrap(), short + 200.0);
    // Read from the maker's STEP: no ~.
    set_spec(&mut doc, 500.0, Some(20.0), Source::Step);
    let row = wire_row(&report(&doc, "wires"), "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[9], "door + depth (spec)", "{row:?}");
    // A number missing: marked ~ and says so.
    set_spec(&mut doc, 500.0, None, Source::Catalogue);
    let row = wire_row(&report(&doc, "wires"), "=A1+CAB-F1:2", "=A1+CAB-K1:1");
    assert_eq!(row[9], "~ door, spec has no depth", "{row:?}");
}

/// Writes the QA fixtures for scenario 2450:
/// `cargo test -p novo-reports --test it write_door_wire_spec_fixtures -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/door-wire-*.novo"]
fn write_door_wire_spec_fixtures() {
    use novo_layout::spec::Source;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures");
    let cases = [
        ("door-wire-no-spec", None),
        (
            "door-wire-spec-a",
            Some((300.0, Some(20.0), Source::Catalogue)),
        ),
        (
            "door-wire-spec-b",
            Some((500.0, Some(20.0), Source::Catalogue)),
        ),
        (
            "door-wire-spec-step",
            Some((500.0, Some(20.0), Source::Step)),
        ),
        ("door-wire-spec-gap", Some((500.0, None, Source::Catalogue))),
        (
            "door-wire-long-names",
            Some((300.0, Some(20.0), Source::Catalogue)),
        ),
    ];
    for (name, spec) in cases {
        let mut doc = door_doc();
        if let Some((depth, setback, source)) = spec {
            set_spec(&mut doc, depth, setback, source);
        }
        if name.ends_with("long-names") {
            // Long tags and potential names: the wire list must keep Length basis on screen.
            doc.transact("Long names", |tx| {
                let devices: Vec<_> = tx.project().devices().map(|d| d.id).collect();
                for (i, id) in devices.into_iter().enumerate() {
                    let tag = DeviceTag::parse(&format!("=A1+CAB-KLONGCONTACTOR{i}"))?;
                    tx.update::<novo_core::Device>(id, |d| d.tag = tag)?;
                }
                let potentials: Vec<_> = tx.project().potentials().map(|p| p.id).collect();
                for id in potentials {
                    tx.update::<novo_core::Potential>(id, |p| {
                        p.name = format!("{}-CONTROL-SUPPLY-LONG-NAME", p.name);
                    })?;
                }
                Ok(())
            })
            .expect("names");
        }
        let path = dir.join(format!("{name}.novo"));
        let _ = std::fs::remove_file(&path);
        novo_storage::ProjectFile::create(&path, doc.project()).expect("save");
    }
}

#[test]
fn every_phase_wire_of_the_example_says_the_section_it_needs() {
    let (doc, _) = starter();
    let wires = report(&doc, "wires");
    let section = wires.section("wires").unwrap();
    let col = |key: &str| section.columns.iter().position(|c| c.key == key).unwrap();
    let (potential, needs, sizing) = (col("potential"), col("needs_mm2"), col("sizing"));
    let mut phases = 0;
    for row in rows(&wires, "wires") {
        if matches!(row[potential].as_str(), "L1" | "L2" | "L3") {
            phases += 1;
            assert!(!row[needs].is_empty(), "{row:?}");
            assert!(!row[sizing].is_empty(), "{row:?}");
        }
    }
    assert!(phases >= 9, "{phases} phase connections");
}
