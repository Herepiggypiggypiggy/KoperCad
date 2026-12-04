//! The Edit menu names the Cabinet step it undoes.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

#[test]
fn cabinet_edits_are_named_in_the_edit_menu() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let undo = novo_workflow::commands::get("edit.undo").expect("registered");
    let redo = novo_workflow::commands::get("edit.redo").expect("registered");
    assert!(d.app.cabinet_edit("Wire rule", |tx| {
        novo_routing::project_rules::set_rule(tx, novo_routing::project_rules::SLACK_MM, Some(60.0))
    }));
    assert_eq!(d.app.command_label(undo), "Undo Wire rule");
    d.app.run(&ctx, Action::Undo);
    assert_eq!(d.app.command_label(undo), "Undo");
    assert_eq!(d.app.command_label(redo), "Redo Wire rule");
}
