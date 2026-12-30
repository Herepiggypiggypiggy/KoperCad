//! The I/O check sheet of a generated station lists every signal once, with a test, and counts
//! the spare channels of every card.

use novo_core::{Document, Project};
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind};
use novo_reports::io_check::io_check_sheet;

#[test]
fn every_signal_is_on_the_sheet_and_the_spares_add_up() {
    let group = |name: &str, kind, count| SignalGroup {
        name: name.into(),
        kind,
        count,
        node: String::new(),
        link: None,
    };
    let station = PlcStation {
        groups: vec![
            group("Start", SignalKind::DiNo, 6),
            group("Lamp", SignalKind::DqLamp, 3),
            group("Level", SignalKind::AiTransmitter, 1),
        ],
        ..PlcStation::default()
    };
    let spec = station.build_spec().unwrap();
    let mut doc = Document::new(Project::new("check"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let sheet = io_check_sheet(doc.project()).unwrap();
    let tested: usize = sheet
        .sections
        .iter()
        .filter(|s| s.key != "spares")
        .map(|s| s.rows.len())
        .sum();
    assert_eq!(tested, 10);
    let spares = sheet.section("spares").unwrap();
    assert_eq!(spares.rows.len(), 3, "one row per card");
}

#[test]
fn a_project_without_a_plc_has_no_sheet() {
    assert!(io_check_sheet(&Project::new("empty")).is_none());
}

#[test]
fn the_wizard_is_accepted() {
    use novo_addons::kit_content::generators::GENERATORS;
    let read = |file: &str| {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../addons/plc-kit/pack/data")
                .join(file),
        )
        .unwrap()
    };
    novo_addons::kit_content::wizard::Wizard::parse(
        &read("wizards/plc-io-check-sheet.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    novo_addons::kit_content::template::Template::parse(
        &read("templates/plc-io-check-sheet.template.toml"),
        GENERATORS,
    )
    .unwrap();
}
