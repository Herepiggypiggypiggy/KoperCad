//! Part of the former single-file `reports.rs`; no behaviour change.

use super::*;

#[test]
fn wire_list_csv_carries_the_cut_length() {
    let (doc, _) = starter();
    let csv = to_csv(&report(&doc, "wires"), &CsvOptions::default());
    let header = csv.lines().next().expect("header");
    assert!(
        header.ends_with("Location,Route length mm,Length basis,Needs mm²,Sizing,Torque"),
        "{header}"
    );
    assert!(csv.contains(",~ estimate,,,\r\n"));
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
        strings(&[&[
            "7",
            "(untitled)",
            "",
            "",
            "Schematic",
            "Circuit diagram",
            "",
            ""
        ]])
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
        also: Vec::new(),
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

/// Writes the QA fixture for scenario 24253 (the motor starter with 6 mm²
/// phase wires and 1.5 mm² protective wires):
/// `cargo test -p novo-reports --test reports write_thin_pe_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/wire-sizing-thin-pe.novo"]
fn write_thin_pe_fixture() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures");
    let (mut doc, _) = starter();
    let netlist = doc.project().netlist();
    let pe: Vec<novo_core::WireId> = doc
        .project()
        .wires()
        .filter(|w| {
            netlist
                .net_of_wire(w)
                .and_then(|n| netlist.net(n).potential())
                .and_then(|p| doc.project().potential(p))
                .is_some_and(|p| p.kind == novo_core::PotentialKind::ProtectiveEarth)
        })
        .map(|w| w.id)
        .collect();
    let all: Vec<novo_core::WireId> = doc.project().wires().map(|w| w.id).collect();
    assert!(!pe.is_empty(), "the starter has protective earth wires");
    doc.transact("Thin PE", |tx| {
        for id in all {
            let mm2 = if pe.contains(&id) { 1.5 } else { 6.0 };
            tx.update::<Wire>(id, |w| w.cross_section_mm2 = Some(mm2))?;
        }
        Ok(())
    })
    .expect("sections");
    let path = dir.join("wire-sizing-thin-pe.novo");
    let _ = std::fs::remove_file(&path);
    novo_storage::ProjectFile::create(&path, doc.project()).expect("save");
}

/// Writes the QA fixture for scenario 24252 (the distribution board whose
/// first breaker states a let-through energy the 1.5 mm² wires cannot take):
/// `cargo test -p novo-reports --test reports write_let_through_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/wire-sizing-let-through.novo"]
fn write_let_through_fixture() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures");
    let mut doc = Document::default();
    let board = novo_tests::distribution_board(&mut doc).expect("board");
    doc.transact("Let-through", |tx| {
        for w in board.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(board.q2, "let_through_i2t", Some(50_000.0.into()))
    })
    .expect("let-through");
    let path = dir.join("wire-sizing-let-through.novo");
    let _ = std::fs::remove_file(&path);
    novo_storage::ProjectFile::create(&path, doc.project()).expect("save");
}

/// Writes the QA fixture for scenario 24251 (the distribution board with the
/// first motor's wires too thin for its 25 A load, installation method
/// stated):
/// `cargo test -p novo-reports --test reports write_wire_sizing_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/wire-sizing-undersized.novo"]
fn write_wire_sizing_fixture() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../qa/fixtures");
    let mut doc = Document::default();
    let board = novo_tests::distribution_board(&mut doc).expect("board");
    doc.transact("Thin wires", |tx| {
        for w in board.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
            tx.set_property(
                w,
                "installation_method",
                Some(novo_core::Value::Text("C".into())),
            )?;
        }
        tx.set_property(board.m1, "rated_current_a", Some(25.0.into()))
    })
    .expect("thin");
    let path = dir.join("wire-sizing-undersized.novo");
    let _ = std::fs::remove_file(&path);
    novo_storage::ProjectFile::create(&path, doc.project()).expect("save");
}
