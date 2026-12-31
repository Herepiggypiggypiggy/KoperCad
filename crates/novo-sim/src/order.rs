//! The order in which things switch when a circuit is worked: the hand moves a button, the
//! contacts it feeds move, coils pull in or drop out, their contacts move, and so on. The
//! solver settles a circuit in exactly these rounds; this reads them off.
//!
//! An ideal order, not a measurement: every device takes the same no time, so changes of one
//! round are listed together, and contact bounce, operate times and races between a make and a
//! break contact of one relay are not modelled.

use std::collections::BTreeSet;

use novo_core::{Netlist, Project, SymbolId};

use crate::coupling::settle_observed;
use crate::{Clock, Faults, PoleState};

/// What one symbol does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Closes,
    Opens,
    /// A changeover moves to its other path.
    ChangesOver,
    PullsIn,
    DropsOut,
}

/// One change, and the round it happens in (from 1; equal rounds happen together).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchStep {
    pub round: usize,
    pub symbol: SymbolId,
    pub change: Change,
}

/// The changes from a solution (`before_poles`, `before_coils`) to the one the circuit settles
/// in with the hand-set `manual` poles. `clock` is the clock as it stood before that solve; pass
/// a copy, because it moves like in [`crate::settle_timed`].
#[allow(clippy::too_many_arguments)]
pub fn switching_order(
    project: &Project,
    netlist: &Netlist,
    before_poles: &PoleState,
    before_coils: &BTreeSet<SymbolId>,
    manual: &PoleState,
    forced: &BTreeSet<SymbolId>,
    clock: &mut Clock,
    faults: &Faults,
) -> Vec<SwitchStep> {
    let mut steps = Vec::new();
    let mut poles = before_poles.clone();
    let mut coils = before_coils.clone();
    let mut round = 0;
    settle_observed(
        project,
        netlist,
        manual,
        forced,
        before_coils,
        clock,
        faults,
        &mut |next_poles, next_coils| {
            let contacts: Vec<(SymbolId, Change)> = project
                .symbols()
                .filter_map(|s| {
                    let groups = s.pass_through.len();
                    let moved: Vec<usize> = (0..groups)
                        .filter(|&g| poles.is_closed(s.id, g) != next_poles.is_closed(s.id, g))
                        .collect();
                    let &first = moved.first()?;
                    let closes = next_poles.is_closed(s.id, first);
                    let change = if moved
                        .iter()
                        .any(|&g| next_poles.is_closed(s.id, g) != closes)
                    {
                        Change::ChangesOver
                    } else if closes {
                        Change::Closes
                    } else {
                        Change::Opens
                    };
                    Some((s.id, change))
                })
                .collect();
            let dropped = coils.difference(next_coils).map(|&c| (c, Change::DropsOut));
            let pulled = next_coils.difference(&coils).map(|&c| (c, Change::PullsIn));
            let moved_coils: Vec<(SymbolId, Change)> = dropped.chain(pulled).collect();
            for group in [contacts, moved_coils] {
                if group.is_empty() {
                    continue;
                }
                round += 1;
                steps.extend(group.into_iter().map(|(symbol, change)| SwitchStep {
                    round,
                    symbol,
                    change,
                }));
            }
            poles = next_poles.clone();
            coils = next_coils.clone();
        },
    );
    steps
}
