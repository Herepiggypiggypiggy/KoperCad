//! Compare layouts drives the whole app: the command opens the window with every layout, "Use"
//! applies one as a single undo step.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

#[test]
fn the_command_compares_and_use_is_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.switch_workspace(Workspace::Cabinet);
    for _ in 0..3 {
        d.frame();
    }
    let structure = d.app.cabinet_plate().expect("a plate").0;
    d.app.run_command(&ctx, "cabinet.layouts", None);
    for _ in 0..3 {
        d.frame();
    }
    let keys: Vec<_> = d
        .app
        .cabinet
        .layouts
        .as_ref()
        .expect("the window is open")
        .rows
        .iter()
        .map(|o| o.key)
        .collect();
    assert_eq!(keys, ["standard", "cool", "tidy", "open"]);
    let before = format!(
        "{:?}",
        novo_layout::model::load(d.doc().project(), structure)
    );
    d.app.use_cabinet_layout("open");
    d.frame();
    assert!(d.app.cabinet.layouts.is_none());
    let after = format!(
        "{:?}",
        novo_layout::model::load(d.doc().project(), structure)
    );
    assert_ne!(before, after, "the plate was laid out again");
    d.app.run(&ctx, Action::Undo);
    d.frame();
    let back = format!(
        "{:?}",
        novo_layout::model::load(d.doc().project(), structure)
    );
    assert_eq!(before, back, "one undo step puts it back");
}

#[test]
fn asked_from_the_schematic_it_opens_on_the_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run_command(&ctx, "cabinet.layouts", None);
    for _ in 0..4 {
        d.frame();
    }
    assert!(
        d.app.cabinet.layouts.is_some(),
        "no window for the starter's plate"
    );
}

/// The table measures what "Use" gives, the hinge loop it adds included.
#[test]
fn the_wire_in_the_table_is_the_wire_after_use_without_a_hinge_loop() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.switch_workspace(Workspace::Cabinet);
    for _ in 0..3 {
        d.frame();
    }
    let structure = d.app.cabinet_plate().expect("a plate").0;
    let loops = crate::app::cabinet::hinge_loops::door_loops(d.doc().project(), structure);
    assert!(
        !loops.is_empty(),
        "the starter has a hinge loop to take off"
    );
    assert!(d.app.cabinet_edit("Take the loop off", |tx| {
        for o in &loops {
            tx.set_property(structure, novo_layout::openings::key(&o.name), None)?;
        }
        Ok(())
    }));
    d.app.run_command(&ctx, "cabinet.layouts", None);
    for _ in 0..3 {
        d.frame();
    }
    let said = d.app.cabinet.layouts.as_ref().expect("the window").rows[0].wire_mm;
    d.app.use_cabinet_layout("standard");
    d.frame();
    let routed = novo_routing::model::route_project(d.doc().project());
    let wire: f64 = routed
        .plans
        .iter()
        .filter(|(id, _)| *id == structure)
        .flat_map(|(_, plan)| plan.routes.iter())
        .map(|r| r.length_mm)
        .sum();
    assert!((said - wire).abs() < 1.0, "table {said}, after use {wire}");
}

/// A plan still waiting for Accept was made for the plate as it was, so "Use" drops it. The
/// present plate has its own row, so a layout with fewer ducts can be seen.
#[test]
fn use_drops_a_waiting_plan_and_the_present_plate_is_listed() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.switch_workspace(Workspace::Cabinet);
    for _ in 0..3 {
        d.frame();
    }
    let structure = d.app.cabinet_plate().expect("a plate").0;
    d.app.run_command(&ctx, "cabinet.layouts", None);
    for _ in 0..3 {
        d.frame();
    }
    let present = d
        .app
        .cabinet
        .layouts
        .as_ref()
        .and_then(|c| c.present.clone());
    let present = present.expect("a row for the plate as it is");
    let ducts = novo_layout::model::load(d.doc().project(), structure)
        .expect("a layout")
        .ducts
        .len();
    assert_eq!(present.ducts, ducts);
    let plan = novo_layout::plan::Plan::default();
    d.app
        .cabinet
        .surface_preview
        .push(("Door".to_owned(), plan));
    d.app.use_cabinet_layout("open");
    assert!(d.app.cabinet.surface_preview.is_empty());
}
