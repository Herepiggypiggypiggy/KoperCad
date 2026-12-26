//! With the main switch off no brake coil of a crane has voltage (walk row PW-B-169): a brake
//! rectifier gives its DC output only while its AC input is fed. That the brakes are still fed
//! when the crane is driven is checked in `crane_restart`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use novo_core::{Document, Endpoint, Project};
use novo_examples::gallery::template::crane::{CraneOptions, Drive, build_crane_template_on};
use novo_examples::{build::build_spec, external};
use novo_sim::{Live, Settled, rest_state, settle};

/// A main switch: by its symbol, or a switch-disconnector the design calls its main switch.
fn main_switch(project: &Project, s: &novo_core::SymbolInstance) -> bool {
    s.symbol.0.contains("/switches/main_switch")
        || (s.symbol.0.contains("/switches/switch_disconnector")
            && s.device()
                .and_then(|d| project.device(d))
                .is_some_and(|d| d.description.starts_with("Main switch")))
}

/// The solved state of `project` with every main switch `closed` or open.
fn solved(project: &Project, closed: bool) -> (std::sync::Arc<novo_core::Netlist>, Settled) {
    let netlist = project.netlist();
    let mut poles = rest_state(project);
    for s in project.symbols() {
        if main_switch(project, s) {
            poles.set_all(project, s.id, closed);
        }
    }
    let none = BTreeSet::new();
    let mut held = BTreeSet::new();
    let mut now = settle(project, &netlist, &poles, &none, &held);
    for _ in 0..12 {
        if now.energized == held {
            break;
        }
        held = now.energized.clone();
        now = settle(project, &netlist, &poles, &none, &held);
    }
    (netlist, now)
}

fn tag(project: &Project, symbol: &novo_core::SymbolInstance) -> String {
    symbol
        .device()
        .and_then(|d| project.device(d))
        .map_or_else(|| symbol.symbol.0.clone(), |d| d.tag.to_string())
}

/// Whether any pin of `s` carries a voltage.
fn has_voltage(netlist: &novo_core::Netlist, now: &Settled, s: &novo_core::SymbolInstance) -> bool {
    (0..s.pins.len()).any(|i| {
        let end = Endpoint::pin(s.id, i as u16);
        !matches!(now.solution.of(netlist, end), Live::Dead)
    })
}

/// The brake coils that carry a voltage with every main switch open.
fn faults(project: &Project) -> Vec<String> {
    if !project.symbols().any(|s| main_switch(project, s)) {
        return vec!["no main switch".into()];
    }
    let (netlist, off) = solved(project, false);
    let mut faults: Vec<String> = project
        .symbols()
        .filter(|s| s.symbol.0 == "iec/coils/brake" && has_voltage(&netlist, &off, s))
        .map(|s| tag(project, s))
        .collect();
    faults
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn no_brake_coil_of_the_overhead_crane_template_has_voltage_with_the_main_switch_open() {
    let mut bad = Vec::new();
    for hoist_units in 1..=4 {
        for travel_drive in [Drive::Frequency, Drive::TwoSpeed] {
            for hoist_drive in [Drive::Frequency, Drive::TwoSpeed] {
                let options = CraneOptions {
                    hoist_units,
                    travel_drive,
                    hoist_drive,
                };
                let mut doc = Document::new(Project::new(""));
                build_crane_template_on(&mut doc, "2026-12-26", options).unwrap();
                let found = faults(doc.project());
                if !found.is_empty() {
                    bad.push(format!(
                        "{hoist_units} hoists, travel {travel_drive:?}, hoist {hoist_drive:?}: {found:?}"
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn no_brake_coil_of_a_crane_kit_example_has_voltage_with_the_main_switch_open() {
    let kit = root().join("addons/crane-kit/pack/data/examples");
    let mut bad = Vec::new();
    let mut checked = 0;
    for entry in std::fs::read_dir(&kit).unwrap() {
        let id = entry.unwrap().file_name().into_string().unwrap();
        let folder = kit.join(&id);
        let read = |_: &str, path: &str| {
            std::fs::read_to_string(folder.join(path.trim_start_matches(&format!("{id}/"))))
                .map_err(|e| e.to_string())
        };
        let example = external::load_one("crane-kit", &format!("{id}/example.toml"), &read)
            .unwrap_or_else(|e| panic!("{id}: {e:?}"));
        let mut doc = Document::new(Project::new(""));
        build_spec(&mut doc, &example.spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let found = faults(doc.project());
        if !found.is_empty() {
            bad.push(format!("{id}: {found:?}"));
        }
        checked += 1;
    }
    assert!(checked >= 8, "only {checked} kit examples found");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
