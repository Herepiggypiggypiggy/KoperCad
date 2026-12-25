//! The PLC kit's fieldbus topology wizard and card are accepted by the add-on reader, and a
//! pasted table becomes the two lines the topology model reads.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Wizard, parse_rows};
use novo_examples::lineup::Topology;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_wizard_and_its_card_are_accepted() {
    let w = Wizard::parse(
        &kit("wizards/configure-plc-topology.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(w.generator, "generate.plc_topology");
    let t = Template::parse(&kit("templates/plc-topology.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-plc-topology"));
}

#[test]
fn a_pasted_table_becomes_two_lines() {
    let w = Wizard::parse(
        &kit("wizards/configure-plc-topology.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    let table = &w.fields[0];
    let rows = parse_rows(
        &table.columns,
        "Line 1;profinet;19.2;Press;12;8;4\nMeters;modbus_rtu;19.2;Meter;700;4;0\n",
    )
    .unwrap();
    let topology = Topology::from_rows(&rows).unwrap();
    assert_eq!(topology.lines.len(), 2);
    assert!(topology.lines[1].plan().is_ok());
}
