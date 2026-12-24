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
    let poles = d.app.wb.live.poles.is_closed(symbol, 0);
    d.app.live_pole_clicked(symbol, 0, true);
    assert_eq!(d.app.wb.live.poles.is_closed(symbol, 0), poles);
    d.frame();
    let flags = d.app.sim_flags_of(crate::app::sim::flags::LIVE);
    assert!(
        flags.iter().any(|f| f.title.contains("-F3 has tripped")),
        "the click says why nothing happens: {flags:?}"
    );
}

#[test]
fn switching_on_an_engine_tripped_breaker_resets_it() {
    use novo_checks::protection::live::{Cause, Trip};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.toggle_live();
    for _ in 0..3 {
        d.frame();
    }
    let project = d.app.backend.document().unwrap().project();
    let guard = d
        .app
        .wb
        .live
        .protect
        .bench
        .guards
        .iter()
        .find(|g| g.tag.ends_with("-F3"))
        .expect("the live view protects -F3");
    let (id, tag) = (guard.id, guard.tag.clone());
    let symbol = project
        .symbols()
        .find(|s| s.device() == Some(id) && !s.pass_through.is_empty())
        .expect("-F3 is drawn")
        .id;
    let guards = &mut d.app.wb.live.protect.bench.guards;
    guards.iter_mut().find(|g| g.id == id).unwrap().tripped = Some(Trip {
        cause: Cause::Magnetic,
        at_s: 0.0,
        current_a: 100.0,
    });
    let trip = Defect::Tripped { device: tag };
    d.app.wb.live.defects.inject(trip.clone());
    d.app.live_pole_clicked(symbol, 0, true);
    let live = &d.app.wb.live;
    assert!(
        live.protect.bench.guard(id).unwrap().tripped.is_none(),
        "the breaker is reset"
    );
    assert!(!live.defects.has(&trip), "its contacts close again");
}
