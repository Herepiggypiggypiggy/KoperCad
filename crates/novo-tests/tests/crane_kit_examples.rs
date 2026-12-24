//! The crane examples of the crane kit (`addons/crane-kit/pack/data/examples/<id>/`, kind
//! `example`): the program no longer carries them, the kit is their home. Each loads and builds
//! through the add-on reader, and the scorecard sees it through `novo_examples::external_registry`.

use std::path::{Path, PathBuf};

use novo_core::{Document, Project};
use novo_examples::{build::build_spec, external};

const IDS: [&str; 7] = [
    "crane-cabinet",
    "crane-cabinet-vfd-hoist",
    "crane-simulation",
    "gantry-crane",
    "jib-crane",
    "monorail-hoist",
    "two-crane-runway",
];

/// Examples the crane generator wrote (`crane_profile::run`): spec files, a README and goldens.
const GENERATED: [&str; 1] = ["default-crane"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, base, out);
        } else {
            out.push(p.strip_prefix(base).unwrap().to_owned());
        }
    }
}

#[test]
fn the_kit_examples_build_through_the_add_on_reader_and_are_on_the_scorecard() {
    for id in IDS {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let mut list = Vec::new();
        files(&kit, &kit, &mut list);
        assert!(list.len() >= 8, "{id}: the folder looks empty");
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(ex.id, id);
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            doc.project().devices().count() > 20,
            "{id}: too few devices"
        );
    }
    let ids: Vec<&str> = novo_examples::all_examples(&root())
        .iter()
        .map(|s| s.id)
        .collect();
    for id in IDS {
        assert!(ids.contains(&id), "{id} is not on the scorecard");
    }
}

#[test]
fn the_generated_kit_examples_build_and_are_on_the_scorecard() {
    for id in GENERATED {
        let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert_eq!(ex.id, id);
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            doc.project().devices().count() > 50,
            "{id}: too few devices"
        );
        // Built as the registry builds it: the drawing, then the planning values (walk row AC-12).
        novo_examples::calc_inputs::complete(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
        // The goldens are what the pack builds now (`example update-golden`).
        let mut committed: Vec<String> = std::fs::read_dir(kit.join("golden"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        committed.sort();
        let now = novo_examples::gates::golden_files(doc.project());
        assert_eq!(committed, now.keys().cloned().collect::<Vec<_>>(), "{id}");
        for (name, text) in now {
            let golden = std::fs::read_to_string(kit.join("golden").join(&name)).unwrap();
            assert!(
                golden.replace("\r\n", "\n") == text,
                "{id}: golden/{name} is out of date: example update-golden {id}"
            );
        }
        let ids: Vec<&str> = novo_examples::all_examples(&root())
            .iter()
            .map(|s| s.id)
            .collect();
        assert!(ids.contains(&id), "{id} is not on the scorecard");
    }
}

/// Two phases that only reach the hoist page through the poles of the main contactor (L1.1 and
/// L3.1) are refused by the wire tool before the wire is drawn, like two defined feeds.
#[test]
fn the_wire_tool_refuses_joining_two_carried_phases_on_the_hoist_page() {
    use novo_core::{Endpoint, Point};
    use novo_editor::{clash::clash_between, geometry::Target};
    let id = "crane-cabinet";
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read).unwrap();
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap();
    let project = doc.project();
    let q11 = project
        .symbols()
        .find(|s| {
            s.device()
                .and_then(|d| project.device(d))
                .is_some_and(|d| d.tag.to_string().ends_with("-Q11"))
        })
        .expect("Q11")
        .id;
    let pin = |n: u16| Target::Endpoint(Endpoint::pin(q11, n), Point::new(0.0, 0.0));
    let nl = project.netlist();
    for n in [0, 2, 4] {
        let net = nl.net_of(Endpoint::pin(q11, n)).unwrap();
        eprintln!(
            "pin {n}: {:?} {:?}",
            nl.net(net).potentials,
            nl.net(net).endpoints.len()
        );
    }
    let clash = clash_between(project, pin(0), pin(4)).expect("L1.1 to L3.1 is refused");
    let mut names = [clash.a.name.clone(), clash.b.name.clone()];
    names.sort();
    assert_eq!(names, ["L1", "L3"]);
}

/// The generated crane sizes its power wires: the wires at the main switch carry the sum of the
/// motions and are at least as thick as any motion's, and the leads at a motor's winding pins are
/// thicker than the 1.5 mm2 default (the settings are 12 A and more). Before, the generator wrote
/// no section at all and every wire stayed at the default, so no check could judge one.
#[test]
fn the_generated_crane_sizes_its_power_wires_from_the_protection() {
    let id = "default-crane";
    let kit = root().join("addons/crane-kit/pack/data/examples").join(id);
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches(&format!("{id}/"))))
            .map_err(|e| e.to_string())
    };
    let ex = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
        .unwrap_or_else(|e| panic!("{id}: {e:?}"));
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &ex.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
    let p = doc.project();
    let section_at = |key: &str| -> Vec<f64> {
        let mut out = Vec::new();
        for w in p.wires() {
            for end in [w.from, w.to] {
                let novo_core::Endpoint::Pin { symbol, .. } = end else {
                    continue;
                };
                if p.symbol(symbol).is_some_and(|s| s.symbol.0.contains(key)) {
                    out.push(w.cross_section_mm2.unwrap_or(1.5));
                }
            }
        }
        out
    };
    let switch = section_at("main_switch_3p");
    let breakers = section_at("motor_protection_breaker");
    let motors = section_at("motor_3ph");
    assert!(!switch.is_empty() && !breakers.is_empty() && !motors.is_empty());
    let thickest_motion = breakers.iter().cloned().fold(0.0, f64::max);
    assert!(
        switch.iter().all(|s| *s >= thickest_motion),
        "main switch {switch:?} thinner than a motion {breakers:?}"
    );
    assert!(
        motors.iter().filter(|s| **s <= 1.5).count() <= 8,
        "motor wires stayed at the default section: {motors:?}"
    );
}
