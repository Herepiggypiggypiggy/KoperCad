//! The "Crane project" wizard of the crane kit (`wizards/configure-crane-std.wizard.toml` and the
//! template card that opens it): it passes the add-on reader's check, asks or derives every
//! parameter of its generator, every project kind walks through its pages, the pages that do not
//! apply to a kind are skipped, the nameplate currents must be entered, and the answers kept in a
//! project start the wizard again.

use std::collections::BTreeMap;
use std::path::Path;

use novo_addons::kit_content::crane_answers::crane_answers;
use novo_addons::kit_content::flow::{Ctx, Flow, Place};
use novo_addons::kit_content::generators::{GENERATORS, generator, kept_prefix};
use novo_addons::kit_content::template::Template;
use novo_addons::kit_content::wizard::{Answers, NoPicks, Wizard};
use serde_json::{Value, json};

#[path = "support/crane_kit.rs"]
mod crane_kit;

fn kit(file: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../addons/crane-kit/pack/data")
            .join(file),
    )
    .unwrap()
}

fn wizard() -> Wizard {
    Wizard::parse(&kit("wizards/configure-crane-std.wizard.toml"), GENERATORS).unwrap()
}

const KINDS: [&str; 8] = [
    "single",
    "two_cranes",
    "tandem",
    "tandem_addon",
    "addon",
    "extension",
    "slewing",
    "safety_plc",
];

/// Defaults of the kind, with the nameplate currents typed in (they must be entered).
fn answers(w: &Wizard, kind: &str) -> Answers {
    let mut a = w.defaults(GENERATORS);
    a.insert("crane_kind".into(), json!(kind));
    for id in [
        "motors_bridge_current_fast_a",
        "motors_crab_current_fast_a",
        "motors_hoist_current_fast_a",
    ] {
        a.insert(id.into(), json!(12.5));
    }
    a
}

fn pages(w: &Wizard, kind: &str) -> Vec<String> {
    w.pages(&answers(w, kind))
        .into_iter()
        .map(|p| p.step)
        .collect()
}

#[test]
fn the_wizard_and_its_template_are_accepted_and_every_parameter_is_asked_or_derived() {
    let w = wizard();
    assert_eq!(w.title, "Crane project");
    let spec = generator(&w.generator).unwrap();
    for p in spec.params {
        assert!(
            w.fields.iter().any(|f| f.param == p.name)
                || w.derives.iter().any(|d| d.param == p.name),
            "the wizard neither asks nor derives {}",
            p.name
        );
    }
    for f in &w.fields {
        assert!(
            spec.param(&f.param).is_some(),
            "{} has no generator parameter",
            f.id
        );
    }
    let t = Template::parse(&kit("templates/crane-project.template.toml"), GENERATORS).unwrap();
    assert_eq!(
        (t.name.as_str(), t.verb.as_str()),
        ("Crane project", "Create")
    );
    assert_eq!(t.wizard.as_deref(), Some("configure-crane-std"));
}

#[test]
fn the_project_kind_decides_which_pages_are_shown() {
    let w = wizard();
    let all = [
        "project",
        "bridge",
        "crab",
        "hoist",
        "controller",
        "options",
        "cabinet",
    ];
    for kind in ["single", "two_cranes", "tandem", "safety_plc"] {
        assert_eq!(pages(&w, kind), all, "{kind}");
    }
    assert_eq!(
        pages(&w, "slewing"),
        [
            "project",
            "bridge",
            "hoist",
            "controller",
            "options",
            "cabinet"
        ],
        "a slewing crane has no crab"
    );
    for kind in ["addon", "tandem_addon"] {
        assert_eq!(
            pages(&w, kind),
            ["project", "controller", "options", "cabinet"],
            "{kind}"
        );
    }
    assert_eq!(pages(&w, "extension"), ["project", "options", "cabinet"]);
}

#[test]
fn tandem_questions_appear_only_for_tandem_kinds_and_the_split_is_preselected() {
    let w = wizard();
    let shown = |a: &Answers| {
        let i = w
            .fields
            .iter()
            .position(|f| f.id == "tandem_project_split")
            .unwrap();
        w.is_visible(i, a)
    };
    assert!(!shown(&answers(&w, "single")));
    for kind in ["tandem", "tandem_addon"] {
        assert!(shown(&answers(&w, kind)), "{kind}");
    }
    assert_eq!(
        answers(&w, "tandem")["tandem_project_split"],
        json!("both_cranes_one_project")
    );
}

#[test]
fn the_nameplate_current_must_be_entered_before_next() {
    let w = wizard();
    let ctx = Ctx::new(GENERATORS);
    let mut a = w.defaults(GENERATORS);
    let mut f = Flow::new();
    f.next(&w, &a, &ctx).unwrap(); // the project page is fine as it is
    let bad = f.next(&w, &a, &ctx).unwrap_err();
    assert_eq!(bad.len(), 1, "{bad:?}");
    assert_eq!(bad[0].field, "motors_bridge_current_fast_a");
    assert_eq!(bad[0].why, "enter a value");
    a.insert("motors_bridge_current_fast_a".into(), json!(12.5));
    f.next(&w, &a, &ctx).unwrap();
}

#[test]
fn every_kind_walks_to_the_review_and_creates() {
    let w = wizard();
    let ctx = Ctx::new(GENERATORS);
    for kind in KINDS {
        let mut a = answers(&w, kind);
        w.reconcile(&mut a, GENERATORS, &NoPicks);
        assert!(w.problems(&a, GENERATORS).is_empty(), "{kind}");
        let mut f = Flow::new();
        for _ in 0..w.pages(&a).len() {
            f.next(&w, &a, &ctx)
                .unwrap_or_else(|p| panic!("{kind}: {p:?}"));
        }
        assert_eq!(f.place(&w, &a), Place::Review, "{kind}");
        f.finish(&w, &a, &ctx).unwrap();
        let params = w.params(&a, GENERATORS).unwrap();
        assert_eq!(params["crane.kind"], json!(kind));
        assert_eq!(params["control_voltage"], json!("48V_AC"));
        let out = crane_answers(&params);
        let n = if matches!(kind, "two_cranes" | "tandem" | "tandem_addon") {
            2
        } else {
            1
        };
        assert_eq!(out["cranes"].as_array().unwrap().len(), n, "{kind}");
    }
}

#[test]
fn a_hidden_page_gives_the_generators_defaults_not_old_answers() {
    let w = wizard();
    let mut a = answers(&w, "single");
    a.insert("motors_bridge_count".into(), json!(4));
    a.insert("crane_kind".into(), json!("addon"));
    let p = w.params(&a, GENERATORS).unwrap();
    assert_eq!(p["motors.bridge.count"], json!(2), "the generator default");
    assert_eq!(p["motors.bridge.current_fast_a"], json!(0.0), "not given");
}

#[test]
fn answers_a_project_kept_start_the_wizard_again() {
    assert_eq!(kept_prefix("generate.crane_std"), Some("crane.std"));
    let w = wizard();
    let mut a = answers(&w, "tandem");
    a.insert(
        "tandem_project_split".into(),
        json!("one_project_per_crane"),
    );
    a.insert("control_voltage".into(), json!("230V_AC"));
    a.insert("hoist_units".into(), json!(2));
    a.insert("limits_bridge_fwd_anti_collision".into(), json!(false));
    a.insert("limits_bridge_bwd_anti_collision".into(), json!(true));
    a.insert(
        "ext_rows".into(),
        json!([{ "kind": "32a", "count": 2, "crane": "both", "power_kw": 5.5, "feed": "after_main", "unit": 1, "panel": "crab", "rcd": "30ma" }]),
    );
    let kept: BTreeMap<String, Value> = w.params(&a, GENERATORS).unwrap();
    let mut again = w.defaults(GENERATORS);
    w.prefill(&mut again, &kept, &NoPicks);
    assert_eq!(w.params(&again, GENERATORS).unwrap(), kept);
}

#[test]
fn a_table_row_with_a_wrong_option_names_its_row() {
    let w = wizard();
    let mut a = answers(&w, "single");
    a.insert(
        "ext_rows".into(),
        json!([
            { "kind": "16a", "count": 1, "crane": "both", "power_kw": 1.0, "feed": "before_main", "unit": 1, "panel": "crane", "rcd": "auto" },
            { "kind": "99a", "count": 1, "crane": "both", "power_kw": 1.0, "feed": "before_main", "unit": 1, "panel": "crane", "rcd": "auto" },
        ]),
    );
    let bad = w.problems(&a, GENERATORS);
    assert_eq!(bad.len(), 1);
    assert_eq!(bad[0].row, Some(1));
}

fn derived(kind: &str, set: &[(&str, Value)]) -> (Value, Value) {
    let w = wizard();
    let mut a = answers(&w, kind);
    for (k, v) in set {
        a.insert((*k).into(), v.clone());
    }
    let p = w.params(&a, GENERATORS).unwrap();
    (
        p["estop.reset_remote"].clone(),
        p["feedback.contacts"].clone(),
    )
}

#[test]
fn the_remote_reset_follows_the_ten_function_radio_only() {
    assert_eq!(
        derived("single", &[]),
        (json!(false), json!(false)),
        "pendant"
    );
    let radio = |profile: &str| {
        derived(
            "single",
            &[
                ("controller_kind", json!("radio")),
                ("radio_profile", json!(profile)),
            ],
        )
    };
    assert_eq!(radio("radio_10").0, json!(true));
    for other in [
        "radio_6x2",
        "radio_4x1",
        "radio_multi_hoist",
        "radio_digital_in",
        "radio_interposing",
    ] {
        assert_eq!(radio(other).0, json!(false), "{other}");
    }
    // The radio profile of a pendant is hidden, so an old answer never counts.
    assert_eq!(
        derived(
            "single",
            &[
                ("controller_kind", json!("pendant")),
                ("radio_profile", json!("radio_10"))
            ]
        )
        .0,
        json!(false)
    );
}

#[test]
fn feedback_contacts_follow_the_digital_input_radio_or_a_safety_plc_with_feedback() {
    let radio = derived(
        "single",
        &[
            ("controller_kind", json!("radio")),
            ("radio_profile", json!("radio_digital_in")),
        ],
    );
    assert_eq!(radio.1, json!(true));
    assert_eq!(
        derived("safety_plc", &[("safety_feedback_contactors", json!(true))]).1,
        json!(true)
    );
    assert_eq!(
        derived(
            "safety_plc",
            &[("safety_feedback_contactors", json!(false))]
        )
        .1,
        json!(false),
        "a safety PLC without contactor feedback"
    );
    // The toggle only exists for a safety-PLC crane.
    assert_eq!(
        derived("single", &[("safety_feedback_contactors", json!(false))]).1,
        json!(false)
    );
}

#[test]
fn an_external_device_row_kept_before_the_count_and_crane_columns_still_loads() {
    let w = wizard();
    let kept: BTreeMap<String, Value> = [(
        "ext.rows".to_owned(),
        json!([{ "kind": "16a", "power_kw": 1.0, "feed": "before_main", "unit": 1, "panel": "crane", "rcd": "auto" }]),
    )]
    .into();
    let mut a = w.defaults(GENERATORS);
    w.prefill(&mut a, &kept, &NoPicks);
    let rows = a["ext_rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["count"], json!(1));
    assert_eq!(rows[0]["crane"], json!("both"));
}

#[test]
fn the_new_external_kinds_and_counts_pass_the_wizard() {
    let w = wizard();
    let mut a = answers(&w, "two_cranes");
    a.insert(
        "ext_rows".into(),
        json!([
            { "kind": "fixed", "count": 1, "crane": "1", "power_kw": 3.0, "feed": "before_main", "unit": 1, "panel": "crane", "rcd": "none" },
            { "kind": "grab", "count": 2, "crane": "both", "power_kw": 7.5, "feed": "after_main", "unit": 1, "panel": "crab", "rcd": "none" },
        ]),
    );
    assert!(w.problems(&a, GENERATORS).is_empty());
    a.insert(
        "ext_rows".into(),
        json!([{ "kind": "grab", "count": 5, "crane": "3", "power_kw": 7.5, "feed": "after_main", "unit": 1, "panel": "crab", "rcd": "none" }]),
    );
    let bad = w.problems(&a, GENERATORS);
    assert_eq!(bad.len(), 2, "{bad:?}");
}

/// A current, a length or a rating is a decimal number: a field without a fractional step is
/// treated as whole by the form and rounds what is typed (2.2 A became 2 A).
#[test]
fn no_number_field_in_the_kit_wizards_rounds_a_current_or_a_length() {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data/wizards");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".wizard.toml") {
            continue;
        }
        let w = Wizard::parse(&std::fs::read_to_string(&path).unwrap(), GENERATORS).unwrap();
        for f in &w.fields {
            if f.param.ends_with("_a") || f.param.ends_with("_m") {
                assert!(
                    f.step.is_some_and(|s| s.fract() != 0.0),
                    "{}: {} needs a fractional step",
                    path.display(),
                    f.param
                );
                seen += 1;
            }
        }
    }
    assert!(seen >= 12, "{seen}");
}

/// 2.2 A typed into a motor current is sized as 2.2 A, not 2 A.
#[test]
fn a_motor_current_with_a_decimal_sizes_the_protection_from_that_value() {
    let report = |amps: f64| {
        let w = wizard();
        let mut a = w.defaults(GENERATORS);
        a.insert("crane_kind".into(), json!("single"));
        for m in ["bridge", "crab", "hoist"] {
            a.insert(format!("motors_{m}_current_fast_a"), json!(amps));
        }
        w.reconcile(&mut a, GENERATORS, &NoPicks);
        let params = w.params(&a, GENERATORS).unwrap();
        assert_eq!(params["motors.bridge.current_fast_a"], json!(amps));
        let kit = crane_kit::Kit::load();
        novo_examples::crane_profile::run::run(&kit.files(), &kit.library, &crane_answers(&params))
            .unwrap()
            .projects
            .remove(0)
            .report
    };
    let (two, two_two) = (report(2.0), report(2.2));
    assert_ne!(two, two_two, "2.2 A is not sized as 2 A");
    assert!(two_two.contains("2.2"), "{two_two}");
}
