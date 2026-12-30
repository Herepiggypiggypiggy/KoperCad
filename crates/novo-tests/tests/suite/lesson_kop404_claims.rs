//! The numbers and names the KOP-404 lessons (assets/lessons/kop404-*) quote, checked against the
//! engines on the Site cabinet example (`examples/site-plant`).
//!
//! A lesson that says "550.2 A", "250 A", "1517 cm2" or "six cables" is only as true as these tests.
//! Registered in the lesson's own `assets/lessons/<id>/claims.toml`.

use novo_core::{Document, Project, Value};
use novo_examples::build::{Built, build_spec};
use novo_examples::spec;
use novo_layout::sizing::{EnclosureCatalog, SizingRequest, recommend};
use novo_layout::sizing_model::sizing_devices;

fn site() -> (Project, Built) {
    let mut doc = Document::new(Project::new(""));
    let built =
        build_spec(&mut doc, &spec::embedded::site_plant()).expect("the site example builds");
    (doc.project().clone(), built)
}

fn top_current(project: &Project) -> (f64, usize) {
    let sl = novo_reports::single_line::build(project);
    let supply = &sl.nodes[0];
    (
        supply.current_a.value.expect("a supply current"),
        supply.loads_without_current,
    )
}

/// kop404-site-brief and kop404-supply-and-space-limits: the sum at the supply, the switch.
#[test]
fn the_site_supply_sums_550_amps_against_a_250_amp_main_switch() {
    let (project, _) = site();
    let (sum, _) = top_current(&project);
    assert!(
        (sum - 550.2).abs() < 0.05,
        "the supply box shows Ib {sum:.1} A, the lessons say 550.2 A"
    );
    let sl = novo_reports::single_line::build(&project);
    let switch = sl
        .nodes
        .iter()
        .find(|n| n.tag.ends_with("-Q0"))
        .expect("the main switch -Q0 has a box");
    assert_eq!(
        switch.rated_a.value,
        Some(250.0),
        "the main switch is 250 A"
    );
    assert!((sl.voltage_v - 400.0).abs() < 0.01, "the site is 400 V");
}

/// The lessons count 36 motors in seven cabinets and name the page titles they ask for.
#[test]
fn the_site_has_36_motors_in_seven_cabinets_and_the_pages_the_lessons_open() {
    let (project, _) = site();
    let motors = project
        .devices()
        .filter(|d| {
            let tag = d.tag.to_string();
            tag.contains("+FLD") && tag.contains("-M")
        })
        .count();
    assert_eq!(motors, 36, "36 motors in the field");
    let cabinets: std::collections::BTreeSet<String> = project
        .devices()
        .filter_map(|d| {
            let tag = d.tag.to_string();
            let at = tag.find("+CAB")?;
            Some(tag[at..].chars().take_while(|c| *c != '-').collect())
        })
        .collect();
    assert_eq!(cabinets.len(), 7, "seven cabinets: {cabinets:?}");
    let titles: Vec<&str> = project.pages().map(|p| p.title.as_str()).collect();
    for wanted in [
        "Conveyors 1",
        "24 V control link to the feeder sections",
        "Raw water pumps 1",
        "Process pumps and dosing 1",
        "Mixers and scrapers 1",
        "Fans and blowers 1",
        "Compressors and utilities 1",
    ] {
        assert!(titles.contains(&wanted), "no page titled {wanted}");
    }
    // The Cabinet workspace and the 3D view open on the cabinet of the open page: for Conveyors 1
    // (decompose-into-cabinets, steps cabinet and three-d) that is +CAB5, not the incoming +CAB1.
    let rows = novo_reports::query::run(
        &project,
        "SELECT page_group FROM pages WHERE title = 'Conveyors 1'",
    )
    .expect("the query runs");
    assert_eq!(rows.rows.len(), 1);
    assert!(
        format!("{:?}", rows.rows[0][0]).contains("CAB5"),
        "{:?}",
        rows.rows[0]
    );
}

/// kop404-supply-and-space-limits: a factor of 0.4 at the supply gives 220.08 A, about 30 A under 250 A.
#[test]
fn a_diversity_factor_of_0_4_brings_the_supply_figure_to_220_amps() {
    let mut doc = Document::new(Project::new(""));
    build_spec(&mut doc, &spec::embedded::site_plant()).expect("the site example builds");
    doc.transact("Diversity factor", |tx| {
        tx.set_info(|i| {
            i.properties.insert(
                novo_checks::single_line::SUPPLY_DIVERSITY_FACTOR.to_owned(),
                Value::Float(0.4),
            );
        })
    })
    .expect("the factor is stored");
    let (sum, _) = top_current(doc.project());
    assert!(
        (sum - 220.08).abs() < 0.005,
        "with a factor of 0.4 the supply box shows Ib {sum:.2} A, the lesson says 220.08 A"
    );
    assert!(
        (250.0 - sum - 30.0).abs() < 0.5,
        "the headroom is about 30 A"
    );
}

/// kop404-supply-and-space-limits: 36 motor cables, 1368 m.
#[test]
fn the_motor_cables_are_36_and_1368_metres() {
    let (project, _) = site();
    let motor: Vec<f64> = project
        .cables()
        .filter(|c| c.description.contains("motor cable"))
        .map(|c| c.length_m.unwrap_or(0.0))
        .collect();
    assert_eq!(motor.len(), 36);
    assert!((motor.iter().sum::<f64>() - 1368.0).abs() < 0.5);
}

/// kop404-cables-between-locations: 37 cables now, six proposals of two wires, 43 after accepting.
#[test]
fn the_control_link_proposes_six_cables_of_two_wires_and_the_site_has_37_cables() {
    let (project, _) = site();
    assert_eq!(project.cables().count(), 37, "37 cables before");
    let proposals = novo_cables::propose::propose_cables(&project);
    assert_eq!(proposals.len(), 6, "six proposed cables");
    assert!(
        proposals.iter().all(|p| p.wires.len() == 2),
        "each proposed cable carries two wires"
    );
    assert_eq!(37 + proposals.len(), 43);
}

/// kop404-defend-the-split: what the learner reads in the app for +CAB5 to +CAB7. The plate
/// is the one placed in the project (Inspector), "Plate needed" is what Size enclosure shows.
#[test]
fn three_feeder_cabinets_need_more_than_one_plate_together() {
    let (project, _) = site();
    let request = SizingRequest {
        free_space: 0.2,
        duct_allowance: 0.2,
        ..SizingRequest::default()
    };
    let plate_and_need = |loc: &str| {
        let cab = project
            .all::<novo_core::Structure>()
            .find(|s| s.plate.is_some() && s.tag.to_string().ends_with(loc))
            .unwrap_or_else(|| panic!("no cabinet {loc}"));
        let plate = cab.plate.as_ref().expect("a plate");
        let devices = sizing_devices(&project, cab.id);
        let rec = recommend(&devices, &EnclosureCatalog::new(), &request);
        (
            (plate.width, plate.height),
            (rec.required_plate_area / 100.0).round(),
        )
    };
    let (plate_five, five) = plate_and_need("+CAB5");
    let (plate_six, six) = plate_and_need("+CAB6");
    let (plate_seven, seven) = plate_and_need("+CAB7");
    assert_eq!(plate_five, (450.0, 550.0));
    assert_eq!(plate_six, plate_five, "one plate size");
    assert_eq!(plate_seven, plate_five, "one plate size");
    assert_eq!(
        (five, six, seven),
        (1408.0, 1580.0, 1568.0),
        "Plate needed, cm2"
    );
    let one_plate = 450.0 * 550.0 / 100.0;
    assert!(five + six > one_plate, "not even two of them fit one plate");
    assert_eq!(five + six + seven, 4556.0);
    assert!(five + six + seven > one_plate, "three do not");
}
