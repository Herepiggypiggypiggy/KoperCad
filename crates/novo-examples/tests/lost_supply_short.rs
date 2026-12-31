//! A supply's conductors are still wires when the supply is lost: with another line shorted to
//! it, nothing that carried it on the healthy drawing reads dead.

use novo_core::{Document, Endpoint, PotentialId, PotentialKind, SymbolId};
use novo_sim::inject::DefectSet;
use novo_sim::{Clock, Defects, Live, rest_state, settle_faulted};
use std::collections::BTreeSet;

/// The rest state and this many poles toggled one at a time.
const POLES: usize = 6;
/// A few small shipped examples: a run over every one of them takes six minutes.
const EXAMPLES: [&str; 4] = ["roller-door", "motor-starter", "emc", "pump-station"];

#[test]
fn no_conductor_of_a_lost_supply_reads_dead_under_a_short_to_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut cases = 0;
    let mut dead = Vec::new();
    let shipped = novo_examples::all_examples(&root);
    for spec in shipped.iter().filter(|s| EXAMPLES.contains(&s.id)) {
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let project = doc.project();
        let netlist = project.netlist();
        let lines: Vec<PotentialId> = project
            .potentials()
            .filter(|p| p.kind == PotentialKind::Line)
            .map(|p| p.id)
            .collect();
        let poles: Vec<(SymbolId, usize)> = project
            .symbols()
            .flat_map(|s| (0..s.pass_through.len()).map(|g| (s.id, g)))
            .take(POLES)
            .collect();
        for pole in std::iter::once(None).chain(poles.into_iter().map(Some)) {
            let mut manual = rest_state(project);
            if let Some((s, g)) = pole {
                let closed = !manual.is_closed(s, g);
                manual.set(s, g, closed);
            }
            let run = |defects: &Defects| {
                let mut faults = DefectSet::new().prepare(project).faults().clone();
                faults.defects = defects.clone();
                let none = BTreeSet::new();
                settle_faulted(
                    project,
                    &netlist,
                    &manual,
                    &none,
                    &BTreeSet::new(),
                    &mut Clock::default(),
                    &faults,
                )
                .solution
            };
            let healthy = run(&Defects::default());
            for &lost in &lines {
                let mut defects = Defects::default();
                defects.lost.insert(lost);
                let gone = run(&defects);
                // A pin that another line still feeds.
                let other = netlist
                    .nets()
                    .iter()
                    .find_map(|net| match gone.net(net.id) {
                        Live::Carries(p) if *p != lost && lines.contains(p) => net
                            .endpoints
                            .iter()
                            .copied()
                            .find(|e| matches!(e, Endpoint::Pin { .. })),
                        _ => None,
                    });
                let Some(pin) = other else { continue };
                defects.leaks.push((pin, lost));
                let shorted = run(&defects);
                cases += 1;
                for net in netlist.nets() {
                    if matches!(healthy.net(net.id), Live::Carries(p) if *p == lost)
                        && matches!(shorted.net(net.id), Live::Dead)
                    {
                        dead.push(format!("{} net {} pole {pole:?}", spec.id, net.id.0));
                    }
                }
            }
        }
    }
    assert!(cases > 40, "only {cases} cases");
    assert!(
        dead.is_empty(),
        "{} dead: {:?}",
        dead.len(),
        &dead[..dead.len().min(10)]
    );
}
