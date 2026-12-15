//! What the ALU-313 lessons (Retrofit) say about the motor starter and the pump station template,
//! checked against the engines: the page and device names a step clicks, that issuing with the
//! lock box ticked locks every page, that the fuses are drawn on one page only (so one unlock is
//! enough), the 16 symbols the delete and restore steps count, and that the surveyed pump station
//! starts without parts. Find the lessons in the app under Help, Learn, Aluminium.

use novo_core::{Document, Project};
use novo_revisions::issue_revision_locked;
use novo_storage::Session;

fn build(id: &str) -> Document {
    let mut doc = Document::default();
    let spec = novo_examples::registry()
        .into_iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("no example {id}"));
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id} builds: {e}"));
    doc
}

fn page_of<'a>(project: &'a Project, title: &str) -> &'a novo_core::Page {
    project
        .pages()
        .find(|p| p.title == title || p.name == title)
        .unwrap_or_else(|| panic!("no page {title}"))
}

#[test]
fn alu_313_the_starter_has_the_pages_and_the_one_page_fuses_the_lessons_use() {
    let doc = build("motor-starter");
    let project = doc.project();
    let main = page_of(project, "Main circuit");
    page_of(project, "Control circuit");
    // The delete and restore steps count 16 symbols on Main circuit.
    let on_main = project.symbols().filter(|s| s.page == main.id).count();
    assert_eq!(on_main, 16);
    // -F1 is drawn on that page only, so one unlock lets the lesson delete it.
    let f1 = project
        .devices()
        .find(|d| d.tag.to_string().ends_with("-F1"))
        .expect("-F1");
    let pages: std::collections::BTreeSet<_> = project
        .symbols()
        .filter(
            |s| matches!(&s.role, novo_core::SymbolRole::Device { device, .. } if *device == f1.id),
        )
        .map(|s| s.page)
        .collect();
    assert_eq!(pages.len(), 1);
    // The motor is drawn on one page only too (the cut-over lesson retags it after one unlock).
    let m1 = project
        .devices()
        .find(|d| d.tag.to_string().ends_with("-M1"))
        .expect("-M1");
    let pages: std::collections::BTreeSet<_> = project
        .symbols()
        .filter(
            |s| matches!(&s.role, novo_core::SymbolRole::Device { device, .. } if *device == m1.id),
        )
        .map(|s| s.page)
        .collect();
    assert_eq!(pages.len(), 1);
    assert_eq!(project.revisions().count(), 0);
}

#[test]
fn alu_313_issuing_with_the_lock_box_ticked_locks_every_page() {
    let mut doc = build("motor-starter");
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::create(dir.path().join("p.novo"), doc.project()).unwrap();
    issue_revision_locked(
        &mut doc,
        &mut session,
        "A".into(),
        "2026-12-15",
        "AB",
        "As found",
        "",
    )
    .unwrap();
    let project = doc.project();
    assert_eq!(project.revisions().count(), 1);
    assert!(project.pages().all(|p| p.locked.is_some()));
}

#[test]
fn alu_313_the_surveyed_pump_station_starts_without_parts() {
    let doc = build("template-pump-station");
    let project = doc.project();
    for tag in ["-Q1", "-M1", "-K3"] {
        let d = project
            .devices()
            .find(|d| d.tag.to_string().ends_with(tag))
            .unwrap_or_else(|| panic!("no {tag}"));
        assert!(d.parts.is_empty(), "{tag} has a part");
    }
    // The page the parts lesson opens on.
    page_of(project, "Pump 1 feeder and motor protection");
}
