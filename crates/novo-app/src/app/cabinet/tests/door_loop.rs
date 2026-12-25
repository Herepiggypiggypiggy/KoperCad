//! Place all that sends wired devices to the door also gives their wires a way across.

use crate::actions::Action;
use crate::app::cabinet::{Ask, hinge_loops};
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

#[test]
fn place_all_adds_a_hinge_loop_for_wired_door_devices() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.switch_workspace(Workspace::Cabinet);
    for _ in 0..3 {
        d.frame();
    }
    let s = d.app.cabinet_plate().expect("a plate").0;
    // Start from an empty plate with no way across to the door.
    let doc = d.app.backend.document_mut().expect("open");
    doc.transact("Empty", |tx| {
        let placed: Vec<_> = tx
            .project()
            .all::<novo_core::CabinetPlacement>()
            .map(|p| p.device)
            .collect();
        for device in placed {
            novo_layout::model::unplace_device(tx, device.raw())?;
        }
        for o in hinge_loops::door_loops(tx.project(), s) {
            tx.set_property(s, novo_layout::openings::key(&o.name), None)?;
        }
        Ok(())
    })
    .expect("emptied");
    assert!(hinge_loops::door_loops(d.doc().project(), s).is_empty());
    d.app.cabinet_ask(
        Ask::PlaceAll,
        Some(s),
        novo_layout::model::load(d.doc().project(), s),
        &novo_layout::model::candidates(d.doc().project(), s),
    );
    d.frame();
    d.app.cabinet_ask(Ask::Accept, Some(s), None, &[]);
    d.frame();
    assert!(
        hinge_loops::has_door_devices(d.doc().project(), s),
        "the starter has pilots"
    );
    assert_eq!(hinge_loops::door_loops(d.doc().project(), s).len(), 1);
}
