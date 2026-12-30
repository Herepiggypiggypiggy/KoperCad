//! The crane kit add-on carries copies of the generator's module sets and rule set. With
//! `CRANE_TEMPLATES_DIR` set (the folder with `core/` and `options/`; `CRANE_RULES_DIR` for the
//! rules, default `<templates>/../rules`) this test fails when a copy differs from its source or
//! is missing; `scripts/sync-crane-kit-data.sh` brings them level. Without the variable it only
//! checks that the add-on has module sets and a rule set.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data")
}

fn files(dir: &Path, suffix: &str) -> BTreeMap<String, String> {
    fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(suffix))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(&p).unwrap(),
            )
        })
        .collect()
}

#[test]
fn bundled_kit_data_matches_the_templates() {
    let bundled = files(&data().join("modules"), ".module-set.toml");
    assert!(!bundled.is_empty(), "the add-on has no module sets");
    let bundled_rules = files(&data().join("rules"), ".rules.toml");
    assert!(!bundled_rules.is_empty(), "the add-on has no rule set");
    let Ok(tpl) = std::env::var("CRANE_TEMPLATES_DIR") else {
        return;
    };
    let tpl = PathBuf::from(tpl);
    let mut source = files(&tpl.join("core"), ".module-set.toml");
    source.extend(files(&tpl.join("options"), ".module-set.toml"));
    let mut stale = Vec::new();
    for (name, text) in &source {
        match bundled.get(name) {
            None => stale.push(format!("{name}: missing in the add-on")),
            Some(b) if b != text => stale.push(format!("{name}: differs from the templates")),
            _ => {}
        }
    }
    for name in bundled.keys().filter(|n| !source.contains_key(*n)) {
        stale.push(format!("{name}: no longer in the templates"));
    }
    let rules_dir = std::env::var("CRANE_RULES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| tpl.join("../rules"));
    // The sync script words line 2 as "standard profile"; compare with that applied.
    let rules = fs::read_to_string(rules_dir.join("crane-drive.rules.toml"))
        .unwrap()
        .replacen("conventions profile", "standard profile", 1);
    if bundled_rules.get("crane-drive.rules.toml") != Some(&rules) {
        stale.push("crane-drive.rules.toml: differs from the rules".into());
    }
    assert!(
        stale.is_empty(),
        "the bundled kit data is out of date; run scripts/sync-crane-kit-data.sh:\n{}",
        stale.join("\n")
    );
}

/// Two names that meet are a short circuit in the simulation unless the project states that they
/// are one conductor, so the crane's rails that go by a second name must keep their statement. A
/// sync from sources without these lines would drop them without any other sign.
#[test]
fn the_crane_rails_with_a_second_name_keep_their_statement() {
    let stated = |file: &str| -> Vec<String> {
        let text = fs::read_to_string(data().join("modules").join(file)).unwrap();
        let set: toml::Table = toml::from_str(&text).unwrap();
        let mut rails: Vec<String> = set["module"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|m| {
                m.get("page")
                    .and_then(toml::Value::as_array)
                    .into_iter()
                    .flatten()
            })
            .flat_map(|p| {
                p.get("continues")
                    .and_then(toml::Value::as_array)
                    .into_iter()
                    .flatten()
            })
            .map(|row| {
                format!(
                    "{} = {}",
                    row[0].as_str().unwrap(),
                    row[1].as_str().unwrap()
                )
            })
            .collect();
        rails.sort();
        rails
    };
    let mut behind_the_main_contactor: Vec<String> = ["MB", "MC", "MD"]
        .iter()
        .flat_map(|rail| (1..=3).map(move |n| format!("{rail}{n} = rail:MA{n}")))
        .collect();
    behind_the_main_contactor.push("CO = rail:CC".to_owned());
    behind_the_main_contactor.sort();
    assert_eq!(
        stated("core-estop.module-set.toml"),
        behind_the_main_contactor
    );
    assert_eq!(
        stated("core-control.module-set.toml"),
        ["C0 = Tc:L-", "CC = Tc:L+", "CE = Tc:L+", "CR = Tc:L+"]
    );
}
