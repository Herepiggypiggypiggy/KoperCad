//! One count of the circuits sharing a duct, for Check and the wire list.

use novo_checks::calc::tables::TableSet;
use novo_checks::wire_size::{duct_grouping, size_wires};
use novo_checks::{ProblemKind, check};

#[test]
fn check_and_the_wire_list_count_the_same_circuits() {
    let mut doc = novo_core::Document::default();
    novo_examples::gallery::mcc::build_mcc_example(&mut doc).unwrap();
    let project = doc.project();
    let netlist = project.netlist();
    let tables = TableSet::builtin();
    let grouping = duct_grouping(project, &netlist, &tables);
    let sizes = size_wires(project, &netlist, &tables);
    for (wire, size) in &sizes.by_wire {
        if let Some(n) = grouping.get(wire) {
            assert_eq!(size.grouped_circuits, *n);
        }
    }
    // Every wire Check reports for its size is one the list calls undersized.
    let listed: Vec<_> = sizes.undersized().map(|s| s.wire).collect();
    for p in check(project) {
        if p.kind != ProblemKind::CableRating || !p.message.contains("its run needs") {
            continue;
        }
        assert!(
            p.at.iter()
                .any(|a| matches!(a, novo_core::AnyId::Wire(w) if listed.contains(w))),
            "{}",
            p.message
        );
    }
}

/// Circuits that use one trunk at different places along it never lie side by
/// side: the hall's 54 circuits in the trunk are at most 43 at any cross-section.
#[test]
fn a_trunk_is_counted_at_its_fullest_cross_section() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::registry::all_examples(&repo)
        .into_iter()
        .find(|s| s.id == "production-hall-mcc")
        .expect("the production hall example");
    let mut doc = novo_core::Document::default();
    (spec.build)(&mut doc).unwrap();
    let project = doc.project();
    let grouping = duct_grouping(project, &project.netlist(), &TableSet::builtin());
    let most = grouping.values().copied().max().expect("wires share ducts");
    assert!((20..=43).contains(&most), "{most} circuits side by side");
}

/// A breaker's stated setting is its rating for cable sizing only when it is
/// inside the breaker's range and not below the load; otherwise the wire is
/// judged at the top of the range, as before.
#[test]
fn a_cable_is_sized_on_a_usable_breaker_setting() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::registry::all_examples(&repo)
        .into_iter()
        .find(|s| s.id == "production-hall-mcc")
        .expect("the production hall example");
    let mut doc = novo_core::Document::default();
    (spec.build)(&mut doc).unwrap();
    let breaker = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-Q28"))
        .map(|d| d.id)
        .expect("the first blower's breaker");
    // The largest rating the breaker is judged at, and the largest section
    // any wire behind it needs.
    let judged = |doc: &novo_core::Document| {
        let project = doc.project();
        let sizes = size_wires(project, &project.netlist(), &TableSet::builtin());
        let behind: Vec<_> = sizes
            .by_wire
            .values()
            .filter(|s| {
                s.protector
                    .as_ref()
                    .is_some_and(|(tag, _)| tag.ends_with("-Q28"))
            })
            .collect();
        let rating = behind
            .iter()
            .filter_map(|s| s.protector.as_ref().map(|p| p.1))
            .fold(0.0, f64::max);
        let section = behind
            .iter()
            .filter_map(|s| s.required_mm2)
            .fold(0.0, f64::max);
        (rating, section)
    };
    assert_eq!(judged(&doc), (20.0, 10.0));
    // Not stated, below the range, above it: each time the top of the range.
    for setting in [None, Some(18.0), Some(30.0)] {
        doc.transact("Setting", |tx| {
            tx.set_property(breaker, "setting_a", setting.map(novo_core::Value::Float))
        })
        .unwrap();
        assert_eq!(judged(&doc), (25.0, 16.0), "setting {setting:?}");
    }
}
