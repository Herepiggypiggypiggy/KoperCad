//! The MCC lineup generator: the hall preset reproduces the shipped spec byte for byte, other
//! lineups parse, validate and build, and bad input is refused in plain words.

use novo_core::Document;
use novo_examples::lineup::{self, FeederGroup, Lineup};
use novo_examples::spec_validate::validate;

macro_rules! shipped {
    ($f:literal) => {
        include_str!(concat!("../../../examples/production-hall-mcc/", $f))
    };
}

#[test]
fn the_hall_preset_reproduces_the_shipped_spec_byte_for_byte() {
    let t = lineup::hall().generate().unwrap();
    assert_eq!(t.example, shipped!("example.toml"), "example.toml");
    assert_eq!(t.devices, shipped!("devices.toml"), "devices.toml");
    assert_eq!(t.drawing, shipped!("drawing.toml"), "drawing.toml");
    assert_eq!(t.wiring, shipped!("wiring.toml"), "wiring.toml");
    assert_eq!(t.cabinet, shipped!("cabinet.toml"), "cabinet.toml");
}

#[test]
fn the_generated_hall_equals_the_embedded_spec() {
    let spec = lineup::hall().build_spec().unwrap();
    assert_eq!(spec, novo_examples::spec::embedded::production_hall_mcc());
    assert_eq!(validate(&spec), vec![]);
}

fn small(groups: Vec<FeederGroup>) -> Lineup {
    let mut l = lineup::hall();
    l.id = "test-lineup".into();
    l.name = "Test lineup".into();
    l.plant = "=TST".into();
    l.groups = groups;
    l
}

fn group(count: usize, name: &str, kind: lineup::FeederKind, length: f64) -> FeederGroup {
    FeederGroup {
        count,
        name: name.into(),
        kind,
        cable_length_m: length,
    }
}

#[test]
fn other_lineups_validate_and_build_with_the_counts_they_asked_for() {
    for (dol, drives) in [(1, 0), (0, 1), (2, 2), (5, 4), (8, 7)] {
        let mut groups = Vec::new();
        if dol > 0 {
            groups.push(group(dol, "Fan", lineup::dol_4(), 20.0));
        }
        if drives > 0 {
            groups.push(group(drives, "Pump", lineup::drive_22(), 30.0));
        }
        let l = small(groups);
        let spec = l.build_spec().unwrap();
        assert_eq!(validate(&spec), vec![], "{dol} + {drives}");
        let feeders = dol + drives;
        // one power and one control page per bay of three, plus the supply page
        let pages = 1 + 2 * feeders.div_ceil(3);
        assert_eq!(spec.example.pages.len(), pages, "{dol} + {drives}");
        // one motor cable per feeder plus nothing else
        assert_eq!(spec.wiring.cables.len(), feeders);
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    }
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let mut l = lineup::hall();
    l.groups.clear();
    assert!(l.generate().unwrap_err().0.contains("at least one feeder"));
    let mut l = lineup::hall();
    l.power_per_page = 0;
    assert!(l.generate().unwrap_err().0.contains("power page"));
    let mut l = lineup::hall();
    l.groups[0].kind.motor = "nope";
    assert!(l.generate().unwrap_err().0.contains("nope"));
    let mut l = lineup::hall();
    l.groups[0].kind.drive = None;
    l.groups[0].kind.starter = lineup::Starter::Drive;
    assert!(l.generate().unwrap_err().0.contains("names none"));
}

macro_rules! site {
    ($f:literal) => {
        include_str!(concat!("../../../examples/process-site/", $f))
    };
}

#[test]
fn the_process_site_preset_reproduces_the_shipped_spec_byte_for_byte() {
    let t = lineup::process_site().generate().unwrap();
    assert_eq!(t.example, site!("example.toml"), "example.toml");
    assert_eq!(t.devices, site!("devices.toml"), "devices.toml");
    assert_eq!(t.drawing, site!("drawing.toml"), "drawing.toml");
    assert_eq!(t.wiring, site!("wiring.toml"), "wiring.toml");
    assert_eq!(t.cabinet, site!("cabinet.toml"), "cabinet.toml");
}

#[test]
fn the_generated_process_site_equals_the_embedded_spec() {
    let spec = lineup::process_site().build_spec().unwrap();
    assert_eq!(spec, novo_examples::spec::embedded::process_site());
    assert_eq!(validate(&spec), vec![]);
}

#[test]
fn star_delta_feeders_need_a_lineup_with_sections() {
    let mut l = lineup::hall();
    l.groups[0].kind = lineup::star_delta_11();
    assert!(l.generate().unwrap_err().0.contains("star-delta"));
}

#[test]
fn a_two_section_lineup_with_a_star_delta_feeder_builds() {
    let mut l = lineup::process_site();
    l.sections = vec![
        l.sections[0].clone(),
        l.sections[7].clone(),
        l.sections[8].clone(),
    ];
    let spec = l.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    assert_eq!(spec.cabinet.sections.len(), 3);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
}
