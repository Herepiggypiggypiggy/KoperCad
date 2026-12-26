//! Which contactor coils pull in together: the coils one command really switches, found by
//! working every hand-operated device in the circuit and watching what comes on.
//!
//! Starting from the plant at rest, each command is operated in turn; the coils that come on
//! with it (directly or through each other's contacts) form one group. What stays on after the
//! command is let go (a main contactor that sealed itself in) is kept, so that the commands
//! behind it can be tried too. Coils held by selectors and key switches left on
//! also form a group, the one that pulls in when power comes back. A coil no command reaches (switched by a program, a device model
//! or a sensor) is in no group, and the caller says so.

use std::collections::BTreeSet;

use novo_core::{DeviceId, Netlist, Project, SymbolId};

use crate::coupling::{is_hand_operated, rest_state, settle};
use crate::{PoleState, is_coil};

/// The groups of coils that one command switches together.
#[derive(Debug, Default)]
pub(crate) struct Groups {
    pub together: BTreeSet<BTreeSet<SymbolId>>,
}

/// Commands tried are repeated until nothing new stays on, at most this often.
const PASSES: usize = 6;

/// How much work the search may do, as settles times symbols of the drawing: enough for every
/// command of a machine many times over, and a bound for a very large project, whose coils
/// beyond it are reported as traced to no command.
const WORK: usize = 400_000;

pub(crate) fn pull_in_groups(project: &Project, netlist: &Netlist) -> Groups {
    let mut commands: Vec<(Option<DeviceId>, Vec<SymbolId>)> = Vec::new();
    for symbol in project.symbols().filter(|s| is_hand_operated(project, s)) {
        match commands
            .iter_mut()
            .find(|(d, _)| d.is_some() && *d == symbol.device())
        {
            Some((_, list)) => list.push(symbol.id),
            None => commands.push((symbol.device(), vec![symbol.id])),
        }
    }
    let rest = rest_state(project);
    let forced = BTreeSet::new();
    let mut settles = WORK / project.symbols().count().max(1);
    let run = |poles: &PoleState, held: &BTreeSet<SymbolId>| {
        settle(project, netlist, poles, &forced, held).energized
    };
    let mut poles = rest.clone();
    let mut on = run(&poles, &forced);
    let mut kept: BTreeSet<Vec<SymbolId>> = BTreeSet::new();
    let mut groups = Groups::default();
    let coil = |id: &SymbolId| project.symbol(*id).is_some_and(is_coil);
    for _ in 0..PASSES {
        let mut changed = false;
        for (_, contacts) in &commands {
            if kept.contains(contacts) {
                continue;
            }
            if settles == 0 {
                return groups;
            }
            settles -= 1;
            let mut worked = poles.clone();
            let mut momentary = false;
            for &id in contacts {
                let Some(symbol) = project.symbol(id) else {
                    continue;
                };
                momentary |= symbol.symbol.0.contains("push");
                for group in 0..symbol.pass_through.len() {
                    worked.set(id, group, !rest.is_closed(id, group));
                }
            }
            let pressed = run(&worked, &on);
            let came_on: BTreeSet<SymbolId> =
                pressed.difference(&on).copied().filter(coil).collect();
            if came_on.is_empty() {
                continue;
            }
            groups.together.insert(came_on);
            let released = run(&poles, &pressed);
            if released.is_superset(&on) && released.len() > on.len() {
                // Sealed itself in: what is behind it can be commanded now.
                on = released;
                changed = true;
            } else if !momentary {
                // A selector or handle stays where it was put.
                poles = worked;
                on = pressed;
                kept.insert(contacts.clone());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // A selector or key switch left on holds its coils closed through a power cut: when power
    // comes back, all of them pull in in the same instant.
    let mut left_on = rest.clone();
    let mut any = false;
    for contacts in &kept {
        for &id in contacts {
            let Some(symbol) = project.symbol(id) else {
                continue;
            };
            let path = &symbol.symbol.0;
            if !(path.contains("selector") || path.contains("keyswitch")) {
                continue;
            }
            any = true;
            for group in 0..symbol.pass_through.len() {
                left_on.set(id, group, !rest.is_closed(id, group));
            }
        }
    }
    if any {
        let restored: BTreeSet<SymbolId> =
            run(&left_on, &forced).into_iter().filter(coil).collect();
        if !restored.is_empty() {
            groups.together.insert(restored);
        }
    }
    groups
}
