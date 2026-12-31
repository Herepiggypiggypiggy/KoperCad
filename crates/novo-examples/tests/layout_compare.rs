//! The layout comparison on the shipped motor starter.

use novo_core::{Document, Project, Wire, WireId};
use novo_layout::rules::RuleSet;

/// With 70 mm2 wires one layout's ducts are over the limit and the others' are not: the row
/// says which.
#[test]
fn a_layout_with_a_full_duct_says_so() {
    let mut doc = Document::new(Project::new("t"));
    novo_examples::gallery::build_example(&mut doc).unwrap();
    let wires: Vec<WireId> = doc.project().all::<Wire>().map(|w| w.id).collect();
    doc.transact("thick wires", |tx| {
        for id in &wires {
            tx.update::<Wire>(*id, |w| w.cross_section_mm2 = Some(70.0))?;
        }
        Ok(())
    })
    .unwrap();
    let cabinet = doc.project().structures().find(|s| s.enclosure).unwrap().id;
    let options = novo_reports::layout_options(doc.project(), cabinet, &RuleSet::standard());
    let full: Vec<_> = options.iter().map(|o| (o.key, o.overfull_ducts)).collect();
    assert_eq!(
        full,
        [("standard", 0), ("cool", 0), ("tidy", 0), ("open", 1)]
    );
}
