//! Selectivity by time delay: a breaker with an electronic trip unit
//! upstream, read from the device properties.

use novo_checks::protection::devices::MakerTables;
use novo_checks::protection::map::{CellClass, SelectivityMap};
use novo_checks::protection::model::{SUPPLY_SHORT_CIRCUIT_KA, Study};
use novo_checks::protection::selectivity::Settings;
use novo_core::{Device, DeviceId, Document, Value};
use novo_tests::distribution_board;

fn set(doc: &mut Document, device: DeviceId, props: &[(&str, &str)]) {
    doc.transact("set", |tx| {
        tx.update::<Device>(device, |d| {
            for (k, v) in props {
                let value = v
                    .parse::<f64>()
                    .map_or_else(|_| Value::Text((*v).to_owned()), Value::Float);
                d.properties.insert((*k).to_string(), value);
            }
        })
    })
    .unwrap();
}

/// -Q1 (63 A) over -Q2 (16 A, 25 kA) with `supply_ka` at the board.
fn board(q1: &[(&str, &str)], supply_ka: f64) -> (Document, novo_tests::Board) {
    let mut doc = Document::default();
    let b = distribution_board(&mut doc).unwrap();
    set(&mut doc, b.q1, &[("breaking_capacity_ka", "50")]);
    set(
        &mut doc,
        b.q2,
        &[("breaking_capacity_ka", "25"), ("trip_curve", "C")],
    );
    set(&mut doc, b.q1, q1);
    doc.transact("supply", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert(SUPPLY_SHORT_CIRCUIT_KA.into(), Value::Float(supply_ka));
        })
    })
    .unwrap();
    (doc, b)
}

fn cell_of(doc: &Document, b: &novo_tests::Board) -> (Study, usize, usize, SelectivityMap) {
    let project = doc.project();
    let study = Study::read(project, &project.netlist());
    let up = study.devices.iter().position(|d| d.id == b.q1).unwrap();
    let down = study.devices.iter().position(|d| d.id == b.q2).unwrap();
    let map = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    (study, up, down, map)
}

const DELAYED: &[(&str, &str)] = &[
    ("trip_unit", "electronic"),
    ("setting_a", "63"),
    ("tr_s", "12"),
    ("isd", "8"),
    ("tsd_s", "0.3"),
    ("icw_ka", "20"),
];

#[test]
fn a_delayed_upstream_unit_is_selective_by_time_up_to_its_withstand() {
    let (doc, b) = board(DELAYED, 10.0);
    let (study, up, down, map) = cell_of(&doc, &b);
    assert!(study.devices[up].short_time);
    assert_eq!(study.devices[up].device.icw_a, Some(20_000.0));
    let cell = map.get(up, down).unwrap();
    assert!(cell.by_delay);
    assert_eq!(cell.icw_ka, Some(20.0));
    assert_eq!(cell.class, CellClass::Selective, "{:?}", cell.selectivity);
    assert!(cell.is_estimate());
}

#[test]
fn above_the_withstand_the_delay_cannot_be_relied_on() {
    let (doc, b) = board(DELAYED, 30.0);
    let (_, up, down, map) = cell_of(&doc, &b);
    let cell = map.get(up, down).unwrap();
    assert!(cell.by_delay);
    assert_ne!(cell.class, CellClass::Selective);
    assert!(
        (cell.selectivity.limit_a - 20_000.0).abs() < 1.0,
        "{:?}",
        cell.selectivity
    );
}

#[test]
fn a_missing_withstand_is_listed_not_invented() {
    let props: Vec<(&str, &str)> = DELAYED
        .iter()
        .copied()
        .filter(|(k, _)| *k != "icw_ka")
        .collect();
    let (doc, b) = board(&props, 10.0);
    let (study, up, down, map) = cell_of(&doc, &b);
    assert!(study.devices[up].device.icw_a.is_none());
    assert!(
        study.devices[up]
            .assumed
            .iter()
            .any(|a| a.contains("icw_ka")),
        "{:?}",
        study.devices[up].assumed
    );
    assert_eq!(map.get(up, down).unwrap().icw_ka, None);
}

#[test]
fn without_a_delay_there_is_no_time_basis() {
    let (doc, b) = board(
        &[
            ("trip_unit", "electronic"),
            ("setting_a", "63"),
            ("ii", "10"),
        ],
        10.0,
    );
    let (study, up, down, map) = cell_of(&doc, &b);
    assert!(!study.devices[up].short_time);
    assert!(!map.get(up, down).unwrap().by_delay);
}

#[test]
fn a_plain_miniature_breaker_is_unchanged() {
    let (doc, b) = board(&[], 10.0);
    let (study, up, _, _) = cell_of(&doc, &b);
    assert!(!study.devices[up].short_time);
    assert!(study.devices[up].device.curve.label != "LSI 63 A");
}
