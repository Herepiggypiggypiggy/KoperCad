//! The table import with a mapping step: CSV and Excel files with any column
//! layout, units converted, every row checked, nothing guessed.
//!
//! All data here is made up (maker "Example Maker").

use novo_parts::*;

fn csv_sheet(text: &str) -> Sheet {
    TableFile::read("parts.csv", text.as_bytes())
        .unwrap()
        .sheets
        .remove(0)
}

fn preview(sheet: &Sheet, mapping: &Mapping) -> ImportPreview {
    build_preview(sheet, mapping, "parts.csv", "2026-10-21", &Catalog::new())
}

fn target_of<'a>(mapping: &'a Mapping, header: &str) -> &'a Target {
    &mapping
        .columns
        .iter()
        .find(|c| c.header == header)
        .unwrap_or_else(|| panic!("no column {header}"))
        .target
}

const GERMAN: &str = "Hersteller;Artikelnummer;Bezeichnung;Nennstrom [A];Verlustleistung (W);Breite mm;Höhe mm;Tiefe mm;ETIM;Preis\n\
Example Maker;EX-100;Schütz 9 A;9;1,2;45;85;70;EC000066;12,50 €\n\
Example Maker;EX-101;Schütz 12 A;12;1,8;45;85;70;EC000066;1.234,56 €\n";

#[test]
fn german_headers_units_and_decimal_commas_map_and_convert() {
    let sheet = csv_sheet(GERMAN);
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(*target_of(&mapping, "Hersteller"), Target::Manufacturer);
    assert_eq!(*target_of(&mapping, "Artikelnummer"), Target::OrderNumber);
    assert_eq!(
        *target_of(&mapping, "Nennstrom [A]"),
        Target::Measure("rated_current_a")
    );
    assert_eq!(
        *target_of(&mapping, "Verlustleistung (W)"),
        Target::Measure("power_loss_w")
    );
    assert_eq!(*target_of(&mapping, "ETIM"), Target::Etim);
    assert_eq!(*target_of(&mapping, "Preis"), Target::Price);
    let p = preview(&sheet, &mapping);
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert_eq!(p.counts().new, 2);
    let part = &p.parts[0];
    assert_eq!(part.order_number, "EX-100");
    assert_eq!(part.data["power_loss_w"], novo_core::Value::Float(1.2));
    assert_eq!(part.data["rated_current_a"], novo_core::Value::Float(9.0));
    let d = part.dimensions.unwrap();
    assert_eq!((d.width_mm, d.height_mm, d.depth_mm), (45.0, 85.0, 70.0));
    assert_eq!(part.class.etim.as_deref(), Some("EC000066"));
    let price = part.price.as_ref().unwrap();
    assert_eq!((price.amount, price.currency.as_str()), (12.5, "EUR"));
    // European thousands and decimals in one cell.
    assert_eq!(p.parts[1].price.as_ref().unwrap().amount, 1234.56);
    // Header units are not "assumed".
    assert!(p.assumptions.is_empty(), "{:?}", p.assumptions);
}

#[test]
fn a_cell_unit_beats_the_column_unit_and_milliamps_convert() {
    let sheet = csv_sheet(
        "Maker,Order no,Rated current,Width\nExample Maker,A-1,500 mA,6 cm\nExample Maker,A-2,2 A,45\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    assert_eq!(
        p.parts[0].data["rated_current_a"],
        novo_core::Value::Float(0.5)
    );
    assert_eq!(p.parts[0].data["width_mm"], novo_core::Value::Float(60.0));
    // A cell without any unit in a column without one: taken as the stored
    // unit, and the preview says so.
    assert_eq!(p.parts[1].data["width_mm"], novo_core::Value::Float(45.0));
    assert!(
        p.assumptions
            .iter()
            .any(|a| a.contains("Width") && a.contains("mm")),
        "{:?}",
        p.assumptions
    );
}

#[test]
fn rows_that_cannot_be_trusted_are_skipped_or_stripped_and_said_so() {
    let sheet = csv_sheet(
        "Maker;Order number;Width [mm];Height [mm];Depth [mm];Power loss [W];ETIM;Rated current [A]\n\
         Example Maker;B-1;45;85;70;2;EC000066;10\n\
         Example Maker;;45;85;70;2;EC000066;10\n\
         ;B-3;45;85;70;2;EC000066;10\n\
         Example Maker;B-4;45000;85;70;2;12345;10 kV\n\
         Example Maker;B-5;45;85;70;-3;EC000066;1,500\n\
         Example Maker;B-1;50;85;70;2;EC000066;10\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    let status: Vec<RowStatus> = p.rows.iter().map(|r| r.status).collect();
    assert_eq!(
        status,
        [
            RowStatus::Skipped, // B-1 replaced by the later duplicate
            RowStatus::Skipped, // no order number
            RowStatus::Skipped, // no manufacturer
            RowStatus::New,
            RowStatus::New,
            RowStatus::New, // the later B-1
        ]
    );
    let issue =
        |row: usize, text: &str| p.rows[row].issues.iter().any(|i| i.message.contains(text));
    assert!(issue(0, "same part is in row 7"));
    assert!(issue(1, "no order number"));
    assert!(issue(2, "no manufacturer"));
    // B-4: absurd width dropped, bad ETIM dropped, a kV unit on an ampere column refused.
    assert!(issue(3, "not a possible size"));
    assert!(issue(3, "not an ETIM class"));
    assert!(issue(3, "does not fit"));
    let b4 = p.parts.iter().find(|x| x.order_number == "B-4").unwrap();
    assert!(b4.dimensions.is_none());
    assert!(b4.class.etim.is_none());
    assert!(!b4.data.contains_key("rated_current_a"));
    // B-5: negative loss dropped; 1,500 is flagged as ambiguous.
    assert!(issue(4, "not a possible power loss"));
    assert!(issue(4, "decimal separator"));
    // Rows are numbered as the spreadsheet shows them: header is row 1.
    assert_eq!(p.rows[0].line, 2);
    assert_eq!(p.parts.len(), 3);
    // Two rows have no usable order number or maker; the third is the same part twice.
    assert_eq!((p.counts().skipped, p.counts().repeated), (2, 1));
}

#[test]
fn what_the_file_does_not_say_stays_unknown_and_is_counted() {
    let sheet = csv_sheet(
        "Maker,Order number,Description,Power loss [W]\nExample Maker,C-1,Relay,1.5\nExample Maker,C-2,Relay big,\n",
    );
    let p = preview(&sheet, &Mapping::suggest(&sheet, 0));
    let cov = |label: &str| p.coverage.iter().find(|c| c.label == label).unwrap();
    assert_eq!((cov("Power loss").have, cov("Power loss").total), (1, 2));
    assert_eq!(cov("Dimensions (width, height, depth)").have, 0);
    assert_eq!(cov("Price").have, 0);
    assert!(p.parts[1].price.is_none() && p.parts[1].dimensions.is_none());
    assert!(!p.parts[1].data.contains_key("power_loss_w"));
}

#[test]
fn the_source_of_values_is_recorded_only_when_the_person_says_what_the_file_is() {
    let sheet = csv_sheet("Maker,Order number,Power loss [W]\nExample Maker,D-1,2\n");
    let mut mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    assert_eq!(p.parts[0].source_of("power_loss_w"), DataSource::Unknown);
    mapping.origin = DataSource::MakerDatasheet;
    let p = preview(&sheet, &mapping);
    assert_eq!(
        p.parts[0].source_of("power_loss_w"),
        DataSource::MakerDatasheet
    );
    let prov = p.parts[0].provenance.as_ref().unwrap();
    assert_eq!(
        (
            prov.source.as_str(),
            prov.file.as_str(),
            prov.imported.as_str()
        ),
        ("import:table", "parts.csv", "2026-10-21")
    );
    assert!(!prov.redistributable());
}

#[test]
fn a_default_maker_fills_rows_without_one() {
    let sheet = csv_sheet("Order number,Description\nF-1,Relay\n");
    let mut mapping = Mapping::suggest(&sheet, 0);
    assert!(!mapping.maker_known());
    assert_eq!(preview(&sheet, &mapping).counts().skipped, 1);
    mapping.default_manufacturer = "Example Maker".into();
    let p = preview(&sheet, &mapping);
    assert_eq!(p.parts[0].manufacturer, "Example Maker");
}

#[test]
fn mapping_problems_block_the_import_in_words() {
    let sheet = csv_sheet("Maker,Order number,Article\nExample Maker,E-1,E-1b\n");
    let mut mapping = Mapping::suggest(&sheet, 0);
    // "Article" also means order number: the suggestion keeps it as data.
    assert!(matches!(target_of(&mapping, "Article"), Target::Custom(_)));
    mapping.columns[2].target = Target::OrderNumber;
    let p = preview(&sheet, &mapping);
    assert!(
        p.problems
            .iter()
            .any(|t| t.contains("both mapped to Order number"))
    );
    assert!(p.parts.is_empty() && !p.can_import());
    mapping.columns[1].target = Target::Ignore;
    mapping.columns[2].target = Target::Ignore;
    assert!(
        mapping
            .problems()
            .iter()
            .any(|t| t.contains("No column is the order number"))
    );
    // A unit that does not fit the field.
    mapping.columns[1].target = Target::OrderNumber;
    mapping.columns[2].target = Target::Measure("rated_current_a");
    mapping.columns[2].unit = "kg".into();
    assert!(
        mapping
            .problems()
            .iter()
            .any(|t| t.contains("does not fit"))
    );
}

#[test]
fn importing_twice_changes_nothing_and_a_new_value_shows_as_changed() {
    let sheet = csv_sheet("Maker,Order number,Power loss [W]\nExample Maker,G-1,2\n");
    let mapping = Mapping::suggest(&sheet, 0);
    let mut catalog = Catalog::new();
    let first = build_preview(&sheet, &mapping, "a.csv", "d", &catalog);
    assert!(first.can_import());
    assert_eq!(first.apply(&mut catalog), 1);
    let again = build_preview(&sheet, &mapping, "a.csv", "d", &catalog);
    assert_eq!(again.counts().unchanged, 1);
    assert!(!again.can_import());
    let newer = csv_sheet("Maker,Order number,Power loss [W]\nExample Maker,G-1,3\n");
    let changed = build_preview(&newer, &mapping, "a.csv", "d", &catalog);
    assert_eq!(changed.counts().changed, 1);
    assert_eq!(changed.merge.changed.len(), 1);
    assert!(changed.summary().contains("1 changed"));
}

#[test]
fn a_terminal_block_with_a_count_gets_its_terminals_with_the_conductor_range() {
    let sheet = csv_sheet(
        "Maker;Order number;Function;Connections;Connection type;Conductor range\nExample Maker;T-1;terminal;2;push-in;0,14 ... 4 mm²\nExample Maker;T-2;contactor;2;screw;1,5 mm²\n",
    );
    let p = preview(&sheet, &Mapping::suggest(&sheet, 0));
    let t = &p.parts[0];
    assert_eq!(t.terminals.len(), 2);
    assert_eq!(t.terminals[0].kind, ConnectionKind::PushIn);
    assert_eq!(t.terminals[0].wire_mm2, Some((0.14, 4.0)));
    // A contactor is not a terminal block: only the data keys, and a single
    // value is the largest conductor with the smallest unknown.
    let c = &p.parts[1];
    assert!(c.terminals.is_empty());
    assert!(c.data.contains_key("wire_max_mm2") && !c.data.contains_key("wire_min_mm2"));
    assert!(
        p.rows[1]
            .issues
            .iter()
            .any(|i| i.message.contains("largest conductor"))
    );
}

#[test]
fn american_conductor_sizes_are_converted_to_square_millimetres() {
    let sheet = csv_sheet(
        "Maker;Order number;Function;Connections;Connection type;Conductor range [AWG]\n\
Example Maker;T-1;terminal;2;screw;22-10\n\
Example Maker;T-2;terminal;2;screw;4/0 AWG\n\
Example Maker;T-3;terminal;2;screw;12 AWG - 500 kcmil\n\
Example Maker;T-4;terminal;2;screw;14.5\n\
Example Maker;T-5;terminal;2;screw;2,5 mm²\n\
Example Maker;T-6;terminal;2;screw;-3 AWG\n\
Example Maker;T-7;terminal;2;screw;14 AWG\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(
        *target_of(&mapping, "Conductor range [AWG]"),
        Target::WireRange
    );
    let p = preview(&sheet, &mapping);
    // A range reads from the larger gauge number to the smaller, whichever way it is written.
    assert_eq!(p.parts[0].terminals[0].wire_mm2, Some((0.326, 5.261)));
    assert!(
        p.rows[0]
            .issues
            .iter()
            .any(|i| i.message.contains("AWG converted"))
    );
    // One size is the largest conductor; the smallest stays unknown.
    assert!(p.parts[1].data.contains_key("wire_max_mm2"));
    assert!(!p.parts[1].data.contains_key("wire_min_mm2"));
    // Mixed AWG and kcmil.
    assert_eq!(p.parts[2].terminals[0].wire_mm2, Some((3.309, 253.354)));
    // Not an AWG size: left unknown with a warning, never guessed.
    assert!(!p.parts[3].data.contains_key("wire_max_mm2"));
    assert!(
        p.rows[3]
            .issues
            .iter()
            .any(|i| i.message.contains("not an AWG size"))
    );
    // "-3 AWG" is refused, not read as 3 AWG.
    assert!(!p.parts[5].data.contains_key("wire_max_mm2"));
    assert!(p.rows[5].issues.iter().any(|i| i.message.contains("sign")));
    assert_eq!(
        p.parts[6].data.get("wire_max_mm2"),
        Some(&novo_core::Value::Float(2.081))
    );
    // The metric cell in the same column is read as it is.
    assert!(p.parts[4].data.contains_key("wire_max_mm2"));
}

#[test]
fn an_awg_column_without_a_unit_in_the_header_or_cells_is_not_guessed() {
    // Plain numbers under a header that does not say AWG stay square millimetres.
    let sheet = csv_sheet(
        "Maker;Order number;Function;Connections;Connection type;Conductor range\n\
Example Maker;T-1;terminal;2;screw;14\n",
    );
    let p = preview(&sheet, &Mapping::suggest(&sheet, 0));
    assert_eq!(p.parts[0].terminals[0].wire_mm2, None);
    assert!(p.parts[0].data.contains_key("wire_max_mm2"));
    // The header AWG alone names the unit.
    let sheet = csv_sheet(
        "Maker;Order number;Function;Connections;Connection type;AWG\n\
Example Maker;T-1;terminal;2;screw;14\n",
    );
    let p = preview(&sheet, &Mapping::suggest(&sheet, 0));
    assert!(p.parts[0].data.contains_key("wire_max_mm2"));
}

#[test]
fn an_excel_workbook_with_a_title_row_and_several_sheets_reads_through_the_same_path() {
    use rust_xlsxwriter::Workbook;
    let mut book = Workbook::new();
    let cover = book.add_worksheet();
    cover.set_name("Cover").unwrap();
    cover
        .write_string(0, 0, "Price list, example only")
        .unwrap();
    let sheet = book.add_worksheet();
    sheet.set_name("Contactors").unwrap();
    sheet
        .write_string(0, 1, "Example Maker price list 2026")
        .unwrap();
    for (c, h) in [
        "Manufacturer",
        "Article number",
        "Description",
        "Rated current [A]",
        "Power loss [W]",
        "Width [mm]",
        "Height [mm]",
        "Depth [mm]",
    ]
    .iter()
    .enumerate()
    {
        sheet.write_string(2, c as u16, *h).unwrap();
    }
    sheet.write_string(3, 0, "Example Maker").unwrap();
    // A long number stored as a number: Excel shows 1.23457E+11.
    sheet.write_number(3, 1, 123_456_789_012.0).unwrap();
    sheet.write_string(3, 2, "Contactor").unwrap();
    sheet.write_number(3, 3, 9.0).unwrap();
    sheet.write_number(3, 4, 1.4).unwrap();
    for (c, v) in [45.0, 85.0, 70.0].iter().enumerate() {
        sheet.write_number(3, 5 + c as u16, *v).unwrap();
    }
    sheet.write_string(4, 0, "Example Maker").unwrap();
    sheet.write_string(4, 1, "XL-2").unwrap();
    sheet.write_number(4, 3, 12.0).unwrap();
    let bytes = book.save_to_buffer().unwrap();
    let file = TableFile::read("list.xlsx", &bytes).unwrap();
    assert_eq!(file.sheets.len(), 2);
    assert_eq!(file.sheets[0].name, "Cover");
    let sheet = &file.sheets[1];
    // The blank row 2 is not kept; the header is the second kept row.
    assert_eq!(guess_header_row(sheet), 1);
    let mapping = Mapping::suggest(sheet, 1);
    assert_eq!(*target_of(&mapping, "Article number"), Target::OrderNumber);
    let p = build_preview(sheet, &mapping, "list.xlsx", "d", &Catalog::new());
    assert_eq!(p.parts.len(), 2, "{:#?}", p.rows);
    assert_eq!(p.parts[0].order_number, "123456789012");
    assert_eq!(
        p.parts[0].data["power_loss_w"],
        novo_core::Value::Float(1.4)
    );
    assert_eq!(
        p.parts[1].data["rated_current_a"],
        novo_core::Value::Float(12.0)
    );
    // Row numbers are the sheet's own: the first part is on row 4.
    assert_eq!(p.rows[0].line, 4);
}

#[test]
fn saved_mappings_come_back_for_the_same_columns() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("maps.json");
    let sheet = csv_sheet("Maker,Order number,Weird col\nExample Maker,H-1,x\n");
    let mut mapping = Mapping::suggest(&sheet, 0);
    mapping.columns[2].target = Target::Ignore;
    mapping.default_manufacturer = "Example Maker".into();
    mapping.origin = DataSource::MakerDatasheet;
    let headers = sheet.rows[0].clone();
    let mut saved = SavedMappings::load(&path);
    assert!(saved.find(&headers).is_none());
    saved.remember(&headers, &mapping);
    saved.save(&path).unwrap();
    let back = SavedMappings::load(&path).find(&headers).unwrap();
    assert_eq!(back.columns[2].target, Target::Ignore);
    assert_eq!(back.origin, DataSource::MakerDatasheet);
    assert_eq!(back.default_manufacturer, "Example Maker");
    // Other columns: nothing saved.
    assert!(
        SavedMappings::load(&path)
            .find(&["A".into(), "B".into()])
            .is_none()
    );
}

#[test]
fn the_text_report_names_every_finding_with_its_row_and_column() {
    let sheet = csv_sheet("Maker,Order number,Width [mm]\nExample Maker,R-1,9999\n");
    let p = preview(&sheet, &Mapping::suggest(&sheet, 0));
    let text = p.render("parts.csv");
    assert!(text.contains("WARNING row 2 R-1 [Width [mm]]"), "{text}");
    assert!(text.contains("FIELD    Dimensions"), "{text}");
}

#[test]
fn a_title_line_above_the_table_is_not_the_header_even_when_it_has_the_delimiter() {
    let sheet = csv_sheet(
        "Price list 2026 (example; not real)\n\nMaker;Order number;Description;Width [mm]\nExample Maker;K-1;Relay;22\n",
    );
    assert_eq!(guess_header_row(&sheet), 1);
    let mapping = Mapping::suggest(&sheet, 1);
    let p = preview(&sheet, &mapping);
    assert_eq!(p.parts.len(), 1);
    // Row numbers are the file's own lines: the part is on line 4.
    assert_eq!(p.rows[0].line, 4);
}

#[test]
fn oversized_tables_are_refused_in_words() {
    let big = vec![b'a'; MAX_FILE_BYTES as usize + 1];
    assert!(matches!(
        TableFile::read("x.csv", &big),
        Err(TableError::TooLarge(_))
    ));
    let rows = "a;b\n".repeat(MAX_ROWS + 1);
    let err = TableFile::read("x.csv", rows.as_bytes()).unwrap_err();
    assert!(err.to_string().contains("rows"), "{err}");
}

#[test]
fn a_workbook_starts_on_the_sheet_that_has_an_order_number_column() {
    let sheet = |name: &str, rows: &[&[&str]]| Sheet {
        name: name.into(),
        rows: rows
            .iter()
            .map(|r| r.iter().map(|c| c.to_string()).collect())
            .collect(),
        lines: Vec::new(),
    };
    let file = TableFile {
        name: "list.xlsx".into(),
        sheets: vec![
            sheet("Cover", &[&["Contents only"]]),
            sheet(
                "Contactors",
                &[&["Maker", "Order number"], &["Example Maker", "EX-1"]],
            ),
        ],
    };
    assert_eq!(file.first_sheet(), 0);
    assert_eq!(file.best_sheet(), 1);
    // No sheet has one: the first with rows, as before.
    let none = TableFile {
        name: "n.xlsx".into(),
        sheets: vec![sheet("A", &[&["x"]]), sheet("B", &[&["y"]])],
    };
    assert_eq!(none.best_sheet(), 0);
}

#[test]
fn excel_unicode_text_is_read_and_a_binary_file_is_refused() {
    let text = "Maker\tOrder number\nExample Maker\tEX-1\n";
    let mut bytes = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        bytes.extend(u.to_le_bytes());
    }
    let file = TableFile::read("unicode.txt", &bytes).unwrap();
    assert_eq!(file.sheets[0].rows[1], vec!["Example Maker", "EX-1"]);
    let junk: Vec<u8> = (0..2000u32).map(|i| (i * 37 % 251) as u8).collect();
    assert_eq!(TableFile::read("p.csv", &junk), Err(TableError::NotText));
}

#[test]
fn a_price_header_with_a_currency_after_it_is_the_price() {
    let sheet = csv_sheet("Maker;Order number;Price EUR;Preis USD\nExample Maker;EX-1;12,5;13\n");
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(target_of(&mapping, "Price EUR"), &Target::Price);
    // The second price column is kept as data, nothing is overwritten.
    assert_ne!(target_of(&mapping, "Preis USD"), &Target::Price);
}

#[test]
fn an_order_number_that_excel_turned_into_a_power_of_ten_is_not_imported() {
    let sheet = csv_sheet("Maker;Order number\nExample Maker;1,23E+11\nExample Maker;EX-2\n");
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    assert_eq!(p.parts.len(), 1, "{:#?}", p.rows);
    assert_eq!(p.parts[0].order_number, "EX-2");
    assert!(
        p.rows[0]
            .issues
            .iter()
            .any(|i| i.message.contains("power of ten") && i.message.contains("not imported"))
    );
}

#[test]
fn plain_order_numbers_that_look_like_exponents_are_imported() {
    let sheet = csv_sheet(
        "Maker;Order number\nExample Maker;3E10\nExample Maker;2E4\nExample Maker;100E3\nExample Maker;1.23457E+11\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    let orders: Vec<&str> = p.parts.iter().map(|p| p.order_number.as_str()).collect();
    assert_eq!(orders, ["3E10", "2E4", "100E3"], "{:#?}", p.rows);
}

const DUTCH_MAKER: &str = "Fabrikant;Bestelnummer;Omschrijving;Bedrijfsstroom (A);Warmteverlies W;Spoel;Aansluitwijze;Aantal klemmen;Prijs;Prijsdatum;Prijseenheid;Leverstatus\n\
Example Maker;NL-1;Contactor 9 A;9;1,3;24;Schroef;3;45,00;05-10-2026;100;leverbaar\n\
Example Maker;NL-2;Hulprelais;6;0,4;230;Veer;2;12,00;2026-10-01;1;uit productie\n";

#[test]
fn dutch_maker_headers_map_with_price_date_basis_and_status() {
    let sheet = csv_sheet(DUTCH_MAKER);
    let mapping = Mapping::suggest(&sheet, 0);
    for (header, target) in [
        ("Fabrikant", Target::Manufacturer),
        ("Bestelnummer", Target::OrderNumber),
        ("Omschrijving", Target::Description),
        ("Bedrijfsstroom (A)", Target::Measure("rated_current_a")),
        ("Warmteverlies W", Target::Measure("power_loss_w")),
        ("Spoel", Target::Measure("coil_voltage_v")),
        ("Aansluitwijze", Target::Connection),
        ("Aantal klemmen", Target::ConnectionCount),
        ("Prijs", Target::Price),
        ("Prijsdatum", Target::PriceDate),
        ("Prijseenheid", Target::PricePer),
        ("Leverstatus", Target::Lifecycle),
    ] {
        assert_eq!(*target_of(&mapping, header), target, "{header}");
    }
    let p = preview(&sheet, &mapping);
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let price = p.parts[0].price.as_ref().unwrap();
    // 45,00 per 100 pieces, dated by the file, not by the day of the import.
    assert_eq!(
        (price.amount, price.per, price.date.as_str()),
        (45.0, 100, "2026-10-05")
    );
    assert_eq!(p.parts[1].price.as_ref().unwrap().date, "2026-10-01");
    assert_eq!(p.parts[0].lifecycle, Lifecycle::Active);
    assert_eq!(p.parts[1].lifecycle, Lifecycle::PhasingOut);
    // The first date has day and month both at most 12: read day first, and said so.
    assert!(
        p.rows[0]
            .issues
            .iter()
            .any(|i| i.message.contains("read as day.month.year")),
        "{:?}",
        p.rows[0].issues
    );
}

#[test]
fn accents_in_headers_do_not_hide_them() {
    let sheet = csv_sheet(
        "Hersteller;Artikelnummer;Anschlüsse;Höhe;Gültig ab;Preiseinheit\nExample Maker;X-1;4;85;15.10.2026;10\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(*target_of(&mapping, "Anschlüsse"), Target::ConnectionCount);
    assert_eq!(*target_of(&mapping, "Höhe"), Target::Height);
    assert_eq!(*target_of(&mapping, "Gültig ab"), Target::PriceDate);
    assert_eq!(*target_of(&mapping, "Preiseinheit"), Target::PricePer);
}

#[test]
fn unreadable_dates_and_bases_are_said_and_a_price_per_metre_is_left_out() {
    let sheet = csv_sheet(
        "Maker,Order no,Price,Price date,Per\n\
         Example Maker,D-1,10,31.02.2026,1\n\
         Example Maker,D-2,10,10/2026,100 pcs\n\
         Example Maker,D-3,10,2026-10-02,per metre\n\
         Example Maker,D-4,10,46300,abc\n",
    );
    let mut mapping = Mapping::suggest(&sheet, 0);
    // "abc" in the last row keeps the guess off this column: the person sets it.
    let per = mapping
        .columns
        .iter()
        .position(|c| c.header == "Per")
        .unwrap();
    mapping.columns[per].target = Target::PricePer;
    let p = preview(&sheet, &mapping);
    let date_of = |i: usize| p.parts[i].price.as_ref().map(|p| (p.date.clone(), p.per));
    // 31 February is not a date: the import date stands in, and the row says so.
    assert_eq!(date_of(0), Some(("2026-10-21".into(), 1)));
    assert!(
        p.rows[0]
            .issues
            .iter()
            .any(|i| i.message.contains("is not a date"))
    );
    // Month and year: the first of the month, said so.
    assert_eq!(date_of(1), Some(("2026-10-01".into(), 100)));
    assert!(
        p.rows[1]
            .issues
            .iter()
            .any(|i| i.message.contains("no day"))
    );
    // A price per metre cannot be compared with a price per piece: left out.
    assert_eq!(date_of(2), None);
    assert!(
        p.rows[2]
            .issues
            .iter()
            .any(|i| i.message.contains("not for pieces"))
    );
    // An Excel date number is a date (46300 is 2026-10-05 in Excel's calendar).
    assert_eq!(p.parts[3].price.as_ref().unwrap().date, "2026-10-05");
    // Text that is no number of pieces: per piece, said so.
    assert!(
        p.rows[3]
            .issues
            .iter()
            .any(|i| i.message.contains("not a number of pieces"))
    );
}

#[test]
fn an_excel_date_cell_is_the_price_list_date() {
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (c, h) in ["Maker", "Order no", "Price", "Valid from"]
        .iter()
        .enumerate()
    {
        sheet.write_string(0, c as u16, *h).unwrap();
    }
    sheet.write_string(1, 0, "Example Maker").unwrap();
    sheet.write_string(1, 1, "XD-1").unwrap();
    sheet.write_number(1, 2, 12.5).unwrap();
    let format = Format::new().set_num_format("dd.mm.yyyy");
    let date = ExcelDateTime::from_ymd(2026, 3, 1).unwrap();
    sheet
        .write_datetime_with_format(1, 3, &date, &format)
        .unwrap();
    let bytes = book.save_to_buffer().unwrap();
    let file = TableFile::read("dates.xlsx", &bytes).unwrap();
    let sheet = &file.sheets[0];
    let mapping = Mapping::suggest(sheet, 0);
    assert_eq!(*target_of(&mapping, "Valid from"), Target::PriceDate);
    let p = preview(sheet, &mapping);
    assert_eq!(p.parts[0].price.as_ref().unwrap().date, "2026-03-01");
}

#[test]
fn metric_horsepower_btu_and_feet_convert() {
    let sheet = csv_sheet(
        "Maker,Order no,Motor power [PS],Heat loss [BTU/h],Width [ft]\nExample Maker,U-1,10,1000,0.5\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let part = &p.parts[0];
    let kw = match part.data["rated_power_kw"] {
        novo_core::Value::Float(f) => f,
        ref other => panic!("{other:?}"),
    };
    assert!((kw - 7.355).abs() < 1e-9, "{kw}");
    let w = match part.data["power_loss_w"] {
        novo_core::Value::Float(f) => f,
        ref other => panic!("{other:?}"),
    };
    assert!((w - 293.071).abs() < 1e-6, "{w}");
}

const REPEATED: &str = "Maker,Order no,Description,Width [mm],Price\n\
Example Maker,R-1,First row,,10\n\
Example Maker,R-2,Single,45,5\n\
Example Maker,R-1,Last row,60,12\n\
Example Maker,R-1,,,\n";

#[test]
fn repeated_order_numbers_are_listed_and_the_person_picks_what_is_kept() {
    let sheet = csv_sheet(REPEATED);
    let mut mapping = Mapping::suggest(&sheet, 0);
    // Default: the last row, as before, but now listed.
    let p = preview(&sheet, &mapping);
    assert_eq!(p.repeated.len(), 1);
    let group = &p.repeated[0];
    assert_eq!(
        (group.order_number.as_str(), group.lines.as_slice()),
        ("R-1", &[2, 4, 5][..])
    );
    assert_eq!(group.used, 5);
    assert_eq!(p.parts.len(), 2);
    // The last row of R-1 has nothing but the order number.
    let kept = p.parts.iter().find(|x| x.order_number == "R-1").unwrap();
    assert_eq!(kept.description, "");
    assert_eq!((p.counts().skipped, p.counts().repeated), (0, 2));
    assert!(p.rows[0].issues.iter().any(|i| i.message.contains("row 5")));

    mapping.duplicates = DuplicateRule::KeepFirst;
    let p = preview(&sheet, &mapping);
    let kept = p.parts.iter().find(|x| x.order_number == "R-1").unwrap();
    assert_eq!(kept.description, "First row");
    assert_eq!(p.repeated[0].used, 2);
    assert_eq!((p.counts().skipped, p.counts().repeated), (0, 2));
    assert!(p.rows[2].issues.iter().any(|i| i.message.contains("row 2")));

    mapping.duplicates = DuplicateRule::Merge;
    let p = preview(&sheet, &mapping);
    let kept = p.parts.iter().find(|x| x.order_number == "R-1").unwrap();
    // The first row wins; the width it lacks comes from the next row that has one.
    assert_eq!(kept.description, "First row");
    assert_eq!(kept.dimensions, None); // a width alone is not a size
    assert_eq!(kept.price.as_ref().unwrap().amount, 10.0);
    assert_eq!(p.parts.len(), 2);
    // Nothing is dropped in silence: every other row says why it is not a part,
    // and the summary says they were merged, not that they failed.
    for row in [&p.rows[2], &p.rows[3]] {
        assert!(!row.issues.is_empty(), "{row:?}");
    }
    let summary = p.summary();
    assert!(
        summary.contains("1 repeated order number (2 rows merged into the first row)"),
        "{summary}"
    );
    assert!(!summary.contains("not imported"), "{summary}");
}

#[test]
fn pe_is_the_price_basis_only_for_a_column_of_numbers() {
    let sheet =
        csv_sheet("Maker,Order no,PE,Price\nExample Maker,T-1,100,5\nExample Maker,T-2,1,6\n");
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(*target_of(&mapping, "PE"), Target::PricePer);
    // A protective-earth column of Yes/No or marks is not.
    let sheet =
        csv_sheet("Maker,Order no,PE,Price\nExample Maker,T-1,yes,5\nExample Maker,T-2,no,6\n");
    let mapping = Mapping::suggest(&sheet, 0);
    assert_ne!(*target_of(&mapping, "PE"), Target::PricePer);
}

#[test]
fn a_withdrawn_part_is_never_read_as_active() {
    // "nicht lieferbar" contains "lieferbar": the withdrawn words are tested first.
    let withdrawn = [
        "nicht lieferbar",
        "unlieferbar",
        "nicht verfügbar",
        "niet leverbaar",
        "niet meer leverbaar",
        "onleverbaar",
        "niet beschikbaar",
        "unavailable",
        "not available",
    ];
    let mut text = String::from("Maker,Order no,Status\n");
    for (i, w) in withdrawn.iter().enumerate() {
        text.push_str(&format!("Example Maker,W-{i},{w}\n"));
    }
    text.push_str(
        "Example Maker,A-1,lieferbar\nExample Maker,A-2,leverbaar\nExample Maker,A-3,available\n",
    );
    let sheet = csv_sheet(&text);
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(*target_of(&mapping, "Status"), Target::Lifecycle);
    let p = preview(&sheet, &mapping);
    for part in &p.parts {
        let want = if part.order_number.starts_with('W') {
            Lifecycle::Discontinued
        } else {
            Lifecycle::Active
        };
        assert_eq!(part.lifecycle, want, "{}", part.order_number);
    }
}

#[test]
fn lifecycle_words_are_whole_words_and_a_negation_is_never_active() {
    let cases: &[(&str, Lifecycle)] = &[
        ("active", Lifecycle::Active),
        ("Active (in production)", Lifecycle::Active),
        ("In Produktion", Lifecycle::Unknown),
        ("aktiv", Lifecycle::Active),
        ("actief", Lifecycle::Active),
        ("A", Lifecycle::Active),
        ("lieferbar", Lifecycle::Active),
        ("leverbaar", Lifecycle::Active),
        ("available", Lifecycle::Active),
        ("Serienprodukte", Lifecycle::Active),
        ("current", Lifecycle::Active),
        ("inactive", Lifecycle::Discontinued),
        ("Inactief", Lifecycle::Discontinued),
        ("inaktiv", Lifecycle::Discontinued),
        ("not in production", Lifecycle::Discontinued),
        ("no longer available", Lifecycle::Discontinued),
        ("no longer in production", Lifecycle::Discontinued),
        ("nicht lieferbar", Lifecycle::Discontinued),
        ("nicht mehr lieferbar", Lifecycle::Discontinued),
        ("niet meer leverbaar", Lifecycle::Discontinued),
        ("geen serienprodukt", Lifecycle::Discontinued),
        ("not current", Lifecycle::Discontinued),
        ("discontinued", Lifecycle::Discontinued),
        ("Abgekündigte Serie", Lifecycle::Discontinued),
        ("phase-out", Lifecycle::PhasingOut),
        ("Auslaufartikel", Lifecycle::PhasingOut),
        ("uitlopend model", Lifecycle::PhasingOut),
        ("end of life", Lifecycle::PhasingOut),
        ("uit productie", Lifecycle::PhasingOut),
        // A word that only contains an active word is not one.
        ("proactive", Lifecycle::Unknown),
        ("reactivated soon", Lifecycle::Unknown),
        ("unknown", Lifecycle::Unknown),
        ("", Lifecycle::Unknown),
    ];
    let mut text = String::from("Maker,Order no,Status\n");
    for (i, (status, _)) in cases.iter().enumerate() {
        text.push_str(&format!("Example Maker,L-{i:02},\"{status}\"\n"));
    }
    let sheet = csv_sheet(&text);
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    assert_eq!(p.parts.len(), cases.len());
    for (part, (status, want)) in p.parts.iter().zip(cases) {
        assert_eq!(part.lifecycle, *want, "status \"{status}\"");
    }
}

/// Prices as real lists write them. Whatever is not clearly an amount is left
/// unknown with a warning, never read as a different number.
#[test]
fn prices_in_every_spelling_are_read_exactly_or_refused() {
    let cases: [(&str, Option<(f64, &str)>); 17] = [
        ("12,50 €", Some((12.5, "EUR"))),
        ("€ 12.50", Some((12.5, "EUR"))),
        ("$1,234.56", Some((1234.56, "USD"))),
        ("1.234,56 EUR", Some((1234.56, "EUR"))),
        ("1 234,50", Some((1234.5, "EUR"))),
        ("1'234.50", Some((1234.5, "EUR"))),
        ("CHF 1'250.-", Some((1250.0, "CHF"))),
        ("1.234.567,89", Some((1234567.89, "EUR"))),
        // Not amounts: used to be read as 1.53, 1.0, 12.501, 12.0 and 12.5.
        ("1.5E3", None),
        ("1 2 3", None),
        ("12,50/100", None),
        ("ab12cd", None),
        ("12.5%", None),
        ("kr 100", None),
        ("12.5% EUR", None),
        ("ca. 5 EUR per piece", None),
        ("1 2345", None),
    ];
    let mut text = String::from("Manufacturer;Order number;Price\n");
    for (i, (raw, _)) in cases.iter().enumerate() {
        text.push_str(&format!("M;P{i};\"{raw}\"\n"));
    }
    let sheet = csv_sheet(&text);
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    for (i, (raw, want)) in cases.iter().enumerate() {
        let part = p
            .parts
            .iter()
            .find(|x| x.order_number == format!("P{i}"))
            .unwrap_or_else(|| panic!("row {raw} missing"));
        let got = part.price.as_ref().map(|p| (p.amount, p.currency.as_str()));
        assert_eq!(got, *want, "price `{raw}`");
    }
}

#[test]
fn one_row_with_stray_extra_cells_does_not_become_the_header() {
    // The report's file: a four-column header and one row of seven cells.
    let sheet = csv_sheet(
        "Manufacturer,Order number,Description,Price\nAcme,RG-1,short row\nAcme,RG-2,long row,5.00,extra,extra2,extra3\nAcme\n,,,\nAcme,RG-5,ok,1.00\n",
    );
    assert_eq!(guess_header_row(&sheet), 0);
    // The wide row last, or very wide: still the first line.
    let last = csv_sheet(
        "Manufacturer,Order number,Description,Price\nAcme,A-1,x,1.00\nAcme,A-2,y,2.00\nAcme,A-3,z,3.00,1,2,3\n",
    );
    assert_eq!(guess_header_row(&last), 0);
    let wide = csv_sheet(
        "Manufacturer,Order number,Description,Price\nAcme,A-1,x,1.00\nAcme,A-2,y,2.00,a,b,c,d,e,f\n",
    );
    assert_eq!(guess_header_row(&wide), 0);
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(*target_of(&mapping, "Order number"), Target::OrderNumber);
}

#[test]
fn a_title_line_is_still_skipped_when_a_row_has_extra_cells() {
    let sheet = csv_sheet(
        "Price list 2026 (example; not real)\nMaker;Order number;Description;Price\nAcme;A-1;x;1,00\nAcme;A-2;y;2,00;a;b;c;d\nAcme;A-3;z;3,00\n",
    );
    assert_eq!(guess_header_row(&sheet), 1);
}

#[test]
fn an_absurd_or_tiny_price_is_not_taken_silently() {
    let sheet = csv_sheet(
        "Maker,Order number,Price\nAcme,P-1,99999999999999\nAcme,P-2,\"0,001\"\nAcme,P-3,\"12,50\"\n",
    );
    let p = preview(&sheet, &Mapping::suggest(&sheet, 0));
    let text = p.render("parts.csv");
    let part = |o: &str| p.parts.iter().find(|x| x.order_number == o).unwrap();
    assert!(part("P-1").price.is_none(), "{text}");
    assert!(text.contains("too large to be a price"), "{text}");
    assert!(part("P-2").price.is_some());
    assert!(text.contains("unusually low"), "{text}");
    assert_eq!(part("P-3").price.as_ref().unwrap().amount, 12.5);
}

/// The header row of a Phoenix Contact product list export.
const PRODUCT_LIST: &str = "Item Number,GTIN,Type,Item Description,Quantity\n\
3209510,4046356329781,\"PT 2,5\",Feed-through terminal block,\n\
2904600,4046356985321,QUINT4-PS/1AC/24DC/5,Power supply,\n";

#[test]
fn a_product_list_with_item_description_gets_its_description() {
    let sheet = csv_sheet(PRODUCT_LIST);
    let mapping = Mapping::suggest(&sheet, 0);
    assert_eq!(*target_of(&mapping, "Item Number"), Target::OrderNumber);
    assert_eq!(*target_of(&mapping, "Type"), Target::TypeNumber);
    assert_eq!(
        *target_of(&mapping, "Item Description"),
        Target::Description
    );
}

#[test]
fn a_description_only_list_still_gives_the_coil_and_contact_data_its_text_states() {
    let sheet = csv_sheet(
        "Maker;Order number;Description\n\
Example Maker;DS-1;Spoel 24 V DC / 2 hulpcontacten 1 NO + 1 NC\n\
Example Maker;DS-2;Coil 230 V AC / Rated current 12 A\n\
Example Maker;DS-3;Contactor, 24 V\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    let p = preview(&sheet, &mapping);
    let one = &p.parts[0].data;
    assert_eq!(one["coil_voltage_v"], novo_core::Value::Float(24.0));
    assert_eq!(one["aux_contacts_no"], novo_core::Value::Int(1));
    assert_eq!(one["aux_contacts_nc"], novo_core::Value::Int(1));
    assert_eq!(
        p.parts[1].data["coil_voltage_v"],
        novo_core::Value::Float(230.0)
    );
    // A number without its label states nothing.
    assert!(!p.parts[2].data.contains_key("coil_voltage_v"));
}

#[test]
fn a_preview_built_with_loaded_aliases_gives_the_same_maker_names() {
    let sheet = csv_sheet("Hersteller;Artikelnummer\nSE;LC1D09\n");
    let mapping = Mapping::suggest(&sheet, 0);
    let aliases = MakerAliases::default();
    let with = build_preview_with(&sheet, &mapping, "p.csv", "d", &Catalog::new(), &aliases);
    let plain = build_preview(&sheet, &mapping, "p.csv", "d", &Catalog::new());
    assert_eq!(with.parts[0].manufacturer, aliases.display("SE"));
    assert_eq!(with.parts[0].manufacturer, plain.parts[0].manufacturer);
}

#[test]
fn a_column_named_after_a_pair_key_becomes_that_property_of_the_part() {
    // The Map reads these keys from the parts (Check > Protection > Map), so a
    // maker's selectivity or coordination table imported with the parts needs
    // no editing afterwards.
    let sheet = csv_sheet(
        "Maker,Order number,selectivity_pairs,backup_pairs,coordination_pairs\n\
         Example Maker,Q-1,\"NSX100=6; NG125=T\",NSX100=25,\n\
         Example Maker,K-1,,,3RV2021=2@50\n",
    );
    let mapping = Mapping::suggest(&sheet, 0);
    for key in ["selectivity_pairs", "backup_pairs", "coordination_pairs"] {
        assert_eq!(
            *target_of(&mapping, key),
            Target::Custom(key.to_owned()),
            "{key}"
        );
    }
    let p = preview(&sheet, &mapping);
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert_eq!(
        p.parts[0].data["selectivity_pairs"],
        novo_core::Value::Text("NSX100=6; NG125=T".into())
    );
    assert_eq!(
        p.parts[1].data["coordination_pairs"],
        novo_core::Value::Text("3RV2021=2@50".into())
    );
    assert!(!p.parts[1].data.contains_key("selectivity_pairs"));
}
