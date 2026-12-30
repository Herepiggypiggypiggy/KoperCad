//! Repairs what the "Wire size at terminal" rows report about a block of the
//! shared ladder: every terminal whose block is too small gets one that holds
//! its conductor and protective device, and its strip takes that much more
//! rail. The generators run it on their own drawings; a person runs it from
//! the row's right-click menu.

use novo_core::{
    CabinetPlacement, CabinetPlacementId, Device, DeviceId, PartId, Rail, RailId, Result, Terminal,
    TerminalKind, Tx, Value,
};
use novo_parts::{Catalog, PE_STUD, pick_terminal};

use crate::undersized_blocks;

/// The project's part for a maker and order number, taken from the starter
/// catalogue on first use.
fn part(tx: &mut Tx<'_>, catalog: &Catalog, maker: &str, order: &str) -> Result<PartId> {
    let held = tx
        .project()
        .parts()
        .find(|p| p.manufacturer == maker && p.order_number == order)
        .map(|p| p.id);
    if let Some(id) = held {
        return Ok(id);
    }
    let id = tx.add_part(maker, order)?;
    if let Some(entry) = catalog.find(maker, order) {
        let model = entry.to_model(id);
        tx.update::<novo_core::Part>(id, |p| *p = model)?;
    }
    Ok(id)
}

/// Moves whatever stands after `strip` on its rail by `delta`, so the wider
/// strip does not lie over its neighbour, and lengthens the rail if the plate
/// has the room. A rail that cannot grow is left for the layout checks to say.
fn make_room(tx: &mut Tx<'_>, strip: DeviceId, delta: f64) -> Result<()> {
    let project = tx.project();
    let Some((rail, from)) = project
        .all::<CabinetPlacement>()
        .find(|p| p.device == strip)
        .and_then(|p| Some((p.rail?, p.rail_offset?)))
    else {
        return Ok(());
    };
    if project.all::<Rail>().any(|r| r.id == rail && r.vertical) {
        return Ok(());
    }
    let after: Vec<CabinetPlacementId> = project
        .all::<CabinetPlacement>()
        .filter(|p| p.rail == Some(rail) && p.rail_offset.is_some_and(|o| o > from))
        .map(|p| p.id)
        .collect();
    for id in after {
        tx.update::<CabinetPlacement>(id, |p| {
            p.x += delta;
            p.rail_offset = p.rail_offset.map(|o| o + delta);
        })?;
    }
    lengthen(tx, rail)
}

/// Grows a level rail to its devices plus the end allowance, as far as the
/// plate margin and an upright duct to the right of it allow.
fn lengthen(tx: &mut Tx<'_>, rail: RailId) -> Result<()> {
    let project = tx.project();
    let Some(cab) = project.get::<Rail>(rail).map(|r| r.structure) else {
        return Ok(());
    };
    let Some(layout) = novo_layout::model::load(project, cab) else {
        return Ok(());
    };
    let Some(level) = layout.rails.iter().find(|r| r.id == rail.raw()) else {
        return Ok(());
    };
    let used = layout
        .placements
        .iter()
        .filter(|p| p.rail == Some(level.id))
        .map(|p| p.footprint().right())
        .fold(level.x, f64::max);
    let need = used + novo_layout::stock::RAIL_END_MM - level.x;
    if need <= level.length + 1e-9 {
        return Ok(());
    }
    let room = layout
        .ducts
        .iter()
        .filter(|d| d.vertical)
        .map(|d| d.footprint())
        .filter(|f| f.x > level.x && f.y < level.y && f.bottom() > level.y)
        .map(|f| f.x)
        .fold(layout.plate.usable().right(), f64::min);
    if level.x + need <= room + 1e-9 {
        tx.update::<Rail>(rail, |r| r.length = need)?;
    }
    Ok(())
}

/// Puts a block large enough on every terminal that has a smaller one and
/// returns how many changed. A conductor larger than any block of the ladder
/// leaves its terminal as it is, for the checks to keep reporting. In a
/// generator, run it before the cabinet is sized and laid out.
pub fn use_larger_blocks(tx: &mut Tx<'_>) -> Result<usize> {
    let needs = undersized_blocks(tx.project());
    if needs.is_empty() {
        return Ok(0);
    }
    let catalog = Catalog::starter();
    let mut changed = 0;
    for (id, need) in needs {
        let Some(terminal) = tx.project().terminal(id) else {
            continue;
        };
        let (strip, kind) = (terminal.strip, terminal.kind);
        let pe = kind == TerminalKind::ProtectiveEarth;
        // The PE conductor carries no protected current of its own.
        let Some(size) = pick_terminal(need.conductor_mm2, need.protection_a.filter(|_| !pe))
        else {
            continue;
        };
        let (maker, order) = match size.order_number(kind) {
            Some(order) => ("Phoenix Contact", order),
            None if pe => PE_STUD,
            None => continue,
        };
        let old_width = novo_terminals::terminal_part(tx.project(), id)
            .and_then(|p| tx.project().part(p))
            .and_then(|p| novo_parts::ladder_width_mm(&p.manufacturer, &p.order_number));
        let part = part(tx, &catalog, maker, order)?;
        tx.update::<Terminal>(id, |t| t.part = Some(part))?;
        if let (Some(old), Some(new)) = (old_width, novo_parts::ladder_width_mm(maker, order)) {
            tx.update::<Device>(strip, |d| {
                if let Some(Value::Float(w)) = d.properties.get_mut("width_mm") {
                    *w += new - old;
                }
            })?;
            make_room(tx, strip, new - old)?;
        }
        changed += 1;
    }
    Ok(changed)
}
