//! One count of the circuits sharing a duct, for Check and the wire list.

use std::collections::{BTreeMap, BTreeSet};

use novo_checks::calc::tables::TableSet;
use novo_checks::single_line::single_line;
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
/// side: the count is the fullest cross-section, below the number of circuits
/// that use the busiest duct anywhere along it.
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
    let netlist = project.netlist();
    let tables = TableSet::builtin();
    let grouping = duct_grouping(project, &netlist, &tables);
    let most = grouping.values().copied().max().expect("wires share ducts");
    let diagram = single_line(project, &netlist, &tables, &BTreeMap::new());
    let routed = novo_routing::model::route_project(project);
    let mut runs: BTreeMap<u64, BTreeSet<usize>> = BTreeMap::new();
    for node in &diagram.nodes {
        let segments = node.link.iter().flat_map(|l| &l.segments);
        for duct in segments
            .filter_map(|s| routed.routes.get(&s.wire.raw()))
            .flat_map(|r| &r.ducts)
        {
            runs.entry(*duct).or_default().insert(node.id);
        }
    }
    let busiest = runs.values().map(BTreeSet::len).max().expect("routed runs");
    assert!(
        most >= 6 && (most as usize) < busiest,
        "{most} circuits side by side, {busiest} in the busiest duct"
    );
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
    let fan = doc
        .project()
        .devices()
        .find(|d| {
            d.description
                .starts_with("Extraction fan 1 motor protection")
        })
        .expect("the first extraction fan's breaker");
    let (breaker, tag) = (fan.id, fan.tag.to_string());
    // The largest rating the breaker is judged at, and the largest section
    // any wire behind it needs.
    let judged = |doc: &novo_core::Document| {
        let project = doc.project();
        let sizes = size_wires(project, &project.netlist(), &TableSet::builtin());
        let behind: Vec<_> = sizes
            .by_wire
            .values()
            .filter(|s| s.protector.as_ref().is_some_and(|(t, _)| *t == tag))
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
    let set = judged(&doc);
    assert_eq!(set.0, 8.5);
    // Not stated, below the range, above it: each time the top of the range.
    let mut tops = Vec::new();
    for setting in [None, Some(6.0), Some(12.0)] {
        doc.transact("Setting", |tx| {
            tx.set_property(breaker, "setting_a", setting.map(novo_core::Value::Float))
        })
        .unwrap();
        tops.push(judged(&doc));
    }
    assert_eq!(tops, vec![tops[0]; 3]);
    assert_eq!(tops[0].0, 10.0);
    assert!(tops[0].1 >= set.1, "{set:?} then {:?}", tops[0]);
}

/// Equal cables side by side in one run each count in the bunch of a duct: in a project in which every
/// run is two cables, the fullest cross-section of a duct holds more circuits than with single cables.
/// (A single wire may group fewer: each of its cables carries less of the rating, so it can turn light.)
#[test]
fn cables_in_parallel_crowd_a_duct_with_each_of_their_bodies() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::registry::all_examples(&repo)
        .into_iter()
        .find(|s| s.id == "production-hall-mcc")
        .expect("the production hall example");
    let mut doc = novo_core::Document::default();
    (spec.build)(&mut doc).unwrap();
    let tables = TableSet::builtin();
    let before = duct_grouping(doc.project(), &doc.project().netlist(), &tables);
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Parallel", |tx| {
        for id in &wires {
            tx.set_property(*id, "parallel", Some(novo_core::Value::Int(2)))?;
        }
        Ok(())
    })
    .unwrap();
    let after = duct_grouping(doc.project(), &doc.project().netlist(), &tables);
    let most_before = before.values().copied().max().expect("wires share ducts");
    let most_after = after.values().copied().max().expect("wires share ducts");
    assert!(most_after > most_before, "{most_before} then {most_after}");
}
