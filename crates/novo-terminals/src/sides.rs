//! Puts the cabinet side of drawn terminals on connection point 1.
//!
//! A terminal's first connection point is its internal side (see [`crate::occurrence`]). A
//! generator that draws the field above a terminal (the incoming supply, a sensor's signal on its
//! way back) therefore has to have point 1 at the bottom, or the terminal diagrams list the two
//! sides swapped.

use std::collections::BTreeSet;

use novo_core::{
    Endpoint, Project, Result, SymbolId, SymbolInstance, SymbolRole, Tx, Wire, WireId,
};

use crate::occurrence::{Target, occurrences};

/// Where a location of field devices starts: `+FLD`, `+FLD1`.
const FIELD_LOCATION: &str = "FLD";
/// The product tag of the incoming supply strip in the generated projects.
const SUPPLY_STRIP: &str = "X0";

fn in_field(project: &Project, target: &Target) -> bool {
    let Some(SymbolRole::Device { device, .. }) =
        project.symbol(target.pin.symbol).map(|s| &s.role)
    else {
        return false;
    };
    project.device(*device).is_some_and(|d| {
        d.tag
            .location
            .last()
            .is_some_and(|l| l.starts_with(FIELD_LOCATION))
    })
}

fn is_supply_feed(project: &Project, target: &Target) -> bool {
    matches!(
        project.symbol(target.pin.symbol).map(|s| &s.role),
        Some(SymbolRole::PotentialFeed { .. })
    )
}

/// Terminal symbols whose connection point 1 faces the field: a field device on the internal side
/// and none on the external side, or the incoming supply entering the supply strip there on the way to a device in the cabinet.
pub fn facing_field(project: &Project) -> Vec<SymbolId> {
    let mut found = BTreeSet::new();
    for terminal in project.terminals() {
        let supply_strip = project
            .device(terminal.strip)
            .is_some_and(|d| d.tag.product.last().is_some_and(|p| p == SUPPLY_STRIP));
        for o in occurrences(project, terminal.id) {
            let field = o.internal.targets.iter().any(|t| in_field(project, t))
                && !o.external.targets.iter().any(|t| in_field(project, t));
            let supply = supply_strip
                && o.internal
                    .targets
                    .iter()
                    .any(|t| is_supply_feed(project, t))
                && !o.external.targets.iter().any(|t| in_field(project, t))
                && o.external.targets.iter().any(|t| {
                    matches!(
                        project.symbol(t.pin.symbol).map(|s| &s.role),
                        Some(SymbolRole::Device { .. } | SymbolRole::Terminal { .. })
                    )
                });
            if (field || supply) && o.internal.pins.len() == 1 && o.external.pins.len() == 1 {
                found.insert(o.symbol);
            }
        }
    }
    found.into_iter().collect()
}

/// Swaps the two connection points of every [`facing_field`] terminal symbol. The points change
/// places and the wires change points, so the drawing looks exactly the same. Returns how many
/// symbols were turned.
pub fn face_cabinet(tx: &mut Tx<'_>) -> Result<usize> {
    let turned = facing_field(tx.project());
    for &id in &turned {
        let Some(symbol) = tx.project().symbol(id) else {
            continue;
        };
        if symbol.pins.len() != 2 {
            continue;
        }
        let swap = |end: Endpoint| match end {
            Endpoint::Pin { symbol, pin } if symbol == id => Endpoint::pin(id, 1 - pin),
            other => other,
        };
        let wires: BTreeSet<WireId> = [0, 1]
            .into_iter()
            .flat_map(|p| tx.project().wires_at(Endpoint::pin(id, p)))
            .collect();
        tx.update::<SymbolInstance>(id, |s| {
            let (offset, direction) = (s.pins[0].offset, s.pins[0].direction);
            s.pins[0].offset = s.pins[1].offset;
            s.pins[0].direction = s.pins[1].direction;
            s.pins[1].offset = offset;
            s.pins[1].direction = direction;
        })?;
        for wire in wires {
            tx.update::<Wire>(wire, |w| {
                w.from = swap(w.from);
                w.to = swap(w.to);
            })?;
        }
    }
    Ok(turned.len())
}
