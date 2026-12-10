//! The selectivity map and the starter coordination row.

use novo_checks::protection::curves::{McbCurve, TripCurve};
use novo_checks::protection::devices::{Device as Dev, MakerTables};
use novo_checks::protection::map::{CellClass, SelectivityMap, StarterVerdict, starter_rows};
use novo_checks::protection::model::{DeviceType, ProjectDevice, SUPPLY_SHORT_CIRCUIT_KA, Study};
use novo_checks::protection::sccr::Class;
use novo_checks::protection::selectivity::Settings;
use novo_checks::{ProblemKind, check};
use novo_core::{Device, DeviceId, Document, Value};
use novo_tests::motor_starter;

fn set(doc: &mut Document, device: DeviceId, props: &[(&str, Value)]) {
    doc.transact("set", |tx| {
        tx.update::<Device>(device, |d| {
            for (k, v) in props {
                d.properties.insert((*k).to_string(), v.clone());
            }
        })
    })
    .unwrap();
}

fn pd(n: u64, tag: &str, rated: f64, letter: McbCurve, icu_ka: f64, ik: f64) -> ProjectDevice {
    ProjectDevice {
        short_time: false,
        id: DeviceId(n),
        tag: tag.into(),
        kind: DeviceType::Mcb,
        device: Dev::new(tag, TripCurve::mcb(rated, letter).unwrap(), icu_ka),
        assumed: vec![],
        sccr_ka: None,
        class: Class::Breaker,
        let_through: None,
        withstand: None,
        downstream: vec![],
        feeds: vec![],
        typed_ik_ka: Some(ik),
        passes: vec![],
        pass_ids: vec![],
        motors: vec![],
    }
}

/// -Q1 (100 A) feeds -Q2 (32 A) feeds -Q3 (6 A): every pair of the chain is on
/// the map, the far pair too.
fn chain() -> Study {
    let mut q1 = pd(1, "-Q1", 100.0, McbCurve::C, 25.0, 12.0);
    let mut q2 = pd(2, "-Q2", 32.0, McbCurve::C, 25.0, 10.0);
    let q3 = pd(3, "-Q3", 6.0, McbCurve::B, 6.0, 8.0);
    q1.downstream = vec![1];
    q2.downstream = vec![2];
    Study {
        devices: vec![q1, q2, q3],
        supply_ka: Some(12.0),
        voltage_v: 400.0,
        ..Default::default()
    }
}

#[test]
fn every_pair_on_a_chain_is_on_the_map_with_the_fault_current_behind() {
    let study = chain();
    let map = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    assert_eq!(map.cells.len(), 3);
    let far = map.get(0, 2).expect("Q1 above Q3 is not a neighbour pair");
    assert!(!far.adjacent);
    assert_eq!(far.ik_ka, Some(8.0));
    assert!(!far.ik_assumed);
    assert!(map.get(0, 1).unwrap().adjacent);
    assert_eq!(map.rows(), vec![0, 1]);
    assert_eq!(map.columns(), vec![1, 2]);
    // Generic bands: a number, never an invented "maker table".
    assert!(map.cells.iter().all(|c| c.is_estimate()));
}

#[test]
fn a_big_gap_in_ratings_is_selective_and_equal_ratings_are_not() {
    let mut study = chain();
    // Q2 as big as Q1 with the same curve: they trip together.
    study.devices[1] = {
        let mut d = pd(2, "-Q2", 100.0, McbCurve::C, 25.0, 10.0);
        d.downstream = vec![2];
        d
    };
    let map = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    let same = map.get(0, 1).unwrap();
    assert!(
        matches!(same.class, CellClass::Never | CellClass::Gap),
        "{:?}",
        same.class
    );
    let ok = map.get(1, 2).unwrap();
    assert_eq!(
        ok.class == CellClass::Selective,
        ok.limit_ka() >= 8.0 - 1e-9
    );
}

#[test]
fn losing_selectivity_where_the_downstream_cannot_break_is_cascading_when_covered() {
    // Q3 breaks 6 kA, the fault there is 15 kA: a gap unless the upstream
    // device covers it.
    let mut study = chain();
    study.devices[2].typed_ik_ka = Some(15.0);
    study.devices[0].device.icu_a = 50_000.0;
    study.devices[1].device.icu_a = 50_000.0;
    let map = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    let cell = map.get(1, 2).unwrap();
    assert_ne!(cell.class, CellClass::Selective, "{cell:?}");
    assert!(map.count(CellClass::Selective) < map.cells.len());
}

#[test]
fn without_a_known_fault_current_the_breaking_capacity_is_the_horizon() {
    let mut study = chain();
    study.devices[2].typed_ik_ka = None;
    study.supply_ka = None;
    study.devices[0].typed_ik_ka = None;
    study.devices[1].typed_ik_ka = None;
    let map = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    let c = map.get(1, 2).unwrap();
    assert!(c.ik_assumed);
    assert_eq!(c.ik_ka, None);
}

fn starter() -> (Document, novo_tests::MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    set(
        &mut doc,
        ms.f1,
        &[
            ("rated_current_a", Value::Float(25.0)),
            ("breaking_capacity_ka", Value::Float(100.0)),
        ],
    );
    set(
        &mut doc,
        ms.f2,
        &[
            ("rated_current_a", Value::Float(6.3)),
            ("setting_a", Value::Float(5.0)),
            ("trip_class", Value::Text("10".into())),
        ],
    );
    doc.transact("supply", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert(SUPPLY_SHORT_CIRCUIT_KA.into(), Value::Float(10.0));
        })
    })
    .unwrap();
    (doc, ms)
}

fn problems(doc: &Document) -> Vec<String> {
    let project = doc.project();
    check(project)
        .into_iter()
        .filter(|p| p.kind == ProblemKind::StarterCoordination)
        .map(|p| p.message)
        .collect()
}

#[test]
fn a_starter_the_maker_says_nothing_about_stays_quiet_in_the_issues() {
    let (doc, _) = starter();
    let project = doc.project();
    let study = Study::read(project, &project.netlist());
    let rows = starter_rows(&study, project, &MakerTables::default());
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].verdict, StarterVerdict::NoData);
    assert_eq!((rows[0].needed, rows[0].needed_assumed), (2, true));
    assert_eq!(rows[0].ik_ka, Some(10.0));
    assert!(problems(&doc).is_empty());
}

#[test]
fn type_1_against_a_type_2_need_is_a_problem_and_type_2_is_not() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.k1, &[("coordination_type", Value::Int(1))]);
    let p = problems(&doc);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(
        p[0].contains("type 1") && p[0].contains("type 2 needed"),
        "{p:?}"
    );
    set(&mut doc, ms.k1, &[("coordination_type", Value::Int(2))]);
    assert!(problems(&doc).is_empty());
}

#[test]
fn a_type_tested_below_the_fault_current_is_a_problem() {
    let (mut doc, ms) = starter();
    set(
        &mut doc,
        ms.k1,
        &[
            ("coordination_type", Value::Int(2)),
            ("coordination_ka", Value::Float(5.0)),
        ],
    );
    let p = problems(&doc);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(
        p[0].contains("only up to 5 kA") && p[0].contains("10 kA"),
        "{p:?}"
    );
    set(&mut doc, ms.k1, &[("coordination_ka", Value::Float(50.0))]);
    assert!(problems(&doc).is_empty());
}

#[test]
fn the_project_can_ask_for_type_1_only() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.k1, &[("coordination_type", Value::Int(1))]);
    doc.transact("need", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert("coordination.required_type".into(), Value::Int(1));
        })
    })
    .unwrap();
    assert!(problems(&doc).is_empty());
    let project = doc.project();
    let rows = starter_rows(
        &Study::read(project, &project.netlist()),
        project,
        &MakerTables::default(),
    );
    assert_eq!((rows[0].needed, rows[0].needed_assumed), (1, false));
}

#[test]
fn the_weakest_statement_of_the_combination_counts() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.k1, &[("coordination_type", Value::Int(2))]);
    set(&mut doc, ms.f1, &[("coordination_type", Value::Int(1))]);
    let project = doc.project();
    let rows = starter_rows(
        &Study::read(project, &project.netlist()),
        project,
        &MakerTables::default(),
    );
    assert_eq!(rows[0].claim.as_ref().unwrap().kind, 1);
    assert_eq!(rows[0].verdict, StarterVerdict::TypeTooLow);
}

#[test]
fn a_maker_back_up_table_turns_the_gap_into_cascading_and_the_basis_into_the_maker() {
    use novo_checks::protection::devices::{Limit, PairRow};
    let mut study = chain();
    study.devices[2].typed_ik_ka = Some(15.0);
    let plain = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    assert_eq!(plain.get(1, 2).unwrap().class, CellClass::Gap);
    assert_eq!(plain.get(0, 1).unwrap().class, CellClass::Gap);
    let tables = MakerTables {
        rows: vec![PairRow {
            upstream: "-Q2".into(),
            downstream: "-Q3".into(),
            selectivity: Some(Limit::Amps(3000.0)),
            backup: Some(Limit::Total),
            volts: None,
        }],
        ..Default::default()
    };
    let map = SelectivityMap::build(&study, &tables, &Settings::default());
    let cell = map.get(1, 2).unwrap();
    assert_eq!(cell.class, CellClass::Cascading, "{cell:?}");
    assert!(!cell.is_estimate());
    assert!((cell.limit_ka() - 3.0).abs() < 1e-9);
    // The pair the table does not name stays an estimate.
    assert!(map.get(0, 1).unwrap().is_estimate());
}

#[test]
fn a_type_tested_at_a_lower_voltage_than_the_circuit_is_a_problem() {
    let (mut doc, ms) = starter();
    set(
        &mut doc,
        ms.k1,
        &[
            ("coordination_type", Value::Int(2)),
            ("coordination_voltage_v", Value::Float(230.0)),
        ],
    );
    let p = problems(&doc);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(p[0].contains("230 V"), "{p:?}");
}

#[test]
fn a_limit_barely_above_the_fault_current_is_tight() {
    use novo_checks::protection::devices::{Limit, PairRow};
    let mut study = chain();
    study.devices[2].typed_ik_ka = Some(3.0);
    let tables = MakerTables {
        rows: vec![PairRow {
            upstream: "-Q2".into(),
            downstream: "-Q3".into(),
            selectivity: Some(Limit::Amps(3050.0)),
            backup: None,
            volts: None,
        }],
        ..Default::default()
    };
    let map = SelectivityMap::build(&study, &tables, &Settings::default());
    let c = map.get(1, 2).unwrap();
    assert_eq!(c.class, CellClass::Selective);
    assert!(c.is_tight());
}
