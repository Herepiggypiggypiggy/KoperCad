//! The incoming supply of a generated crane, from the crane kit's own module files: every wire of
//! the supply page carries the supply section and the earth follows Table 54.2, for every supply
//! choice of the wizard.

use std::path::Path;

use novo_drive::sizing::drive_design::{Catalogue, MotorData, Rotor, RuleSet};
use novo_examples::crane_profile::assemble::{Answers, CraneAnswers, generate};
use novo_examples::crane_profile::condition::{Context, Val};
use novo_examples::crane_profile::emit::{EmitInfo, SymbolMap, emit};
use novo_examples::crane_profile::module_set::ModuleSet;
use novo_examples::crane_profile::profile::StandardProfile;

const PROFILE: &str = include_str!("../src/crane_profile/data/neutral-crane-basic.standard.toml");

#[test]
fn the_supply_page_carries_the_supply_section_for_every_supply_choice() {
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/crane-kit/pack/data");
    let texts: Vec<String> = std::fs::read_dir(kit.join("modules"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".module-set.toml"))
        .filter(|p| !p.to_string_lossy().contains("documentation-reports"))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let set = ModuleSet::parse_many(&refs).unwrap();
    let map = std::fs::read_to_string(kit.join("symbols/crane-basic.symbols.toml")).unwrap();
    let mut map = SymbolMap::parse(&map).unwrap();
    map.check_library(&novo_symbols::Library::builtin().unwrap());
    let profile = StandardProfile::parse(PROFILE).unwrap();
    let rules = RuleSet::default();
    let motor = MotorData {
        current_fast_a: 12.0,
        current_slow_a: Some(4.0),
        rotor: Rotor::Conical,
    };
    let text = |v: &str| Val::Text(v.to_owned());
    let mut thickest: f64 = 0.0;
    for (phases, cable_m) in [("3P", 0), ("3PN", 0), ("3P", 1000), ("3PN", 1000)] {
        let supply: Context = [
            ("supply.phases".to_owned(), text(phases)),
            ("supply.cable_m".to_owned(), Val::Int(cable_m)),
        ]
        .into_iter()
        .collect();
        let mut crane = supply.clone();
        crane.insert("controller.kind".to_owned(), text("pendant"));
        let answers = Answers {
            values: supply,
            first_crane: 0,
            cranes: vec![CraneAnswers {
                values: crane,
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
            id: "supply".into(),
            name: "supply".into(),
            description: "test".into(),
            plant: "=CRN".into(),
            cabinet: "+A1".into(),
            supply_v: 400.0,
            properties: Default::default(),
        };
        let wiring: toml::Table = emit(&project, &profile, &map, &info)
            .texts
            .unwrap()
            .wiring
            .parse()
            .unwrap();
        let page: Vec<(String, Option<f64>)> = wiring["wire"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["page"].as_str() == Some("1"))
            .map(|w| {
                let ends = format!("{} {}", w["from"], w["to"]);
                let mm2 = w
                    .get("mm2")
                    .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)));
                (ends, mm2)
            })
            .collect();
        let phase = page.iter().filter_map(|(_, mm2)| *mm2).fold(0.0, f64::max);
        assert!(
            phase >= 16.0,
            "{phases} {cable_m} m: supply section {phase}"
        );
        thickest = thickest.max(phase);
        let earth = match phase {
            p if p <= 16.0 => p,
            p if p <= 35.0 => 16.0,
            p if p <= 50.0 => 25.0,
            p if p <= 70.0 => 35.0,
            p if p <= 95.0 => 50.0,
            p if p <= 120.0 => 70.0,
            _ => 95.0,
        };
        for (ends, mm2) in &page {
            // Terminal 4 of the incoming strip is the earth.
            let is_earth = ends.contains("PE") || ends.contains("Xin_T1_4");
            let want = if is_earth { earth } else { phase };
            assert_eq!(*mm2, Some(want), "{phases} {cable_m} m: {ends}");
        }
        assert!(
            page.len() >= if phases == "3PN" { 19 } else { 14 },
            "{page:#?}"
        );
    }
    assert!(
        thickest > 35.0,
        "no case reached the halved earth: {thickest}"
    );
}
