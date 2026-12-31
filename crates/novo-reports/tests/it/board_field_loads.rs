//! The board documents and the bill of materials of a drawn board: the group device of a
//! circuit is the one of its own board, and a field load is left off the bill only while it
//! carries the generator's placeholder article (strict review of PR 4830).

use novo_core::{DeviceTag, Project, Value};
use novo_reports::board_docs::circuits;
use novo_reports::{BillOfMaterials, Report};

fn device(tx: &mut novo_core::Tx<'_>, tag: &str, props: &[(&str, Value)]) -> novo_core::DeviceId {
    let id = tx
        .add_device(DeviceTag::parse(tag).unwrap(), "Sockets")
        .unwrap();
    for (k, v) in props {
        tx.set_property(id, *k, Some(v.clone())).unwrap();
    }
    id
}

fn text(s: &str) -> Value {
    Value::Text(s.into())
}

/// Group 1 and group 2 each have a device; the circuit in group 1 names -F101 and no other.
#[test]
fn a_circuit_names_the_group_device_of_its_own_group_and_board() {
    let mut p = Project::new("t");
    p.transact("board", |tx| {
        device(tx, "=BRD+CAB-F1", &[("layout.group", text("F101"))]);
        device(
            tx,
            "=BRD+CAB-F101",
            &[
                ("layout.group", text("F101")),
                ("rcd_ma", Value::Float(30.0)),
                ("rcd_type", text("A")),
            ],
        );
        device(
            tx,
            "=BRD+CAB-F102",
            &[
                ("layout.group", text("F102")),
                ("rcd_ma", Value::Float(300.0)),
                ("rcd_type", text("B")),
            ],
        );
        // A circuit with no group and no residual current device of its own names nothing, even
        // though a device without a group key exists that has a rating.
        device(tx, "=BRD+CAB-F2", &[]);
        device(
            tx,
            "=BRD+CAB-F103",
            &[("rcd_ma", Value::Float(30.0)), ("rcd_type", text("A"))],
        );
        // Another board in the same project with the same group key.
        device(
            tx,
            "=OTHER+CAB-F101",
            &[
                ("layout.group", text("F101")),
                ("rcd_ma", Value::Float(100.0)),
                ("rcd_type", text("AC")),
            ],
        );
        Ok(())
    })
    .unwrap();
    let c = circuits(&p);
    assert_eq!(c.len(), 2, "{c:?}");
    assert_eq!(c[0].rcd, "30 mA type A, group F101");
    assert_eq!(c[1].rcd, "", "{:?}", c[1]);
}

/// A load flagged `bom.skip` with a LOAD- article is not bought; with a real article it is.
#[test]
fn a_field_load_is_left_off_the_bill_only_while_it_is_a_placeholder() {
    let mut p = Project::new("t");
    let (load, real) = p
        .transact("loads", |tx| {
            let skip = [("bom.skip", Value::Bool(true))];
            let load = device(tx, "=BRD+FLD-E1", &skip);
            let placeholder = tx.add_part("", "LOAD-SOCKETS")?;
            tx.assign_part(load, placeholder)?;
            let real = device(tx, "=BRD+FLD-E2", &skip);
            let part = tx.add_part("Acme", "SOCKET-1")?;
            tx.assign_part(real, part)?;
            Ok((load, real))
        })
        .unwrap()
        .0;
    let _ = (load, real);
    let bom = format!("{:?}", BillOfMaterials.generate(&p));
    assert!(!bom.contains("LOAD-SOCKETS"), "{bom}");
    assert!(bom.contains("SOCKET-1"), "{bom}");
}
