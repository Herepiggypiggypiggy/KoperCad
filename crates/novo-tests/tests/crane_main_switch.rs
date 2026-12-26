//! With the main switch off a crane has no control voltage and no contactor in (walk row
//! PW-B-158): the control transformer is fed from behind the switch in every shipped crane design.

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

/// The transformer pins that carry a voltage.
fn live_transformers(
    project: &Project,
    netlist: &novo_core::Netlist,
    now: &Settled,
) -> Vec<String> {
    let mut live = Vec::new();
    for s in project.symbols() {
        if !s.symbol.0.contains("transformer") {
            continue;
        }
        for (i, pin) in s.pins.iter().enumerate() {
            let end = Endpoint::pin(s.id, i as u16);
            if !matches!(now.solution.of(netlist, end), Live::Dead) {
                live.push(format!("{}:{}", tag(project, s), pin.name));
            }
        }
    }
    live
}

/// What is wrong with a design, empty when the main switch takes the control with it.
fn faults(project: &Project) -> Vec<String> {
    let mut faults = Vec::new();
    if !project.symbols().any(|s| main_switch(project, s)) {
        return vec!["no main switch".into()];
    }
    let (netlist, on) = solved(project, true);
    if live_transformers(project, &netlist, &on).is_empty() {
        faults
            .push("no transformer is live with the main switch on: the check sees nothing".into());
    }
    let (netlist, off) = solved(project, false);
    let live = live_transformers(project, &netlist, &off);
    if !live.is_empty() {
        faults.push(format!("transformer live with the switch off: {live:?}"));
    }
    let held: BTreeSet<String> = project
        .symbols()
        .filter(|s| off.energized.contains(&s.id))
        // Brake coils behind a rectifier: the live view takes the named DC output as a supply of
        // its own (a simulator matter, not the drawing: the rectifier is fed behind the switch).
        .filter(|s| {
            !(0..s.pins.len()).any(|i| {
                let end = Endpoint::pin(s.id, i as u16);
                off.solution
                    .of(&netlist, end)
                    .potential()
                    .and_then(|p| project.potential(p))
                    .is_some_and(|p| p.name.starts_with("BRK_DC"))
            })
        })
        .map(|s| tag(project, s))
        .collect();
    if !held.is_empty() {
        faults.push(format!("energized with the switch off: {held:?}"));
    }
    faults
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_overhead_crane_template_is_dead_behind_its_open_main_switch() {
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
fn every_crane_kit_example_is_dead_behind_its_open_main_switch() {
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
