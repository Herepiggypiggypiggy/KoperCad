//! `Project::revision` says which project it is, not only how often it was edited (PC2-347):
//! views cache against it.

use novo_core::{DeviceTag, Document, Project};

fn add_device(doc: &mut Document, tag: &str) {
    doc.transact("Device", |tx| tx.add_device(DeviceTag::parse(tag)?, ""))
        .expect("device");
}

#[test]
fn every_project_counts_on_a_number_of_its_own() {
    let a = Project::new("a");
    let b = Project::new("a");
    assert_ne!(a.revision(), b.revision(), "two equal new projects");
    assert_eq!((a.edit_count(), b.edit_count()), (0, 0));
}

#[test]
fn a_clone_keeps_the_number_and_edits_and_undo_move_on_from_it() {
    let original = Project::new("a");
    let other = Project::new("b");
    let clone = original.clone();
    assert_eq!(clone.revision(), original.revision(), "same content");

    let mut doc = Document::new(clone);
    add_device(&mut doc, "-K1");
    assert_eq!(doc.project().revision(), original.revision() + 1);
    assert_eq!(doc.project().edit_count(), 1);
    assert!(doc.undo().expect("undo").is_some());
    assert_eq!(doc.project().revision(), original.revision() + 2);
    assert_eq!(doc.project().edit_count(), 2);
    assert!(doc.redo().expect("redo").is_some());
    assert_eq!(doc.project().revision(), original.revision() + 3);
    assert_ne!(doc.project().revision(), other.revision());
}

#[test]
fn a_reload_is_a_new_project_to_every_cache() {
    let mut doc = Document::new(Project::new("a"));
    add_device(&mut doc, "-K1");
    let json = doc.project().to_json();
    let first = Project::from_json(&json).expect("loads");
    let second = Project::from_json(&json).expect("loads");
    assert_eq!(first.edit_count(), second.edit_count());
    assert_ne!(first.revision(), second.revision(), "the same file twice");
    assert_ne!(first.revision(), doc.project().revision());
}
