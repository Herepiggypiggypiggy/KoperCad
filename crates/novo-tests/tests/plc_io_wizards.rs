//! The PLC kit's I/O list wizard and card are accepted by the add-on reader.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::Wizard;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_wizard_and_its_card_are_accepted() {
    let id = "plc-io-import";
    let w = Wizard::parse(&kit(&format!("wizards/{id}.wizard.toml")), GENERATORS).unwrap();
    assert_eq!(w.id, id);
    let t = Template::parse(&kit(&format!("templates/{id}.template.toml")), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some(id));
}
