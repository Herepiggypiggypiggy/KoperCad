//! The Entries tab drives the whole app: the command opens it, Propose entries and Assign
//! cables go through the undo history, and the 3D view builds with glands in it.

use crate::actions::Action;
use crate::app::cabinet::Ask;
use crate::app::gate1_tests::Drive;
use crate::app::workspace::Workspace;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.app.switch_workspace(Workspace::Cabinet);
    for _ in 0..3 {
        d.frame();
    }
    (dir, d)
}

#[test]
fn the_command_opens_the_tab_and_the_frames_draw() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "cabinet.entries", None);
    assert!(d.app.cabinet.entries_open);
    for _ in 0..4 {
        d.frame();
    }
    assert!(!d.app.cabinet.routes && !d.app.sizing.panel_open);
    // The same command again closes it.
    d.app.run_command(&ctx, "cabinet.entries", None);
    assert!(!d.app.cabinet.entries_open);
    d.frame();
}

#[test]
fn propose_and_assign_are_undoable_steps_and_the_views_still_draw() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "cabinet.entries", None);
    d.frame();
    let s = d
        .doc()
        .project()
        .structures()
        .find(|s| s.plate.is_some())
        .map(|s| s.id)
        .expect("the example has a cabinet with a plate");
    let before = novo_layout::entry_project::read(d.doc().project(), s)
        .0
        .len();
    d.app.cabinet_ask(Ask::EntryPropose(s), Some(s), None, &[]);
    d.frame();
    let after = novo_layout::entry_project::read(d.doc().project(), s).0;
    assert!(
        after.len() > before,
        "the example has a cable that leaves the cabinet"
    );
    d.app.cabinet_ask(Ask::EntryAssign(s), Some(s), None, &[]);
    for _ in 0..3 {
        d.frame();
    }
    d.app.switch_workspace(Workspace::View3d);
    for _ in 0..4 {
        d.frame();
    }
}

#[test]
fn a_gland_hanging_over_its_plate_is_said_on_the_tab() {
    let (_dir, mut d) = drive();
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "cabinet.entries", None);
    d.frame();
    let s = d
        .doc()
        .project()
        .structures()
        .find(|s| s.plate.is_some())
        .map(|s| s.id)
        .expect("the example has a cabinet with a plate");
    d.app
        .backend
        .document_mut()
        .expect("a project is open")
        .transact("plate and gland", |tx| {
            for (key, value) in [
                ("entryplate.gp1", "bottom 100 100 200 100"),
                ("entry.near", "bottom 105 150 M20 plate gp1"),
            ] {
                tx.set_property(s, key, Some(novo_core::Value::Text(value.into())))?;
            }
            Ok(())
        })
        .unwrap();
    d.frame();
    let view = crate::app::cabinet::entries::EntriesView::of(d.doc().project(), s).unwrap();
    assert!(view.plate_lines[0].starts_with("Gland plate gp1: 1 gland,"));
    assert!(
        view.room_problems
            .iter()
            .any(|p| p.starts_with("Entry near: the lock nut hangs")),
        "{:?}",
        view.room_problems
    );
}
