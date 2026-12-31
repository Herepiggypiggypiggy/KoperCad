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

/// Sizes of every wire and cable core, in the project's own order.
fn sizes(d: &Drive) -> Vec<Option<f64>> {
    let p = d.app.backend.document().unwrap().project();
    p.wires()
        .map(|w| w.cross_section_mm2)
        .chain(
            p.cables()
                .flat_map(|c| c.cores.iter().map(|core| core.cross_section_mm2)),
        )
        .collect()
}

/// A size a person set stays as set, however thin: opening a project file never sizes it again.
#[test]
fn a_reopened_project_keeps_the_sizes_it_was_saved_with() {
    let (dir, mut d) = drive();
    let path = dir.path().join("thin.kopercad");
    let ctx = d.ctx.clone();
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == "pump-station")
        .unwrap();
    assert!(d.app.open_built(
        "Pump",
        move |doc| {
            (spec.build)(doc).unwrap();
            Ok(novo_core::ChangeSet::default())
        },
        "",
        false,
    ));
    let doc = d.app.backend.document_mut().unwrap();
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    let cables: Vec<_> = doc.project().cables().map(|c| c.id).collect();
    assert!(!wires.is_empty() && !cables.is_empty());
    doc.transact("Thin every conductor", |tx| {
        for id in &wires {
            tx.update::<novo_core::Wire>(*id, |w| w.cross_section_mm2 = Some(0.5))?;
        }
        for id in &cables {
            tx.update::<novo_core::Cable>(*id, |c| {
                for core in &mut c.cores {
                    core.cross_section_mm2 = Some(0.5);
                }
            })?;
        }
        Ok(())
    })
    .unwrap();
    let saved = sizes(&d);
    assert!(saved.iter().all(|s| *s == Some(0.5)), "{saved:?}");
    assert!(d.app.save_to(&path));
    d.app.run(&ctx, Action::CloseProject);
    d.frame();
    d.app.open_path(&path);
    for _ in 0..5 {
        d.frame();
    }
    assert_eq!(sizes(&d), saved);
}
