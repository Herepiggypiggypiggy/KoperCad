//! The numbers and names the KOP-404 lessons (assets/lessons/kop404-*) quote, checked against the
//! engines on the Site cabinet example (`examples/site-plant`).
//!
//! A lesson that says "550.2 A", "250 A", "54 %" or "six cables" is only as true as these tests.
//! Registered in the lesson's own `assets/lessons/<id>/claims.toml`.

use novo_core::{Document, Project, Value};
use novo_examples::build::{Built, build_spec};
use novo_examples::spec;

fn site() -> (Project, Built) {
    let mut doc = Document::new(Project::new(""));
    let built =
        build_spec(&mut doc, &spec::embedded::site_plant()).expect("the site example builds");
    (doc.project().clone(), built)
}

fn fill_percent(built: &Built, location: &str) -> f64 {
    let section = built
        .sections
        .iter()
        .find(|s| s.location == location)
        .unwrap_or_else(|| panic!("no section {location}"));
    (section.fill.expect("a plate fill") * 100.0).round()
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

/// kop404-defend-the-split: +CAB5 plate 54 %, +CAB6 plate 60 %, the same size, 114 % together.
#[test]
fn the_conveyor_and_fan_cabinets_are_54_and_60_percent_full_of_one_plate_size() {
    let (_, built) = site();
    let five = fill_percent(&built, "+CAB5");
    let six = fill_percent(&built, "+CAB6");
    assert_eq!(five, 54.0, "+CAB5 plate fill");
    assert_eq!(six, 60.0, "+CAB6 plate fill");
    assert_eq!(five + six, 114.0);
    let size = |loc: &str| {
        built
            .sections
            .iter()
            .find(|s| s.location == loc)
            .map(|s| s.enclosure.clone())
    };
    assert_eq!(size("+CAB5"), size("+CAB6"), "one plate size");
    assert_eq!(
        size("+CAB5").as_deref(),
        Some("Polyester 400 x 500 x 200"),
        "the 400 x 500 enclosure the lessons mention"
    );
}
