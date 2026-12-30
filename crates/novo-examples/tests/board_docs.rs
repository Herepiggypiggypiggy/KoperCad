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

/// PW-B-245: a circuit behind a group device names that device and its rating.
/// PW-B-248: the loads in the field are not on the bill of materials.
#[test]
fn group_rcds_are_named_per_circuit_and_field_loads_are_not_bought() {
    use novo_reports::Report;
    let (input, rows) = presets::apartment();
    let texts = spec_texts(&plan(&rows, &input).unwrap()).unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &texts.parse().unwrap()).unwrap();
    let project = doc.project();
    let c = circuits(project);
    let lighting = &c[0];
    assert!(
        lighting.rcd.contains("30 mA") && lighting.rcd.contains("group F10"),
        "{:?}",
        lighting.rcd
    );
    let bom = novo_reports::BillOfMaterials.generate(project);
    let text = format!("{bom:?}");
    assert!(!text.contains("LOAD-"), "field loads on the bill: {text}");
    assert!(text.contains("MCB-") || text.contains("RCBO-"));
}
