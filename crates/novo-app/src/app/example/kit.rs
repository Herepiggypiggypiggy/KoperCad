//! The drawing kit of the examples lives in `novo_examples::kit` (headless, shared with the spec
//! builder). What stays here is the finishing step that files pages through the outline.

pub(in crate::app) use novo_examples::kit::*;

use novo_core::{MountingPlate, Result as ModelResult, Tx};
use novo_layout::enclosure::Enclosure;

/// What the finishing step of an example needs to know.
pub(in crate::app) struct Finish<'a> {
    pub name: &'a str,
    pub description: &'a str,
    /// The cabinet's location tag (`+CAB`).
    pub cabinet: &'a str,
    pub plate: MountingPlate,
    pub enclosure: Enclosure,
    pub supply_v: f64,
    pub short_circuit_ka: f64,
}

/// What every example does after its pages are drawn, in the order the
/// motor starter does it: files the pages by their tags, numbers the wires,
/// copies catalog data into the parts, plans the cabinet (rails, ducts and
/// places, the same as Place all) and states the supply.
pub(in crate::app) fn finish(tx: &mut Tx<'_>, finish: &Finish<'_>) -> ModelResult<()> {
    settle(tx)?;
    let cab = novo_examples::cabinet::prepare_cabinet(
        tx,
        finish.cabinet,
        finish.plate,
        &finish.enclosure,
    )?;
    novo_examples::cabinet::plan_cabinet(tx, cab)?;
    state_supply(
        tx,
        finish.name,
        finish.description,
        finish.supply_v,
        finish.short_circuit_ka,
    )
}

/// The steps of [`finish`] before the cabinet: files the pages, declares the sources, numbers the
/// wires and gives the parts their catalog data.
pub(in crate::app) fn settle(tx: &mut Tx<'_>) -> ModelResult<()> {
    crate::app::outline::tree::auto_file(tx)?;
    // Sources the examples did not draw as feeds: PLC output channels carry their card's supply.
    let catalog = novo_editor::Catalog::builtin();
    novo_editor::sources::declare_all(tx, &catalog)?;
    // A supply gives way to the +24V and 0V feeds the example drew on its outputs.
    novo_editor::sources::refresh(tx, &catalog)?;
    novo_numbering::number_new_wires(tx)?;
    novo_examples::cabinet::give_parts_their_data(tx)
}
