//! Placement fixes from the feature tests: Place all keeps the zones, a
//! device is never put on another one.

use super::cabinet::Ask;
use super::cabinet_rules;
use super::gate1_tests::Drive;
use crate::actions::Action;

fn project(d: &Drive) -> &novo_core::Project {
    d.app.backend.document().unwrap().project()
}

#[test]
fn place_all_on_the_example_keeps_breakers_above_terminals() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let ids: Vec<u64> = layout.placements.iter().map(|p| p.id).collect();
    d.app.cabinet_ask(Ask::Remove(ids), Some(cab), None, &[]);
    d.frame();
    let layout = novo_layout::model::load(project(&d), cab);
    let cands = novo_layout::model::candidates(project(&d), cab);
    d.app.cabinet_ask(Ask::PlaceAll, Some(cab), layout, &cands);
    d.frame();
    d.app.cabinet_ask(Ask::Accept, Some(cab), None, &[]);
    d.frame();
    let layout = novo_layout::model::load(project(&d), cab).unwrap();
    let y_of = |d: &Drive, tail: &str| {
        let id = project(d)
            .all::<novo_core::Device>()
            .find(|dev| dev.tag.to_string().ends_with(tail))
            .unwrap()
            .id
            .raw();
        layout.placements.iter().find(|p| p.id == id).unwrap().y
    };
    // The plate still has the example's ducts, which cut it into bands; the
    // zones hold over the whole plate all the same.
    assert!(!layout.ducts.is_empty());
    assert!(y_of(&d, "-F1") < y_of(&d, "-K1"), "breakers above relays");
    assert!(y_of(&d, "-K1") < y_of(&d, "-X1"), "terminals at the bottom");
    let judged = cabinet_rules::judge(project(&d), cab, &d.app.cabinet.rules.rules);
    assert!(judged.violations.is_empty(), "{:?}", judged.violations);
}
