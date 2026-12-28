//! Part of the former single-file `reports.rs`; no behaviour change.

use super::*;

#[test]
fn table_of_contents_lists_pages_in_order() {
    let (doc, _) = starter();
    let toc = report(&doc, "toc");
    assert_eq!(
        rows(&toc, "pages"),
        strings(&[
            &[
                "1",
                "Main circuit",
                "",
                "",
                "Schematic",
                "Circuit diagram",
                "",
                ""
            ],
            &[
                "2",
                "Control circuit",
                "",
                "",
                "Schematic",
                "Circuit diagram",
                "",
                ""
            ],
        ])
    );
}

#[test]
fn bill_of_materials_groups_parts() {
    let (doc, _) = starter();
    let bom = report(&doc, "bom");
    assert_eq!(
        rows(&bom, "parts"),
        strings(&[
            &["1", "1", "Lapp", "00100654", "", "", "12", "=A1-W1"],
            &[
                "2",
                "3",
                "Phoenix Contact",
                "3044076",
                "",
                "",
                "",
                "=A1+CAB-X1:1, =A1+CAB-X1:2, =A1+CAB-X1:3"
            ],
            &[
                "3",
                "1",
                "Phoenix Contact",
                "3044092",
                "",
                "",
                "",
                "=A1+CAB-X1:PE"
            ],
            &[
                "4",
                "1",
                "Siemens",
                "1LE1003-0EB42-2AA4",
                "",
                "",
                "",
                "=A1+FLD-M1"
            ],
            &["5", "1", "Siemens", "3NW7033", "", "", "", "=A1+CAB-F1"],
            &[
                "6",
                "1",
                "Siemens",
                "3RT2016-1AP01",
                "",
                "",
                "",
                "=A1+CAB-K1"
            ],
            &[
                "7",
                "1",
                "Siemens",
                "3RU2116-1FB0",
                "",
                "",
                "",
                "=A1+CAB-F2"
            ],
            &[
                "8",
                "1",
                "Siemens",
                "3SU1100-0AB20-1CA0",
                "",
                "",
                "",
                "=A1+CAB-S0"
            ],
            &[
                "9",
                "1",
                "Siemens",
                "3SU1100-0AB40-1BA0",
                "",
                "",
                "",
                "=A1+CAB-S1"
            ],
            &["10", "1", "Siemens", "5SY6106-7", "", "", "", "=A1+CAB-F3"],
        ])
    );
    // Every fixture device has a part.
    assert!(bom.section("without_parts").is_none());
    // Quantities are numbers, not text.
    let qty = &bom.sections[0].rows[0].cells[1];
    assert_eq!(qty, &Cell::Int(1));
}

#[test]
fn bill_of_materials_counts_uses_and_lists_devices_without_parts() {
    let (mut doc, h) = starter();
    doc.transact("More devices", |tx| {
        // A second contactor with the same article as -K1.
        let k2 = tx.add_device(DeviceTag::parse("=A1+CAB-K2")?, "Second contactor")?;
        let k1_part = tx.project().device(h.k1).expect("k1").parts[0];
        tx.assign_part(k2, k1_part)?;
        // Terminal parts are counted per terminal.
        let clamp = tx.add_part("Phoenix Contact", "3031212")?;
        for terminal in tx
            .project()
            .terminals_of_strip(h.x1)
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>()
        {
            tx.update::<Terminal>(terminal, |t| t.part = Some(clamp))?;
        }
        tx.add_device(DeviceTag::parse("=A1+CAB-K10")?, "Spare relay")?;
        tx.add_device(DeviceTag::parse("=A1+CAB-H1")?, "Lamp")?;
        Ok(())
    })
    .expect("edit");
    let bom = report(&doc, "bom");
    let parts = rows(&bom, "parts");
    let k1 = parts
        .iter()
        .find(|r| r[3] == "3RT2016-1AP01")
        .expect("k1 row");
    assert_eq!(k1[1], "2");
    assert_eq!(k1[7], "=A1+CAB-K1, =A1+CAB-K2");
    let clamps = parts.iter().find(|r| r[3] == "3031212").expect("clamps");
    assert_eq!(clamps[1], "4");
    assert_eq!(
        clamps[7],
        "=A1+CAB-X1:1, =A1+CAB-X1:2, =A1+CAB-X1:3, =A1+CAB-X1:PE"
    );
    // Natural tag order: K10 after K2's neighbours, H1 before K10.
    assert_eq!(
        rows(&bom, "without_parts"),
        strings(&[
            &["=A1+CAB-H1", "Lamp", "Device"],
            &["=A1+CAB-K10", "Spare relay", "Device"],
        ])
    );
}

#[test]
fn a_strip_with_some_terminals_bare_is_listed_as_the_checks_say() {
    let (mut doc, _) = starter();
    doc.transact("A second strip with one bare clamp", |tx| {
        let strip = tx.add_terminal_strip(DeviceTag::parse("=A1+CAB-X9")?)?;
        let one = tx.add_terminal(strip, "1")?;
        tx.add_terminal(strip, "N")?;
        let clamp = tx.add_part("Phoenix Contact", "3031212")?;
        tx.update::<novo_core::Terminal>(one, |t| t.part = Some(clamp))
    })
    .unwrap();
    let bom = report(&doc, "bom");
    assert_eq!(
        rows(&bom, "without_parts"),
        strings(&[&["=A1+CAB-X9", "Terminals N have no part", "Terminal strip"]])
    );
}

#[test]
fn device_list_shows_the_original_eplan_name_only_when_an_import_kept_one() {
    let (mut doc, h) = starter();
    let plain = report(&doc, "devices");
    // The starter has a motor in the field, so the Mounted column is there.
    let headers: Vec<_> = plain
        .section("devices")
        .unwrap()
        .columns
        .iter()
        .map(|c| c.header.clone())
        .collect();
    assert_eq!(headers.len(), 9);
    assert_eq!(headers.last().unwrap(), "Mounted");
    doc.transact("keep name", |tx| {
        tx.set_property(
            h.f1,
            "eplan.name",
            Some(novo_core::Value::Text("-F1/7".into())),
        )
    })
    .unwrap();
    let shown = report(&doc, "devices");
    let section = shown.section("devices").unwrap();
    assert_eq!(section.columns[8].header, "EPLAN name");
    let rows = section.text_rows();
    assert_eq!(rows[0][8], "-F1/7");
    assert_eq!(rows[1][8], "");
}

#[test]
fn device_list_has_structure_parts_and_locations() {
    let (doc, _) = starter();
    let devices = report(&doc, "devices");
    // The last column says where each device is mounted; the rest is compared below.
    let mounted: Vec<String> = devices
        .section("devices")
        .unwrap()
        .text_rows()
        .iter()
        .map(|r| r.last().unwrap().clone())
        .collect();
    assert_eq!(mounted.last().unwrap(), "In the field");
    assert!(
        mounted[..mounted.len() - 1]
            .iter()
            .all(|m| m == "In the cabinet")
    );
    let mut devices = devices;
    for section in &mut devices.sections {
        section.columns.pop();
        for row in &mut section.rows {
            row.cells.pop();
        }
    }
    assert_eq!(
        rows(&devices, "devices"),
        strings(&[
            &[
                "=A1+CAB-F1",
                "=A1",
                "+CAB",
                "Main circuit fuses",
                "Device",
                "3NW7033",
                "Siemens",
                "1.1"
            ],
            &[
                "=A1+CAB-F2",
                "=A1",
                "+CAB",
                "Overload relay",
                "Device",
                "3RU2116-1FB0",
                "Siemens",
                "1.1, 2.1"
            ],
            &[
                "=A1+CAB-F3",
                "=A1",
                "+CAB",
                "Control circuit breaker",
                "Device",
                "5SY6106-7",
                "Siemens",
                "2.1"
            ],
            // Main function (the coil) first, then reading order.
            &[
                "=A1+CAB-K1",
                "=A1",
                "+CAB",
                "Motor contactor",
                "Device",
                "3RT2016-1AP01",
                "Siemens",
                "2.1, 1.1, 2.2"
            ],
            &[
                "=A1+CAB-S0",
                "=A1",
                "+CAB",
                "Stop",
                "Device",
                "3SU1100-0AB20-1CA0",
                "Siemens",
                "2.1"
            ],
            &[
                "=A1+CAB-S1",
                "=A1",
                "+CAB",
                "Start",
                "Device",
                "3SU1100-0AB40-1BA0",
                "Siemens",
                "2.1"
            ],
            &[
                "=A1+CAB-X1",
                "=A1",
                "+CAB",
                "",
                "Terminal strip",
                "",
                "",
                "1.1, 1.2"
            ],
            &[
                "=A1+FLD-M1",
                "=A1",
                "+FLD",
                "Pump motor 2.2 kW",
                "Device",
                "1LE1003-0EB42-2AA4",
                "Siemens",
                "1.1"
            ],
        ])
    );
}

/// IEC 60204-1:2018 Annex I names the kinds of document: the contents list
/// says which pages are circuit diagrams, terminal lists, cable lists and
/// parts lists, and leaves the kind empty for the rest.
#[test]
fn the_contents_list_names_the_annex_i_document_kind() {
    use novo_core::PageKind;
    let (doc, _) = starter();
    let base = doc.project().pages_in_order()[0].clone();
    let page = |kind| {
        let mut p = base.clone();
        p.kind = kind;
        p
    };
    let generated = |g: &str| {
        page(PageKind::Generated {
            generator: g.into(),
        })
    };
    let kind = novo_reports::document_kind;
    assert_eq!(kind(&page(PageKind::Schematic)), "Circuit diagram");
    assert_eq!(kind(&generated("terminals")), "Terminal list");
    assert_eq!(kind(&generated("cables")), "Cable list");
    assert_eq!(kind(&generated("bom")), "Parts list");
    assert_eq!(kind(&generated("devices")), "Parts list");
    assert_eq!(
        kind(&generated("labels")),
        "",
        "no Annex I word, none invented"
    );
    assert_eq!(kind(&page(PageKind::Overview)), "");
}

/// Once one device is on a plate, the others that belong there say they are not placed yet, as
/// the design check does (PW-B-220).
#[test]
fn device_list_says_which_cabinet_devices_are_not_placed() {
    let mut doc = novo_core::Document::default();
    let h = novo_tests::motor_starter(&mut doc).expect("fixture builds");
    doc.transact("Place", |tx| {
        let cab = tx.add_structure(novo_core::DeviceTag::parse("+CAB")?, "Cabinet", true)?;
        tx.set_plate(
            cab,
            Some(novo_core::MountingPlate {
                width: 600.0,
                height: 600.0,
                margin: 10.0,
            }),
        )?;
        tx.place_device(h.f1, cab, novo_core::Point::new(100.0, 100.0), false, None)?;
        Ok(())
    })
    .expect("places F1");
    let rows = report(&doc, "devices")
        .section("devices")
        .unwrap()
        .text_rows();
    let mounted = |tag: &str| {
        rows.iter()
            .find(|r| r[0] == tag)
            .and_then(|r| r.last().cloned())
    };
    let f1 = doc.project().device(h.f1).unwrap().tag.to_string();
    let k1 = doc.project().device(h.k1).unwrap().tag.to_string();
    assert_eq!(mounted(&f1).as_deref(), Some("In the cabinet"));
    assert_eq!(mounted(&k1).as_deref(), Some("Not placed on a plate"));
}
