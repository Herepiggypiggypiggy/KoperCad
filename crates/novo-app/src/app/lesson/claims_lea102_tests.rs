//! What the Lead 102 lessons (first-tags, first-pages, first-xref, first-command, first-standard)
//! say about the motor starter example, checked against what the program gives: the full names
//! and letters they read out, the pages they walk, and what choosing a standard does.

use novo_checks::standards::{self, StandardSet};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

fn starter() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    (dir, d)
}

fn tags(d: &Drive) -> Vec<String> {
    d.app
        .backend
        .document()
        .unwrap()
        .project()
        .devices()
        .map(|dev| dev.tag.to_string())
        .collect()
}

/// first-tags: the contactor is =A1+CAB-K1, the motor sits in +FLD, the letters are F, K, M and S,
/// and renaming the contactor leaves no device with the old tag (its coil is the same device).
#[test]
fn first_tags_quotes_the_full_names_and_the_letters() {
    let (_dir, mut d) = starter();
    let tags = tags(&d);
    for want in [
        "=A1+CAB-K1",
        "=A1+FLD-M1",
        "=A1+CAB-F1",
        "=A1+CAB-F2",
        "=A1+CAB-S1",
    ] {
        assert!(
            tags.iter().any(|t| t == want),
            "no device {want} in {tags:?}"
        );
    }
    d.app.solve_rename("-K1", "-K7").expect("rename");
    let after = super::claims_lea102_tests::tags(&d);
    assert!(after.iter().any(|t| t == "=A1+CAB-K7"));
    assert!(!after.iter().any(|t| t == "=A1+CAB-K1"));
}

/// first-pages and first-xref: the drawn pages are Main circuit and Control circuit, the
/// project holds eight pages with the generated ones, and a new page makes nine.
#[test]
fn first_pages_quotes_the_drawn_pages_and_the_count() {
    let (_dir, mut d) = starter();
    let names = |d: &Drive| -> Vec<String> {
        d.app
            .backend
            .document()
            .unwrap()
            .project()
            .pages()
            .map(|p| p.title.to_string())
            .collect()
    };
    let before = names(&d);
    assert_eq!(before.len(), 8, "{before:?}");
    assert!(before.iter().any(|n| n == "Main circuit"));
    assert!(before.iter().any(|n| n == "Control circuit"));
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "page.new", None);
    d.frame();
    assert_eq!(names(&d).len(), 9);
}

/// first-standard: no standard is chosen on a fresh example, choosing IEC 60204-1 puts that set
/// in the report, and one undo takes it out again.
#[test]
fn first_standard_choosing_a_set_is_one_undo_step() {
    let (_dir, mut d) = starter();
    let chosen = |d: &Drive| {
        standards::compliance(d.app.backend.document().unwrap().project())
            .sets
            .clone()
    };
    assert!(chosen(&d).is_empty());
    assert!(d.app.edit_project("Select standards", |tx| {
        standards::select(tx, &[StandardSet::Iec60204])
    }));
    assert_eq!(chosen(&d), vec![StandardSet::Iec60204]);
    let ctx = d.ctx.clone();
    d.app.run_command(&ctx, "edit.undo", None);
    d.frame();
    assert!(chosen(&d).is_empty());
}

/// first-standard and first-reading: the starter opens without errors, yet ticking IEC 60204-1 adds
/// findings: no supply disconnecting device, no emergency stop and wire colours.
#[test]
fn first_standard_finds_gaps_in_a_starter_that_opens_without_errors() {
    let (_dir, mut d) = starter();
    let before = novo_reports::issues::all(d.app.backend.document().unwrap().project()).len();
    assert!(d.app.edit_project("Select standards", |tx| {
        standards::select(tx, &[StandardSet::Iec60204])
    }));
    let after: Vec<String> = novo_reports::issues::all(d.app.backend.document().unwrap().project())
        .into_iter()
        .map(|p| p.message.to_lowercase())
        .collect();
    assert!(after.len() > before, "the standard adds findings");
    for said in ["disconnect", "emergency stop", "should be black"] {
        assert!(
            after.iter().any(|m| m.contains(said)),
            "no finding about {said}: {after:?}"
        );
    }
    let lesson = include_str!("../../../../../assets/lessons/first-standard/lesson.toml");
    assert!(lesson.contains("no supply disconnecting device, no emergency stop"));
}
