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

    // Without a revision the window still opens: the backups, the revision
    // history and another copy are reached from it.
    assert!(crate::app::workbench::app_runs("revision.compare"));
    d.app.run_command(&ctx, "revision.compare", None);
    d.frame();
    let win = d.app.wb.revisions.compare.take().expect("the window opens");
    assert_eq!((win.from, win.to), (Side::Now, Side::Now));

    let a = d
        .app
        .backend
        .issue_revision(None, "2026-10-15", "AB", "First")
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
        .issue_revision(None, "2026-10-16", "AB", "Second")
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
        .issue_revision(None, "2026-10-15", "AB", "First")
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

/// Build 8 walk: the window of the lesson before stayed up and showed an internal id. It belongs
/// to the project it compared.
#[test]
fn another_project_closes_the_compare_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    let a = d
        .app
        .backend
        .issue_revision(None, "2026-10-15", "AB", "First")
        .unwrap();
    d.app.changed_outside_canvas(&a.changes);
    d.app.run_command(&ctx, "revision.compare", None);
    d.frame();
    assert!(d.app.wb.revisions.compare.is_some());
    d.app.backend.new_project("Other").unwrap();
    d.app.document_replaced();
    d.frame();
    assert!(d.app.wb.revisions.compare.is_none());
}

#[test]
fn the_filter_shows_only_the_generated_sheets_it_names() {
    let sheet = |name: &str| novo_revisions::SheetChange {
        page: novo_core::PageId(1),
        report: "bom".to_owned(),
        name: name.to_owned(),
        kind: novo_revisions::SheetChangeKind::Changed,
    };
    let c = novo_revisions::Comparison {
        from: Side::Now,
        to: Side::Now,
        rows: Vec::new(),
        sheets: vec![sheet("Parts list 1"), sheet("Wire list 1")],
        info: Vec::new(),
    };
    let names = |filter: &str| {
        super::sheets_matching(&c, filter)
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(""), ["Parts list 1", "Wire list 1"]);
    assert_eq!(names(" WIRE "), ["Wire list 1"]);
    assert!(names("cable").is_empty());
}

/// A second copy of the project on disk compares with the one that is open,
/// without any issued revision.
#[test]
fn another_copy_on_disk_compares_with_the_open_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.place("mcb3", 80.0, 48.0);
    d.frame();
    let copy = dir.path().join("copy.kopercad");
    let project = d.app.backend.document().unwrap().project().clone();
    drop(novo_storage::Session::create(&copy, &project).unwrap());
    d.place("mcb3", 120.0, 48.0);
    d.frame();
    d.app.compare_with_file(&copy);
    d.frame();
    d.frame();
    let shown = d.app.wb.revisions.compare.as_ref().unwrap();
    let (_, from, to, result) = shown.shown.as_ref().unwrap();
    assert_eq!((*from, *to), (Side::File, Side::Now));
    let rows = &result.as_ref().unwrap().rows;
    assert!(rows.iter().any(|r| r.kind == ChangeKind::Added), "{rows:?}");
}

/// Every project counts its objects from one, so a project of its own would list nonsense.
#[test]
fn a_project_of_its_own_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.place("mcb3", 80.0, 48.0);
    d.frame();
    let file = dir.path().join("own.kopercad");
    let project = d.app.backend.document().unwrap().project().clone();
    drop(novo_storage::Session::create(&file, &project).unwrap());

    let mut other = Drive::new(&dir.path().join("second"));
    let ctx = other.ctx.clone();
    other.app.run(&ctx, Action::NewProject);
    other.frame();
    other.place("lamp", 80.0, 48.0);
    other.frame();
    other.app.compare_with_file(&file);
    assert!(other.app.wb.revisions.compare.is_none());
}

/// PC2-346: a changed property was listed by its key.
#[test]
fn a_changed_property_is_called_what_the_inspector_calls_it() {
    let field = |name: &str| novo_revisions::FieldChange {
        name: name.to_owned(),
        old: None,
        new: Some("6.5".to_owned()),
        note: None,
    };
    let side = novo_revisions::Side::Now;
    let mut comparison = novo_revisions::Comparison {
        from: side,
        to: side,
        rows: Vec::new(),
        sheets: Vec::new(),
        info: vec![
            field("properties.flc_a"),
            field("properties.wire_colour"),
            field("description"),
        ],
    };
    super::name_fields(&mut comparison);
    let lines: Vec<String> = comparison.info.iter().map(super::field_line).collect();
    assert_eq!(
        lines,
        [
            "Full-load current: (none) → 6.5",
            "Wire colour: (none) → 6.5",
            "description: (none) → 6.5",
        ]
    );
}

#[test]
fn compare_from_the_changes_card_takes_a_mark_with_a_space() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    let issued = d
        .app
        .backend
        .issue_revision(Some("Rev 1".to_owned()), "2026-10-15", "AB", "First")
        .unwrap();
    d.app.changed_outside_canvas(&issued.changes);
    d.frame();
    d.app.toggle_changes(None);
    d.app.open_compare_from_changes();
    assert!(d.app.wb.revisions.compare.is_some());
}

#[test]
fn a_backup_compares_however_much_was_drawn_anew() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, crate::actions::Action::NewProject);
    d.frame();
    d.place("mcb3", 80.0, 48.0);
    let old = dir.path().join("old.kopercad");
    d.app.backend.save(&old).unwrap();
    d.app
        .backend
        .save(&dir.path().join("now.kopercad"))
        .unwrap();
    // Everything drawn anew: new objects, none of the old ones.
    d.app.backend.document_mut().unwrap().undo().unwrap();
    d.place("mcb3", 120.0, 48.0);
    d.app.compare_with_copy(&old, "a file".to_owned(), true);
    assert!(d.app.wb.revisions.compare.is_none(), "another drawing");
    d.app.compare_with_copy(&old, "Backup".to_owned(), false);
    assert!(d.app.wb.revisions.compare.is_some());
}
