//! PW-A-107: each motor breaker of the generated default crane states its set current, and the
//! crab motor circuit, whose two breaker-to-contactor wires share a duct, is thick enough for it.

use std::path::Path;

use novo_core::{Document, Endpoint, Project, Value};
use novo_examples::{build::build_spec, external};

fn default_crane() -> Project {
    let id = "default-crane";
    let kit = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/crane-kit/pack/data/examples")
        .join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    doc.project().clone()
}

#[test]
fn each_motor_breaker_of_the_default_crane_states_its_set_current() {
    let project = default_crane();
    for (tag, amps) in [
        ("=V1CRB+A1P1-Q08b", 12.0),
        ("=V1HST+A1P1-Q15b", 12.0),
        ("=WTRV+A1P1-Q22b", 24.0),
    ] {
        let device = project
            .devices()
            .find(|d| d.tag.to_string() == tag)
            .unwrap();
        let stated = device.properties.get("setting_a");
        assert_eq!(stated, Some(&Value::Float(amps)), "{tag}");
    }
}

/// 2.5 mm2 carries 10.8 A beside the other circuits in the duct (estimate), less than the 12 A
/// the crab breaker is set to.
#[test]
fn the_crab_motor_circuit_of_the_default_crane_carries_its_breaker_setting() {
    let project = default_crane();
    let netlist = project.netlist();
    let breaker = project
        .devices()
        .find(|d| d.tag.to_string() == "=V1CRB+A1P1-Q08b")
        .unwrap();
    let outputs: Vec<_> = project
        .symbols_of_device(breaker.id)
        .into_iter()
        .flat_map(|s| {
            s.pins
                .iter()
                .enumerate()
                .filter(|(_, p)| ["2", "4", "6"].contains(&p.name.as_str()))
                .map(|(i, _)| Endpoint::pin(s.id, u16::try_from(i).unwrap()))
        })
        .filter_map(|e| netlist.net_of(e))
        .collect();
    assert_eq!(outputs.len(), 3);
    let sections: Vec<_> = project
        .wires()
        .filter(|w| netlist.net_of(w.from).is_some_and(|n| outputs.contains(&n)))
        .map(|w| w.cross_section_mm2)
        .collect();
    assert!(sections.len() >= 6, "{sections:?}");
    assert!(sections.iter().all(|s| *s == Some(4.0)), "{sections:?}");
}
