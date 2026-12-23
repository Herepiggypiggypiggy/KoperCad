//! The lineup documents read the feeders of a generated lineup back out of the project.

use novo_core::{Document, Project};
use novo_reports::lineup_docs::{self, Starter};

fn built(spec: novo_examples::spec::Spec) -> Document {
    let mut doc = Document::new(Project::default());
    novo_examples::build::build_spec(&mut doc, &spec).expect("builds");
    doc
}

#[test]
fn the_hall_documents_list_every_feeder_once() {
    let doc = built(novo_examples::lineup::hall().build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    assert_eq!(f.len(), 21);
    assert_eq!(f.iter().filter(|f| f.starter == Starter::Drive).count(), 10);
    assert_eq!(f[0].name, "Conveyor 1");
    assert_eq!(f[0].motor_kw, Some(2.2));
    assert_eq!(f[0].setting, "3.5-5 A");
    assert_eq!(f[0].cable_m, Some(30.0));
    let docs = lineup_docs::lineup_documents(doc.project());
    assert_eq!(docs.len(), 3);
    assert_eq!(docs[0].sections[0].rows.len(), 21);
    let total = docs[1].sections[0].rows.last().unwrap();
    assert_eq!(total.cells[1], novo_reports::Cell::Int(21));
}

#[test]
fn the_process_site_documents_split_by_section_and_find_star_delta() {
    let doc = built(novo_examples::lineup::process_site().build_spec().unwrap());
    let f = lineup_docs::feeders(doc.project());
    assert_eq!(f.len(), 51);
    assert_eq!(
        f.iter().filter(|f| f.starter == Starter::StarDelta).count(),
        3
    );
    let docs = lineup_docs::lineup_documents(doc.project());
    // Seven feeder sections of eight and the compressor section, plus the total row.
    assert!(docs[1].sections[0].rows.len() >= 9);
}

#[test]
fn a_project_without_feeders_has_no_documents() {
    assert!(lineup_docs::lineup_documents(&Project::default()).is_empty());
}
