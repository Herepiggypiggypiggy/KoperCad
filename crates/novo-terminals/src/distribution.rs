//! The distribution view of a strip: what the blocks carry, by potential.
//!
//! The terminal diagram lists every clamp with its internal and external
//! designations, which suits feed-through terminals that bring field
//! devices into a cabinet. For power distribution inside the cabinet (a
//! 24 V or 0 V bar, a comb, a chain of bridged clamps) the useful answer is
//! different: per potential, which blocks, how many positions each has, how
//! many are used, what they feed and how many are left. This is that view,
//! built from the same strip rows and the same physical blocks
//! ([`crate::blocks`]) the bill of materials counts, so the numbers agree.

use std::collections::HashMap;

use novo_core::{BlockShape, DeviceId, Netlist, Project, TerminalId};

use crate::blocks::{Block, blocks};
use crate::order::potential_key;
use crate::strip::{Row, strip_view};

/// One physical block in the distribution view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributionRow {
    /// The potential the block carries (`+24V`, `0V`, `PE`); empty when
    /// nothing says.
    pub potential: String,
    /// Where it sits: 0 supplies, 1 returns, 2 earth.
    pub group: u8,
    /// Block designation along the strip (`3` or `3-5`).
    pub block: String,
    /// What it is: `bar`, `chain`, `comb`, `stack`, or `clamp` for a single
    /// one-position terminal.
    pub shape: &'static str,
    /// The article (order number, else type number), if the block has one.
    pub article: String,
    pub positions: u32,
    /// Clamps the block is built from (fewer than `positions` when partial).
    pub fitted: u32,
    /// Positions with something wired to them.
    pub used: u32,
    /// Positions left (`positions - used`).
    pub free: u32,
    /// The block has fewer clamps than its article has positions.
    pub partial: bool,
    /// What the block feeds or is fed from: distinct designations, in first
    /// seen order.
    pub loads: Vec<String>,
    /// Numbers of the wires landing on the block.
    pub wires: Vec<String>,
    /// Pages the block is drawn on.
    pub pages: Vec<String>,
}

/// The shape word of a block.
fn shape_word(block: &Block) -> &'static str {
    match block.shape {
        Some(BlockShape::Chain) => "chain",
        Some(BlockShape::Comb) => "comb",
        Some(BlockShape::Stack) => "stack",
        Some(BlockShape::Bar) => "bar",
        None if block.positions > 1 => "chain",
        None => "clamp",
    }
}

fn distinct(into: &mut Vec<String>, items: impl IntoIterator<Item = String>) {
    for item in items {
        if !item.is_empty() && !into.contains(&item) {
            into.push(item);
        }
    }
}

/// The blocks of a strip grouped by potential: supplies first, then 0V and
/// N, then PE; inside a potential in strip order.
pub fn distribution(project: &Project, strip: DeviceId) -> Vec<DistributionRow> {
    distribution_with(project, strip, &Netlist::build(project))
}

/// [`distribution`] for every strip of the project, building the netlist
/// once (it is the expensive part), in the order of `strips`.
pub fn distribution_all(
    project: &Project,
    strips: &[DeviceId],
) -> Vec<(DeviceId, Vec<DistributionRow>)> {
    let netlist = Netlist::build(project);
    strips
        .iter()
        .map(|&strip| (strip, distribution_with(project, strip, &netlist)))
        .collect()
}

fn distribution_with(
    project: &Project,
    strip: DeviceId,
    netlist: &Netlist,
) -> Vec<DistributionRow> {
    let view = strip_view(project, strip);
    let by_terminal: HashMap<TerminalId, &Row> = view
        .rows
        .iter()
        .flat_map(|r| r.terminals.iter().map(move |&t| (t, r)))
        .collect();
    let mut out: Vec<DistributionRow> = Vec::new();
    for block in blocks(project, strip) {
        let mut rows: Vec<&Row> = Vec::new();
        for id in &block.terminals {
            if let Some(&row) = by_terminal.get(id)
                && !rows.iter().any(|r| std::ptr::eq(*r, row))
            {
                rows.push(row);
            }
        }
        let Some(first) = rows.first() else {
            continue;
        };
        let (group, potential) = potential_key(project, netlist, first);
        let mut loads = Vec::new();
        let mut wires = Vec::new();
        let mut pages = Vec::new();
        let mut wired = 0u32;
        for row in &rows {
            let before = loads.len();
            let targets = row
                .internal_targets()
                .into_iter()
                .chain(row.external_targets());
            distinct(&mut loads, targets.map(|t| t.designation.clone()));
            distinct(
                &mut wires,
                row.occurrences
                    .iter()
                    .flat_map(|o| o.internal.wires.iter().chain(&o.external.wires))
                    .filter_map(|&w| project.wire(w).and_then(|w| w.number.clone())),
            );
            distinct(
                &mut pages,
                row.occurrences
                    .iter()
                    .filter_map(|o| project.page(o.page).map(|p| p.name.clone())),
            );
            if !row.is_spare() || loads.len() > before {
                wired += 1;
            }
        }
        // A bar, comb or stack is one record: its pins used are the things
        // landing on it, at most its pins.
        let used = if block.single {
            (loads.len() as u32).min(block.positions)
        } else {
            wired.min(block.positions.max(block.terminals.len() as u32))
        };
        let positions = block.positions.max(block.terminals.len() as u32);
        let article = block
            .part
            .and_then(|p| project.part(p))
            .map(|p| {
                if p.order_number.is_empty() {
                    p.type_number.clone()
                } else {
                    p.order_number.clone()
                }
            })
            .unwrap_or_default();
        out.push(DistributionRow {
            potential,
            group,
            block: block.designation(project),
            shape: shape_word(&block),
            article,
            positions,
            fitted: block.terminals.len() as u32,
            used,
            free: positions - used,
            partial: block.partial,
            loads,
            wires,
            pages,
        });
    }
    // Stable: strip order survives inside one potential.
    out.sort_by(|a, b| {
        a.group
            .cmp(&b.group)
            .then_with(|| match (a.potential.is_empty(), b.potential.is_empty()) {
                (false, false) => novo_core::natural_cmp(&a.potential, &b.potential),
                (x, y) => x.cmp(&y),
            })
    });
    out
}
