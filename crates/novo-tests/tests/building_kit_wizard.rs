//! The board wizard of the Building kit (`addons/building-kit/pack/data/wizards`, kind `wizard`,
//! and the template cards that open it): the add-on reader accepts them against the generators
//! this program offers, every parameter of the generator is asked, and a new room row is a
//! circuit the planner can draw.

use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::{GENERATORS, generator};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Wizard, new_row};
use serde_json::json;

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/building-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

fn wizard(file: &str) -> Wizard {
    Wizard::parse(&kit(file), GENERATORS).unwrap()
}

#[test]
fn the_board_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = wizard("wizards/configure-board.wizard.toml");
    assert_eq!(w.generator, "generate.board_from_room_list");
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
fn the_check_wizard_is_accepted() {
    let w = wizard("wizards/check-board.wizard.toml");
    assert_eq!(w.generator, "generate.board_check");
}

#[test]
fn the_template_cards_open_their_wizards() {
    let t = Template::parse(&kit("templates/board.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-board"));
    let t = Template::parse(&kit("templates/board-check.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-board"));
}

#[test]
fn every_kind_the_wizard_offers_is_a_kind_the_planner_knows() {
    let w = wizard("wizards/configure-board.wizard.toml");
    let table = w.fields.iter().find(|f| f.param == "rooms").unwrap();
    let kind = table.columns.iter().find(|c| c.id == "kind").unwrap();
    let offered: Vec<String> = kind.options.iter().map(|o| o.value.clone()).collect();
    let known = novo_examples::board::kinds();
    for o in &offered {
        assert!(known.contains(&o.as_str()), "the planner has no kind {o}");
    }
    for k in known {
        assert!(offered.iter().any(|o| o == k), "the wizard hides kind {k}");
    }
}

#[test]
fn a_new_room_row_is_a_circuit_the_planner_can_draw() {
    let w = wizard("wizards/configure-board.wizard.toml");
    let table = w.fields.iter().find(|f| f.param == "rooms").unwrap();
    let row = new_row(&table.columns);
    assert_eq!(row["kind"], json!("sockets"));
    assert_eq!(row["power_w"].as_f64(), Some(2300.0));
    assert_eq!(row["count"], json!(1));
    assert_eq!(row["spare"], json!(false));
}

#[test]
fn the_wizard_refuses_an_empty_list_and_takes_a_row() {
    let w = wizard("wizards/configure-board.wizard.toml");
    let mut answers = w.defaults(GENERATORS);
    assert!(w.params(&answers, GENERATORS).is_err(), "needs one row");
    let table = w.fields.iter().find(|f| f.param == "rooms").unwrap();
    let mut row = new_row(&table.columns);
    row["name"] = json!("Living room");
    answers.insert("rooms".into(), json!([row]));
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["rooms"][0]["name"], json!("Living room"));
    assert_eq!(params["phases"], json!("1"));
}
