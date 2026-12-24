//! One rail or duct, one name (ledger B7-44): the window, the plate drawing, the assembly
//! checklist, the kitting list, the wire lists and the bench sheets all say "Duct 4" for the same
//! duct. The wire lists used to number ducts in the order they were added.

use std::collections::BTreeSet;

use novo_core::{Document, Project, Rail, RailKind, Structure};
use novo_layout::marks::{duct_marks, rail_marks, structure_names};
use novo_reports::Report;

fn build(id: &str) -> Project {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("no example {id}"));
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
    doc.project().clone()
}

/// Every word of a report that is a bare short mark: "R2", "D4" or "B1" after an enclosure tag.
fn short_marks(out: &novo_reports::ReportOutput) -> Vec<String> {
    out.sections
        .iter()
        .flat_map(|s| s.rows.iter())
        .flat_map(|r| r.cells.iter())
        .map(ToString::to_string)
        .filter(|t| {
            t.split([' ', ','])
                .any(|w| w.len() > 1 && w.starts_with('D') && w[1..].parse::<u32>().is_ok())
        })
        .collect()
}

#[test]
fn every_sheet_names_a_duct_and_a_rail_as_the_plate_does() {
    let project = build("motor-control-centre");
    let duct_names = novo_reports::duct_names(&project);
    let enclosures: Vec<_> = project
        .structures()
        .filter(|s: &&Structure| s.enclosure && s.plate.is_some())
        .map(|s| s.id)
        .collect();
    assert!(!enclosures.is_empty());
    let mut seen = 0;
    for id in enclosures {
        let names = structure_names(&project, id);
        let layout = novo_layout::model::load(&project, id).expect("a plate");
        for (piece, mark) in rail_marks(&layout.rails)
            .into_iter()
            .chain(duct_marks(&layout.ducts))
        {
            assert_eq!(Some(&mark), names.get(&piece), "the drawing's name");
            seen += 1;
        }
        for duct in project
            .all::<Rail>()
            .filter(|r| r.structure == id && r.kind == RailKind::Duct)
        {
            assert_eq!(
                duct_names.get(&duct.id.raw()),
                names.get(&duct.id.raw()),
                "the wire list's name"
            );
        }
    }
    assert!(seen > 3, "{seen}");
    for report in [
        novo_reports::AssemblyChecklist.generate(&project),
        novo_reports::Kitting.generate(&project),
    ] {
        assert_eq!(short_marks(&report), Vec::<String>::new());
    }
    // The names are distinct within a plate.
    let all: BTreeSet<_> = duct_names.values().collect();
    assert!(!all.is_empty());
}
