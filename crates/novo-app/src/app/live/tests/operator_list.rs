//! SF-03: the Live card lists the two-channel emergency stop with the other hand devices.

#[test]
fn the_two_channel_emergency_stop_is_on_the_live_card() {
    let mut doc = novo_core::Document::default();
    novo_examples::gallery::estop_machine::build_estop_machine_example(&mut doc).unwrap();
    let project = doc.project();
    let page = project
        .symbols()
        .find(|s| s.symbol.0.ends_with("emergency_stop_2ch"))
        .expect("the stop is drawn")
        .page;
    let rest = novo_sim::rest_state(project);
    let listed = crate::app::live::operators(project, page, &rest);
    let stop = listed
        .iter()
        .find(|o| o.label.ends_with("-S0"))
        .expect("-S0 is listed");
    assert_eq!(
        (stop.kind, stop.state, stop.action),
        ("emergency stop", "released", "Press in")
    );
}
