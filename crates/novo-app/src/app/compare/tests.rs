//! The Compare revisions window: command, sides, and what it lists.

use novo_core::SymbolInstance;
use novo_revisions::{ChangeKind, Side};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

#[test]
fn compare_lists_what_changed_between_two_revisions_and_now() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let moved = d.place("mcb3", 80.0, 48.0);
    d.frame();

    // Without a revision there is nothing to compare.
    assert!(crate::app::workbench::app_runs("revision.compare"));
    d.app.run_command(&ctx, "revision.compare", None);
    assert!(d.app.wb.revisions.compare.is_none());

    let a = d
        .app
        .backend
        .issue_revision(None, "2026-10-15", "TV", "First")
        .unwrap();
    d.app.changed_outside_canvas(&a.changes);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Move", |tx| {
            tx.update::<SymbolInstance>(moved, |s| s.placement.origin.x += 10.0)
        })
        .unwrap();
    let b = d
        .app
        .backend
        .issue_revision(None, "2026-10-16", "TV", "Second")
        .unwrap();
    d.app.changed_outside_canvas(&b.changes);
    d.frame();

    // Default: the latest revision against now, which differ in nothing.
    d.app.run_command(&ctx, "revision.compare", None);
    d.frame();
    let win = d
        .app
        .wb
        .revisions
        .compare
        .as_ref()
        .expect("the window opens");
    let (_, from, to, result) = win.shown.as_ref().expect("compared");
    assert_eq!((*from, *to), (Side::Revision(b.revision), Side::Now));
    assert!(result.as_ref().unwrap().is_empty());

    // A against B names the moved symbol with its old and new position.
    d.app.run_command(&ctx, "revision.compare", Some("A B"));
    d.frame();
    let win = d.app.wb.revisions.compare.as_ref().unwrap();
    let (_, _, _, result) = win.shown.as_ref().unwrap();
    let c = result.as_ref().unwrap();
    let row = c
        .rows
        .iter()
        .find(|r| matches!(r.kind, ChangeKind::Changed { .. }))
        .expect("a changed row");
    let position = row.fields.iter().find(|f| f.name == "position").unwrap();
    assert_eq!(position.note.as_deref(), Some("moved 10 mm right"));
    assert!(super::field_line(position).contains("→"));

    // An unknown revision keeps the window as it was and says so.
    d.app.run_command(&ctx, "revision.compare", Some("Q"));
    assert!(
        d.app
            .messages()
            .iter()
            .any(|m| m.text.contains("no revision Q") || m.text.contains("There is no revision Q"))
    );
}

#[test]
fn compare_draws_a_side_read_only_with_the_changes_outlined() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let moved = d.place("mcb3", 80.0, 48.0);
    d.frame();
    let a = d
        .app
        .backend
        .issue_revision(None, "2026-10-15", "TV", "First")
        .unwrap();
    d.app.changed_outside_canvas(&a.changes);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Move", |tx| {
            tx.update::<SymbolInstance>(moved, |s| s.placement.origin.x += 10.0)
        })
        .unwrap();
    d.frame();

    d.app.run_command(&ctx, "revision.compare", Some("A now"));
    d.app.wb.revisions.compare.as_mut().unwrap().show_drawing();
    d.frame();
    d.frame();
    let marks = d
        .app
        .wb
        .revisions
        .compare
        .as_ref()
        .unwrap()
        .drawing_marks()
        .unwrap();
    assert!(
        marks.iter().any(|m| m.text.starts_with("changed")),
        "the moved symbol is outlined on the drawing"
    );
    // Laid over each other the moved breaker is there twice, once in each colour, and what did
    // not change (the sheet) once.
    d.app.wb.revisions.compare.as_mut().unwrap().show_overlay();
    d.frame();
    d.frame();
    let win = d.app.wb.revisions.compare.as_ref().unwrap();
    let count = win.overlay_count().unwrap();
    assert!(count.old > 0 && count.new > 0, "{count:?}");
    assert_eq!(count.old, count.new, "{count:?}");
    assert!(count.same > 0, "{count:?}");
    // Drawing is read only: the project is untouched by it.
    assert!(d.app.backend.document().unwrap().project().revision() > 0);
}

#[test]
fn a_copy_in_another_file_is_compared_and_a_project_of_its_own_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ours = dir.path().join("ours");
    let mut d = Drive::new(&ours);
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let moved = d.place("mcb3", 80.0, 48.0);
    d.frame();
    let copy = dir.path().join("copy.kopercad");
    let save = |d: &Drive, to: &std::path::Path| {
        novo_storage::ProjectFile::create(to, d.app.backend.document().unwrap().project()).unwrap();
    };
    save(&d, &copy);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Move", |tx| {
            tx.update::<SymbolInstance>(moved, |s| s.placement.origin.x += 10.0)
        })
        .unwrap();
    assert!(crate::app::workbench::app_runs("revision.compare_file"));
    assert!(d.app.compare_with(&copy));
    d.app.wb.revisions.compare.as_mut().unwrap().show_overlay();
    d.frame();
    d.frame();
    let win = d.app.wb.revisions.compare.as_ref().unwrap();
    let (_, from, to, result) = win.shown.as_ref().unwrap();
    assert_eq!((*from, *to), (Side::File, Side::Now));
    let rows = &result.as_ref().unwrap().rows;
    assert!(rows.iter().any(|r| r.id == moved.into()), "{rows:?}");
    let count = win.overlay_count().unwrap();
    assert!(count.old > 0 && count.new > 0, "{count:?}");

    // The same on paper: the page that differs and no other.
    let print = d.app.compared_print(win).expect("both sides are drawn");
    assert_eq!(print.pages(), 1);

    // A project of its own shares no page: a list of everything would say nothing.
    d.app.wb.revisions.compare = None;
    let mut other = Drive::new(&dir.path().join("other"));
    let ctx = other.ctx.clone();
    other.app.run(&ctx, Action::NewProject);
    other.frame();
    assert!(!other.app.compare_with(&copy));
    assert!(other.app.wb.revisions.compare.is_none());
}
