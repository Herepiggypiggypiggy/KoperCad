//! WS-11 acceptance: WORKFLOW.md J5 plus the "Lessons from EPLAN" rows on
//! terminals.

use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, JoinLink, ModelError, PageId, Pin, Placement, Point,
    PotentialKind, Project, Result, SameName, SymbolId, SymbolRole, TerminalKind, TerminalRules,
    Tx, Value, WireId,
};
use novo_terminals::*;

/// The records an edit could touch, to show a refused edit changed nothing.
fn snapshot(
    p: &Project,
) -> (
    Vec<novo_core::Terminal>,
    Vec<novo_core::SymbolInstance>,
    Vec<novo_core::Wire>,
) {
    (
        p.terminals().cloned().collect(),
        p.symbols().cloned().collect(),
        p.wires().cloned().collect(),
    )
}

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

/// A device symbol with pins in a row at `y`, 8 mm apart.
fn row_of_pins(
    tx: &mut Tx<'_>,
    page: PageId,
    device: DeviceId,
    names: &[&str],
    x: f64,
    y: f64,
) -> Result<SymbolId> {
    let pins = names
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, 8.0 * i as f64, 0.0))
        .collect();
    tx.place_symbol(
        page,
        "test/block",
        Placement::at(Point::new(x, y)),
        pins,
        SymbolRole::Device { device, main: true },
    )
}

fn feed(
    tx: &mut Tx<'_>,
    page: PageId,
    potential: novo_core::PotentialId,
    x: f64,
    y: f64,
) -> Result<SymbolId> {
    tx.place_symbol(
        page,
        "iec/connectivity/potential_feed",
        Placement::at(Point::new(x, y)),
        vec![Pin::new("1", 0.0, 0.0)],
        SymbolRole::PotentialFeed { potential },
    )
}

struct Motor {
    page: PageId,
    wires: Vec<WireId>,
}

/// Contactor `-K1` at y = 20 wired straight down to motor `-M1` at y = 100:
/// L1, L2, L3 and PE, x = 40, 48, 56, 64.
fn motor_circuit(tx: &mut Tx<'_>) -> Result<Motor> {
    let page = tx.add_page("1")?;
    let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
    let l1 = tx.add_potential("L1", PotentialKind::Line)?;
    let k1 = tx.add_device(tag("-K1"), "Contactor")?;
    let m1 = tx.add_device(tag("-M1"), "Motor")?;
    let k = row_of_pins(tx, page, k1, &["2", "4", "6"], 40.0, 20.0)?;
    let m = row_of_pins(tx, page, m1, &["U1", "V1", "W1", "PE"], 40.0, 100.0)?;
    let pe_feed = feed(tx, page, pe, 64.0, 20.0)?;
    let l1_feed = feed(tx, page, l1, 40.0, 10.0)?;
    tx.connect(Endpoint::pin(l1_feed, 0), Endpoint::pin(k, 0))?;
    let mut wires = Vec::new();
    for i in 0..3u16 {
        wires.push(tx.connect(Endpoint::pin(k, i), Endpoint::pin(m, i))?);
    }
    wires.push(tx.connect(Endpoint::pin(pe_feed, 0), Endpoint::pin(m, 3))?);
    Ok(Motor { page, wires })
}

fn drops(wires: &[WireId], y: f64, project: &Project) -> Vec<Drop> {
    wires
        .iter()
        .map(|&w| {
            let x = project
                .endpoint_position(project.wire(w).unwrap().from)
                .unwrap()
                .x;
            Drop {
                wire: w,
                at: Point::new(x, y),
            }
        })
        .collect()
}

mod blocks;
mod duplicates;
mod ordering;
use duplicates::*;
mod placing;
use placing::*;
mod proposals;
mod rename_and_kind;
mod renumber;
use renumber::*;
mod strips_and_nets;
mod styles_and_gate1;
