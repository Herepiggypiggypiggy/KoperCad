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
    assert_eq!(rows[0][7], "unknown", "a set of bars has its own spacing");
    assert_eq!(rows[0][1], "unknown");
    assert!(rows[0][9].contains("no short-circuit current"));
}

#[test]
fn a_higher_fault_current_needs_supports_closer_together() {
    let (mut p, _) = cabinet();
    with_spacing(&mut p, 80.0);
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
        cells(p)[0][1].parse::<u32>().expect("a number of supports")
    };
    let low = count(&mut p, 10.0);
    let high = count(&mut p, 50.0);
    assert!(low >= 2 && high > low, "{low} then {high}");
}

/// Puts the property `key` on every busbar.
fn on_every_bar(p: &mut Project, key: &str, value: novo_core::Value) {
    let bars: Vec<novo_core::RailId> = p.all::<novo_core::Rail>().map(|r| r.id).collect();
    p.transact("bar data", |tx| {
        for rail in &bars {
            tx.set_property(*rail, key, Some(value.clone()))?;
        }
        Ok(())
    })
    .expect("set");
}

fn with_spacing(p: &mut Project, mm: f64) {
    on_every_bar(p, "busbar.phase_spacing_mm", mm.into());
}

fn at_fifty_ka() -> Project {
    let (mut p, _) = cabinet();
    p.transact("supply", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 50.0.into());
        })?;
        Ok(())
    })
    .expect("set");
    p
}

#[test]
fn without_a_phase_spacing_a_set_of_bars_is_not_judged() {
    let p = at_fifty_ka();
    let row = &cells(&p)[0];
    assert_eq!(row[1], "unknown");
    assert!(row[9].contains("phase spacing"), "{row:?}");
}

#[test]
fn a_single_bar_takes_the_distance_to_the_bar_beside_it() {
    let mut p = at_fifty_ka();
    on_every_bar(&mut p, "busbar.bars", novo_core::Value::Int(1));
    assert_eq!(cells(&p)[0][7], "80");
}

#[test]
fn an_inner_support_carries_about_three_times_an_end_support() {
    let mut p = at_fifty_ka();
    with_spacing(&mut p, 80.0);
    let row = &cells(&p)[0];
    let count: f64 = row[1].parse().expect("count");
    assert!(count >= 3.0, "{row:?}");
    let end: f64 = row[3].parse().expect("end force");
    let inner: f64 = row[4].parse().expect("inner force");
    // Two to eight spans: between 2.7 and 3.4 times, and never less than a simple span gives.
    assert!(inner > 2.7 * end && inner < 3.4 * end, "{row:?}");
}

#[test]
fn a_phase_spacing_that_makes_the_bars_touch_is_refused() {
    for mm in [5.0, 10.0] {
        let mut p = at_fifty_ka();
        with_spacing(&mut p, mm);
        let row = &cells(&p)[0];
        assert_eq!(row[1], "unknown", "{row:?}");
        assert_eq!(row[4], "unknown", "{row:?}");
        assert!(
            row[9].contains("not larger than the bar is thick"),
            "{row:?}"
        );
    }
}
