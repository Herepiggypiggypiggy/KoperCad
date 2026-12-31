//! A meter across a 24 V contactor coil in the shipped PLC cabinet reads a coil's ohms, not
//! those of a mains coil (walk PC2-197: 17.63 kOhm on -K21).

use novo_core::Endpoint;

#[test]
fn the_conveyor_contactor_reads_like_a_24_v_coil() {
    let mut doc = novo_core::Document::default();
    novo_examples::gallery::plc::build_plc_example(&mut doc).unwrap();
    let project = doc.project();
    let coil = project
        .symbols()
        .find(|s| {
            novo_sim::is_coil(s)
                && s.device()
                    .and_then(|d| project.device(d))
                    .is_some_and(|d| d.tag.to_string().ends_with("-K21"))
        })
        .expect("the coil of -K21");
    let netlist = project.netlist();
    let reading = novo_sim::measure::resistance(
        project,
        &netlist,
        &novo_sim::rest_state(project),
        Endpoint::pin(coil.id, 0),
        Endpoint::pin(coil.id, 1),
    );
    let text = format!("{reading:?}");
    assert!(text.contains("192"), "24 V, 3 W: {text}");
}
