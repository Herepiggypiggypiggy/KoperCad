//! Multi-section cabinets: the site example builds one enclosure per section, each sized from its own
//! parts, every part in the section its tag names, every section with its own entries, and the
//! feeder sections with a busbar.

use novo_core::{Document, RailKind, Structure};
use novo_examples::spec;
use novo_examples::spec_validate::validate;

fn built() -> (Document, novo_examples::build::Built) {
    let spec = spec::embedded::site_plant();
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    let built = novo_examples::build::build_spec(&mut doc, &spec).expect("the site example builds");
    (doc, built)
}

#[test]
fn the_site_example_builds_seven_sections_each_with_its_own_enclosure() {
    let (doc, built) = built();
    let locations: Vec<_> = built.sections.iter().map(|s| s.location.as_str()).collect();
    assert_eq!(
        locations,
        [
            "+CAB1", "+CAB2", "+CAB3", "+CAB4", "+CAB5", "+CAB6", "+CAB7"
        ]
    );
    let p = doc.project();
    let cabs: Vec<&Structure> = p
        .structures()
        .filter(|s| s.enclosure && s.plate.is_some())
        .collect();
    assert_eq!(cabs.len(), 7, "one enclosure with a plate per section");
    // Every device of the project belongs to exactly one section, or is in the field.
    let belonging: usize = cabs
        .iter()
        .map(|s| novo_layout::model::belonging(p, s.id).len())
        .sum();
    let in_field = p
        .devices()
        .filter(|d| novo_layout::site::is_field(p, d))
        .count();
    assert_eq!(belonging + in_field, p.devices().count());
    for s in &built.sections {
        assert!(s.devices > 0, "{} holds parts", s.location);
        assert!(s.fill.is_some_and(|f| f > 0.0), "{} has a fill", s.location);
    }
}

#[test]
fn every_section_has_cable_entries_and_the_feeder_sections_a_busbar() {
    let (doc, _) = built();
    let p = doc.project();
    for s in p.structures().filter(|s| s.enclosure && s.plate.is_some()) {
        let (entries, bad) = novo_routing::entry::entries(p, s.id);
        assert!(bad.is_empty(), "{}: {bad:?}", s.tag);
        assert!(!entries.is_empty(), "{} has no entries", s.tag);
        let bars = p
            .all::<novo_core::Rail>()
            .filter(|r| r.structure == s.id && r.kind == RailKind::Busbar)
            .count();
        let feeder = !s.tag.to_string().ends_with("CAB1");
        assert_eq!(bars, usize::from(feeder), "{} busbars", s.tag);
    }
}
