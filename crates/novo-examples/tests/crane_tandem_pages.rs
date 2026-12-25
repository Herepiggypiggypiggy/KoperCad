//! The tandem pages of the crane generator, from the crane kit's own module files: no two symbols
//! stand on one spot (a suppressor was drawn on a relay coil) and every name written to the right of
//! a point ends inside the frame.

use std::path::Path;

use novo_drive::sizing::drive_design::{Catalogue, MotorData, Rotor, RuleSet};
use novo_examples::crane_profile::assemble::{Answers, CraneAnswers, generate};
use novo_examples::crane_profile::condition::{Context, Val};
use novo_examples::crane_profile::emit::{EmitInfo, SymbolMap, emit};
use novo_examples::crane_profile::module_set::ModuleSet;
use novo_examples::crane_profile::profile::StandardProfile;

const PROFILE: &str = include_str!("../src/crane_profile/data/neutral-crane-basic.standard.toml");

#[test]
fn tandem_pages_keep_symbols_apart_and_names_inside_the_frame() {
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data");
    let mut files: Vec<_> = std::fs::read_dir(kit.join("modules"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".module-set.toml"))
        .filter(|p| !p.to_string_lossy().contains("documentation-reports"))
        .collect();
    files.sort();
    let texts: Vec<String> = files
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).unwrap();
    let map = std::fs::read_to_string(kit.join("symbols/crane-basic.symbols.toml")).unwrap();
    let mut map = SymbolMap::parse(&map).unwrap();
    assert!(
        map.check_library(&novo_symbols::Library::builtin().unwrap())
            .is_empty()
    );
    let profile = StandardProfile::parse(PROFILE).unwrap();
    let text = |v: &str| Val::Text(v.to_owned());
    let values: Context = [
        ("controller.kind", text("pendant")),
        ("stages.any", Val::Bool(true)),
        ("tandem.active", Val::Bool(true)),
        ("plc.sensors", Val::Bool(false)),
        ("crane.kind", text("tandem")),
        ("tandem.technique", text("relay_interface")),
        ("tandem.project_split", text("both_cranes_one_project")),
        ("tandem.crab_interface", Val::Bool(true)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let motor = MotorData {
        current_fast_a: 12.0,
        current_slow_a: Some(4.0),
        rotor: Rotor::Conical,
    };
    let rules = RuleSet::default();
    let answers = Answers {
        values: Context::new(),
        first_crane: 0,
        cranes: vec![CraneAnswers {
            values,
            motors: ["bridge", "crab", "hoist"]
                .iter()
                .map(|m| ((*m).to_owned(), motor))
                .collect(),
        }],
    };
    let project = generate(
        &set,
        &profile,
        &rules,
        &Catalogue::from_ladders(&rules),
        &answers,
    )
    .unwrap();
    let info = EmitInfo {
        id: "tandem".into(),
        name: "tandem".into(),
        description: "test".into(),
        plant: "=CRN".into(),
        cabinet: "+A1".into(),
        supply_v: 400.0,
        properties: Default::default(),
    };
    let drawing: toml::Table = emit(&project, &profile, &map, &info)
        .texts
        .unwrap()
        .drawing
        .parse()
        .unwrap();
    let elements = drawing["element"].as_array().unwrap();
    let at = |e: &toml::Value| {
        let at = e["at"].as_array().unwrap();
        (at[0].as_float().unwrap(), at[1].as_float().unwrap())
    };
    let symbols: Vec<_> = elements
        .iter()
        .filter(|e| e["kind"].as_str() == Some("symbol"))
        .collect();
    let mut stacked = Vec::new();
    for (i, a) in symbols.iter().enumerate() {
        for b in &symbols[i + 1..] {
            let ((ax, ay), (bx, by)) = (at(a), at(b));
            if a["page"] == b["page"] && (ax - bx).abs() < 8.0 && (ay - by).abs() < 8.0 {
                stacked.push(format!("page {}: {} on {}", a["page"], a["id"], b["id"]));
            }
        }
    }
    assert!(stacked.is_empty(), "{stacked:#?}");
    // Terminals wired only from the pendant above are turned over, so no wire loops under them.
    assert!(
        elements
            .iter()
            .any(|e| e.get("flip").and_then(toml::Value::as_bool) == Some(true)),
        "no terminal is turned over"
    );
    let edge = profile.frame.origin_mm
        + f64::from(profile.frame.ruler_columns) * profile.frame.column_width_mm;
    for e in elements {
        if e["kind"].as_str() == Some("interruption") && e["leaves_down"].as_bool() == Some(true) {
            let name = e["name"].as_str().unwrap();
            let end = at(e).0 + name.chars().count() as f64 * 1.5;
            assert!(end < edge, "{name} on page {} ends at {end} mm", e["page"]);
        }
    }
}
