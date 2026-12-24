//! The analog loop wizard of the PLC kit: the add-on reader accepts it and its card against the
//! generator, every parameter is asked, and the default answers with one row draw a loop.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::{GENERATORS, generator};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Wizard, new_row};
use novo_examples::analog::{AnalogCard, Isolator, LoopSpec};
use serde_json::json;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

fn wizard() -> Wizard {
    Wizard::parse(
        &kit("wizards/configure-analog-loops.wizard.toml"),
        GENERATORS,
    )
    .unwrap()
}

#[test]
fn every_parameter_is_asked_and_the_card_opens_the_wizard() {
    let w = wizard();
    for p in generator(&w.generator).unwrap().params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(&kit("templates/plc-analog-loops.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-analog-loops"));
}

#[test]
fn every_choice_is_one_the_generator_understands() {
    let w = wizard();
    let field = |p: &str| w.fields.iter().find(|f| f.param == p).unwrap();
    for o in &field("card").options {
        assert!(AnalogCard::from_word(&o.value).is_some(), "{}", o.value);
    }
    for o in &field("isolator").options {
        assert!(Isolator::from_word(&o.value).is_some(), "{}", o.value);
    }
    let cols = &field("loops").columns;
    let col = |id: &str| cols.iter().find(|c| c.id == id).unwrap();
    for s in &col("signal").options {
        for n in &col("wiring").options {
            assert!(LoopSpec::words(&s.value, &n.value).is_some());
        }
    }
}

#[test]
fn the_default_answers_with_one_row_are_accepted() {
    let w = wizard();
    let mut answers = w.defaults(GENERATORS);
    let table = w.fields.iter().find(|f| f.param == "loops").unwrap();
    let mut row = new_row(&table.columns);
    row["name"] = json!("Tank level");
    answers.insert("loops".into(), json!([row]));
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["loops"][0]["signal"], json!("ma"));
    assert_eq!(params["card"], json!("generic"));
}
