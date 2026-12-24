//! The family profiles of the PLC kit (`addons/plc-kit/pack/data/families`): the reader accepts
//! every file, a family id is unique, and every module row names a family the kit has.

use std::collections::BTreeSet;
use std::path::Path;

use novo_core::Value;
use novo_parts::parse_parts_file;
use novo_plc::family::parse_family;

fn data(sub: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(sub)
}

fn families() -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for e in std::fs::read_dir(data("families")).unwrap() {
        let path = e.unwrap().path();
        if !path.to_string_lossy().ends_with(".family.toml") {
            continue;
        }
        let p = parse_family(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(ids.insert(p.id.clone()), "{} appears twice", p.id);
    }
    ids
}

#[test]
fn the_kit_has_family_profiles() {
    assert!(families().contains("siemens-s7-1500"));
}

#[test]
fn every_module_row_names_a_family_of_the_kit() {
    let known = families();
    let mut checked = 0;
    for e in std::fs::read_dir(data("parts")).unwrap() {
        let path = e.unwrap().path();
        if !path.to_string_lossy().ends_with(".parts.toml") {
            continue;
        }
        for row in parse_parts_file(&std::fs::read_to_string(&path).unwrap()).unwrap() {
            let Some(Value::Text(family)) = row.data.get("plc_family") else {
                continue;
            };
            checked += 1;
            assert!(
                known.contains(family),
                "{}: family {family} has no profile",
                row.order_number
            );
        }
    }
    assert!(checked > 0, "no module row names a family");
}
