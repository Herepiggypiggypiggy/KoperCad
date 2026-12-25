//! The Revision history window.

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

#[test]
fn history_lists_revisions_and_closes_with_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();

    assert!(crate::app::workbench::app_runs("revision.history"));
    d.app.run_command(&ctx, "revision.history", None);
    d.frame();
    let listed = |d: &Drive| {
        let win = d.app.wb.revisions.history.as_ref().expect("open");
        win.history().expect("built").clone()
    };
    assert!(listed(&d).entries.is_empty());

    let a = d
        .app
        .backend
        .issue_revision(None, "2026-10-15", "KV", "First")
        .unwrap();
    d.app.changed_outside_canvas(&a.changes);
    d.place("mcb3", 80.0, 48.0);
    d.frame();
    d.frame();
    let history = listed(&d);
    assert_eq!(history.entries.len(), 1);
    assert_eq!(history.entries[0].author, "KV");
    assert!(!history.pending.expect("A has a kept copy").is_none());

    d.app.backend.new_project("Other").unwrap();
    d.app.document_replaced();
    d.frame();
    assert!(d.app.wb.revisions.history.is_none());
}
