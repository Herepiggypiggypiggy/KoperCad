//! Maker pair-table data on the parts of the project and in CSV.

use novo_checks::protection::devices::{Limit, MakerTables};
use novo_checks::protection::map::{SelectivityMap, StarterVerdict, starter_rows};
use novo_checks::protection::model::{SUPPLY_SHORT_CIRCUIT_KA, Study};
use novo_checks::protection::pairs::{parse_coordination, parse_limits, project_tables};
use novo_checks::protection::selectivity::Settings;
use novo_checks::{ProblemKind, check};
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

fn starter() -> (Document, novo_tests::MotorStarter) {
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
            ("type_designation", "RELAY-Y"),
        ],
    );
    set(&mut doc, ms.k1, &[("type_designation", "KM-Z")]);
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
    check(doc.project())
        .into_iter()
        .filter(|p| p.kind == ProblemKind::StarterCoordination)
        .map(|p| p.message)
        .collect()
}

#[test]
fn csv_reads_the_three_kinds_of_line_in_ka_and_t() {
    let t = MakerTables::from_csv(
        "# maker x\nselective,NSX100,iC60N C16,6\nselective,NSX100,iC60N C10,T\nbackup,NSX100,iC60N C16,25\ncoordination,3RV2021,3RT2025,2,50\ncoordination,3RV2021,3RT2015,1\n",
    )
    .unwrap();
    let row = t.row("nsx100", "ic60n c16").unwrap();
    assert_eq!(row.selectivity, Some(Limit::Amps(6000.0)));
    assert_eq!(row.backup, Some(Limit::Amps(25000.0)));
    assert_eq!(
        t.row("NSX100", "iC60N C10").unwrap().selectivity,
        Some(Limit::Total)
    );
    let c = t.coordination("3rv2021", "3RT2025").unwrap();
    assert_eq!((c.kind, c.ka), (2, Some(50.0)));
    assert_eq!(t.coordination("3RV2021", "3RT2015").unwrap().ka, None);
    assert!(t.knows_contactor("3RT2015"));
}

#[test]
fn a_bad_csv_line_is_named_and_nothing_is_guessed() {
    let e = MakerTables::from_csv("selective,a,b,6\nselective,a,b,fast\n").unwrap_err();
    assert!(e.starts_with("line 2"), "{e}");
    let e = MakerTables::from_csv("coordination,a,b,3\n").unwrap_err();
    assert!(e.contains("1 or 2"), "{e}");
    assert!(MakerTables::from_csv("nonsense\n").is_err());
}

#[test]
fn a_later_table_wins_a_pair_it_shares() {
    let mut a = MakerTables::from_csv("selective,u,d,3\nselective,u,e,3\n").unwrap();
    a.merge(MakerTables::from_csv("selective,u,d,T\n").unwrap());
    assert_eq!(a.row("u", "d").unwrap().selectivity, Some(Limit::Total));
    assert_eq!(
        a.row("u", "e").unwrap().selectivity,
        Some(Limit::Amps(3000.0))
    );
}

#[test]
fn part_entries_parse_and_bad_ones_say_which() {
    let l = parse_limits("NSX100=T; NG125=6,5\niC60N=3").unwrap();
    assert_eq!(l.len(), 3);
    assert_eq!(l[1], ("NG125".to_owned(), Limit::Amps(6500.0), None));
    assert!(parse_limits("NSX100").unwrap_err().contains("TYPE=kA"));
    let c = parse_coordination("3RV2021=2@50; NSX100=1").unwrap();
    assert_eq!(c[0], ("3RV2021".to_owned(), 2, Some(50.0), None));
    assert_eq!(c[1].2, None);
    assert!(parse_coordination("x=3").unwrap_err().contains("1 or 2"));
}

#[test]
fn selectivity_on_the_downstream_part_turns_an_estimate_into_the_makers_word() {
    let (mut doc, ms) = starter();
    let project = doc.project();
    let study = Study::read(project, &project.netlist());
    let plain = SelectivityMap::build(&study, &MakerTables::default(), &Settings::default());
    assert!(plain.cells[0].is_estimate());
    set(&mut doc, ms.f2, &[("selectivity_pairs", "FUSE-X=T")]);
    let project = doc.project();
    let (tables, notes) = project_tables(project);
    assert!(notes.is_empty(), "{notes:?}");
    let study = Study::read(project, &project.netlist());
    let map = SelectivityMap::build(&study, &tables, &Settings::default());
    let cell = &map.cells[0];
    assert!(!cell.is_estimate(), "{cell:?}");
    assert_eq!(study.devices[cell.upstream].device.name, "FUSE-X");
}

#[test]
fn good_entries_next_to_a_bad_one_are_kept() {
    let (mut doc, ms) = starter();
    set(
        &mut doc,
        ms.f2,
        &[("selectivity_pairs", "FUSE-X=T; broken")],
    );
    let (tables, notes) = project_tables(doc.project());
    assert_eq!(tables.rows.len(), 1);
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn an_unreadable_entry_on_a_part_is_reported_not_dropped_silently() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.f2, &[("selectivity_pairs", "FUSE-X=fast")]);
    let (tables, notes) = project_tables(doc.project());
    assert!(tables.rows.is_empty());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("selectivity_pairs") && notes[0].contains("fast"));
}

#[test]
fn the_contactors_row_for_this_exact_protective_device_is_the_claim() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.k1, &[("coordination_pairs", "FUSE-X=2@50")]);
    let project = doc.project();
    let (tables, _) = project_tables(project);
    let study = Study::read(project, &project.netlist());
    let rows = starter_rows(&study, project, &tables);
    let c = rows[0].claim.as_ref().unwrap();
    assert!(c.exact);
    assert_eq!((c.kind, c.ka), (2, Some(50.0)));
    assert_eq!(rows[0].verdict, StarterVerdict::Meets);
    assert!(problems(&doc).is_empty());
}

#[test]
fn a_row_of_type_1_or_too_low_a_current_is_a_problem() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.k1, &[("coordination_pairs", "FUSE-X=1@50")]);
    let p = problems(&doc);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(p[0].contains("type 1"), "{p:?}");
    set(&mut doc, ms.k1, &[("coordination_pairs", "FUSE-X=2@5")]);
    let p = problems(&doc);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(p[0].contains("only up to 5 kA"), "{p:?}");
}

#[test]
fn a_contactor_listed_only_with_other_protective_devices_is_not_in_the_table() {
    let (mut doc, ms) = starter();
    set(
        &mut doc,
        ms.k1,
        &[("coordination_pairs", "OTHER-FUSE=2@50")],
    );
    let project = doc.project();
    let (tables, _) = project_tables(project);
    let study = Study::read(project, &project.netlist());
    let rows = starter_rows(&study, project, &tables);
    assert_eq!(rows[0].verdict, StarterVerdict::NotInTable);
    assert!(rows[0].claim.is_none() && rows[0].not_in_table);
    let p = problems(&doc);
    assert_eq!(p.len(), 1, "{p:?}");
    assert!(p[0].contains("no row for this protective device"), "{p:?}");
}

#[test]
fn a_device_without_a_typed_designation_is_known_by_the_order_number_of_its_part() {
    let (mut doc, ms) = starter();
    set(&mut doc, ms.f1, &[("type_designation", "")]);
    let project = doc.project();
    let study = Study::read(project, &project.netlist());
    // The fixture's fuse holder carries the part 3NW7033.
    assert_eq!(study.devices[0].device.name, "3NW7033");
}
