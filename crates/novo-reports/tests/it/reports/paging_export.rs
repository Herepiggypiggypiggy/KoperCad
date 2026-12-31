//! Part of the former single-file `reports.rs`; no behaviour change.

use super::*;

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
    // Two projects never share a revision; everything else of their reports is the same.
    let contents = |p| {
        let mut all = generate_all(p);
        all.iter_mut().for_each(|o| o.revision = 0);
        all
    };
    assert_eq!(contents(a.project()), contents(b.project()));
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
pub(super) fn many_devices(n: usize) -> Document {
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
    // No device has a part: no sheet with only the header of the parts table.
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].section, 1);
    assert!(
        layout_page(&bom, &pages[0], &setup)
            .texts
            .iter()
            .any(|t| t.text == "Bill of materials · Devices without parts")
    );
}

/// A report with one section of each row count; all but the first may share a page.
fn flowing_report(rows: &[usize]) -> novo_reports::ReportOutput {
    use novo_reports::{Cell, Column, Section};
    let sections = rows.iter().enumerate().map(|(i, &n)| {
        let key = format!("W{i}");
        let mut s = Section::new(
            &key,
            &format!("{key} cable"),
            vec![Column::new("c", "Core", 1.0)],
        );
        for r in 0..n {
            s.push(vec![Cell::text(format!("{key}:{r}"))], vec![]);
        }
        if i > 0 { s.flowing() } else { s }
    });
    novo_reports::ReportOutput {
        report: "cables".into(),
        title: "Cable diagram".into(),
        revision: 0,
        sections: sections.collect(),
    }
}

#[test]
fn short_flowing_sections_share_a_page_and_none_is_lost_or_split() {
    let setup = PageSetup::default();
    let rows = [4, 3, 3, 3, 3, 3, 3, 3, 60, 3];
    let report = flowing_report(&rows);
    let pages = paginate(&report, &setup);
    assert!(pages.len() < rows.len(), "{} pages", pages.len());
    assert!(!pages[0].also.is_empty());
    let (_, y, _, h) = setup.table_area();
    let mut seen = Vec::new();
    for page in &pages {
        let layout = layout_page(&report, page, &setup);
        assert!(layout.bottom() <= y + h + 1e-6, "{} mm", layout.bottom());
        assert_eq!(
            layout
                .texts
                .iter()
                .filter(|t| t.text.starts_with("page "))
                .count(),
            1
        );
        seen.extend(
            layout
                .texts
                .iter()
                .filter(|t| t.text.starts_with('W') && t.text.contains(':'))
                .map(|t| t.text.clone()),
        );
        // One table never runs into the next.
        let mut tops: Vec<f64> = layout
            .texts
            .iter()
            .filter(|t| !t.bold && !t.text.starts_with("page "))
            .map(|t| t.y)
            .collect();
        tops.dedup();
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= setup.row_mm - 1e-6));
    }
    let all: Vec<String> = rows
        .iter()
        .enumerate()
        .flat_map(|(i, &n)| (0..n).map(move |r| format!("W{i}:{r}")))
        .collect();
    assert_eq!(seen, all);
    assert!(pages[0].shows(&report).starts_with("W0 cable, W1 to W"));
}

#[test]
fn a_change_in_a_shared_section_changes_the_fingerprint_of_its_page() {
    let setup = PageSetup::default();
    let report = flowing_report(&[2, 2, 2]);
    let page = &paginate(&report, &setup)[0];
    assert_eq!(page.also, [1, 2]);
    let mut other = report.clone();
    other.sections[2].rows[1].cells[0] = novo_reports::Cell::text("moved");
    assert_ne!(
        novo_reports::fingerprint(&report, page),
        novo_reports::fingerprint(&other, page)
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
            "Terminal distribution",
            "Cable diagram",
            "IO list",
            "Cable schedule",
            "Plug connection list",
            "Labels",
            "Single-line diagram",
            "Front matter",
            "Weight and lifting",
            "Cable entry schedule",
            "Spare capacity",
            "Build progress",
            "Recommended spare parts",
            "Enclosure order sheet"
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
    assert!(toc.contains("1;\"Main; power\";;;Schematic;Circuit diagram;;\r\n"));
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
