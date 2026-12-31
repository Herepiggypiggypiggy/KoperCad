//! A drive's own-supply statement that the simulation cannot follow is a problem, not silence.

use novo_checks::{ProblemKind, check};
use novo_core::*;

fn found(stated: Option<&str>) -> Vec<String> {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let device = tx.add_device(DeviceTag::parse("-U21").unwrap(), "")?;
        if let Some(stated) = stated {
            tx.update::<Device>(device, |d| {
                d.properties.insert(
                    novo_sim::OWN_SUPPLY_KEY.to_owned(),
                    Value::Text(stated.to_owned()),
                );
            })?;
        }
        Ok(())
    })
    .unwrap();
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::OwnSupplyIgnored)
        .map(|p| p.message)
        .collect()
}

#[test]
fn a_statement_on_a_device_that_is_no_wired_drive_is_reported() {
    assert!(found(None).is_empty());
    let messages = found(Some("24V.U21"));
    assert_eq!(messages.len(), 1, "{messages:?}");
    assert!(messages[0].contains("-U21"), "{messages:?}");
    assert!(messages[0].contains("own_supply"), "{messages:?}");
}

#[test]
fn the_editor_and_the_simulation_name_the_same_property() {
    assert_eq!(
        novo_wiring::edit::SUPPLY_STATEMENT_KEY,
        novo_sim::OWN_SUPPLY_KEY
    );
}
