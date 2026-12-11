//! Ordering a strip by what its terminals carry: potential or wire number.
//!
//! Both return a full terminal order for [`crate::reorder`], so the edit is
//! one undo step like any other move. The sort is stable: terminals that tie
//! keep their current place.

use std::cmp::Ordering;

use novo_core::{
    DeviceId, Endpoint, Netlist, PotentialKind, Project, TerminalId, TerminalKind, natural_cmp,
};

use crate::strip::{Row, strip_view};

/// How to order a strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderBy {
    /// Supply potentials (+24V, L1, L2, ...) first, then 0V and N, then PE.
    Potential,
    /// The lowest wire number landing on the terminal, numbers by value
    /// (`W2` before `W10`); terminals without a wire number go last.
    WireNumber,
}

/// Where a potential sits along a strip: 0 supplies, 1 return, 2 earth.
pub(crate) fn group_of(kind: PotentialKind) -> u8 {
    match kind {
        PotentialKind::Neutral | PotentialKind::DcNegative => 1,
        PotentialKind::ProtectiveEarth | PotentialKind::Pen => 2,
        PotentialKind::Line | PotentialKind::DcPositive | PotentialKind::Signal => 0,
    }
}

/// The group and potential name of a row: the declared feed, else a
/// potential on the net of any drawing of it, else the terminal kind.
pub(crate) fn potential_key(project: &Project, netlist: &Netlist, row: &Row) -> (u8, String) {
    for &id in &row.terminals {
        let Some(t) = project.terminal(id) else {
            continue;
        };
        let mut found = t.feed;
        if found.is_none() {
            'symbols: for s in project.symbols_of_terminal(id) {
                for pin in 0..s.pins.len() {
                    let end = Endpoint::pin(s.id, pin as u16);
                    if let Some(p) = netlist.net_of(end).and_then(|n| netlist.net(n).potential()) {
                        found = Some(p);
                        break 'symbols;
                    }
                }
            }
        }
        if let Some(p) = found.and_then(|p| project.potential(p)) {
            return (group_of(p.kind), p.name.clone());
        }
    }
    let group = match row.kind {
        TerminalKind::ProtectiveEarth => 2,
        TerminalKind::Neutral => 1,
        _ => 0,
    };
    (group, String::new())
}

/// The lowest wire number among the wires landing on a row, by value.
fn wire_number(project: &Project, row: &Row) -> Option<String> {
    let mut numbers: Vec<String> = row
        .occurrences
        .iter()
        .flat_map(|o| o.internal.wires.iter().chain(&o.external.wires))
        .filter_map(|&w| project.wire(w).and_then(|w| w.number.clone()))
        .filter(|n| !n.is_empty())
        .collect();
    numbers.sort_by(|a, b| natural_cmp(a, b));
    numbers.into_iter().next()
}

/// The terminals of a strip in the order asked for, ready for
/// [`crate::reorder`]. Rows that tie keep their current order.
pub fn ordered_by(project: &Project, strip: DeviceId, by: OrderBy) -> Vec<TerminalId> {
    let mut rows = strip_view(project, strip).rows;
    match by {
        OrderBy::Potential => {
            let netlist = Netlist::build(project);
            let mut keyed: Vec<((u8, String), Row)> = rows
                .into_iter()
                .map(|r| (potential_key(project, &netlist, &r), r))
                .collect();
            keyed.sort_by(|a, b| {
                // Within a group, named potentials by name; terminals with
                // no potential behind them follow.
                a.0.0
                    .cmp(&b.0.0)
                    .then_with(|| match (a.0.1.is_empty(), b.0.1.is_empty()) {
                        (false, false) => natural_cmp(&a.0.1, &b.0.1),
                        (a_empty, b_empty) => a_empty.cmp(&b_empty),
                    })
            });
            rows = keyed.into_iter().map(|(_, r)| r).collect();
        }
        OrderBy::WireNumber => {
            let mut keyed: Vec<(Option<String>, Row)> = rows
                .into_iter()
                .map(|r| (wire_number(project, &r), r))
                .collect();
            keyed.sort_by(|a, b| match (&a.0, &b.0) {
                (Some(x), Some(y)) => natural_cmp(x, y),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            });
            rows = keyed.into_iter().map(|(_, r)| r).collect();
        }
    }
    rows.into_iter().flat_map(|r| r.terminals).collect()
}
