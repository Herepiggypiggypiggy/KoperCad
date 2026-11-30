//! Where a project is left, and what the shell says when a key does nothing
//! (session and reopen bugs from the feature tests).

use super::gate1_tests::Drive;
use crate::actions::Action;
use crate::backend::ProjectBackend;

fn drive() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let d = Drive::new(&dir.path().join("untitled"));
    (dir, d)
}

#[test]
fn a_project_reopens_at_the_page_and_zoom_it_was_left_at() {
    let (dir, mut d) = drive();
    let path = dir.path().join("view.kopercad");
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&path));
    // Leave the view somewhere that is not a fit.
    d.app.canvas.restore_view([123.0, 77.0, 3.25]);
    d.frame();
    d.frame();
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    let left = d
        .app
        .settings
        .saved_view(&path)
        .cloned()
        .expect("remembered");
    assert!((left.view[2] - 3.25).abs() < 1e-3, "{:?}", left.view);

    d.app.open_path(&path);
    d.frame();
    d.frame();
    let view = d.app.canvas.view_state().unwrap();
    assert!(
        (view[0] - 123.0).abs() < 0.5 && (view[1] - 77.0).abs() < 0.5,
        "{view:?}"
    );
    assert!((view[2] - 3.25).abs() < 1e-3, "{view:?}");
    assert_eq!(
        d.app.current_page(),
        d.app.pages().get(left.page).map(|p| p.0)
    );
}

#[test]
fn a_project_never_seen_before_opens_fitted() {
    let (dir, mut d) = drive();
    let path = dir.path().join("fresh.kopercad");
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&path));
    d.app.settings.saved_views.clear();
    d.app.run(&ctx, Action::CloseProject);
    d.app.settings.saved_views.clear();
    d.app.open_path(&path);
    d.frame();
    d.frame();
    let view = d.app.canvas.view_state().unwrap();
    assert!(view[2] > 0.05 && view[2] < 20.0, "a fit zoom: {view:?}");
}

#[test]
fn save_in_a_read_only_project_says_why() {
    let (dir, mut d) = drive();
    let path = dir.path().join("ro.kopercad");
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    assert!(d.app.save_to(&path));
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    d.app.open_path_as(&path, true);
    d.frame();
    let before = d.app.messages().len();
    d.app.run(&ctx, Action::SaveProject);
    let said = &d.app.messages()[before..];
    assert!(
        said.iter().any(|m| m.text.contains("read-only")),
        "{:?}",
        said.iter().map(|m| &m.text).collect::<Vec<_>>()
    );
}

#[test]
fn unsaved_projects_from_a_crash_are_listed_when_a_named_project_opens_first() {
    let dir = tempfile::tempdir().unwrap();
    crate::backend::tests::crash_untitled(dir.path());
    let mut backend = crate::backend::StorageBackend::with_untitled_dir(dir.path());
    assert!(backend.unsaved_projects().is_empty());
    backend.shelve_untitled();
    let kept = backend.unsaved_projects();
    assert_eq!(kept.len(), 1, "the crash leftover is now under Unsaved");
    assert!(
        kept[0]
            .0
            .file_name()
            .unwrap()
            .to_string_lossy()
            .contains("Plant"),
        "{:?}",
        kept[0].0
    );
}
