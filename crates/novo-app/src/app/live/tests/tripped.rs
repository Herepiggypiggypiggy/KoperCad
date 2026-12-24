//! LS-TRIP: "Switch on" on a tripped breaker resets it, or says why it stays off.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use novo_sim::inject::Defect;

#[test]
fn a_breaker_tripped_by_a_defect_says_so_when_switched_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    let project = d.app.backend.document().unwrap().project();
    let (page, symbol) = project
        .symbols()
        .find(|s| {
            !s.pass_through.is_empty()
                && s.device()
                    .and_then(|id| project.device(id))
                    .is_some_and(|x| x.tag.to_string().ends_with("-F3"))
        })
        .map(|s| (s.page, s.id))
        .expect("the control fuse or breaker is drawn");
    let tag = project
        .symbol(symbol)
        .and_then(|s| s.device())
        .and_then(|id| project.device(id))
        .map(|x| x.tag.to_string())
        .unwrap();
    d.app.show_page(page);
    d.app.toggle_live();
    d.frame();
    d.app
        .wb
        .live
        .defects
        .inject(Defect::Tripped { device: tag });
    d.frame();
    let before = d.app.messages().len();
    let poles = d.app.wb.live.poles.is_closed(symbol, 0);
    d.app.live_pole_clicked(symbol, 0, true);
    assert_eq!(d.app.wb.live.poles.is_closed(symbol, 0), poles);
    assert!(
        d.app.messages()[before..]
            .iter()
            .any(|m| m.text.contains("-F3 has tripped")),
        "the click says why nothing happens"
    );
}
