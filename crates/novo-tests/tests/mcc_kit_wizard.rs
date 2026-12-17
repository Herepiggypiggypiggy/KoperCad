//! The lineup configurator of the MCC kit (`addons/mcc-kit/pack/data/wizards`, kind `wizard`, and
//! the template card that opens it): the add-on reader accepts both against the generators this
//! program offers, the feeder table's columns are the ones the generator reads, and the first
//! row of a new table is a feeder the planning catalogue can draw.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::{GENERATORS, generator};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Wizard, new_row};
use serde_json::json;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/mcc-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

fn wizard() -> Wizard {
    Wizard::parse(&kit("wizards/configure-mcc-lineup.wizard.toml"), GENERATORS).unwrap()
}

#[test]
fn the_lineup_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = wizard();
    assert_eq!(w.generator, "generate.mcc_lineup");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
}

#[test]
fn the_template_card_opens_the_wizard() {
    let t = Template::parse(&kit("templates/mcc-lineup.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-mcc-lineup"));
}

#[test]
fn a_new_feeder_row_is_a_feeder_the_catalogue_can_draw() {
    let w = wizard();
    let table = w.fields.iter().find(|f| f.param == "feeders").unwrap();
    let row = new_row(&table.columns);
    assert_eq!(row["count"], json!(1));
    assert_eq!(row["power_kw"], json!(2.2));
    assert_eq!(row["starter"], json!("dol"));
    assert_eq!(row["control"], json!("local"));
    assert_eq!(row["heater"], json!(false));
    assert_eq!(row["spare"], json!(false));
}

#[test]
fn the_wizard_refuses_a_table_with_no_rows_and_takes_one_with_a_row() {
    let w = wizard();
    let mut answers = w.defaults(GENERATORS);
    assert!(w.params(&answers, GENERATORS).is_err(), "needs one row");
    let table = w.fields.iter().find(|f| f.param == "feeders").unwrap();
    let mut row = new_row(&table.columns);
    row["name"] = json!("Conveyor");
    answers.insert("feeders".into(), json!([row]));
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["feeders"][0]["name"], json!("Conveyor"));
}

#[test]
fn a_whole_number_column_refuses_a_fraction_when_pasted() {
    use novo_addons::kit_content::wizard::{Wizard, parse_rows};
    let text =
        include_str!("../../../addons/mcc-kit/pack/data/wizards/configure-mcc-lineup.wizard.toml");
    let wiz = Wizard::parse(text, novo_addons::kit_content::generators::GENERATORS).unwrap();
    let f = wiz.fields.iter().find(|f| f.id == "feeders").unwrap();
    let ok = parse_rows(&f.columns, "Pump;2;2.2;dol;local;15;no;no;").unwrap();
    assert_eq!(ok.len(), 1);
    let err = parse_rows(&f.columns, "Pump;2.5;2.2;dol;local;15;no;no;").unwrap_err();
    assert!(
        err.contains("Count") && err.contains("whole number"),
        "{err}"
    );
}
