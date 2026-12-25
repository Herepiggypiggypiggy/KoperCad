//! The board documents read a drawn board: circuits, rooms, groups and the user card.

use novo_core::Document;
use novo_examples::board::{plan, presets, spec_texts};
use novo_reports::board_docs::{board_documents, circuits, groups};

#[test]
fn the_documents_of_the_apartment_board_list_every_circuit() {
    let (input, rows) = presets::apartment();
    let texts = spec_texts(&plan(&rows, &input).unwrap()).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
    let project = doc.project();
    let c = circuits(project);
    assert_eq!(c.len(), 9, "{c:?}");
    assert_eq!(c[0].name, "Lighting living and kitchen");
    assert_eq!(c[0].kind, "lighting");
    assert_eq!(c[0].load_w, Some(700.0));
    assert!(
        c[0].in_a.is_some() && !c[0].breaker.is_empty(),
        "{:?}",
        c[0]
    );
    assert!(
        c[0].cable_mm2.is_some() && c[0].length_m == Some(18.0),
        "{:?}",
        c[0]
    );
    // Group devices carry the lighting and socket circuits.
    let g = groups(project);
    assert!(!g.is_empty());
    assert!(
        g.iter()
            .any(|g| g.circuits.contains("Lighting living and kitchen"))
    );
    let sheets = board_documents(project);
    let names: Vec<_> = sheets.iter().map(|s| s.report.as_str()).collect();
    assert_eq!(
        names,
        [
            "circuit-schedule",
            "room-schedule",
            "group-devices",
            "user-card"
        ]
    );
    // The workbook writes.
    let refs: Vec<_> = sheets.iter().collect();
    assert!(novo_reports::xlsx_bytes(&refs).unwrap().len() > 1000);
}

#[test]
fn a_project_without_circuit_breakers_has_no_board_documents() {
    let doc = Document::default();
    assert!(board_documents(doc.project()).is_empty());
}
