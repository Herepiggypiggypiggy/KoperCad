//! The Process and pumping kit's safety function set reads, and each function can be rated once
//! it is added to a project.

use novo_checks::safety_set::{coverage, parse};

#[test]
fn the_kit_set_reads_and_shows_what_is_open() {
    let text =
        include_str!("../../../addons/process-pumping/pack/data/safety/pumping.safety-set.toml");
    let set = parse(text, "process-pumping", "Process and pumping kit").unwrap();
    let names: Vec<&str> = set
        .functions
        .iter()
        .map(|f| f.function.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Emergency stop", "Dry-run cut-off", "High-level call"]
    );
    let project = novo_core::Document::default();
    let added: Vec<_> = set.functions.iter().map(|f| f.function.clone()).collect();
    let rows = coverage(project.project(), &set, &added[..1]).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].text(), "2 part(s) not bound to a device");
    assert_eq!(rows[1].text(), "not added yet");
}
