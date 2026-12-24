//! B5-11: a defect planted in a button contact does not show as the button being pressed.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

#[test]
fn a_stuck_open_stop_contact_leaves_the_stop_button_released() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let page = project
        .symbols()
        .find(|s| {
            s.device()
                .and_then(|id| project.device(id))
                .is_some_and(|x| x.tag.to_string().ends_with("-S0"))
        })
        .expect("the stop button is drawn")
        .page;
    d.app.show_page(page);
    d.app
        .wb
        .live
        .defects
        .inject(novo_sim::inject::Defect::ContactStuckOpen {
            device: "-S0".to_owned(),
            pin: Some("11".to_owned()),
        });
    d.app.toggle_live();
    for _ in 0..5 {
        d.frame_with(Vec::new());
    }
    let (_, operators) = d
        .app
        .wb
        .live
        .operate
        .list
        .as_ref()
        .expect("the Live card lists what can be operated");
    let stop = operators
        .iter()
        .find(|o| o.label.ends_with("-S0"))
        .expect("-S0 is on the card");
    assert_eq!((stop.state, stop.active), ("released", false));
}
