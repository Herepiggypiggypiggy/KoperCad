//! A second wire between two pins and a wire across a one- or two-pin
//! device are flagged; the editor refuses both, so they come from imports.

use novo_checks::{ProblemKind, check};
use novo_core::*;

fn lamp(tx: &mut Tx<'_>, page: PageId, tag: &str, x: f64) -> Result<SymbolId> {
    let device = tx.add_device(DeviceTag::parse(tag)?, "")?;
    tx.place_symbol(
        page,
        "iec/signalling/lamp",
        Placement::at(Point::new(x, 40.0)),
        vec![Pin::new("X1", 0.0, 0.0), Pin::new("X2", 0.0, 8.0)],
        SymbolRole::Device { device, main: true },
    )
}

fn flagged(project: &Project) -> Vec<novo_checks::Problem> {
    check(project)
        .into_iter()
        .filter(|p| p.kind == ProblemKind::RedundantWire)
        .collect()
}

#[test]
fn duplicate_and_shorting_wires_are_flagged_once_each() {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let a = lamp(tx, page, "-P1", 0.0)?;
            let b = lamp(tx, page, "-P2", 60.0)?;
            tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
            tx.connect(Endpoint::pin(b, 0), Endpoint::pin(a, 1))?;
            tx.connect(Endpoint::pin(a, 0), Endpoint::pin(a, 1))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(flagged(&project).len(), 2);
}

#[test]
fn one_wire_between_two_pins_is_fine() {
    let mut project = Project::default();
    project
        .transact("build", |tx| {
            let page = tx.add_page("1")?;
            let a = lamp(tx, page, "-P1", 0.0)?;
            let b = lamp(tx, page, "-P2", 60.0)?;
            tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
            Ok(())
        })
        .unwrap();
    assert!(flagged(&project).is_empty());
}
