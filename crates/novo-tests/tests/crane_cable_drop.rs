//! The crane generator takes the cable lengths of the wizard into the wire sections: a long cable
//! gets the next section up that keeps the voltage drop within the limit, and with no length given
//! the report says the drop was not judged (our own planning estimate, never a verified value).

use novo_addons::kit_content::crane_answers::crane_answers;
use novo_addons::kit_content::generators::GENERATORS;
use novo_addons::kit_content::wizard::{NoPicks, Wizard};
use novo_examples::crane_profile::run::run;
use serde_json::json;

#[path = "support/crane_kit.rs"]
mod crane_kit;

fn report(lengths: &[(&str, f64)]) -> String {
    let kit = crane_kit::Kit::load();
    let w = Wizard::parse(
        &crane_kit::read("wizards/configure-crane-std.wizard.toml"),
        GENERATORS,
    )
    .unwrap();
    let mut a = w.defaults(GENERATORS);
    a.insert("crane_kind".into(), json!("single"));
    for m in ["bridge", "crab", "hoist"] {
        a.insert(format!("motors_{m}_current_fast_a"), json!(12.0));
    }
    for (id, v) in lengths {
        a.insert((*id).to_owned(), json!(v));
    }
    w.reconcile(&mut a, GENERATORS, &NoPicks);
    let params = w.params(&a, GENERATORS).unwrap();
    run(&kit.files(), &kit.library, &crane_answers(&params))
        .unwrap()
        .projects
        .remove(0)
        .report
}

#[test]
fn a_long_cable_takes_a_thicker_section_and_a_missing_length_is_said_not_judged() {
    let none = report(&[]);
    assert!(none.contains("is not judged"), "{none}");
    assert!(!none.contains("voltage_drop_percent"));
    let long = report(&[
        ("supply_cable_m", 120.0),
        ("bridge_cable_m", 150.0),
        ("crab_cable_m", 60.0),
        ("hoist_lift_m", 20.0),
    ]);
    assert!(long.contains("voltage_drop_percent"), "{long}");
    assert!(long.contains("drop "), "{long}");
    // The bridge cable of 150 m cannot stay on the 4 mm2 of its protection.
    assert!(
        long.contains(
            "| wire_mm2 | 16 mm2 | derived | our estimate: 4 mm2 for the protection; drop"
        ),
        "{long}"
    );
}
