//! Every wizard and card of the PLC kit is accepted by the add-on reader: one that is not is
//! silently missing from the app.

use std::path::Path;

use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::Wizard;

fn each(dir: &str, mut check: impl FnMut(&str, &str)) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(dir);
    let mut seen = 0;
    for entry in std::fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            check(&name, &std::fs::read_to_string(&path).unwrap());
            seen += 1;
        }
    }
    assert!(seen > 0, "no {dir}");
}

#[test]
fn every_wizard_and_card_is_accepted() {
    each("wizards", |name, text| {
        if let Err(e) = Wizard::parse(text, GENERATORS) {
            panic!("{name}: {e}");
        }
    });
    each("templates", |name, text| {
        if let Err(e) = Template::parse(text, GENERATORS) {
            panic!("{name}: {e}");
        }
    });
}
