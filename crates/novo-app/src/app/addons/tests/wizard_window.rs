//! The stepped wizard window: the state it keeps (pages, Next and Back, the review, Create, a
//! dependent choice that is reset), the catalogue provider for `pick` fields, and the window
//! drawn on every page.

use eframe::egui;
use novo_addons::kit_content::flow::Place;
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::{OptionDecl, PickProvider, Wizard};
use novo_core::Value as Prop;
use novo_parts::CatalogPart;
use serde_json::json;

use crate::app::addons::wizard_window::{CataloguePicks, ESTIMATES_KEY, Lookup, WizardWindow};
use crate::app::gate1_tests::Drive;

const STEPPED: &str = r#"
format = 2
[wizard]
id = "stepped"
title = "Stepped test wizard"
generator = "generate.crane_project"
submit = "Create it"

[[step]]
id = "hoists"
title = "Hoists"
help = "How many hoist units there are."

[[step]]
id = "drives"
title = "Drives"

[[step]]
id = "travel"
title = "Travel"
visible_if = { field = "units", at_least = 2 }

[[field]]
id = "units"
label = "Hoist units"
kind = "number"
param = "hoist_units"
in_step = "hoists"
min = 1
max = 4
default = 1

[[field]]
id = "hoist"
label = "Hoist drive"
kind = "choice"
param = "hoist_drive"
in_step = "drives"
section = "Hoist"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]

[[field]]
id = "travel"
label = "Travel drive"
kind = "choice"
param = "travel_drive"
in_step = "travel"
default = "frequency"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]
"#;

fn window() -> WizardWindow {
    let w = Wizard::parse(STEPPED, GENERATORS).unwrap();
    WizardWindow::new(
        "Test kit".into(),
        "Crane".into(),
        w,
        Vec::new(),
        Vec::new(),
        &Default::default(),
    )
}

fn part(order: &str, function: &str, kw: f64, family: &str) -> CatalogPart {
    let mut p = CatalogPart {
        manufacturer: "Maker".into(),
        order_number: order.into(),
        description: format!("Part {order}"),
        function: function.into(),
        ..CatalogPart::default()
    };
    p.data.insert("rated_power_kw".into(), Prop::Float(kw));
    p.data.insert("family".into(), Prop::Text(family.into()));
    p
}

#[test]
fn the_window_starts_on_the_first_page_and_walks_to_the_review() {
    let mut w = window();
    assert_eq!(w.place(), Place::Page(0));
    assert_eq!(w.pages().len(), 2, "the travel page needs two units");
    w.next();
    assert_eq!(w.place(), Place::Page(1));
    w.next();
    assert_eq!(w.place(), Place::Review);
    assert!(!w.tried);
    w.back();
    assert_eq!(w.place(), Place::Page(1));
}

#[test]
fn next_with_a_bad_answer_stays_and_marks_the_page() {
    let mut w = window();
    w.set_answer("units", json!(9));
    w.next();
    assert_eq!(w.place(), Place::Page(0));
    assert!(w.tried);
    let page = &w.pages()[0];
    assert_eq!(w.page_problems(page).len(), 1);
    w.set_answer("units", json!(2));
    w.next();
    assert!(!w.tried);
    assert_eq!(w.place(), Place::Page(1));
}

#[test]
fn create_gives_the_parameters_only_from_the_review() {
    let mut w = window();
    w.set_answer("units", json!(2));
    assert!(w.create().is_none(), "from a page it only shows the review");
    assert_eq!(w.place(), Place::Review);
    let p = w.create().expect("on the review with nothing wrong");
    assert_eq!(p["hoist_units"], json!(2));
    assert_eq!(p["travel_drive"], json!("frequency"));
}

#[test]
fn a_late_problem_sends_the_person_to_its_page() {
    let mut w = window();
    w.next();
    w.next();
    assert_eq!(w.place(), Place::Review);
    w.answers.insert("hoist".into(), json!("rubbish"));
    assert!(w.create().is_none());
    assert!(w.tried);
    assert_eq!(w.place(), Place::Page(1));
}

#[test]
fn the_review_page_can_be_left_for_an_earlier_page() {
    let mut w = window();
    w.next();
    w.next();
    w.goto(0);
    assert_eq!(w.place(), Place::Page(0));
    w.goto(1);
    assert_eq!(w.place(), Place::Page(1));
}

#[test]
fn the_catalogue_offers_parts_of_a_kind_narrowed_by_an_attribute_and_sorted_by_power() {
    let parts = vec![
        part("m-3", "motor", 3.0, "x"),
        part("m-1", "motor", 1.0, "x"),
        part("m-2", "motor", 2.0, "y"),
        part("c-1", "contactor", 5.0, "x"),
    ];
    let picks = CataloguePicks(Lookup {
        parts: &parts,
        profiles: &[],
    });
    let values = |f: serde_json::Value| -> Vec<String> {
        let filters = f.as_object().unwrap().clone().into_iter().collect();
        picks
            .pick("motor", &filters)
            .unwrap()
            .into_iter()
            .map(|o: OptionDecl| o.value)
            .collect()
    };
    assert_eq!(values(json!({})), ["Maker:m-1", "Maker:m-2", "Maker:m-3"]);
    assert_eq!(values(json!({ "family": "x" })), ["Maker:m-1", "Maker:m-3"]);
    assert_eq!(
        values(json!({ "family": null })).len(),
        3,
        "an unanswered filter is skipped"
    );
    assert!(
        values(json!({ "family": "z" })).is_empty(),
        "known kind, nothing fits"
    );
    assert!(
        picks.pick("gearbox", &Default::default()).is_none(),
        "unknown kind"
    );
}

#[test]
fn a_dependent_choice_is_reset_with_a_note_when_the_choice_it_depends_on_changes() {
    const DEPENDENT: &str = r#"
format = 2
[wizard]
id = "dep"
title = "Dependent"
generator = "generate.crane_project"

[[step]]
id = "one"
title = "One"

[[field]]
id = "hoist"
label = "Hoist drive"
kind = "choice"
param = "hoist_drive"
in_step = "one"
options = [{ value = "two_speed", label = "Two-speed" }, { value = "frequency", label = "Frequency drive" }]

[[field]]
id = "travel"
label = "Travel drive"
kind = "choice"
param = "travel_drive"
in_step = "one"
options = [
  { value = "two_speed", label = "Two-speed", when = { field = "hoist", equals = "two_speed" } },
  { value = "frequency", label = "Frequency drive" },
]
"#;
    let w = Wizard::parse(DEPENDENT, GENERATORS).unwrap();
    let mut win = WizardWindow::new(
        "Kit".into(),
        "T".into(),
        w,
        Vec::new(),
        Vec::new(),
        &Default::default(),
    );
    win.set_answer("travel", json!("two_speed"));
    assert!(win.notes.is_empty());
    win.set_answer("hoist", json!("frequency"));
    assert_eq!(win.answers["travel"], json!("frequency"));
    assert_eq!(
        win.notes,
        ["Travel drive was changed because an earlier answer changed"]
    );
    win.set_answer("travel", json!("frequency"));
    assert!(win.notes.is_empty(), "the next edit clears the note");
}

#[test]
fn every_page_and_the_review_are_drawn() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    d.app.wb.addons.wizard = Some(window());
    d.frame();
    d.frame();
    let shown = |d: &Drive| {
        d.ctx
            .memory(|m| m.area_rect(egui::Id::new(("modal", "addon_wizard"))))
            .is_some()
    };
    assert!(shown(&d), "page 1");
    for step in 0..3 {
        d.app.wb.addons.wizard.as_mut().unwrap().next();
        d.frame();
        d.frame();
        assert!(shown(&d), "after Next {}", step + 1);
    }
    assert_eq!(
        d.app.wb.addons.wizard.as_ref().unwrap().place(),
        Place::Review
    );
}

#[test]
fn the_standard_profile_query_lists_the_installed_profiles() {
    let profiles = vec![OptionDecl {
        value: "basic".into(),
        label: "Basic profile".into(),
        when: None,
    }];
    let picks = CataloguePicks(Lookup {
        parts: &[],
        profiles: &profiles,
    });
    let got = picks.pick("standard-profile", &Default::default()).unwrap();
    assert_eq!(got[0].value, "basic");
}

#[test]
fn the_window_starts_from_the_answers_a_project_kept() {
    let w = Wizard::parse(STEPPED, GENERATORS).unwrap();
    let kept = [
        ("hoist_units".to_owned(), json!(2)),
        ("travel_drive".to_owned(), json!("two_speed")),
    ]
    .into();
    let win = WizardWindow::new("Kit".into(), "T".into(), w, Vec::new(), Vec::new(), &kept);
    assert_eq!(win.answers["units"], json!(2));
    assert_eq!(win.answers["travel"], json!("two_speed"));
    assert_eq!(
        win.pages().len(),
        3,
        "the travel page is shown for two units"
    );
}

#[test]
fn a_crane_project_keeps_its_answers_and_the_wizard_starts_from_them_again() {
    use novo_addons::kit_content::generators::kept_prefix;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let params: std::collections::BTreeMap<String, serde_json::Value> = [
        ("crane.kind".to_owned(), json!("tandem")),
        ("control_voltage".to_owned(), json!("230V_AC")),
        ("hoist_units".to_owned(), json!(2)),
        ("drive.hoist.kind".to_owned(), json!("vfd")),
        ("limits.bridge.fwd.anti_collision".to_owned(), json!(true)),
        ("motors.bridge.current_fast_a".to_owned(), json!(12.5)),
    ]
    .into();
    assert_eq!(kept_prefix("generate.crane_std"), Some("crane.std"));
    d.app
        .run_generator("generate.crane_std", &params, "Crane project");
    d.frame();
    let doc = d.app.backend.document().expect("the project is open");
    let props = &doc.project().info().properties;
    assert_eq!(
        props.get("crane.std.crane.kind"),
        Some(&Prop::Text("\"tandem\"".into()))
    );
    assert!(
        props.contains_key("crane.std.supply.phases"),
        "defaults are kept too"
    );
    let kept = d.app.kept_answers("generate.crane_std");
    assert_eq!(kept["control_voltage"], json!("230V_AC"));
    assert_eq!(kept["hoist_units"], json!(2));
    assert_eq!(kept["limits.bridge.fwd.anti_collision"], json!(true));
    // The generator's answers sit beside them, two cranes for a tandem.
    let Some(Prop::Text(answers)) = props.get("crane.std.answers") else {
        panic!("the generator answers are kept");
    };
    let answers: serde_json::Value = serde_json::from_str(answers).unwrap();
    assert_eq!(answers["cranes"].as_array().unwrap().len(), 2);
    assert_eq!(
        answers["cranes"][0]["motors"]["bridge"]["current_fast_a"],
        json!(12.5)
    );
    assert!(d.app.kept_answers("generate.crane_project").is_empty());
}

#[test]
fn a_preset_fills_the_form_and_its_estimates_stay_marked_until_typed() {
    let mut w = window();
    w.wizard.presets = vec![novo_addons::kit_content::wizard::PresetDecl {
        id: "p".into(),
        title: "P".into(),
        help: String::new(),
        values: [(
            w.wizard.fields[0].id.clone(),
            w.answers[&w.wizard.fields[0].id].clone(),
        )]
        .into(),
        estimates: vec![w.wizard.fields[0].id.clone()],
    }];
    assert!(w.estimated().is_empty());
    w.apply_preset(0);
    assert_eq!(w.estimated().len(), 1);
    w.set_answer(&w.wizard.fields[0].id.clone(), json!(4));
    assert!(w.estimated().is_empty());
}

/// A preset with one planning value on the first field (`units`).
fn with_units_preset(w: &mut WizardWindow) {
    w.wizard.presets = vec![novo_addons::kit_content::wizard::PresetDecl {
        id: "p".into(),
        title: "P".into(),
        help: String::new(),
        values: [("units".to_owned(), json!(3))].into(),
        estimates: vec!["units".to_owned()],
    }];
}

#[test]
fn an_estimate_is_still_marked_when_the_wizard_opens_from_the_kept_answers() {
    let mut w = window();
    with_units_preset(&mut w);
    w.apply_preset(0);
    let kept = w.current_params();

    let mut again = window();
    with_units_preset(&mut again);
    again.restore(&kept);
    assert_eq!(again.answers["units"], json!(3));
    assert_eq!(
        again.estimated().len(),
        1,
        "the mark is gone after reopening"
    );

    again.set_answer("units", json!(2));
    assert!(again.estimated().is_empty());
    assert!(!again.current_params().contains_key(ESTIMATES_KEY));
}

#[test]
fn a_preset_says_what_it_reset_and_one_undo_puts_every_answer_back() {
    let mut w = window();
    with_units_preset(&mut w);
    w.set_answer("hoist", json!("frequency"));
    let before = w.answers.clone();
    w.apply_preset(0);
    assert_eq!(
        w.reset_by_preset(),
        ["Hoist: Hoist drive (Frequency drive)"]
    );
    assert!(w.undo_preset());
    assert_eq!(w.answers, before);
    assert!(w.estimated().is_empty());
    assert!(!w.undo_preset(), "there is one undo");
}

#[test]
fn a_second_preset_does_not_list_the_first_ones_values_as_the_persons() {
    let mut w = window();
    with_units_preset(&mut w);
    let mut other = w.wizard.presets[0].clone();
    other.values.insert("units".to_owned(), json!(4));
    w.wizard.presets.push(other);
    w.apply_preset(0);
    w.apply_preset(1);
    assert!(w.reset_by_preset().is_empty(), "{:?}", w.reset_by_preset());
}
