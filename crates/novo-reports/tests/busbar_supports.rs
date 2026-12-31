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
    assert_eq!(rows[0][8], "unknown", "a set of bars has its own spacing");
    assert_eq!(rows[0][1], "unknown");
    assert!(rows[0][5].contains("no short-circuit current"));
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
    assert!(row[5].contains("phase spacing"), "{row:?}");
}

#[test]
fn a_single_bar_takes_the_distance_to_the_bar_beside_it() {
    let mut p = at_fifty_ka();
    on_every_bar(&mut p, "busbar.bars", novo_core::Value::Int(1));
    assert_eq!(cells(&p)[0][8], "80");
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
            row[5].contains("not larger than the bar is thick"),
            "{row:?}"
        );
    }
}

/// Worked case: 30 x 10 copper, 80 mm between phases, 600 mm, 50 kA. R/X 0.1 gives a peak of
/// 123.5 kA and 33.0 kN/m on the middle phase; four spans of 150 mm carry 4950 N each, so an end
/// support takes 11/28 of that and the most loaded inner support 8/7.
#[test]
fn the_worked_case_gives_the_hand_figures() {
    let mut p = at_fifty_ka();
    with_spacing(&mut p, 80.0);
    let row = &cells(&p)[0];
    assert_eq!(row[1..5], ["5", "150", "1945", "5657"], "{row:?}");
    assert_eq!(row[9], "123.5", "{row:?}");
}

#[test]
fn zero_bars_counts_as_not_given() {
    let mut p = at_fifty_ka();
    on_every_bar(&mut p, "busbar.bars", novo_core::Value::Int(0));
    let row = &cells(&p)[0];
    assert_eq!(row[8], "unknown", "{row:?}");
}

#[test]
fn only_busbars_are_listed_and_a_bar_in_line_is_not_beside_it() {
    let (mut p, id) = cabinet();
    p.transact("rails", |tx| {
        for (kind, x) in [(RailKind::DinRail, 50.0), (RailKind::Busbar, 650.0)] {
            tx.execute(Command::AddRail {
                structure: id,
                x,
                y: 400.0,
                length: 100.0,
                kind,
                vertical: false,
                width: 30.0,
                height: 10.0,
            })?;
        }
        // Another starts exactly where that one ends, lower down: end to end is not alongside.
        tx.execute(Command::AddRail {
            structure: id,
            x: 750.0,
            y: 500.0,
            length: 100.0,
            kind: RailKind::Busbar,
            vertical: false,
            width: 30.0,
            height: 10.0,
        })?;
        Ok(())
    })
    .expect("rails");
    on_every_bar(&mut p, "busbar.bars", novo_core::Value::Int(1));
    let rows = cells(&p);
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows[3][8], "unknown", "{rows:?}");
    assert_eq!(rows[4][8], "unknown", "{rows:?}");
}

#[test]
fn a_whole_number_of_kiloamperes_is_a_current_too() {
    let (mut p, _) = cabinet();
    with_spacing(&mut p, 80.0);
    p.transact("supply", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), novo_core::Value::Int(1));
        })
    })
    .expect("set");
    assert_eq!(cells(&p)[0][9], "2.5");
}

#[test]
fn a_current_under_one_kiloampere_is_a_current_too() {
    let (mut p, _) = cabinet();
    with_spacing(&mut p, 80.0);
    p.transact("supply", |tx| {
        tx.set_info(|info| {
            info.properties.insert(
                "supply.short_circuit_ka".into(),
                novo_core::Value::Float(0.8),
            );
        })
    })
    .expect("set");
    assert_ne!(cells(&p)[0][9], "unknown");
}

/// Two bars are single phase or DC: the whole force, 1 / 0.866 of the three-phase one.
#[test]
fn a_pair_of_bars_carries_the_whole_force() {
    let (p, _) = cabinet();
    let bar = p.all::<novo_core::Rail>().next().unwrap().clone();
    let three = novo_reports::support_plan(&bar, 25.0, 80.0).unwrap();
    let mut pair = bar;
    pair.properties
        .insert("busbar.bars".into(), novo_core::Value::Int(2));
    let two = novo_reports::support_plan(&pair, 25.0, 80.0).unwrap();
    assert!(two.span_mm <= three.span_mm, "{two:?} {three:?}");
    let per_mm = |s: &novo_reports::SupportPlan| {
        s.end_force_n
            / s.span_mm
            / match s.count {
                2 => 0.5,
                3 => 3.0 / 8.0,
                4 => 2.0 / 5.0,
                _ => 11.0 / 28.0,
            }
    };
    let ratio = per_mm(&two) / per_mm(&three);
    assert!((ratio - 2.0 / 3f64.sqrt()).abs() < 1e-6, "{ratio}");
}
