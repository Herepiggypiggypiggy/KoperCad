//! The I/O wizard of the PLC kit (`addons/plc-kit/pack/data/wizards`, kind `wizard`, and the
//! template card that opens it): the add-on reader accepts both against the generators this
//! program offers, every generator parameter is asked, and the answers the wizard collects by
//! default draw a station.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::{GENERATORS, generator};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Wizard, new_row, parse_rows};
use serde_json::json;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

fn wizard() -> Wizard {
    Wizard::parse(
        &kit("wizards/configure-plc-station.wizard.toml"),
        GENERATORS,
    )
    .unwrap()
}

#[test]
fn the_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = wizard();
    assert_eq!(w.generator, "generate.plc_station");
    for p in generator(&w.generator).unwrap().params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
}

#[test]
fn the_template_card_opens_the_wizard() {
    let t = Template::parse(&kit("templates/plc-station.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-plc-station"));
}

#[test]
fn every_kind_the_table_offers_is_one_the_generator_draws() {
    let w = wizard();
    let table = w.fields.iter().find(|f| f.param == "signals").unwrap();
    let kinds = table.columns.iter().find(|c| c.id == "kind").unwrap();
    for o in &kinds.options {
        assert!(
            novo_examples::lineup::SignalKind::from_word(&o.value).is_some(),
            "{} is not a signal kind",
            o.value
        );
    }
}

#[test]
fn the_default_answers_with_one_row_make_a_station() {
    let w = wizard();
    let mut answers = w.defaults(GENERATORS);
    assert!(w.params(&answers, GENERATORS).is_err(), "needs one row");
    let table = w.fields.iter().find(|f| f.param == "signals").unwrap();
    let mut row = new_row(&table.columns);
    row["name"] = json!("Limit switch");
    row["count"] = json!(12);
    answers.insert("signals".into(), json!([row]));
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["signals"][0]["kind"], json!("di_no"));
    assert_eq!(params["di_per_card"], json!("16"));
}

#[test]
fn the_power_check_wizard_and_card_are_accepted() {
    let w = Wizard::parse(&kit("wizards/check-plc-power.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.plc_power_check");
    let t = Template::parse(&kit("templates/plc-power-check.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-plc-power"));
}

#[test]
fn a_pasted_sheet_may_leave_out_the_remote_node_column() {
    let w = wizard();
    let table = w.fields.iter().find(|f| f.param == "signals").unwrap();
    let rows = parse_rows(&table.columns, "Limit;di_no;10\nValve;dq_valve;4;Infeed").unwrap();
    assert_eq!(rows[0]["node"], json!(""));
    assert_eq!(rows[1]["node"], json!("Infeed"));
    assert!(parse_rows(&table.columns, "Limit;di_no").is_err());
}

#[test]
fn the_bus_check_wizard_and_card_are_accepted() {
    let w = Wizard::parse(&kit("wizards/check-plc-bus.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.plc_bus_check");
    for p in generator(&w.generator).unwrap().params {
        assert!(w.fields.iter().any(|f| f.param == p.name), "{}", p.name);
    }
    let t = Template::parse(&kit("templates/plc-bus-check.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-plc-bus"));
    // every bus and rate the form offers is one the planner knows
    for f in &w.fields {
        if f.param == "bus" {
            for o in &f.options {
                assert!(novo_examples::lineup::BusKind::from_word(&o.value).is_some());
            }
        }
    }
}
