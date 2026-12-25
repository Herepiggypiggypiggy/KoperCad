//! The line configurator of the Conveyor kit (`addons/conveyor-kit/pack/data/wizards`, kind
//! `wizard`, and the template card that opens it): the add-on reader accepts both against the
//! generators this program offers, the belt table's columns are the ones the generator reads, and
//! pasted rows become belts the generator can size and draw.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::{GENERATORS, generator};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Wizard, new_row, parse_rows};
use serde_json::json;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/conveyor-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

fn wizard() -> Wizard {
    Wizard::parse(
        &kit("wizards/configure-conveyor-line.wizard.toml"),
        GENERATORS,
    )
    .unwrap()
}

#[test]
fn the_line_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = wizard();
    assert_eq!(w.generator, "generate.conveyor_line");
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
    let t = Template::parse(&kit("templates/conveyor-line.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-conveyor-line"));
}

#[test]
fn a_new_belt_row_is_a_belt_the_sizing_can_draw() {
    let w = wizard();
    let table = w.fields.iter().find(|f| f.param == "belts").unwrap();
    let row = new_row(&table.columns);
    assert_eq!(row["support"], json!("rollers"));
    assert_eq!(row["drive"], json!("auto"));
    assert_eq!(
        row["motor_kw"].as_f64(),
        Some(0.0),
        "0 lets the sizing choose"
    );
    assert_eq!(row["sensor"], json!(true));
    assert_eq!(row["speed_m_s"].as_f64(), Some(0.5));
}

#[test]
fn the_wizard_refuses_a_table_with_no_rows_and_takes_pasted_belts() {
    let w = wizard();
    let mut answers = w.defaults(GENERATORS);
    assert!(w.params(&answers, GENERATORS).is_err(), "needs one belt");
    let table = w.fields.iter().find(|f| f.param == "belts").unwrap();
    let rows = parse_rows(
        &table.columns,
        "Infeed;8;500;0.5;15;0;rollers;auto;0;yes;12\nIncline;12;600;0.8;30;10;rollers;drive;0;yes;15",
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1]["incline_deg"].as_f64(), Some(10.0));
    assert_eq!(rows[1]["drive"], json!("drive"));
    answers.insert("belts".into(), json!(rows));
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["belts"][0]["name"], json!("Infeed"));
    assert_eq!(params["start_delay_s"].as_f64(), Some(3.0));
}

#[test]
fn the_conveyor_safety_set_is_accepted_and_every_function_has_words_and_three_blocks() {
    let set = novo_checks::safety_set::parse(
        &kit("safety/conveyor.safety-set.toml"),
        "conveyor-kit",
        "Conveyor kit",
    )
    .unwrap();
    assert_eq!(set.id, "conveyor");
    assert_eq!(set.functions.len(), 6);
    for f in &set.functions {
        assert!(
            f.requirement.len() > 20,
            "{} has no requirement",
            f.function.name
        );
        assert_eq!(f.function.blocks.len(), 3, "{}", f.function.name);
    }
    for name in [
        "Emergency stop",
        "Pull-cord stop along the belt",
        "No restart after a stop",
    ] {
        assert!(set.functions.iter().any(|f| f.function.name == name));
    }
}

#[test]
fn the_plan_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/plan-conveyor-line.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.conveyor_plan");
    let spec = generator(&w.generator).unwrap();
    assert!(!spec.opens_project && !spec.into_site);
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
}

#[test]
fn the_zone_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/plan-conveyor-zones.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.conveyor_zones");
    let spec = generator(&w.generator).unwrap();
    assert!(!spec.opens_project && !spec.into_site);
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(&kit("templates/conveyor-zones.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("plan-conveyor-zones"));
}

#[test]
fn the_cell_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/plan-packaging-cell.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.packaging_cell");
    let spec = generator(&w.generator).unwrap();
    assert!(!spec.opens_project && !spec.into_site);
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(&kit("templates/packaging-cell.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("plan-packaging-cell"));
}
