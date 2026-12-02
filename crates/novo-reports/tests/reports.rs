//! The built-in reports against the Gate 1 motor starter fixture.

use std::io::Cursor;

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use novo_core::{
    Device, DeviceTag, Document, Endpoint, MountingPlate, Page, PageFormat, PaperSize, Pin,
    Placement, Point, RailKind, SymbolRole, Terminal, Wire,
};
use novo_reports::{
    Cell, CsvOptions, CutList, LabelLayout, LiveReports, PageSetup, ReportOutput, generate_all,
    labels_csv, layout_page, paginate, tag_cmp, to_csv, xlsx_bytes,
};
use novo_tests::{MotorStarter, motor_starter};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let handles = motor_starter(&mut doc).expect("fixture builds");
    (doc, handles)
}

fn report(doc: &Document, id: &str) -> ReportOutput {
    LiveReports::standard()
        .get(doc.project(), id)
        .expect("built-in report")
        .clone()
}

fn rows(output: &ReportOutput, section: &str) -> Vec<Vec<String>> {
    output.section(section).expect("section").text_rows()
}

fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|r| r.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

#[test]
fn table_of_contents_lists_pages_in_order() {
    let (doc, _) = starter();
    let toc = report(&doc, "toc");
    assert_eq!(
        rows(&toc, "pages"),
        strings(&[
            &["1", "Main circuit", "", "", "Schematic", "", ""],
            &["2", "Control circuit", "", "", "Schematic", "", ""],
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
            &["1", "1", "Lapp", "1119304", "", "", "12", "=A1-W1"],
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
                "3044089",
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

#[test]
fn wire_list_runs_pin_to_pin() {
    let (doc, _) = starter();
    let wires = report(&doc, "wires");
    // The first eight columns; the cut length has its own tests.
    let first_eight = |rows: Vec<Vec<String>>| -> Vec<Vec<String>> {
        rows.into_iter().map(|r| r[..8].to_vec()).collect()
    };
    assert_eq!(
        first_eight(rows(&wires, "wires")),
        strings(&[
            &["", "=A1+CAB-F1:2", "=A1+CAB-K1:1", "L1", "", "", "", "1.1"],
            &["", "=A1+CAB-K1:2", "=A1+CAB-F2:1", "L1", "", "", "", "1.1"],
            &["", "=A1+CAB-F2:2", "=A1+CAB-X1:1", "L1", "", "", "", "1.1"],
            &[
                "",
                "=A1+CAB-X1:1",
                "=A1+FLD-M1:U1",
                "L1",
                "",
                "1.5",
                "=A1-W1 BK",
                "1.1"
            ],
            &["", "=A1+CAB-F1:4", "=A1+CAB-K1:3", "L2", "", "", "", "1.2"],
            &["", "=A1+CAB-K1:4", "=A1+CAB-F2:3", "L2", "", "", "", "1.2"],
            &["", "=A1+CAB-F2:4", "=A1+CAB-X1:2", "L2", "", "", "", "1.2"],
            &[
                "",
                "=A1+CAB-X1:2",
                "=A1+FLD-M1:V1",
                "L2",
                "",
                "1.5",
                "=A1-W1 BN",
                "1.2"
            ],
            &["", "=A1+CAB-F1:6", "=A1+CAB-K1:5", "L3", "", "", "", "1.2"],
            &["", "=A1+CAB-K1:6", "=A1+CAB-F2:5", "L3", "", "", "", "1.2"],
            &["", "=A1+CAB-F2:6", "=A1+CAB-X1:3", "L3", "", "", "", "1.2"],
            &[
                "",
                "=A1+CAB-X1:3",
                "=A1+FLD-M1:W1",
                "L3",
                "",
                "1.5",
                "=A1-W1 GY",
                "1.2"
            ],
            &[
                "",
                "=A1+CAB-X1:PE",
                "=A1+FLD-M1:PE",
                "PE",
                "",
                "1.5",
                "=A1-W1 GNYE",
                "1.2"
            ],
            &["", "=A1+CAB-F3:2", "=A1+CAB-S0:11", "L", "", "", "", "2.1"],
            // The T-junction below -S0 becomes a daisy chain, top to bottom.
            &["", "=A1+CAB-S0:12", "=A1+CAB-S1:13", "L", "", "", "", "2.1"],
            &["", "=A1+CAB-S1:13", "=A1+CAB-K1:13", "L", "", "", "", "2.1"],
            &["", "=A1+CAB-S1:14", "=A1+CAB-K1:14", "L", "", "", "", "2.1"],
            &["", "=A1+CAB-K1:14", "=A1+CAB-F2:95", "L", "", "", "", "2.2"],
            &["", "=A1+CAB-F2:96", "=A1+CAB-K1:A1", "L", "", "", "", "2.1"],
        ])
    );
    // The supply feeds (L1 into -F1, -K1:A2 to N) are not wiring work.
    let all = rows(&wires, "wires");
    assert!(
        !all.iter()
            .any(|r| r[1].ends_with(":A2") || r[2].ends_with(":A2"))
    );
    // Rows point back at their wires.
    assert!(wires.sections[0].rows.iter().all(|r| !r.sources.is_empty()));
}

#[test]
fn wire_list_reads_numbers_colours_and_joins_interruption_points() {
    let (mut doc, h) = starter();
    doc.transact("Number and continue", |tx| {
        let wire = tx
            .project()
            .wires_at(Endpoint::pin(h.k1_coil, 0))
            .next()
            .expect("coil wire");
        tx.update::<Wire>(wire, |w| {
            w.number = Some("12".into());
            w.color = Some("BU".into());
            w.cross_section_mm2 = Some(0.75);
        })?;
        // -K1:A2 continues to page 3 through an interruption point "N1".
        let page3 = tx.add_page("3")?;
        let on2 = tx.place_symbol(
            h.control_page,
            "iec/connectivity/interruption",
            Placement::at(Point::new(80.0, 184.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Interruption { name: "N1".into() },
        )?;
        let on3 = tx.place_symbol(
            page3,
            "iec/connectivity/interruption",
            Placement::at(Point::new(20.0, 20.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Interruption { name: "N1".into() },
        )?;
        let h1 = tx.add_device(DeviceTag::parse("=A1+CAB-H1")?, "Lamp")?;
        let lamp = tx.place_symbol(
            page3,
            "iec/signalling/lamp",
            Placement::at(Point::new(20.0, 40.0)),
            vec![Pin::new("X1", 0.0, 0.0), Pin::new("X2", 0.0, 16.0)],
            SymbolRole::Device {
                device: h1,
                main: true,
            },
        )?;
        tx.connect(Endpoint::pin(h.k1_coil, 1), Endpoint::pin(on2, 0))?;
        tx.connect(Endpoint::pin(on3, 0), Endpoint::pin(lamp, 1))?;
        Ok(())
    })
    .expect("edit");
    let wires = report(&doc, "wires");
    let all = rows(&wires, "wires");
    let coil = all
        .iter()
        .find(|r| r[2] == "=A1+CAB-K1:A1")
        .expect("coil row");
    assert_eq!(coil[0], "12");
    assert_eq!(coil[4], "BU");
    assert_eq!(coil[5], "0.75");
    let numeric = &wires.sections[0].rows[all
        .iter()
        .position(|r| r[2] == "=A1+CAB-K1:A1")
        .expect("row")]
    .cells[5];
    assert_eq!(numeric, &Cell::Number(0.75));
    // -K1:A2 now reaches -H1:X2 on page 3 (it also touches the N feed).
    let across = all
        .iter()
        .find(|r| r[1] == "=A1+CAB-K1:A2")
        .expect("continued connection");
    assert_eq!(across[2], "=A1+CAB-H1:X2");
    assert_eq!(across[3], "N");
}

#[test]
fn tags_sort_naturally() {
    let parse = |t| DeviceTag::parse(t).expect("tag");
    let mut tags = [
        parse("=A2-K1"),
        parse("=A1-K10"),
        parse("=A1-K2"),
        parse("=A1+CAB2-K1"),
        parse("=A1+CAB10-K1"),
    ];
    tags.sort_by(tag_cmp);
    let text: Vec<String> = tags.iter().map(ToString::to_string).collect();
    assert_eq!(
        text,
        ["=A1-K2", "=A1-K10", "=A1+CAB2-K1", "=A1+CAB10-K1", "=A2-K1"]
    );
}

#[test]
fn reports_are_deterministic() {
    let (a, _) = starter();
    let (b, _) = starter();
    assert_eq!(generate_all(a.project()), generate_all(b.project()));
    // Same bytes for the same project: exports can be compared and cached.
    let outputs = generate_all(a.project());
    let refs: Vec<&ReportOutput> = outputs.iter().collect();
    let csv: Vec<String> = outputs
        .iter()
        .map(|o| to_csv(o, &CsvOptions::default()))
        .collect();
    let again = generate_all(b.project());
    let csv_again: Vec<String> = again
        .iter()
        .map(|o| to_csv(o, &CsvOptions::default()))
        .collect();
    assert_eq!(csv, csv_again);
    // xlsx too, even across a clock tick (a creation timestamp would
    // change the bytes once a second).
    let first = xlsx_bytes(&refs).expect("xlsx");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let again_refs: Vec<&ReportOutput> = again.iter().collect();
    assert_eq!(first, xlsx_bytes(&again_refs).expect("xlsx"));
}

/// A project with `n` devices, for paging.
fn many_devices(n: usize) -> Document {
    let mut doc = Document::default();
    doc.transact("Devices", |tx| {
        for i in 1..=n {
            tx.add_device(DeviceTag::parse(&format!("-K{i}"))?, "Relay")?;
        }
        Ok(())
    })
    .expect("devices");
    doc
}

#[test]
fn paging_repeats_headers_and_numbers_pages() {
    let doc = many_devices(100);
    let devices = report(&doc, "devices");
    let setup = PageSetup::for_format(PageFormat {
        size: PaperSize::A4,
        landscape: false,
        columns: 10,
    });
    let per_page = setup.rows_per_page();
    // Inside the canvas frame: 297 - 15 - 12 - 10 - 40 = 220 mm; minus the
    // 8 mm header: 35 rows of 6 mm.
    assert_eq!(per_page, 35);
    let pages = paginate(&devices, &setup);
    assert_eq!(pages.len(), 3);
    assert_eq!(pages[0].rows, 0..35);
    assert_eq!(pages[2].rows, 70..100);
    assert!(!pages[0].continued && pages[1].continued);
    for page in &pages {
        assert_eq!(page.count, 3);
        let layout = layout_page(&devices, page, &setup);
        assert_eq!((layout.width, layout.height), (210.0, 297.0));
        // Header repeated on every page.
        assert!(layout.texts.iter().any(|t| t.text == "Tag" && t.bold));
        assert!(
            layout
                .texts
                .iter()
                .any(|t| t.text == format!("page {} / 3", page.number))
        );
        // Everything inside the frame and above the title block.
        for text in &layout.texts {
            // 5 mm inside the 10 mm frame, clear of the 36 mm title block.
            assert!(text.x >= 15.0 && text.x + text.width <= 195.0 + 1e-9);
            assert!(text.y >= 15.0 && text.y + text.height <= 297.0 - 10.0 - 36.0 + 1e-9);
        }
    }
    // Natural order across pages: -K35 ends page 1, -K36 starts page 2.
    let tags = |page: &novo_reports::ReportPage| -> Vec<String> {
        layout_page(&devices, page, &setup)
            .texts
            .iter()
            .filter(|t| t.text.starts_with("-K"))
            .map(|t| t.text.clone())
            .collect()
    };
    assert_eq!(tags(&pages[0]).last().map(String::as_str), Some("-K35"));
    assert_eq!(tags(&pages[1]).first().map(String::as_str), Some("-K36"));
    assert!(
        layout_page(&devices, &pages[1], &setup)
            .texts
            .iter()
            .any(|t| t.text == "Device list (continued)")
    );
}

#[test]
fn every_section_starts_a_page_and_empty_reports_get_one() {
    let empty = Document::default();
    let setup = PageSetup::default();
    for output in generate_all(empty.project()) {
        let pages = paginate(&output, &setup);
        // The front matter has a (filled) sheet for each of its five sections.
        let sheets = if output.report == "front" { 5 } else { 1 };
        assert_eq!(pages.len(), sheets, "{}", output.title);
        if sheets == 1 {
            assert_eq!(pages[0].rows, 0..0);
        }
        let layout = layout_page(&output, &pages[0], &setup);
        assert!(
            layout
                .texts
                .iter()
                .any(|t| t.bold && t.text.starts_with(&output.title)),
            "{}",
            output.title
        );
    }
    let mut doc = Document::default();
    doc.transact("Unassigned", |tx| {
        tx.add_device(DeviceTag::parse("-K1")?, "No part")?;
        Ok(())
    })
    .expect("device");
    let bom = report(&doc, "bom");
    let pages = paginate(&bom, &setup);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].section, 1);
    assert!(
        layout_page(&bom, &pages[1], &setup)
            .texts
            .iter()
            .any(|t| t.text == "Bill of materials · Devices without parts")
    );
}

#[test]
fn xlsx_round_trips() {
    let (doc, _) = starter();
    let outputs = generate_all(doc.project());
    let refs: Vec<&ReportOutput> = outputs.iter().collect();
    let bytes = xlsx_bytes(&refs).expect("xlsx");
    let mut book: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).expect("opens");
    assert_eq!(
        book.sheet_names(),
        [
            "Table of contents",
            "Bill of materials",
            "Device list",
            "Wire list",
            "Cut list",
            // The production workbook: one sheet per table.
            "Wires to cut",
            "Production data",
            "Wire stock",
            "Ferrules",
            "Crimp list",
            "Duct fill",
            "Cables",
            "Terminal diagram",
            "Cable diagram",
            "IO list",
            "Cable schedule",
            "Plug connection list",
            "Labels",
            "Single-line diagram",
            "Front matter"
        ]
    );
    // Cell by cell for the one-table sheets (a sheet with several sections
    // stacks them under titles).
    for output in outputs.iter().filter(|o| o.sections.len() == 1) {
        let range = book.worksheet_range(&output.title).expect("sheet");
        let sheet: Vec<Vec<Data>> = range.rows().map(<[Data]>::to_vec).collect();
        let section = &output.sections[0];
        let header: Vec<String> = sheet[0].iter().map(ToString::to_string).collect();
        let expected: Vec<String> = section.columns.iter().map(|c| c.header.clone()).collect();
        assert_eq!(header, expected, "{}", output.title);
        // An explanatory section title goes under the table after a blank row.
        let note = if section.title.is_empty() || section.title == output.title {
            0
        } else {
            2
        };
        assert_eq!(
            sheet.len(),
            1 + section.rows.len() + note,
            "{}",
            output.title
        );
        for (data, row) in sheet[1..].iter().zip(&section.rows) {
            for (value, cell) in data.iter().zip(&row.cells) {
                match cell {
                    Cell::Empty => assert_eq!(value, &Data::Empty),
                    Cell::Text(text) => assert_eq!(value, &Data::String(text.clone())),
                    Cell::Int(n) => assert_eq!(value, &Data::Float(*n as f64)),
                    Cell::Number(n) => assert_eq!(value, &Data::Float(*n)),
                }
            }
        }
    }
    // Page numbers that are whole numbers are numbers in Excel, so a sort
    // gives 1, 2, 10 and not 1, 10, 2. The same holds for wire numbers.
    let toc = outputs
        .iter()
        .find(|o| o.sections.first().is_some_and(|s| s.key == "pages"))
        .expect("table of contents");
    let sheet = book.worksheet_range(&toc.title).expect("sheet");
    let (at, n) = toc.sections[0]
        .rows
        .iter()
        .enumerate()
        .find_map(|(i, r)| match r.cells[0] {
            Cell::Int(n) => Some((i, n)),
            _ => None,
        })
        .expect("a page with a whole number as its name");
    assert_eq!(sheet.rows().nth(1 + at).unwrap()[0], Data::Float(n as f64));
}

#[test]
fn csv_quotes_and_localises() {
    let (mut doc, h) = starter();
    doc.transact("Quote", |tx| {
        tx.update::<Device>(h.m1, |d| d.description = "Pump, \"main\"".into())?;
        tx.update::<Page>(h.main_page, |p| p.title = "Main; power".into())
    })
    .expect("edit");
    let devices = report(&doc, "devices");
    let csv = to_csv(&devices, &CsvOptions::default());
    assert!(csv.starts_with("\u{feff}Tag,Function,Location,Description,"));
    assert!(csv.contains(
        "\"=\"\"=A1+FLD-M1\"\"\",\"=\"\"=A1\"\"\",\"=\"\"+FLD\"\"\",\"Pump, \"\"main\"\"\",Device,"
    ));
    assert!(csv.ends_with("\r\n"));

    let wires = report(&doc, "wires");
    let semicolon = CsvOptions {
        delimiter: ';',
        bom: false,
        excel_safe: false,
        text_formula: false,
    };
    let csv = to_csv(&wires, &semicolon);
    assert!(csv.starts_with("Wire no.;From;To;"));
    assert!(csv.contains(";1,5;=A1-W1 BK;"));
    let toc = to_csv(&report(&doc, "toc"), &semicolon);
    assert!(toc.contains("1;\"Main; power\";;;Schematic;;\r\n"));
}

#[test]
fn csv_for_excel_never_starts_a_text_field_with_a_formula_character() {
    let (mut doc, h) = starter();
    doc.transact("Hostile", |tx| {
        tx.update::<Device>(h.m1, |d| d.description = "@SUM(1+1)".into())?;
        tx.add_device(DeviceTag::parse("-K1")?, "-24 V relay")?;
        Ok(())
    })
    .expect("edit");
    for delimiter in [',', ';'] {
        let options = CsvOptions {
            delimiter,
            ..CsvOptions::default()
        };
        assert!(options.excel_safe, "on by default");
        for output in generate_all(doc.project()) {
            let csv = to_csv(&output, &options);
            for line in csv.trim_start_matches('\u{feff}').lines() {
                for field in line.split(delimiter) {
                    // Text a spreadsheet would run is the text formula
                    // `="..."` (quoted in CSV, so it begins `"=""`).
                    let field = field.trim_start_matches('"');
                    let wrapped = field.starts_with("=\"\"");
                    assert!(
                        wrapped || !field.starts_with(['=', '+', '-', '@', '\t']),
                        "{}: {field:?} in {line:?}",
                        output.title
                    );
                }
            }
        }
    }
    let devices = report(&doc, "devices");
    // Default: Excel shows -K1 and @SUM(1+1) as plain text.
    let csv = to_csv(&devices, &CsvOptions::default());
    assert!(csv.contains("\r\n\"=\"\"-K1\"\"\",,,\"=\"\"-24 V relay\"\"\","));
    assert!(csv.contains(",\"=\"\"@SUM(1+1)\"\"\","));
    assert!(!csv.contains("'-K1"));
    // The apostrophe form on request.
    let apostrophe = CsvOptions {
        text_formula: false,
        ..CsvOptions::default()
    };
    let csv = to_csv(&devices, &apostrophe);
    assert!(csv.contains("\r\n'-K1,,,'-24 V relay,"));
    assert!(csv.contains(",'@SUM(1+1),"));
    // Numbers stay numbers, even negative ones.
    let mut section =
        novo_reports::Section::new("n", "", vec![novo_reports::Column::new("v", "Value", 1.0)]);
    section.push(vec![Cell::Number(-1.5)], vec![]);
    let output = ReportOutput {
        report: "n".into(),
        title: "Numbers".into(),
        revision: 0,
        sections: vec![section],
    };
    assert_eq!(
        to_csv(&output, &CsvOptions::default()),
        "\u{feff}Value\r\n-1.5\r\n"
    );
    // Raw values for machine readers.
    let raw = CsvOptions {
        excel_safe: false,
        ..CsvOptions::default()
    };
    assert!(to_csv(&devices, &raw).contains("\r\n-K1,,,-24 V relay,"));
    // A formula-looking call after a letter is still guarded.
    assert_eq!(
        to_csv(
            &ReportOutput {
                report: "n".into(),
                title: "T".into(),
                revision: 0,
                sections: vec![{
                    let mut s = novo_reports::Section::new(
                        "n",
                        "",
                        vec![novo_reports::Column::new("v", "Value", 1.0)],
                    );
                    s.push(vec![Cell::Text("-SUM(1)".into())], vec![]);
                    s
                }],
            },
            &CsvOptions::default()
        ),
        "\u{feff}Value\r\n\"=\"\"-SUM(1)\"\"\"\r\n"
    );
}

#[test]
fn xlsx_sheet_names_are_always_valid() {
    let named = |title: &str| ReportOutput {
        report: "x".into(),
        title: title.into(),
        revision: 0,
        sections: Vec::new(),
    };
    // 30 characters then an apostrophe that ends up last after cutting.
    let long = format!("{}'{}", "a".repeat(30), "b".repeat(5));
    let outputs = [named("History"), named(&long), named(&long), named("'")];
    let refs: Vec<&ReportOutput> = outputs.iter().collect();
    let bytes = xlsx_bytes(&refs).expect("valid names");
    let book: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).expect("opens");
    let names = book.sheet_names();
    assert_eq!(names.len(), 4);
    for name in &names {
        assert!(name.chars().count() <= 31, "{name}");
        assert!(!name.starts_with('\'') && !name.ends_with('\''), "{name}");
        assert!(!name.eq_ignore_ascii_case("history"), "{name}");
    }
}

#[test]
fn save_xlsx_replaces_the_file_whole() {
    let (doc, _) = starter();
    let outputs = generate_all(doc.project());
    let refs: Vec<&ReportOutput> = outputs.iter().collect();
    let dir = std::env::temp_dir().join(format!("novo-reports-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("reports.xlsx");
    std::fs::write(&path, b"old").expect("old file");
    novo_reports::save_xlsx(&refs, &path).expect("saved");
    let bytes = std::fs::read(&path).expect("read");
    assert_eq!(bytes, xlsx_bytes(&refs).expect("xlsx"));
    assert!(!dir.join("reports.xlsx.partial").exists());
    // A failed write leaves the previous file alone.
    let missing = dir.join("no-such-dir").join("reports.xlsx");
    assert!(novo_reports::save_xlsx(&refs, &missing).is_err());
    assert_eq!(std::fs::read(&path).expect("still there"), bytes);
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

fn wire_row(wires: &ReportOutput, from: &str, to: &str) -> Vec<String> {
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
    assert_eq!(headers, ["Route length mm", "Length basis", "Torque"]);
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
        jobs.iter().any(|j| j.track == "F1"),
        "{:?}",
        jobs.iter().map(|j| j.track.clone()).collect::<Vec<_>>()
    );
    assert!(jobs.iter().all(|j| !j.track.contains('?')));
    let cut = report(&doc, "wirecut");
    let ducts = cut.section("ducts").expect("duct summary").text_rows();
    assert!(
        ducts
            .iter()
            .any(|r| r[0].starts_with("F1 = +CAB factory duct at 50, 250")),
        "{ducts:?}"
    );
    assert_eq!(
        novo_reports::duct_names(doc.project())
            .values()
            .collect::<Vec<_>>(),
        ["F1"]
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
fn set_spec(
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
fn door_doc() -> Document {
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
/// `cargo test -p novo-reports --test reports write_door_wire_spec_fixtures -- --ignored`.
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
fn wire_list_csv_carries_the_cut_length() {
    let (doc, _) = starter();
    let csv = to_csv(&report(&doc, "wires"), &CsvOptions::default());
    let header = csv.lines().next().expect("header");
    assert!(
        header.ends_with("Location,Route length mm,Length basis,Torque"),
        "{header}"
    );
    assert!(csv.contains(",~ estimate,\r\n"));
}

#[test]
fn wire_list_files_say_what_the_rows_count() {
    // The wire list leaves the supply and PE leads out; its section title
    // says so. A one-table file keeps the header first and the title below.
    let (doc, _) = starter();
    let wires = report(&doc, "wires");
    let title = wires.sections[0].title.clone();
    assert!(title.contains("supply and PE leads"), "{title}");

    let csv = to_csv(&wires, &CsvOptions::default());
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.trim_start_matches('\u{feff}').starts_with("Wire no.,"));
    assert!(csv.ends_with(&format!("\r\n\r\n{title}\r\n")), "{csv}");

    let bytes = xlsx_bytes(&[&wires]).expect("xlsx");
    let mut book: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).expect("opens");
    let range = book.worksheet_range("Wire list").expect("sheet");
    let last = range.rows().next_back().expect("rows");
    assert_eq!(last[0], Data::String(title));
    assert_eq!(
        range.rows().next().expect("header")[0].to_string(),
        "Wire no."
    );
}

#[test]
fn cut_list_groups_by_size_and_colour_longest_first() {
    use novo_reports::Report;
    let (mut doc, h) = starter();
    doc.transact("Colours", |tx| {
        let wire = tx
            .project()
            .wires_at(Endpoint::pin(h.k1_coil, 0))
            .next()
            .expect("coil wire");
        tx.update::<Wire>(wire, |w| {
            w.color = Some("BU".into());
            w.cross_section_mm2 = Some(0.75);
        })
    })
    .expect("edit");
    let cuts = CutList::default().generate(doc.project());
    let wires = report(&doc, "wires");
    // Every wire to cut: the wire list's connections and the supply and PE
    // leads.
    let total_wires = report(&doc, "wirecut").section("cuts").unwrap().rows.len();
    assert!(total_wires > wires.section("wires").unwrap().rows.len());

    // Summary first, then one table per cross-section and colour.
    let summary = cuts.section("summary").expect("summary");
    let counts: i64 = summary
        .rows
        .iter()
        .map(|r| match r.cells[1] {
            Cell::Int(n) => n,
            _ => panic!("count is an integer"),
        })
        .sum();
    assert_eq!(counts as usize, total_wires);
    let titles: Vec<String> = summary
        .text_rows()
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(titles.first().map(String::as_str), Some("0.75 mm² BU"));
    assert_eq!(titles.last().map(String::as_str), Some("Size unknown"));
    assert!(titles.contains(&"1.5 mm²".to_owned()), "{titles:?}");

    // Ferrule allowance: 10 mm at each end on top of the wire list's length.
    let table = &cuts.sections[1];
    let row = &table.text_rows()[0];
    let (wire, ends, cut): (f64, f64, f64) = (
        row[5].parse().unwrap(),
        row[6].parse().unwrap(),
        row[7].parse().unwrap(),
    );
    assert_eq!((ends, cut), (20.0, wire + 20.0));
    // Longest first within a table.
    for table in &cuts.sections[1..] {
        let lengths: Vec<f64> = table
            .text_rows()
            .iter()
            .map(|r| r[7].parse().unwrap())
            .collect();
        assert!(lengths.windows(2).all(|w| w[0] >= w[1]), "{lengths:?}");
    }
}

#[test]
fn cut_list_gives_big_wires_lug_allowance() {
    use novo_reports::Report;
    let (mut doc, h) = starter();
    doc.transact("Big wire", |tx| {
        let wire = tx
            .project()
            .wires_at(Endpoint::pin(h.k1_coil, 0))
            .next()
            .expect("coil wire");
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(35.0))
    })
    .expect("edit");
    let cuts = CutList::default().generate(doc.project());
    let table = cuts
        .sections
        .iter()
        .find(|s| s.title == "35 mm²")
        .expect("35 mm² table");
    assert_eq!(table.text_rows()[0][6], "40");
}

#[test]
fn cut_list_is_empty_without_wires_and_exports_to_csv() {
    use novo_reports::Report;
    let doc = Document::default();
    assert_eq!(CutList::default().generate(doc.project()).row_count(), 0);
    let (doc, _) = starter();
    let csv = to_csv(&report(&doc, "cutlist"), &CsvOptions::default());
    assert!(csv.contains("Wire no.,From,To,Cable,Length basis,Wire mm,Ends mm,Cut mm"));
}

#[test]
fn labels_cover_wires_terminals_and_devices() {
    let (doc, _) = starter();
    let labels = report(&doc, "labels");
    let kinds: Vec<&str> = labels.sections.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(kinds, ["wires", "cuts", "terminals", "devices", "cables"]);

    // Two labels per wire to cut (the wire list's connections and the
    // supply and PE leads): this end shows where the other goes.
    let wires = rows(&labels, "wires");
    let cuts = rows(&report(&doc, "wirecut"), "cuts");
    assert_eq!(wires.len(), 2 * cuts.len());
    // One piece label per wire to cut, in the same order.
    let pieces = rows(&labels, "cuts");
    assert_eq!(pieces.len(), cuts.len());
    let list = rows(&report(&doc, "wires"), "wires");
    assert!(
        cuts.len() > list.len(),
        "the supply and PE leads are labelled"
    );
    assert!(wires.contains(&strings(&[&["", "=A1+CAB-K1:1", "=A1+CAB-F1:2"]])[0]));
    assert!(wires.contains(&strings(&[&["", "=A1+CAB-F1:2", "=A1+CAB-K1:1"]])[0]));
    // A supply lead names its potential, not the symbol's pin number.
    assert!(
        wires
            .iter()
            .any(|r| r[1].ends_with("(feed)") || r[2].ends_with("(feed)")),
        "{wires:?}"
    );

    let terminals = rows(&labels, "terminals");
    assert_eq!(terminals.len(), 4);
    assert_eq!(terminals[0][..2], ["=A1+CAB-X1", "1"]);
    assert_eq!(terminals[3][..2], ["=A1+CAB-X1", "PE"]);

    let devices = rows(&labels, "devices");
    assert!(
        devices
            .iter()
            .any(|r| r[0] == "=A1+CAB-K1" && r[1] == "Motor contactor")
    );
    // Rows point back at their objects.
    assert!(
        labels.sections[2]
            .rows
            .iter()
            .all(|r| !r.sources.is_empty())
    );
}

#[test]
fn label_csv_layouts() {
    let (doc, _) = starter();
    let labels = report(&doc, "labels");
    let generic = labels_csv(&labels, &["terminals"], LabelLayout::Generic);
    assert!(generic.contains("Line 1,Line 2,Line 3"), "{generic}");
    assert!(generic.contains("\"=\"\"=A1+CAB-X1\"\"\",PE,"), "{generic}");
    assert!(!generic.contains("Wire labels"), "only the asked kind");

    let brother = labels_csv(&labels, &["terminals"], LabelLayout::Brother);
    assert!(!brother.starts_with('\u{feff}'));
    assert!(!brother.contains("Line 1"), "no header row");
    assert!(brother.starts_with("=A1+CAB-X1\t1\t\r\n"), "{brother:?}");
    assert_eq!(brother.lines().count(), 4);
    assert_eq!(LabelLayout::parse("P-Touch"), Some(LabelLayout::Brother));
    assert_eq!(LabelLayout::parse("zebra"), None);
}

#[test]
fn a_page_without_a_title_is_listed_as_untitled() {
    let mut doc = Document::default();
    doc.transact("page", |tx| tx.add_page("7")).unwrap();
    let toc = report(&doc, "toc");
    assert_eq!(
        rows(&toc, "pages"),
        strings(&[&["7", "(untitled)", "", "", "Schematic", "", ""]])
    );
}

#[test]
fn the_workshop_reports_list_the_same_wires_and_each_title_says_what_it_counts() {
    let (doc, _) = starter();
    let count_in = |title: &str| -> usize {
        title
            .split(|c: char| !c.is_ascii_digit())
            .find(|s| !s.is_empty())
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("no count in {title:?}"))
    };
    let section = |id: &str, key: &str| {
        report(&doc, id)
            .sections
            .into_iter()
            .find(|s| s.key == key)
            .unwrap_or_else(|| panic!("no section {key} in {id}"))
    };

    // The wire list: connections between two device pins.
    let wires = section("wires", "wires");
    let connections = wires.rows.len();
    assert!(connections > 0);
    assert_eq!(count_in(&wires.title), connections, "{}", wires.title);
    assert!(wires.title.contains("connections"), "{}", wires.title);

    // Wire production: those and the supply and PE leads on top.
    let production = section("wirecut", "cuts");
    let to_cut = production.rows.len();
    assert!(to_cut > connections, "the starter has supply and PE leads");
    assert_eq!(
        count_in(production.title.trim_start_matches("Wires to cut · ")),
        to_cut
    );

    // The cut list holds exactly the wires production cuts, with the same
    // cut lengths.
    let cut = report(&doc, "cutlist");
    let mut cut_mm: Vec<String> = cut
        .sections
        .iter()
        .filter(|s| s.key.starts_with("group-"))
        .flat_map(|s| {
            let i = s.column("cut_mm").expect("cut column");
            s.rows.iter().map(move |r| r.cells[i].to_string())
        })
        .collect();
    let mut produced_mm: Vec<String> = {
        let i = production.column("cut").expect("cut column");
        production
            .rows
            .iter()
            .map(|r| r.cells[i].to_string())
            .collect()
    };
    cut_mm.sort();
    produced_mm.sort();
    assert_eq!(cut_mm, produced_mm);
    let summary = cut.sections.iter().find(|s| s.key == "summary").unwrap();
    assert_eq!(
        count_in(summary.title.trim_start_matches("Summary · ")),
        to_cut
    );

    // Wire labels: two per wire to cut.
    let labels = section("labels", "wires");
    assert_eq!(labels.rows.len(), 2 * to_cut);
    assert_eq!(
        count_in(labels.title.trim_start_matches("Wire labels · ")),
        labels.rows.len()
    );
    for title in [&production.title, &summary.title] {
        assert!(title.contains("supply and PE leads"), "{title}");
    }
}

#[test]
fn a_locked_page_does_not_freeze_the_reports_built_from_the_project() {
    let (mut doc, _) = starter();
    let pages: Vec<_> = doc.project().pages().map(|p| p.id).collect();
    for page in pages {
        doc.execute(novo_core::Command::LockPage {
            page,
            revision: "A".into(),
        })
        .expect("lock");
    }
    doc.transact("New device", |tx| {
        tx.add_device(DeviceTag::parse("=A1+CAB-K77")?, "Late addition")
    })
    .expect("a device is not on a locked page");
    let devices = report(&doc, "devices");
    assert!(
        rows(&devices, "devices")
            .iter()
            .any(|r| r.iter().any(|c| c.contains("K77")))
    );
}

#[test]
fn a_column_wider_than_its_share_borrows_from_columns_that_do_not_need_theirs() {
    use novo_reports::{Cell, Column, PageSetup, ReportOutput, ReportPage, Section, layout_page};
    let mut section = Section::new(
        "t",
        "",
        vec![
            Column::new("a", "Internal", 30.0),
            Column::new("b", "Location", 4.0),
            Column::new("c", "Jumpers", 3.0),
        ],
    );
    section.push(
        vec![
            Cell::Text("X".into()),
            Cell::Text("=A1+CAB/1.1".into()),
            Cell::Int(1),
        ],
        vec![],
    );
    let output = ReportOutput {
        report: "t".into(),
        title: "T".into(),
        revision: 0,
        sections: vec![section],
    };
    let setup = PageSetup::default();
    let page = ReportPage {
        section: 0,
        rows: 0..1,
        continued: false,
        number: 1,
        count: 1,
    };
    let layout = layout_page(&output, &page, &setup);
    let width_of = |text: &str| {
        layout
            .texts
            .iter()
            .find(|t| t.text == text)
            .unwrap_or_else(|| panic!("{text}"))
            .width
    };
    // About 0.5 of the text height per character is what Helvetica needs.
    let need = |text: &str| text.chars().count() as f64 * setup.text_mm * 0.5;
    for text in ["=A1+CAB/1.1", "Jumpers"] {
        assert!(
            width_of(text) >= need(text),
            "{text}: {} < {}",
            width_of(text),
            need(text)
        );
    }
}

/// The wire list's screen split is separate from its print split: pages and
/// exports keep the wide From/To columns for long tags, the screen narrows
/// them so Length basis is in view at 1366 px.
#[test]
fn wire_list_print_widths_are_not_the_screen_widths() {
    let (doc, _) = starter();
    let wires = report(&doc, "wires");
    let cols = &wires.sections[0].columns;
    let col = |key: &str| cols.iter().find(|c| c.key == key).unwrap();
    for key in ["from", "to"] {
        assert!(
            col(key).width >= 28.0,
            "{key} keeps room to print =A1+CAB-KM1:A1"
        );
        assert!(col(key).screen_width.unwrap() < col(key).width);
        // About 110 px at 5.5 px per unit: the whole `=A1+CAB-F1:2` shows at 1366.
        assert!(
            col(key).screen_width.unwrap() >= 20.0,
            "{key} readable on screen"
        );
    }
    assert!(col("length_basis").width >= 22.0, "basis prints whole");
}

/// Writes the QA fixtures for scenario 2451 (wires through the factory duct
/// of the enclosure's spec):
/// `cargo test -p novo-reports --test reports write_spec_duct_fixtures -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/spec-duct-*.novo"]
fn write_spec_duct_fixtures() {
    use novo_layout::spec::{CableEntry, EnclosureSpec, FactoryPart, PartKind, Source};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures");
    for (name, y, source) in [
        ("spec-duct-a", 250.0, Source::Catalogue),
        ("spec-duct-b", 450.0, Source::Catalogue),
        ("spec-duct-step", 250.0, Source::Step),
    ] {
        let (mut doc, h) = starter();
        doc.transact("Cabinet", |tx| {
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
            let spec = EnclosureSpec {
                article: "T1".into(),
                parts: vec![FactoryPart {
                    kind: PartKind::Duct,
                    x: 50.0,
                    y,
                    length: 700.0,
                    vertical: false,
                    width: 50.0,
                    height: 60.0,
                    source,
                }],
                entries: vec![CableEntry {
                    name: "gland plate".into(),
                    wall: "bottom".into(),
                    x: 400.0,
                    y: 600.0,
                    diameter: 32.0,
                    source,
                }],
                ..EnclosureSpec::default()
            };
            let mut props = novo_core::Properties::default();
            spec.write(&mut props);
            for (k, v) in props {
                tx.set_property(cab, &k, Some(v))?;
            }
            Ok(())
        })
        .expect("layout");
        let path = dir.join(format!("{name}.novo"));
        let _ = std::fs::remove_file(&path);
        novo_storage::ProjectFile::create(&path, doc.project()).expect("save");
    }
}

/// Writes the QA fixture for scenario 91083 (an Issues list of hundreds of rows):
/// `cargo test -p novo-reports --test reports write_many_issues_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/chk-many-issues.kopercad"]
fn write_many_issues_fixture() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures");
    let mut doc = Document::default();
    doc.transact("Many issues", |tx| {
        let page = tx.add_page("1")?;
        for i in 0..600 {
            // Three devices of every tag: a duplicate-tag row each.
            let tag = DeviceTag::parse(&format!("-K{}", i % 200))?;
            let d = tx.add_device(tag, "Contactor")?;
            tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new((i % 40) as f64 * 20.0, (i / 40) as f64 * 30.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: d,
                    main: true,
                },
            )?;
        }
        Ok(())
    })
    .expect("build");
    let path = dir.join("chk-many-issues.kopercad");
    let _ = std::fs::remove_file(&path);
    novo_storage::ProjectFile::create(&path, doc.project()).expect("save");
}

#[test]
fn my_reports_is_named_in_dutch_in_a_dutch_workbook() {
    use novo_reports::i18n::{ProjectTable, Translator, translate_output};
    use novo_reports::query::SavedQueries;
    use novo_reports::{Column, Report, Section};
    let (doc, _) = starter();
    let english = SavedQueries.generate(doc.project());
    let dutch = translate_output(&english, &Translator::new("nl", &ProjectTable::default()));
    assert_eq!(english.title, "My reports");
    assert_eq!(dutch.title, "Mijn rapporten");

    // The "problem" section of an unreadable preset list is named in Dutch too.
    let mut problem = Section::new(
        "problem",
        "My reports",
        vec![Column::new("problem", "Problem", 80.0)],
    );
    problem.push(vec![Cell::text("x")], Vec::new());
    let broken = ReportOutput {
        report: SavedQueries::ID.into(),
        title: "My reports".into(),
        revision: 0,
        sections: vec![problem],
    };
    let tr = Translator::new("nl", &ProjectTable::default());
    let translated = translate_output(&broken, &tr);
    assert_eq!(translated.sections[0].title, "Mijn rapporten");

    // And the sheet of a real workbook carries the Dutch name.
    let bytes = xlsx_bytes(&[&translated]).expect("xlsx");
    let book: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes)).expect("opens");
    assert_eq!(book.sheet_names(), ["Mijn rapporten"]);
}
