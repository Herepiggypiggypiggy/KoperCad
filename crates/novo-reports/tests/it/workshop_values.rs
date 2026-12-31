//! The figures and the column shares of the workshop sheets.

use novo_core::{
    DeviceTag, Document, MountingPlate, Point, Project, RailKind, Structure, StructureId, Value,
};
use novo_layout::enclosure::Enclosure;
use novo_layout::model::set_enclosure;
use novo_reports::kitting::cutting::{self, Demand, Material, SEARCH_PIECES};
use novo_reports::{Report, ReportOutput, standard_reports};
use novo_tests::motor_starter;

/// A cabinet of plain sizes with the motor starter's contactor and overload on its plate.
fn cabinet(weights: Option<[f64; 2]>, busbar: bool) -> (Project, StructureId) {
    let mut doc = Document::default();
    let h = motor_starter(&mut doc).expect("fixture");
    let cab = doc
        .transact("Cabinet", |tx| {
            let cab = tx.add_structure(DeviceTag::parse("+CAB")?, "Cabinet", true)?;
            tx.set_plate(
                cab,
                Some(MountingPlate {
                    width: 800.0,
                    height: 600.0,
                    margin: 10.0,
                }),
            )?;
            for (i, (device, x)) in [(h.k1, 100.0), (h.f2, 500.0)].into_iter().enumerate() {
                tx.place_device(device, cab, Point::new(x, 100.0), false, None)?;
                if let Some(kg) = weights {
                    tx.set_property(device, "weight_kg", Some(Value::Float(kg[i])))?;
                }
            }
            if busbar {
                tx.add_rail(cab, 20.0, 400.0, 300.0, RailKind::Busbar)?;
            }
            Ok(cab)
        })
        .expect("layout");
    (doc.project().clone(), cab.0)
}

fn rows(report: &dyn Report, project: &Project) -> Vec<Vec<String>> {
    report
        .generate(project)
        .sections
        .iter()
        .flat_map(|s| s.text_rows())
        .collect()
}

fn weight_rows(project: &Project) -> Vec<Vec<String>> {
    rows(&novo_reports::weight::WeightSheet, project)
}

fn weight_row(project: &Project, item: &str) -> Option<Vec<String>> {
    weight_rows(project).into_iter().find(|r| r[0] == item)
}

/// The first figure of "123 mm from left, 45 mm from top".
fn from_left(project: &Project) -> f64 {
    let row = weight_row(project, "Devices' centre of weight").expect("a centre of weight");
    row[1].split(' ').next().unwrap().parse().unwrap()
}

#[test]
fn the_centre_of_weight_is_where_the_devices_on_the_plate_put_it() {
    // Under one kilogram together: the centre is still given.
    let (light, _) = cabinet(Some([0.6, 0.2]), false);
    let (only_first, _) = cabinet(Some([0.6, 1e-9]), false);
    // The second device sits 400 mm further right and carries a quarter of the mass.
    let moved = from_left(&light) - from_left(&only_first);
    assert!((moved - 100.0).abs() <= 2.0, "{moved}");
}

#[test]
fn a_device_off_the_plate_does_not_move_the_centre_of_weight() {
    let (mut project, cab) = cabinet(Some([3.0, 1.0]), false);
    let (only_first, _) = cabinet(Some([3.0, 1e-9]), false);
    let second = project
        .all::<novo_core::CabinetPlacement>()
        .filter(|p| p.structure == cab)
        .max_by(|a, b| a.x.total_cmp(&b.x))
        .map(|p| p.id)
        .unwrap();
    project
        .transact("Surface", |tx| {
            tx.set_property(second, "surface", Some(Value::Text("left".into())))?;
            Ok(())
        })
        .unwrap();
    assert!((from_left(&project) - from_left(&only_first)).abs() <= 1.0);
}

#[test]
fn a_wired_cabinet_lists_its_wires_and_only_fitted_parts_are_not_weighed() {
    let (project, _) = cabinet(Some([1.0, 1.0]), false);
    assert!(weight_row(&project, "Wires routed on the plate").is_some());
    let not_weighed = |p: &Project| {
        weight_rows(p)
            .iter()
            .any(|r| r[0] == "Not weighed" && r[1] == "busbars")
    };
    assert!(!not_weighed(&project));
    assert!(not_weighed(&cabinet(Some([1.0, 1.0]), true).0));
}

#[test]
fn nothing_is_called_estimated_when_every_weight_is_stated() {
    let mut project = Project::new("t");
    project
        .transact("cabinet", |tx| {
            tx.add_structure("+CAB1".parse()?, "", true)?;
            let device = tx.add_device("+CAB1-K1".parse()?, "")?;
            tx.set_property(device, "weight_kg", Some(Value::Float(5.0)))?;
            Ok(())
        })
        .unwrap();
    let total = weight_row(&project, "Total").unwrap();
    assert_eq!(total[1], "of what is listed");
    assert_eq!(total[3], "stated");
    assert!(weight_row(&project, "Estimated part").is_none());
}

#[test]
fn spare_capacity_is_asked_for_and_not_proposed() {
    assert!(!novo_reports::spare::SpareCapacity.proposed_by_default());
}

#[test]
fn the_enclosure_sheet_rounds_to_one_decimal_and_lists_a_single_rail() {
    use novo_layout::spec::{EnclosureSpec, FactoryPart, PartKind, Source};
    let mut project = Project::new("t");
    project
        .transact("cabinet", |tx| {
            let cab = tx.add_structure("+CAB1".parse()?, "", true)?;
            tx.update::<Structure>(cab, |s| {
                s.plate = Some(MountingPlate {
                    width: 250.25,
                    height: 350.0,
                    margin: 0.0,
                });
            })?;
            set_enclosure(
                tx,
                cab,
                &Enclosure {
                    width: 300.0,
                    height: 400.0,
                    depth: 200.0,
                    plate_setback: 0.0,
                    door: None,
                    front_clearance: None,
                    hinge_side_clearance: None,
                },
            )?;
            let spec = EnclosureSpec {
                article: "AE 1".into(),
                parts: vec![FactoryPart {
                    kind: PartKind::Rail,
                    x: 20.0,
                    y: 100.0,
                    length: 200.0,
                    vertical: false,
                    width: 0.0,
                    height: 0.0,
                    source: Source::Typed,
                }],
                ..EnclosureSpec::default()
            };
            let mut props = novo_core::Properties::default();
            spec.write(&mut props);
            for (key, value) in props {
                tx.set_property(cab, key, Some(value))?;
            }
            Ok(())
        })
        .unwrap();
    let sheet = rows(&novo_reports::enclosure_sheet::EnclosureSheet, &project);
    let value = |item: &str| sheet.iter().find(|r| r[0] == item).map(|r| r[1].clone());
    assert_eq!(value("Mounting plate").as_deref(), Some("250.2 x 350 mm"));
    assert_eq!(value("Rails fitted at delivery").as_deref(), Some("1"));
    assert_eq!(value("Ducts fitted at delivery"), None);
}

#[test]
fn the_exact_cut_search_still_runs_at_its_largest_size() {
    // One piece to a bar, so the search is one straight path: finished, though the bars bought
    // are more than the total length, which leaves the start unproven.
    let material = Material {
        catalogue: vec![2500.0],
        kerf: 0.0,
        min_offcut: 100.0,
    };
    let demands: Vec<Demand> = (0..SEARCH_PIECES)
        .map(|i| Demand {
            id: i,
            length: 2000.0,
        })
        .collect();
    assert!(!cutting::plan(&material, &demands, &[]).budget_hit);
}

/// Every workshop table gives its sentence column the most room, and no column takes over the
/// table: the pages share their width by these figures.
#[test]
fn the_workshop_tables_give_the_room_to_the_column_that_says_the_most() {
    let (mut project, cab) = cabinet(None, false);
    project
        .transact("entries", |tx| {
            tx.set_property(
                cab,
                "entry.a",
                Some(Value::Text("bottom 100 600 M20".into())),
            )?;
            tx.add_rail(cab, 20.0, 300.0, 400.0, RailKind::DinRail)?;
            Ok(())
        })
        .unwrap();
    let ids = [
        novo_reports::weight::WeightSheet::ID,
        novo_reports::entry_schedule::EntrySchedule::ID,
        novo_reports::spare::SpareCapacity::ID,
        novo_reports::build_progress::BuildProgress::ID,
        novo_reports::spare_parts::SpareParts::ID,
        novo_reports::enclosure_sheet::EnclosureSheet::ID,
    ];
    let ours: Vec<ReportOutput> = standard_reports()
        .iter()
        .filter(|r| ids.contains(&r.id()))
        .map(|r| r.generate(&project))
        .collect();
    assert_eq!(ours.len(), ids.len(), "a report id has changed");
    let mut seen = 0;
    for output in &ours {
        for section in &output.sections {
            let total: f64 = section.columns.iter().map(|c| c.width).sum();
            let widest = section
                .columns
                .iter()
                .max_by(|a, b| a.width.total_cmp(&b.width))
                .unwrap();
            let has = |key: &str| section.columns.iter().any(|c| c.key == key);
            let talks = ["value", "note", "description", "quantity", "size"]
                .into_iter()
                .find(|key| has(key))
                .unwrap();
            assert_eq!(
                widest.key, talks,
                "{} {}: the widest column",
                output.report, section.title
            );
            assert!(
                widest.width <= 0.6 * total,
                "{} {}: {} takes over",
                output.report,
                section.title,
                widest.key
            );
            seen += 1;
        }
    }
    assert!(seen >= 7, "only {seen} tables");
}
