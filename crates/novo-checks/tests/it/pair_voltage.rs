//! The voltage a maker's pair table was tested at.

use novo_checks::protection::devices::{Limit, MakerTables};
use novo_checks::protection::map::{SelectivityMap, StarterVerdict, starter_rows};
use novo_checks::protection::model::{SUPPLY_SHORT_CIRCUIT_KA, Study};
use novo_checks::protection::pairs::{parse_coordination, parse_limits, project_tables};
use novo_checks::protection::selectivity::Settings;
use novo_core::{Device, DeviceId, Document, Value};
use novo_tests::motor_starter;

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

#[test]
fn entries_carry_a_tested_voltage_in_either_order() {
    let l = parse_limits("NSX100=6@400V; NSX100=4@690").unwrap();
    assert_eq!(
        l[0],
        ("NSX100".to_owned(), Limit::Amps(6000.0), Some(400.0))
    );
    assert_eq!(l[1].2, Some(690.0));
    assert!(parse_limits("NSX100=6@1V").unwrap_err().contains("voltage"));
    let c = parse_coordination("3RV=2@50kA@400V; X=1@400V; Y=2@25").unwrap();
    assert_eq!(c[0], ("3RV".to_owned(), 2, Some(50.0), Some(400.0)));
    assert_eq!((c[1].2, c[1].3), (None, Some(400.0)));
    assert_eq!((c[2].2, c[2].3), (Some(25.0), None));
}

#[test]
fn csv_lines_may_end_in_the_voltage() {
    let t = MakerTables::from_csv(
        "selective,U,D,6,400V\nselective,U,D,4,690V\ncoordination,S,C,2,50,400V\ncoordination,S,C,1,,690V\n",
    )
    .unwrap();
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.coordination.len(), 2);
    assert_eq!(t.coordination[1].ka, None);
    assert_eq!(t.coordination[1].volts, Some(690.0));
    assert!(MakerTables::from_csv("selective,U,D,6,40000000V").is_err());
}

#[test]
fn the_row_tested_at_the_lowest_sufficient_voltage_applies() {
    let t = MakerTables::from_csv(
        "selective,U,D,6,400V\nselective,U,D,4,690V\nselective,U,D,9\nbackup,U,D,25,690V\n",
    )
    .unwrap();
    // 400 V circuit: the 400 V row. 690 V: the 690 V row. 500 V: 690 V.
    let r = |v: f64| t.at_voltage(v).row("U", "D").unwrap().clone();
    assert_eq!(r(400.0).selectivity, Some(Limit::Amps(6000.0)));
    assert_eq!(r(230.0).selectivity, Some(Limit::Amps(6000.0)));
    assert_eq!(r(500.0).selectivity, Some(Limit::Amps(4000.0)));
    assert_eq!(r(690.0).selectivity, Some(Limit::Amps(4000.0)));
    // Above every tested voltage the row without a voltage is what is left.
    assert_eq!(r(1000.0).selectivity, Some(Limit::Amps(9000.0)));
    // Back-up is resolved on its own: only a 690 V row exists.
    assert_eq!(r(400.0).backup, Some(Limit::Amps(25_000.0)));
}

#[test]
fn a_table_tested_below_the_circuit_voltage_does_not_apply() {
    let t = MakerTables::from_csv("selective,U,D,6,400V\n").unwrap();
    assert!(t.at_voltage(690.0).row("U", "D").is_none());
    assert_eq!(t.tested_below("U", "D", 690.0), Some(400.0));
    assert_eq!(t.tested_below("U", "D", 400.0), None);
    assert_eq!(t.tested_below("U", "other", 690.0), None);
}

fn starter(volts: &str) -> (Document, novo_tests::MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    set(
        &mut doc,
        ms.f1,
        &[
            ("rated_current_a", "25"),
            ("breaking_capacity_ka", "100"),
            ("type_designation", "FUSE-X"),
        ],
    );
    set(
        &mut doc,
        ms.f2,
        &[
            ("rated_current_a", "6.3"),
            ("setting_a", "5"),
            ("trip_class", "10"),
            ("selectivity_pairs", &format!("FUSE-X=T@{volts}V")),
            ("type_designation", "RELAY-Y"),
        ],
    );
    set(
        &mut doc,
        ms.k1,
        &[
            ("type_designation", "KM-Z"),
            ("coordination_pairs", &format!("FUSE-X=2@50@{volts}V")),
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

#[test]
fn the_map_and_the_starter_row_read_the_voltage_of_the_feeder() {
    // The feeder is 400 V.
    let (doc, _) = starter("690");
    let project = doc.project();
    let (tables, notes) = project_tables(project);
    assert!(notes.is_empty(), "{notes:?}");
    let study = Study::read(project, &project.netlist());
    assert!((study.voltage_v - 400.0).abs() < 1.0, "{}", study.voltage_v);
    let map = SelectivityMap::build(&study, &tables, &Settings::default());
    assert!(
        !map.cells[0].is_estimate(),
        "tested above the circuit: applies"
    );
    assert_eq!(map.cells[0].table_below_v, None);
    let rows = starter_rows(&study, project, &tables);
    assert_eq!(rows[0].verdict, StarterVerdict::Meets);

    let (doc, _) = starter("230");
    let project = doc.project();
    let (tables, _) = project_tables(project);
    let study = Study::read(project, &project.netlist());
    let map = SelectivityMap::build(&study, &tables, &Settings::default());
    assert!(
        map.cells[0].is_estimate(),
        "tested below the circuit: ignored"
    );
    assert_eq!(map.cells[0].table_below_v, Some(230.0));
    let rows = starter_rows(&study, project, &tables);
    assert_eq!(rows[0].verdict, StarterVerdict::BelowVoltage);
}
