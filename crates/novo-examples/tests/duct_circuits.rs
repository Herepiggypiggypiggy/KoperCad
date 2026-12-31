//! PW-A-105, judged not a fault: two leads of one series branch that lie side by side in a duct
//! both carry the load and both heat the duct, so each is counted.

use novo_core::Document;

#[test]
fn series_leads_side_by_side_in_a_duct_each_count() {
    let spec = novo_examples::all_examples(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )
    .into_iter()
    .find(|s| s.id == "motor-starter")
    .expect("the motor starter example");
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap();
    let project = doc.project();
    let grouping = novo_checks::wire_size::duct_grouping(
        project,
        &project.netlist(),
        &novo_checks::calc::tables::TableSet::builtin(),
    );
    let tag = |end| {
        novo_checks::plant::endpoint_device(project, end)
            .and_then(|d| project.device(d))
            .map(|d| d.tag.to_string())
    };
    // The lead into the fuse and the lead from the fuse to the contactor.
    let mut counted: Vec<(Option<String>, Option<String>, u32)> = grouping
        .iter()
        .filter_map(|(wire, n)| {
            let wire = project.wire(*wire)?;
            Some((tag(wire.from), tag(wire.to), *n))
        })
        .collect();
    counted.sort();
    let fuse = Some("=A1+CAB-F1".to_string());
    let contactor = Some("=A1+CAB-K1".to_string());
    assert_eq!(counted, [(None, fuse.clone(), 2), (fuse, contactor, 2)]);
}
