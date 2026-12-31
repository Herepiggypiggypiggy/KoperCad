//! What the Aluminium lessons (ALU-310 Heat II and ALU-311 EMC deep dive) say about their sample
//! projects, checked against what the engines give: the planning gaps, the shield factor, the first
//! finding, the counts before and after the repairs, the pigtail numbers and the field. The lesson
//! text is the claim; these tests are the reviewer who reads it against the code.

use std::collections::BTreeMap;

use novo_core::{Document, Project};
use novo_emc::{EmcClass, Shield, Termination};

/// The spec-built example `id`, the project a lesson with `@example:<id>` starts from.
fn example(id: &str) -> Project {
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no example {id}"));
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap();
    // As a lesson opens it: without the planning values.
    novo_examples::calc_inputs::strip(&mut doc).unwrap();
    doc.project().clone()
}

fn counts(project: &Project) -> BTreeMap<&'static str, usize> {
    let mut by_rule = BTreeMap::new();
    for f in &novo_emc::project::analyse_project(project).findings {
        *by_rule.entry(f.rule).or_insert(0) += 1;
    }
    by_rule
}

/// Applies the first repair of `rule` that a preview accepts, the way the EMC check window does
/// (Preview, then Apply), and says what the preview listed as cleared and as brought.
fn repair_first(project: &mut Project, rule: &str) -> (Vec<&'static str>, Vec<&'static str>) {
    let report = novo_emc::project::analyse_project(project);
    let fix = report
        .findings
        .iter()
        .filter(|f| f.rule == rule)
        .flat_map(|f| f.fixes.iter())
        .find(|fx| novo_emc::project::preview(project, fx).is_ok())
        .unwrap_or_else(|| panic!("no repair for {rule}"))
        .clone();
    let preview = novo_emc::project::preview(project, &fix).unwrap();
    project
        .transact("repair", |tx| {
            novo_emc::project::apply(tx, &fix).map(|_| ())
        })
        .unwrap();
    (
        preview.cleared.iter().map(|c| c.0).collect(),
        preview.added.iter().map(|c| c.0).collect(),
    )
}

#[test]
fn alu_311_class_gaps_quotes_the_planning_gaps_the_shield_factor_and_the_first_finding() {
    // "Motor output to analog and sensor needs 300 mm, mains power to analog 200 mm, mains power
    // to 24 V control 100 mm and 24 V control to analog 50 mm."
    use EmcClass::*;
    assert_eq!(novo_emc::default_distance_mm(Motor, Analog), 300.0);
    assert_eq!(
        novo_emc::default_distance_mm(Analog, Motor),
        300.0,
        "symmetric"
    );
    assert_eq!(novo_emc::default_distance_mm(Power, Analog), 200.0);
    assert_eq!(novo_emc::default_distance_mm(Power, Control), 100.0);
    assert_eq!(novo_emc::default_distance_mm(Control, Analog), 50.0);
    // "A motor cable shielded all round at both ends needs a quarter of the gap: 75 mm."
    let both = Shield {
        a: Termination::Full360,
        b: Termination::Full360,
    };
    let params = novo_emc::Params::default();
    assert_eq!(both.factor(params.pigtail_max_mm), 0.25);
    assert_eq!(
        novo_emc::default_distance_mm(Motor, Analog) * both.factor(params.pigtail_max_mm),
        75.0
    );
    // "Rule EMC-01 says an analog and sensor wire runs in the same duct as a motor output wire
    // for 662 mm, and that these classes need 300 mm."
    let project = example("emc");
    let report = novo_emc::project::analyse_project(&project);
    let first = &report.findings[0];
    assert_eq!(first.rule, "EMC-01");
    assert!(
        first.message.contains("(Analog and sensor)"),
        "{}",
        first.message
    );
    assert!(
        first.message.contains("(Motor (drive output))"),
        "{}",
        first.message
    );
    assert!(first.message.contains("for 662 mm"), "{}", first.message);
    assert!(
        first.message.contains("need 300 mm between them"),
        "{}",
        first.message
    );
    // "...gives the parallel length and the planning gap as an index, and an induced voltage as
    // an estimate."
    let label = |l: &str| first.metrics.iter().find(|m| m.label == l).map(|m| m.level);
    assert_eq!(label("Parallel length"), Some(novo_emc::Level::Index));
    assert_eq!(label("Planning distance"), Some(novo_emc::Level::Index));
    assert_eq!(label("Induced voltage"), Some(novo_emc::Level::Estimate));
}

#[test]
fn alu_311_motor_cable_quotes_the_counts_the_repair_and_the_pigtail() {
    // "The first draft has 69 findings, most of them EMC-01."
    let mut project = example("emc");
    let start = counts(&project);
    assert_eq!(start.values().sum::<usize>(), 69);
    assert_eq!(start["EMC-01"], 48);
    // Two motor cables without a shield, and the message the lesson paraphrases.
    assert_eq!(start["EMC-04"], 2);
    let report = novo_emc::project::analyse_project(&project);
    let m = report.findings.iter().find(|f| f.rule == "EMC-04").unwrap();
    assert!(m.message.contains("has no shield"), "{}", m.message);
    assert!(
        m.message.contains("steep edges leave the cabinet as noise"),
        "{}",
        m.message
    );
    // Preview then Apply of the shield repair clears EMC-04; the second cable also brings EMC-21.
    let (cleared, added) = repair_first(&mut project, "EMC-04");
    assert_eq!(
        cleared,
        [
            "EMC-02", "EMC-02", "EMC-02", "EMC-02", "EMC-02", "EMC-02", "EMC-04"
        ]
    );
    assert!(
        added.is_empty(),
        "the first repair brings nothing: {added:?}"
    );
    let (cleared, added) = repair_first(&mut project, "EMC-04");
    assert_eq!(cleared, ["EMC-04"]);
    assert_eq!(added, ["EMC-21"]);
    // "A shield led away on a wire of 25 mm adds about 15 nH ... about 0.9 ohm at 10 MHz."
    let nh = novo_emc::geometry::pigtail_nh(25.0);
    assert!((nh - 15.0).abs() < 1.0, "{nh}");
    let ohm = novo_emc::geometry::pigtail_ohm(25.0, 10.0e6);
    assert!((ohm - 0.9).abs() < 0.1, "{ohm}");
    // "KoperCAD flags a pigtail longer than 50 mm as EMC-05", at the assumed 10 MHz.
    let params = novo_emc::Params::default();
    assert_eq!(params.pigtail_max_mm, 50.0);
    assert_eq!(params.frequency_hz, 10.0e6);
}

#[test]
fn alu_311_hot_spots_quotes_the_field_the_planning_value_and_the_badge_limit() {
    let project = example("emc");
    let report = novo_emc::project::analyse_project(&project);
    // "The PLC CPU sits in a field of about 189 uT, the planning value is 12.6 uT, rule EMC-19."
    let f = report
        .findings
        .iter()
        .find(|f| f.rule == "EMC-19" && f.message.contains("=A1+CAB-A1"))
        .expect("the PLC CPU has a field finding");
    assert!(f.message.contains("about 189 µT"), "{}", f.message);
    assert!(
        f.message.contains("planning value is 12.6 µT"),
        "{}",
        f.message
    );
    // "...at most the 60 worst in view are drawn."
    assert_eq!(crate::app::emc::view::MAX_BADGES, 60);
}

#[test]
fn alu_311_fix_it_quotes_the_counts_before_and_after_the_three_repairs() {
    let mut project = example("emc");
    assert_eq!(counts(&project).values().sum::<usize>(), 69);
    repair_first(&mut project, "EMC-04");
    assert_eq!(
        counts(&project).get("EMC-04"),
        Some(&1),
        "one left after the first"
    );
    repair_first(&mut project, "EMC-04");
    assert_eq!(
        counts(&project).get("EMC-04"),
        None,
        "none left after the second"
    );
    // "one new finding, EMC-21"
    assert_eq!(counts(&project).get("EMC-21"), Some(&1));
    // The analog cable: three EMC-14 left (the fieldbus cables have no repair).
    repair_first(&mut project, "EMC-14");
    let after = counts(&project);
    assert_eq!(after.get("EMC-14"), Some(&3));
    // "61 findings remain", most of them EMC-01.
    assert_eq!(after.values().sum::<usize>(), 61);
    assert_eq!(after["EMC-01"], 48);
}

#[test]
fn alu_310_openings_the_ventilation_unit_ships_with_a_grille_and_a_fan_out() {
    // "The example already has two openings: a grille where air comes in and a fan rated 250 m3/h that blows out."
    use crate::app::heat::openings_store;
    use crate::app::heat::settings::Kind;
    let project = example("ventilation-unit");
    let id = crate::app::view3d::enclosure(&project, None).expect("an enclosure");
    let (vents, _seal) = openings_store::parse(&openings_store::stored_text(&project, id));
    let kinds: Vec<_> = vents.iter().map(|v| v.kind).collect();
    assert_eq!(kinds, vec![Kind::Grille, Kind::Fan]);
    assert!(
        !vents[0].exhaust && vents[1].exhaust,
        "the grille lets air in, the fan blows it out"
    );
    assert_eq!(vents[1].flow_m3h, 250.0, "the fan is rated 250 m3/h");
}

#[test]
fn alu_310_assembly_heat_pump_station_fails_the_61439_calculation() {
    // "With the defaults the pump station's cabinet loses about 229 W and the calculation says Fails."
    use crate::app::calculations::assembly_heat::{self as heat, AssemblyForm};
    let project = example("pump-station");
    let input = heat::build_input(&project, &AssemblyForm::default()).expect("an input");
    let r = novo_thermal::assembly::verify(&input);
    use novo_thermal::assembly::{Status, Verdict};
    assert_eq!(r.verdict, Verdict::Fails);
    assert!((r.total_w - 228.8).abs() < 0.5, "total {}", r.total_w);
    // "The air at the top is estimated at 67.5 C, 32.5 K above the 35 C ambient, against 55 C."
    assert!((r.rise_top_k - 32.5).abs() < 0.1, "rise {}", r.rise_top_k);
    assert!((r.air_top_c - 67.5).abs() < 0.1, "air {}", r.air_top_c);
    let air = r
        .checks
        .iter()
        .find(|c| c.id == "air-top")
        .expect("air-top check");
    assert_eq!(air.status, Status::Fail);
    assert!(air.detail.contains("against 55"), "{}", air.detail);
    // "The enclosure surface passes: 12.0 K against a limit of 40 K."
    let surface = r
        .checks
        .iter()
        .find(|c| c.id == "surface")
        .expect("surface check");
    assert_eq!(surface.status, Status::Pass);
    assert!(
        surface.detail.contains("12.0 K") && surface.detail.contains("40 K"),
        "{}",
        surface.detail
    );
    // "The loss figures are planning estimates: the route needs the makers' data."
    let data = r
        .checks
        .iter()
        .find(|c| c.id == "loss-data")
        .expect("loss-data check");
    assert_eq!(data.status, Status::NotStated);
}
