//! The brake relay of a frequency drive whose control terminals are drawn as device pins of the
//! drive: `+24`, `FWD`, `REV` and the relay `RA`/`RC`. The drive closes the relay while it has its
//! supply and a run input is connected to its own `+24` through closed contacts.

use std::collections::BTreeSet;

use novo_core::{Endpoint, Netlist, Project, SymbolId};

use crate::{PoleState, through_closed_poles};

/// The relay pins to join for each of the `powered` drives that has its run command.
pub(crate) fn closed(
    project: &Project,
    netlist: &Netlist,
    state: &PoleState,
    powered: &BTreeSet<SymbolId>,
) -> Vec<(Endpoint, Endpoint)> {
    let mut out = Vec::new();
    for drive in powered {
        let Some(device) = project.symbol(*drive).and_then(|s| s.device()) else {
            continue;
        };
        let pin = |name: &str| {
            project
                .symbols()
                .filter(|s| s.device() == Some(device) && s.pins.len() == 1)
                .find(|s| s.pins[0].name == name)
                .map(|s| Endpoint::pin(s.id, 0))
        };
        let (Some(supply), Some(from), Some(to)) = (pin("+24"), pin("RA"), pin("RC")) else {
            continue;
        };
        let net = |e| netlist.net_of(e).map(|n| n.0 as usize);
        let Some(supply) = net(supply) else {
            continue;
        };
        let mut run: BTreeSet<usize> = ["FWD", "REV"]
            .into_iter()
            .filter_map(|n| pin(n).and_then(net))
            .collect();
        through_closed_poles(project, netlist, state, &mut run);
        if run.contains(&supply) {
            out.push((from, to));
        }
    }
    out
}
