//! The EMC example (View > EMC view, "Open EMC example"): the motor starter
//! plus a page with a frequency converter, an unshielded motor cable, a PLC
//! with an analog input and a 24 V supply, so every layer of the EMC view has
//! something to show. Illustrative: the layout is a typical bad first draft
//! on purpose (signal wires beside the motor output), not a recommendation.

use novo_core::{
    DeviceTag, Document, Endpoint, Page, Placement, Point, PotentialKind, Result as ModelResult,
    Rotation, SymbolId, Tx,
};
use novo_editor::catalog::Catalog;
use novo_editor::edit::{PlaceOptions, draw_wire, place};
use novo_editor::geometry::Target;

use crate::app::example::build_example_named;

/// What the project is called.
pub(crate) const EMC_EXAMPLE_NAME: &str = "Drive and signals (EMC example)";

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).expect("the demo tags are valid")
}

/// Draws the EMC example into a project that has only its empty first page.
pub(crate) fn build_emc_example(doc: &mut Document) -> ModelResult<novo_core::ChangeSet> {
    let catalog = Catalog::builtin();
    build_example_named(doc, EMC_EXAMPLE_NAME, |tx| draw(tx, &catalog))
}

fn put(
    tx: &mut Tx<'_>,
    catalog: &Catalog,
    page: novo_core::PageId,
    key: &str,
    at: (f64, f64),
    parent: Option<&str>,
) -> ModelResult<SymbolId> {
    let symbol = catalog.get(key).expect("the symbol is in the library");
    let mut options = PlaceOptions::new();
    options.parent = parent.map(tag);
    let placement = Placement {
        origin: Point::new(at.0, at.1),
        rotation: Rotation::R0,
        mirrored: false,
    };
    place(tx, page, symbol, placement, &options)
}

fn wire(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    a: (SymbolId, u16),
    b: (SymbolId, u16),
) -> ModelResult<novo_core::WireId> {
    let target = |tx: &Tx<'_>, (symbol, pin): (SymbolId, u16)| {
        let end = Endpoint::pin(symbol, pin);
        let at = tx
            .project()
            .endpoint_position(end)
            .expect("the pin has a position");
        Target::Endpoint(end, at)
    };
    let (from, to) = (target(tx, a), target(tx, b));
    draw_wire(tx, page, from, &[], to)
}

fn draw(tx: &mut Tx<'_>, catalog: &Catalog) -> ModelResult<()> {
    let page = tx.add_page("3")?;
    tx.update::<Page>(page, |p| {
        p.title = "Drive and signals".into();
        p.structure = tag("=A1+CAB");
    })?;
    // The starter already declares the three phases (its feeds enter at -X0): the drive page
    // hangs its feeds on the same potentials, so a name is never two potentials.
    let phase = |tx: &mut Tx<'_>, name: &str| -> ModelResult<novo_core::PotentialId> {
        let known = tx
            .project()
            .potentials()
            .find(|p| p.name == name)
            .map(|p| p.id);
        match known {
            Some(id) => Ok(id),
            None => tx.add_potential(name, PotentialKind::Line),
        }
    };
    let l1 = phase(tx, "L1")?;
    let l2 = phase(tx, "L2")?;
    let l3 = phase(tx, "L3")?;
    let feeds = [l1, l2, l3].map(|potential| {
        let mut options = PlaceOptions::new();
        options.potential = Some(potential);
        options
    });
    let feed_symbol = catalog
        .get("iec/connectivity/potential_feed")
        .expect("the feed symbol is in the library");
    let mut feed_ids = Vec::new();
    for (i, options) in feeds.iter().enumerate() {
        let placement = Placement::at(Point::new(40.0 + 8.0 * i as f64, 20.0));
        feed_ids.push(place(tx, page, feed_symbol, placement, options)?);
    }

    let drive = put(
        tx,
        catalog,
        page,
        "iec/drives/frequency_converter",
        (40.0, 40.0),
        Some("=A1+CAB-U1"),
    )?;
    for (i, feed) in feed_ids.iter().enumerate() {
        wire(tx, page, (*feed, 0), (drive, i as u16))?;
    }

    // The motor cable leaves through a terminal strip: U, V, W and PE.
    let mut motor_out = Vec::new();
    for (i, key) in [
        "iec/terminals/terminal",
        "iec/terminals/terminal",
        "iec/terminals/terminal",
        "iec/terminals/terminal_pe",
    ]
    .iter()
    .enumerate()
    {
        motor_out.push(put(
            tx,
            catalog,
            page,
            key,
            (40.0 + 8.0 * i as f64, 100.0),
            None,
        )?);
    }
    // Drive pins: L1 L2 L3 PE U V W PE2.
    let mut motor_wires = Vec::new();
    for (terminal, pin) in motor_out.iter().zip([4u16, 5, 6, 7]) {
        motor_wires.push(wire(tx, page, (drive, pin), (*terminal, 0))?);
    }
    // An unshielded four-core cable: the first draft the EMC cards start from.
    let cable = tx.add_cable(
        tag("=A1+CAB-W2"),
        ["U", "V", "W", "PE"]
            .iter()
            .map(|n| novo_core::CableCore::new(*n))
            .collect(),
    )?;
    for (core, wire) in motor_wires.iter().enumerate() {
        tx.assign_core(cable, core, Some(*wire))?;
    }

    // 24 V supply, PLC and one analog input, with its field terminal.
    let supply = put(
        tx,
        catalog,
        page,
        "iec/supplies/power_supply_dc",
        (140.0, 40.0),
        Some("=A1+CAB-G1"),
    )?;
    let cpu = put(
        tx,
        catalog,
        page,
        "iec/plc/cpu",
        (200.0, 40.0),
        Some("=A1+CAB-A1"),
    )?;
    // Supply pins: L N PE L+ M. CPU pins: L+ M PE P1 P2 A B SH.
    wire(tx, page, (supply, 3), (cpu, 0))?;
    wire(tx, page, (supply, 4), (cpu, 1))?;
    let input = put(
        tx,
        catalog,
        page,
        "iec/plc/analog_input",
        (200.0, 80.0),
        Some("=A1+CAB-A2"),
    )?;
    let signal = put(
        tx,
        catalog,
        page,
        "iec/terminals/terminal",
        (120.0, 100.0),
        None,
    )?;
    wire(tx, page, (input, 0), (signal, 0))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The net classes lesson starts from the EMC example; `UPDATE_LESSONS=1`
    /// rewrites its `project.json`.
    #[test]
    fn the_emc_net_classes_lesson_project_is_the_emc_example() {
        let mut doc = Document::default();
        build_emc_example(&mut doc).unwrap();
        let json = format!("{}\n", doc.project().to_json());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/lessons/emc-net-classes/project.json");
        if std::env::var_os("UPDATE_LESSONS").is_some() {
            std::fs::write(&path, &json).unwrap();
            return;
        }
        let on_disk = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}. Run with UPDATE_LESSONS=1", path.display()));
        assert!(
            on_disk == json,
            "{} is out of date. Run: UPDATE_LESSONS=1 cargo test -p novo-app --lib emc::demo",
            path.display()
        );
        assert!(json.len() < 400 * 1024, "{} bytes", json.len());
    }

    #[test]
    fn the_emc_example_builds_and_has_a_drive_a_plc_and_wires() {
        let mut doc = Document::default();
        build_emc_example(&mut doc).unwrap();
        let project = doc.project();
        for t in ["-U1", "-A1", "-A2", "-G1"] {
            assert!(
                project.devices().any(|d| d.tag.to_string().ends_with(t)),
                "no device {t}"
            );
        }
        assert!(
            project.wires().count() >= 12,
            "{} wires",
            project.wires().count()
        );
    }
}
