//! The configurator crane's limit switches and operator push buttons are on the machine or the
//! pendant, so they take no room on the cabinet's plate (walk finding PW-B-082).

use novo_examples::gallery::template::crane::{CraneOptions, build_crane_template_on};
use novo_layout::site::{Site, stated_site};

#[test]
fn limit_switches_and_push_buttons_are_in_the_field() {
    let mut doc = novo_core::Document::new(novo_core::Project::new("crane"));
    build_crane_template_on(&mut doc, "2026-12-25", CraneOptions::default()).unwrap();
    let project = doc.project();
    let mut checked = 0;
    for symbol in project.symbols() {
        let kind = &symbol.symbol.0;
        if !(kind.starts_with("iec/operators/") || kind.starts_with("iec/contacts/position_")) {
            continue;
        }
        let device = project.device(symbol.device().unwrap()).unwrap();
        assert_eq!(
            stated_site(project, device),
            Some(Site::Field),
            "{}",
            device.tag
        );
        checked += 1;
    }
    assert!(checked >= 15, "only {checked} switches and buttons found");
}
