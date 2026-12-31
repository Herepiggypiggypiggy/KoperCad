//! Practice faults: a random fault of a chosen level planted hidden in the open drawing, found
//! like an exercise's and scored on how it was searched. Only faults that change what the plant
//! does, at rest or with one button or switch operated, are planted: a fault nothing shows
//! could not be found.

use std::collections::BTreeSet;

use novo_core::{Project, SymbolId};
use novo_sim::inject::{Defect, DefectKind, DefectSet, Target, devices_for, pins_of};
use novo_sim::walkthrough::differences_of;
use novo_sim::{Clock, PoleState, Settled, rest_state, settle_timed};

use super::exercise::Exercise;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Level {
    /// An open coil or a contact that does not close.
    Easy,
    /// A welded contact or a broken conductor.
    Medium,
    /// Two faults at once, on two devices.
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

    pub fn label(self) -> &'static str {
        match self {
            Level::Easy => "Easy",
            Level::Medium => "Medium",
            Level::Hard => "Hard",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Level::Easy => "One open coil or a contact that does not close",
            Level::Medium => "One welded contact or broken conductor",
            Level::Hard => "Two faults at once",
        }
    }
}

/// The score of a solved practice fault, out of 100: a wrong name costs 20, and each reading
/// beyond four per fault costs 5.
pub(super) fn score(faults: usize, wrong: u32, readings: usize) -> u32 {
    let spare = readings.saturating_sub(4 * faults.max(1));
    let cost = 20 * wrong as usize + 5 * spare;
    100usize.saturating_sub(cost) as u32
}

/// A small generator: the same seed gives the same fault.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n.max(1)
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

fn easy(project: &Project) -> Vec<Defect> {
    let coils = devices_for(project, Target::Coil);
    let contacts = devices_for(project, Target::Contacts);
    coils
        .iter()
        .map(|d| DefectKind::CoilOpen.build(d, ""))
        .chain(
            contacts
                .iter()
                .map(|d| DefectKind::ContactStuckOpen.build(d, "")),
        )
        .collect()
}

fn medium(project: &Project) -> Vec<Defect> {
    let mut out: Vec<Defect> = devices_for(project, Target::Contacts)
        .iter()
        .map(|d| DefectKind::ContactWelded.build(d, ""))
        .collect();
    for device in devices_for(project, Target::Pin) {
        for pin in pins_of(project, &device) {
            out.push(DefectKind::ConductorOpen.build(&format!("{device}:{pin}"), ""));
        }
    }
    out
}

/// The healthy plant and each operated variant of it: at rest, then with one switched symbol
/// that no coil drives turned over.
fn operations(project: &Project) -> Vec<PoleState> {
    let rest = rest_state(project);
    let driven: BTreeSet<_> = project
        .symbols()
        .filter(|s| novo_sim::is_coil(s))
        .filter_map(|s| s.device())
        .collect();
    let mut out = vec![rest.clone()];
    for symbol in project.symbols() {
        if symbol.pass_through.is_empty() || symbol.device().is_some_and(|d| driven.contains(&d)) {
            continue;
        }
        let mut turned = rest.clone();
        let closed = turned.is_closed(symbol.id, 0);
        turned.set_all(project, symbol.id, !closed);
        out.push(turned);
    }
    out
}

/// Settles twice, so that a contactor that holds itself in does.
fn twice(mut settle: impl FnMut(&BTreeSet<SymbolId>) -> Settled) -> Settled {
    let first = settle(&BTreeSet::new());
    settle(&first.energized)
}

/// Whether the plant with `defects` does something a healthy one does not.
fn shows(project: &Project, operations: &[PoleState], defects: &[Defect]) -> bool {
    let mut set = DefectSet::default();
    for d in defects {
        set.inject(d.clone());
    }
    let prepared = set.prepare(project);
    if !prepared.problems.is_empty() {
        return false;
    }
    let healthy_net = project.netlist();
    let none = BTreeSet::new();
    operations.iter().any(|poles| {
        let healthy = twice(|held| {
            settle_timed(
                project,
                &healthy_net,
                poles,
                &none,
                held,
                &mut Clock::default(),
            )
        });
        let faulted =
            twice(|held| prepared.settle(project, poles, &none, held, &mut Clock::default()));
        !differences_of(project, &healthy_net, &healthy, &prepared, &faulted).is_empty()
    })
}

/// A practice exercise for `project`, or `None` when the drawing has no fault of that level
/// that shows.
pub(super) fn pick(project: &Project, level: Level, seed: u64) -> Option<Exercise> {
    let mut random = Seeded(seed);
    let operations = operations(project);
    let mut pool = match level {
        Level::Easy => easy(project),
        Level::Medium => medium(project),
        Level::Hard => easy(project).into_iter().chain(medium(project)).collect(),
    };
    random.shuffle(&mut pool);
    let wanted = if level == Level::Hard { 2 } else { 1 };
    let mut chosen: Vec<Defect> = Vec::new();
    for defect in pool {
        let device = defect.sits_on_device().map(str::to_owned);
        if chosen
            .iter()
            .any(|c| c.sits_on_device().map(str::to_owned) == device)
        {
            continue;
        }
        if shows(project, &operations, std::slice::from_ref(&defect)) {
            chosen.push(defect);
            if chosen.len() == wanted {
                break;
            }
        }
    }
    (chosen.len() == wanted).then(|| Exercise {
        format: super::exercise::VERSION,
        name: format!("Practice, {}", level.label().to_lowercase()),
        brief: "Operate the circuit, measure, and name what is faulty.".to_owned(),
        defects: chosen,
        loose: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(id: &str) -> Project {
        let spec = novo_examples::registry()
            .into_iter()
            .find(|s| s.id == id)
            .expect("the example is registered");
        let mut doc = novo_core::Document::new(Project::default());
        (spec.build)(&mut doc).expect("the example builds");
        doc.project().clone()
    }

    #[test]
    fn every_level_plants_faults_that_show_and_the_seed_decides_which() {
        let project = example("motor-starter");
        for level in Level::ALL {
            let mut names = BTreeSet::new();
            for seed in 1..6 {
                let x = pick(&project, level, seed).expect("a fault that shows");
                assert_eq!(x.defects.len(), if level == Level::Hard { 2 } else { 1 });
                assert!(shows(&project, &operations(&project), &x.defects));
                assert_eq!(pick(&project, level, seed), Some(x.clone()), "repeatable");
                names.insert(format!("{:?}", x.defects));
            }
            assert!(names.len() > 1, "{level:?} always plants the same fault");
        }
    }

    #[test]
    fn a_wrong_name_and_spare_readings_cost_points() {
        assert_eq!(score(1, 0, 3), 100);
        assert_eq!(score(1, 1, 4), 80);
        assert_eq!(score(2, 0, 10), 90);
        assert_eq!(score(1, 9, 0), 0);
    }
}
