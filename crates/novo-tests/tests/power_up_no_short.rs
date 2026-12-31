//! PW-B-318: powering up a shipped drawing shows no "Short circuit". Every example and template,
//! the crane kit's examples and its default crane: at rest, then with each push button pressed
//! and let go, in drawing order, twice over, so a button that needs another one first gets it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use novo_core::{Document, Netlist, Project, SymbolId};
use novo_sim::cog::{CogBench, embedded_lookup};
use novo_sim::{Clock, Faults, Live, PoleState, Settled, rest_state};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The pins whose net carries two potentials, as `-K1:2 (MA1 and MB1)`.
fn shorted(project: &Project, netlist: &Netlist, settled: &Settled) -> Vec<String> {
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

/// A drawing that is powered: the coils that are in stay in, and the device models (safety
/// relays and the like) run, as in Live view.
struct Plant<'a> {
    project: &'a Project,
    netlist: std::sync::Arc<Netlist>,
    bench: CogBench,
    clock: Clock,
    held: BTreeSet<SymbolId>,
}

impl<'a> Plant<'a> {
    fn new(project: &'a Project) -> Self {
        let mut bench = CogBench::new();
        bench.sync(project, &embedded_lookup(project));
        Self {
            project,
            netlist: project.netlist(),
            bench,
            clock: Clock::new(),
            held: BTreeSet::new(),
        }
    }

    /// Lets a second pass with the hands on `manual`.
    fn settle(&mut self, manual: &PoleState) -> Settled {
        let none = BTreeSet::new();
        let mut settled = None;
        for _ in 0..10 {
            let next = self.bench.run(
                self.project,
                &self.netlist,
                manual,
                &none,
                &self.held,
                &mut self.clock,
                &Faults::default(),
                0.1,
            );
            self.held.clone_from(&next.energized);
            settled = Some(next);
        }
        settled.unwrap()
    }
}

/// The shipped examples and templates, and the default crane.
const DRAWINGS: usize = 38;

/// The first short met while powering `project` up, with what had just been done.
fn power_up(project: &Project) -> Option<String> {
    let buttons: Vec<SymbolId> = project
        .symbols()
        .filter(|s| s.symbol.0.contains("/operators/pushbutton_no"))
        .map(|s| s.id)
        .collect();
    let rest = rest_state(project);
    let mut plant = Plant::new(project);
    let mut look = |manual: &PoleState, did: &str| {
        let settled = plant.settle(manual);
        let shorts = shorted(project, &plant.netlist, &settled);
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

fn default_crane() -> Project {
    let kit = root().join("addons/crane-kit/pack/data/examples/default-crane");
    let read = |_: &str, path: &str| {
        std::fs::read_to_string(kit.join(path.trim_start_matches("default-crane/")))
            .map_err(|e| e.to_string())
    };
    let ex = novo_examples::external::load_one("crane-kit", "default-crane/example.toml", &read)
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    novo_examples::build::build_spec(&mut doc, &ex.spec).unwrap();
    doc.project().clone()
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
    specs.push(("default-crane".to_owned(), default_crane()));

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
    // Fewer would mean that the gallery or the kit is no longer read.
    assert!(specs.len() >= DRAWINGS, "only {} drawings", specs.len());
    assert!(found.is_empty(), "short circuits:\n{}", found.join("\n"));
}

/// The sweep above only means something if it gets the crane ready: after -S04c and -S05a the
/// default crane's main contactor is in, and it stays in with both let go.
#[test]
fn the_default_crane_is_ready_after_its_two_buttons() {
    let project = default_crane();
    let of = |tag: &str| {
        project
            .symbols()
            .filter(|s| {
                s.device()
                    .and_then(|d| project.device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with(tag))
            })
            .collect::<Vec<_>>()
    };
    let rest = rest_state(&project);
    let mut plant = Plant::new(&project);
    let mut settled = plant.settle(&rest);
    for button in ["-S04c", "-S05a"] {
        let mut pressed = rest.clone();
        for symbol in of(button) {
            for group in 0..symbol.pass_through.len() {
                pressed.set(symbol.id, group, !rest.is_closed(symbol.id, group));
            }
        }
        plant.settle(&pressed);
        settled = plant.settle(&rest);
    }
    assert!(
        of("-Q03c")
            .iter()
            .any(|s| settled.energized.contains(&s.id)),
        "the main contactor is in"
    );
    assert!(shorted(&project, &plant.netlist, &settled).is_empty());
}

/// The crane's rails state which conductor they are by id, so no new name may bring the short
/// back: not a retagged control transformer, and not a renamed rail.
#[test]
fn the_default_crane_stays_clean_under_new_names() {
    let mut doc = Document::new(default_crane());
    let catalog = novo_editor::Catalog::builtin();
    let transformer = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-T02b"))
        .map(|d| (d.id, d.tag.clone()))
        .expect("the control transformer");
    // As Find and replace does it: the potential gets the new name where it stands.
    let rail = doc
        .project()
        .potentials()
        .find(|p| p.name == "MA1")
        .map(|p| p.id)
        .expect("MA1");
    doc.transact("Rename", |tx| {
        let (id, mut tag) = transformer;
        tag.product = vec!["T9".to_owned()];
        tx.set_tag(id, tag)?;
        novo_editor::sources::refresh(tx, &catalog)?;
        tx.update::<novo_core::Potential>(rail, |p| p.name = "L1".to_owned())
    })
    .unwrap();
    let names: Vec<&str> = doc
        .project()
        .potentials()
        .map(|p| p.name.as_str())
        .collect();
    assert!(
        names.iter().any(|n| n.contains("-T9:")),
        "the output was renamed: {names:?}"
    );
    assert_eq!(power_up(doc.project()), None);
}
