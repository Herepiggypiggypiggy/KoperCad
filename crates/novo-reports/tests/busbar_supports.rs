//! Busbar supports from the supply's short-circuit current.

use novo_core::{Command, Document, MountingPlate, Project, RailKind, StructureId};
use novo_reports::{BusbarSupports, Report};

fn cabinet() -> (Project, StructureId) {
    let mut p = Project::new("busbars");
    let mut id = None;
    p.transact("cabinet", |tx| {
        let out = tx.execute(Command::AddStructure {
            tag: "+K1".parse().expect("tag"),
            description: String::new(),
            enclosure: true,
        })?;
        let Some(novo_core::AnyId::Structure(s)) = out.first() else {
            unreachable!("a structure was added");
        };
        id = Some(*s);
        tx.execute(Command::SetPlateSize {
            structure: *s,
            plate: Some(MountingPlate {
                width: 800.0,
                height: 1000.0,
                margin: 0.0,
            }),
        })?;
        for y in [100.0, 180.0, 260.0] {
            tx.execute(Command::AddRail {
                structure: *s,
                x: 50.0,
                y,
                length: 600.0,
                kind: RailKind::Busbar,
                vertical: false,
                width: 30.0,
                height: 10.0,
            })?;
        }
        Ok(())
    })
    .expect("cabinet built");
    (p, id.expect("id"))
}

fn cells(p: &Project) -> Vec<Vec<String>> {
    let out = BusbarSupports.generate(p);
    out.sections[0]
        .rows
        .iter()
        .map(|r| r.cells.iter().map(|c| c.to_string()).collect())
        .collect()
}

#[test]
fn without_a_fault_current_nothing_is_guessed() {
    let (p, _) = cabinet();
    let rows = cells(&p);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][3], "80");
    assert_eq!(rows[0][5], "unknown");
    assert!(rows[0][8].contains("no short-circuit current"));
}

#[test]
fn a_higher_fault_current_needs_supports_closer_together() {
    let (mut p, _) = cabinet();
    let count = |p: &mut Project, ka: f64| {
        let mut doc = Document::new(p.clone());
        doc.transact("supply", |tx| {
            tx.set_info(|info| {
                info.properties
                    .insert("supply.short_circuit_ka".into(), ka.into());
            })?;
            Ok(())
        })
        .expect("set");
        *p = doc.project().clone();
        cells(p)[0][5].parse::<u32>().expect("a number of supports")
    };
    let low = count(&mut p, 10.0);
    let high = count(&mut p, 50.0);
    assert!(low >= 2 && high > low, "{low} then {high}");
}
