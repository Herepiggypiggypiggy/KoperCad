//! PW-B-318: powering up a shipped drawing shows no "Short circuit". Every example and template,
//! the crane kit's examples and its default crane: at rest, then with each push button pressed
//! and let go, in drawing order, twice over, so a button that needs another one first gets it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use novo_core::{Document, Netlist, Project, SymbolId};
use novo_sim::{Clock, Live, PoleState, rest_state, settle_timed};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The pins whose net carries two potentials, as `-K1:2 (MA1 and MB1)`.
fn shorted(project: &Project, netlist: &Netlist, settled: &novo_sim::Settled) -> Vec<String> {
    let name = |p| {
        project
            .potential(p)
            .map_or_else(String::new, |p| p.name.clone())
    };
    netlist
        .nets()
        .iter()
        .filter_map(|net| {
            let end = *net.endpoints.first()?;
            let Live::Shorted(potentials) = settled.solution.of(netlist, end) else {
                return None;
            };
            let at = match end {
                novo_core::Endpoint::Pin { symbol, pin } => project
                    .pin_designation(novo_core::PinRef::new(symbol, pin))
                    .unwrap_or_default(),
                _ => format!("net {}", net.id.0),
            };
            let names: Vec<String> = potentials.iter().map(|&p| name(p)).collect();
            Some(format!("{at} ({})", names.join(" and ")))
        })
        .collect()
}

/// The first short met while powering `project` up, with what had just been done.
fn power_up(project: &Project) -> Option<String> {
    let netlist = project.netlist();
    let buttons: Vec<SymbolId> = project
        .symbols()
        .filter(|s| s.symbol.0.contains("/operators/pushbutton_no"))
        .map(|s| s.id)
        .collect();
    let rest = rest_state(project);
    let mut clock = Clock::default();
    let none = BTreeSet::new();
    let mut look = |manual: &PoleState, did: &str| {
        let settled = settle_timed(project, &netlist, manual, &none, &none, &mut clock);
        let shorts = shorted(project, &netlist, &settled);
        (!shorts.is_empty()).then(|| format!("{did}: {}", shorts.join(", ")))
    };
    if let Some(found) = look(&rest, "at rest") {
        return Some(found);
    }
    for _ in 0..2 {
        for &button in &buttons {
            let Some(symbol) = project.symbol(button) else {
                continue;
            };
            let tag = symbol
                .device()
                .and_then(|d| project.device(d))
                .map_or_else(String::new, |d| d.tag.to_string());
            let mut pressed = rest.clone();
            for group in 0..symbol.pass_through.len() {
                pressed.set(button, group, !rest.is_closed(button, group));
            }
            if let Some(found) = look(&pressed, &format!("pressing {tag}"))
                .or_else(|| look(&rest, &format!("letting go of {tag}")))
            {
                return Some(found);
            }
        }
    }
    None
}

#[test]
fn every_example_and_the_default_crane_powers_up_without_a_short_circuit() {
    let mut specs: Vec<(String, Project)> = novo_examples::all_examples(&root())
        .iter()
        .map(|ex| {
            let mut doc = Document::new(Project::new(""));
            (ex.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", ex.id));
            (ex.id.to_string(), doc.project().clone())
        })
        .collect();
    // The generated default crane is spec files only, not in the list above.
    let kit = root().join("addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let ex = novo_examples::external::load_one("crane-kit", "default-crane/example.toml", &read)
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &ex.spec).unwrap();
    specs.push(("default-crane".to_owned(), doc.project().clone()));

    // One drawing per thread: they share nothing, and this is the slow part.
    let found: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = specs
            .iter()
            .map(|(id, project)| {
                scope.spawn(move || power_up(project).map(|found| format!("{id}: {found}")))
            })
            .collect();
        runs.into_iter()
            .filter_map(|run| run.join().unwrap())
            .collect()
    });
    println!("{} drawings powered up", specs.len());
    assert!(found.is_empty(), "short circuits:\n{}", found.join("\n"));
}
