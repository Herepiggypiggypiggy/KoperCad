//! PW-A-105: the fuse, contactor, overload relay and motor of one branch were counted as
//! separate circuits lying in the same duct.

#[test]
fn one_motor_branch_is_one_circuit_in_the_duct() {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let all = novo_examples::registry::all_examples(&repo);
    let spec = all.iter().find(|s| s.id == "motor-starter").unwrap();
    let mut doc = novo_core::Document::default();
    (spec.build)(&mut doc).unwrap();
    let project = doc.project();
    let grouping = novo_checks::wire_size::duct_grouping(
        project,
        &project.netlist(),
        &novo_checks::calc::tables::TableSet::builtin(),
    );
    // One circuit everywhere, so no wire is listed.
    assert!(grouping.is_empty(), "circuits counted: {grouping:?}");
}
