//! Gate 1 window tests: revisions.

use super::*;

#[test]
fn the_issue_revision_window_proposes_everything_and_issues_in_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(super::super::workbench::app_runs("revision.issue"));
    d.app
        .run_command(&ctx, "revision.issue", Some("Motor M3 added"));
    d.frame();
    let draft = d.app.wb.revisions.issue.take().expect("the window opens");
    assert_eq!(draft.index, "A", "the first index of the rule");
    assert_eq!(draft.description, "Motor M3 added", "text after the verb");
    assert_eq!(draft.date.len(), 10);
    let mut draft = draft;
    draft.author = "TV".into();
    d.app.submit_issue(draft);
    d.frame();
    assert!(
        d.app.wb.revisions.issue.is_none(),
        "the window closes: {:?}",
        d.app.wb.revisions.issue
    );
    assert_eq!(d.app.settings.initials, "TV", "the initials are remembered");
    let project = d.app.backend.document().unwrap().project();
    let latest = project.latest_revision().unwrap();
    assert_eq!(
        (
            latest.index.as_str(),
            latest.author.as_str(),
            latest.description.as_str()
        ),
        ("A", "TV", "Motor M3 added")
    );
    assert!(
        project
            .pages()
            .all(|p| p.frozen.as_ref().is_some_and(|f| f.revision == "A"))
    );
    // Later: an empty description is refused unless "No description" is ticked.
    d.app.run_command(&ctx, "revision.issue", None);
    let mut blank = d.app.wb.revisions.issue.take().unwrap();
    blank.description = "  ".into();
    d.app.submit_issue(blank);
    let kept = d
        .app
        .wb
        .revisions
        .issue
        .take()
        .expect("the window stays open");
    assert!(kept.error.as_deref().unwrap().contains("what changed"));
    assert_eq!(
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .revisions()
            .count(),
        1
    );
    // The next proposal follows, and a taken index is refused in place.
    d.app.run_command(&ctx, "revision.issue", None);
    assert_eq!(d.app.wb.revisions.issue.as_ref().unwrap().index, "B");
    let mut again = d.app.wb.revisions.issue.take().unwrap();
    again.index = "A".into();
    d.app.submit_issue(again);
    assert!(d.app.wb.revisions.issue.as_ref().unwrap().error.is_some());
    d.app.run(&ctx, Action::Undo);
    d.app.run(&ctx, Action::Undo);
    d.frame();
}

#[test]
fn the_title_block_prints_the_set_revision_after_an_issue() {
    use novo_canvas::model::item_id;
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let page = d.app.current_page.expect("a page is shown");
    let texts = |d: &Drive| -> Vec<String> {
        let view = d.app.canvas.schematic_ref().unwrap();
        let scene = view.scene().unwrap().scene();
        scene
            .get(item_id(page))
            .unwrap()
            .labels
            .iter()
            .map(|l| l.text.clone())
            .collect()
    };
    assert!(!texts(&d).iter().any(|t| t.contains("set A")));
    let doc = d.app.backend.document_mut().unwrap();
    let outcome = doc
        .execute(novo_core::Command::IssueRevision {
            index: "A".into(),
            date: "2026-10-15".into(),
            author: "TV".into(),
            description: String::new(),
            note: String::new(),
        })
        .unwrap();
    d.app.changed_outside_canvas(&outcome.changes);
    d.frame();
    d.frame();
    assert!(
        texts(&d).iter().any(|t| t == "(set A)"),
        "a page without a kept snapshot shows only the set: {:?}",
        texts(&d)
    );
}

#[test]
fn changes_mode_marks_added_changed_and_removed_objects_since_a_revision() {
    use novo_canvas::marks::{MarkKind, MarkTarget};
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    // Without a revision there is nothing to compare with.
    d.app.run_command(&ctx, "view.changes", None);
    assert!(d.app.wb.changes_ui.mode.is_none());
    let kept = d.place("mcb3", 80.0, 48.0);
    let gone = d.place("mcb3", 80.0, 120.0);
    d.frame();
    let issued = d
        .app
        .backend
        .issue_revision(None, "2026-10-15", "TV", "First");
    d.app.changed_outside_canvas(&issued.unwrap().changes);
    let added = d.place("mcb3", 160.0, 48.0);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Move", |tx| {
            tx.update::<novo_core::SymbolInstance>(kept, |s| s.placement.origin.x += 10.0)
        })
        .unwrap();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Delete", |tx| tx.remove(gone))
        .unwrap();
    d.frame();
    d.app.run_command(&ctx, "view.changes", None);
    d.frame();
    d.frame();
    assert!(
        d.app.wb.changes_ui.mode.is_some(),
        "the mode opens against A"
    );
    let marks = d
        .app
        .canvas
        .schematic_ref()
        .unwrap()
        .canvas
        .marks
        .list
        .clone();
    let on = |kind, id: SymbolId| {
        marks.iter().any(|m| {
            m.kind == kind && m.target == MarkTarget::Item(novo_canvas::model::item_id(id))
        })
    };
    assert!(on(MarkKind::Added, added), "{marks:?}");
    assert!(on(MarkKind::Modified, kept));
    assert!(
        marks
            .iter()
            .any(|m| m.kind == MarkKind::Removed && matches!(m.target, MarkTarget::Area(_))),
        "a dashed ghost where the removed symbol was"
    );
    d.app.run_command(&ctx, "view.changes", None);
    d.frame();
    assert!(
        d.app.wb.changes_ui.mode.is_none(),
        "the same command turns it off"
    );
}
