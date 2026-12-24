//! Circuits added from the floor plan: a breaker on the board drawing, with
//! its supply above and its outgoing terminal below, so the checks find
//! nothing left open.

use novo_core::{
    DeviceId, Endpoint, ModelError, PageId, Placement, Point, PotentialKind, Result, SymbolId,
    SymbolRole, Tx,
};
use novo_editor::catalog::Catalog;
use novo_editor::edit::{self, PlaceOptions};
use novo_editor::geometry::Target;

const TITLE: &str = "Board";
const FIRST_X: f64 = 40.0;
const PITCH: f64 = 24.0;
const ROW_Y: f64 = 80.0;

/// Adds the next breaker to the Board page, making the page when the project
/// has none.
pub(super) fn add_breaker(tx: &mut Tx<'_>) -> Result<DeviceId> {
    let found = tx
        .project()
        .pages()
        .find(|p| p.title == TITLE)
        .map(|p| p.id);
    let page = match found {
        Some(page) => page,
        None => {
            let last = tx.project().pages().map(|p| p.id).last();
            let (page, _) = novo_editor::pages::add_page(tx, last)?;
            tx.update::<novo_core::Page>(page, |p| p.title = TITLE.into())?;
            page
        }
    };
    // One column to the right of what is on the page.
    let right = tx
        .project()
        .symbols()
        .filter(|s| s.page == page)
        .map(|s| s.placement.origin.x)
        .fold(None, |max: Option<f64>, x| {
            Some(max.map_or(x, |m| m.max(x)))
        });
    breaker(tx, page, right.map_or(FIRST_X, |x| x + PITCH), "")
}

/// One circuit at column `x`: supply L1, breaker, outgoing terminal.
pub(super) fn breaker(tx: &mut Tx<'_>, page: PageId, x: f64, name: &str) -> Result<DeviceId> {
    let supply = edit::find_or_add_potential(tx, "L1", PotentialKind::Line, None)?;
    let feed = place(
        tx,
        page,
        "iec/connectivity/potential_feed",
        (x, 56.0),
        Some(supply),
    )?;
    let mcb = place(tx, page, "iec/protection/mcb_1p", (x, ROW_Y), None)?;
    let terminal = place(tx, page, "iec/terminals/terminal", (x, 120.0), None)?;
    wire(tx, page, (feed, 0), (mcb, 0))?;
    wire(tx, page, (mcb, 1), (terminal, 0))?;
    let device = match tx.project().symbol(mcb).map(|s| &s.role) {
        Some(&SymbolRole::Device { device, .. }) => device,
        _ => return Err(refused("the breaker has no device")),
    };
    // Empty until named: the symbol's own description says nothing about a
    // circuit.
    tx.update::<novo_core::Device>(device, |d| d.description = name.into())?;
    Ok(device)
}

pub(super) fn place(
    tx: &mut Tx<'_>,
    page: PageId,
    id: &str,
    at: (f64, f64),
    potential: Option<novo_core::PotentialId>,
) -> Result<SymbolId> {
    let catalog = Catalog::builtin();
    let symbol = catalog
        .get(id)
        .ok_or_else(|| refused(&format!("no symbol {id}")))?;
    let options = PlaceOptions {
        potential,
        ..Default::default()
    };
    edit::place(
        tx,
        page,
        symbol,
        Placement::at(Point::new(at.0, at.1)),
        &options,
    )
}

fn wire(tx: &mut Tx<'_>, page: PageId, from: (SymbolId, u16), to: (SymbolId, u16)) -> Result<()> {
    let end = |tx: &Tx<'_>, (symbol, pin): (SymbolId, u16)| {
        let at = tx
            .project()
            .symbol(symbol)
            .and_then(|s| s.pin_position(pin))
            .ok_or_else(|| refused("a symbol has no such pin"))?;
        Ok::<_, ModelError>(Target::Endpoint(Endpoint::pin(symbol, pin), at))
    };
    let (from, to) = (end(tx, from)?, end(tx, to)?);
    edit::draw_wire(tx, page, from, &[], to)?;
    Ok(())
}

fn refused(reason: &str) -> ModelError {
    ModelError::Refused {
        what: "Floor plan circuit".into(),
        reason: reason.into(),
    }
}
