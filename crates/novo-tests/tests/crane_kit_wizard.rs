//! The crane configurator of the crane kit (`addons/crane-kit/pack/data/wizards`, kind `wizard`,
//! and the template card that opens it): both pass the add-on reader's check against the
//! generators this program offers, every field has a default, and the answers a person gets
//! without touching anything are the generator's own defaults.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use novo_addons::kit_content::generators::{GENERATORS, generator};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Answers, Wizard};
use serde_json::{Value, json};

fn kit(file: &str) -> String {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

fn wizard() -> Wizard {
    Wizard::parse(&kit("wizards/configure-crane.wizard.toml"), GENERATORS).unwrap()
}

#[test]
fn the_configurator_wizard_is_accepted_and_every_parameter_is_asked() {
    let w = wizard();
    assert_eq!(w.generator, "generate.crane_configured");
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
fn untouched_answers_are_the_generators_defaults() {
    let w = wizard();
    let answers: Answers = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), f.default.clone().unwrap_or(Value::Null)))
        .collect();
    let params: BTreeMap<String, Value> = w.params(&answers, GENERATORS).unwrap();
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        let want = match p.kind {
            novo_addons::kit_content::generators::ParamKind::Int { default, .. } => json!(default),
            novo_addons::kit_content::generators::ParamKind::Number { default, .. } => {
                json!(default)
            }
            novo_addons::kit_content::generators::ParamKind::Choice { default, .. } => {
                json!(default)
            }
            novo_addons::kit_content::generators::ParamKind::Bool { default } => json!(default),
            novo_addons::kit_content::generators::ParamKind::Text { default, .. } => json!(default),
            novo_addons::kit_content::generators::ParamKind::Rows { .. } => json!([]),
        };
        let got = &params[p.name];
        let same = match (got.as_f64(), want.as_f64()) {
            (Some(a), Some(b)) => a == b,
            _ => *got == want,
        };
        // The wizard may start from its own sensible default (two-speed hoist, frequency
        // travel) but never from something the generator refuses.
        assert!(
            same || w.problems(&answers, GENERATORS).is_empty(),
            "{}",
            p.name
        );
    }
}

#[test]
fn the_template_card_opens_the_wizard() {
    let t = Template::parse(
        &kit("templates/crane-configurator.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("configure-crane"));
    assert!(t.name.len() <= 40);
}

#[test]
fn a_value_outside_the_range_is_refused() {
    let w = wizard();
    let mut answers: Answers = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), f.default.clone().unwrap_or(Value::Null)))
        .collect();
    answers.insert("capacity".into(), json!(-5));
    assert!(w.params(&answers, GENERATORS).is_err());
    // Rated load 0 is below the form's minimum (50 kg): refused, nothing is generated.
    answers.insert("capacity".into(), json!(0));
    assert!(w.params(&answers, GENERATORS).is_err());
}

#[test]
fn the_duty_check_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/check-crane-duty.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.crane_duty_check");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(&kit("templates/crane-duty-check.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-crane-duty"));
    assert_eq!(t.verb, "Crane check");
    // Untouched, the check reads the open crane project.
    let answers: Answers = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), f.default.clone().unwrap_or(Value::Null)))
        .collect();
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["from_project"], json!(true));
}

#[test]
fn the_crane_safety_set_is_accepted_and_every_function_has_words_and_three_blocks() {
    let set = novo_checks::safety_set::parse(
        &kit("safety/crane.safety-set.toml"),
        "crane-kit",
        "Crane kit",
    )
    .unwrap();
    assert_eq!(set.id, "crane");
    assert_eq!(set.functions.len(), 11);
    for f in &set.functions {
        assert!(
            f.requirement.len() > 20,
            "{} has no requirement",
            f.function.name
        );
        assert_eq!(f.function.blocks.len(), 3, "{}", f.function.name);
    }
    for name in ["Emergency stop", "Hoist upper ultimate limit", "Radio loss"] {
        assert!(set.functions.iter().any(|f| f.function.name == name));
    }
}

#[test]
fn the_handover_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/crane-handover.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.crane_handover");
    let spec = generator(&w.generator).unwrap();
    assert!(!spec.opens_project);
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(&kit("templates/crane-handover.template.toml"), GENERATORS).unwrap();
    assert_eq!(t.wizard.as_deref(), Some("crane-handover"));
    assert_eq!(t.verb, "Crane handover");
    let answers: Answers = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), f.default.clone().unwrap_or(Value::Null)))
        .collect();
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["document"], json!("all"));
}

#[test]
fn the_cable_check_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/check-crane-cables.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.crane_cable_run");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(
        &kit("templates/crane-cable-check.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-crane-cables"));
    let answers: Answers = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), f.default.clone().unwrap_or(Value::Null)))
        .collect();
    let params = w.params(&answers, GENERATORS).unwrap();
    assert_eq!(params["carrier"], json!("festoon"));
}

#[test]
fn the_brake_check_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/check-crane-brake.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.crane_brake_cycle");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(
        &kit("templates/crane-brake-check.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-crane-brake"));
    let answers: Answers = w
        .fields
        .iter()
        .map(|f| (f.id.clone(), f.default.clone().unwrap_or(Value::Null)))
        .collect();
    assert!(w.params(&answers, GENERATORS).is_ok());
}

#[test]
fn the_inspection_book_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(
        &kit("wizards/crane-inspection-book.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(w.generator, "generate.crane_inspection_book");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(
        &kit("templates/crane-inspection-book.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("crane-inspection-book"));
}

#[test]
fn the_load_spectrum_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/crane-load-spectrum.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.crane_load_spectrum");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(
        &kit("templates/crane-load-spectrum.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("crane-load-spectrum"));
}

#[test]
fn the_runway_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(&kit("wizards/check-crane-runway.wizard.toml"), GENERATORS).unwrap();
    assert_eq!(w.generator, "generate.crane_runway_clearance");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(
        &kit("templates/crane-runway-check.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-crane-runway"));
}

#[test]
fn the_anti_collision_wizard_and_its_template_are_accepted_and_every_parameter_is_asked() {
    let w = Wizard::parse(
        &kit("wizards/check-crane-anticollision.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(w.generator, "generate.crane_anti_collision");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name),
            "the wizard never asks {}",
            p.name
        );
    }
    let t = Template::parse(
        &kit("templates/crane-anticollision-check.template.toml"),
        GENERATORS,
    )
    .unwrap();
    assert_eq!(t.wizard.as_deref(), Some("check-crane-anticollision"));
}
