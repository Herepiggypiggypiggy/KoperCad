//! What the ALU-314 cost lessons say about their sample project and the windows they point at,
//! checked against what the engines give: the roller door's bill of materials (the article with
//! the highest quantity, the rows with a length, the rows with no maker), the plate sizing (less
//! free space needs less plate, the enclosure list has no price) and the Parts window (the starter
//! catalogue has no price, the Duplicates reason words, the supplier buttons). The lesson text is the
//! claim; these tests read it against the code. When the cost estimate lands and the lessons gain
//! price steps, add their claims here.

use novo_core::{Document, Project};
use novo_layout::sizing::{
    EnclosureCatalog, Installation, SizingDevice, SizingRequest, recommend, starter_sizes,
};
use novo_parts::Catalog;
use novo_parts::{Criterion, DuplicateReason, duplicate_groups, quality_report as report};

fn roller_door() -> Project {
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "roller-door")
        .expect("the roller door example is registered");
    let mut doc = Document::new(Project::default());
    (spec.build)(&mut doc).expect("the roller door builds");
    doc.project().clone()
}

/// The article rows of a report: every row of every section that starts with a position and a quantity.
fn article_rows(project: &Project, report_id: &str) -> Vec<Vec<String>> {
    novo_reports::generate_all(project)
        .into_iter()
        .find(|r| r.report == report_id)
        .expect("report")
        .sections
        .iter()
        .flat_map(|s| s.text_rows())
        .filter(|r| r.len() >= 8 && r[0].trim().parse::<u32>().is_ok())
        .collect()
}

#[test]
fn the_buying_list_lesson_quotes_the_roller_door_bill_of_materials() {
    let project = roller_door();
    let rows = article_rows(&project, "bom");
    assert!(!rows.is_empty(), "the bill of materials has article rows");
    let qty = |r: &Vec<String>| r[1].trim().parse::<u32>().unwrap_or(0);

    // "most": the terminal block has the highest quantity, ahead of contactors and breakers.
    let top = rows.iter().max_by_key(|r| qty(r)).unwrap();
    assert!(
        top[5].to_lowercase().contains("terminal block"),
        "the highest quantity is a terminal block, not {:?}",
        top
    );
    let of = |needle: &str| {
        rows.iter()
            .filter(|r| r[5].to_lowercase().contains(needle))
            .map(qty)
            .max()
            .unwrap_or(0)
    };
    assert!(of("terminal block") > of("contactor, s00"));
    assert!(of("terminal block") > of("motor protection circuit breaker"));

    // "cables": only the cable rows have a length, and the sensor cables are the longest row.
    let with_length: Vec<_> = rows.iter().filter(|r| !r[6].trim().is_empty()).collect();
    assert!(!with_length.is_empty());
    assert!(
        with_length.iter().all(|r| r[4].starts_with("CABLE-")),
        "a length is printed on cable rows only: {with_length:?}"
    );
    let length = |t: &str| -> f64 {
        rows.iter()
            .find(|r| r[4] == t)
            .unwrap_or_else(|| panic!("no row {t}"))[6]
            .trim()
            .parse()
            .unwrap()
    };
    assert!(
        length("CABLE-2X0.75") > length("CABLE-5G2.5"),
        "the three thin sensor cables are the longest row"
    );
    assert!(
        rows.iter()
            .filter(|r| r[4].starts_with("CABLE-"))
            .all(|r| !r[6].trim().is_empty()),
        "every cable row has a length"
    );

    // "generic": rows whose maker is Generic exist besides the cables (the drive, the switch).
    assert!(
        rows.iter()
            .any(|r| r[2] == "Generic" && !r[4].starts_with("CABLE-")),
        "planning articles that are not cables"
    );

    // "no-price": no row has a price column.
    let report = novo_reports::generate_all(&project)
        .into_iter()
        .find(|r| r.report == "bom")
        .unwrap();
    let heads: Vec<String> = report
        .sections
        .iter()
        .flat_map(|s| s.text_rows())
        .next()
        .unwrap_or_default();
    assert!(
        heads.iter().all(|h| !h.to_lowercase().contains("price")),
        "{heads:?}"
    );
    assert!(
        novo_reports::generate_all(&project)
            .iter()
            .any(|r| r.report == "cutlist"),
        "the cut list report exists"
    );
}

fn device(width: f64, height: f64) -> SizingDevice {
    SizingDevice {
        width,
        height,
        depth: 60.0,
        power_loss: 5.0,
        load_factor: 1.0,
        clearance: None,
        guessed: false,
    }
}

#[test]
fn the_enclosure_lesson_quotes_the_plate_sizing() {
    let devices: Vec<_> = (0..12).map(|_| device(45.0, 90.0)).collect();
    let request = |free: f64| SizingRequest {
        free_space: free,
        ..SizingRequest::default()
    };
    let catalog = EnclosureCatalog {
        items: starter_sizes(),
    };
    let at_20 = recommend(&devices, &catalog, &request(0.2));
    let at_10 = recommend(&devices, &catalog, &request(0.1));
    assert!(
        at_10.required_plate_area < at_20.required_plate_area,
        "less free space needs less plate: {} against {}",
        at_10.required_plate_area,
        at_20.required_plate_area
    );
    // The lesson starts the field at 20 percent.
    assert!((SizingRequest::default().free_space - 0.2).abs() < 1e-9);
    // The enclosure list holds sizes, material and IP class, and no price.
    let one = format!("{:?}", starter_sizes()[0]).to_lowercase();
    assert!(!one.contains("price") && !one.contains("cost"), "{one}");
    assert!(one.contains("plate_width") && one.contains("ip") && one.contains("material"));
    let _ = Installation::default;
}

#[test]
fn the_part_lesson_quotes_the_parts_window() {
    let catalog = Catalog::starter();
    let quality = report(&catalog);
    assert!(!quality.is_empty());
    assert_eq!(
        quality.count_gaps(Criterion::Price),
        quality.len(),
        "the starter catalogue has no price, so the Price chip counts every part"
    );
    let groups = duplicate_groups(&catalog);
    assert!(
        groups
            .iter()
            .any(|g| g.reason == DuplicateReason::SameTypeNumber),
        "the starter catalogue has a same-type-number group"
    );
    assert_eq!(
        DuplicateReason::SameTypeNumber.label(),
        "Same type number, different order numbers"
    );
    // The buttons and words the lesson names exist in the window.
    let window = include_str!("../parts/mod.rs");
    for word in ["Get parts from supplier", "Import table"] {
        assert!(window.contains(word), "no {word:?} in the Parts window");
    }
    let tabs = include_str!("../parts/quality.rs");
    for word in ["\"Quality\"", "\"Duplicates\"", "Gaps:"] {
        assert!(tabs.contains(word), "no {word} in the Parts window tabs");
    }
    let table = include_str!("../parts/table.rs");
    assert!(table.contains("Prices are list prices as in the file"));
}
