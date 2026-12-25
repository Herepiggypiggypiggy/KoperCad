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
