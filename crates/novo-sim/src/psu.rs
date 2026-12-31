//! What each DC power supply delivers against what it is rated for.

use novo_core::{Endpoint, Netlist, PotentialId, Project, SymbolId};

use crate::Settled;
use crate::network::{Analysis, number};

/// One powered supply's output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupplyLoad {
    pub symbol: SymbolId,
    /// What the drawn loads take from its positive output, A; `None` when the drawing does not
    /// state the voltages a current needs.
    pub current: Option<f64>,
    /// Its `output_current_a` (or `rated_current_a`), when stated.
    pub rating: Option<f64>,
    /// Its own input is live. A supply without mains delivers nothing, though its `L+` may
    /// carry the potential from a supply beside it.
    pub powered: bool,
}

impl SupplyLoad {
    pub fn overloaded(&self) -> bool {
        self.rating
            .zip(self.current)
            .is_some_and(|(r, i)| i > r * 1.000_001)
    }
}

/// The supplies whose `L+` carries a potential, with the current that potential delivers.
pub fn loading(
    project: &Project,
    netlist: &Netlist,
    settled: &Settled,
    analysis: &Analysis,
) -> Vec<SupplyLoad> {
    let gates = crate::converter_gates(project, netlist);
    let mut loads: Vec<(PotentialId, SupplyLoad)> = project
        .symbols()
        .filter(|s| s.symbol.0.contains("/supplies/power_supply"))
        .filter_map(|s| {
            let pin = s.pins.iter().position(|p| p.name == "L+")?;
            let potential = settled
                .solution
                .of(netlist, Endpoint::pin(s.id, pin as u16))
                .potential()?;
            let current = analysis
                .supplies
                .iter()
                .find(|f| f.potential == potential)
                .map(|f| f.current);
            let powered = gates.iter().find(|g| g.symbol == s.id).is_none_or(|g| {
                g.inputs
                    .iter()
                    .all(|&n| !matches!(settled.solution.nets[n], crate::Live::Dead))
            });
            Some((
                potential,
                SupplyLoad {
                    symbol: s.id,
                    current,
                    rating: number(project, s, &["output_current_a", "rated_current_a"])
                        .filter(|r| *r > 0.0),
                    powered,
                },
            ))
        })
        .collect();
    // Supplies in parallel on one potential share its current, evenly as far as anyone can tell.
    for i in 0..loads.len() {
        let beside = loads
            .iter()
            .filter(|(p, l)| *p == loads[i].0 && l.powered)
            .count();
        loads[i].1.current = loads[i].1.current.map(|c| c / beside.max(1) as f64);
    }
    loads.into_iter().map(|(_, load)| load).collect()
}
