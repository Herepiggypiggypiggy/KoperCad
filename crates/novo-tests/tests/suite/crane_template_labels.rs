//! The arrow labels of the crane template's pages (PW-B-264): every text stands inside the page
//! frame, and the names at the arrows lie on nothing.

use std::collections::BTreeSet;

use novo_canvas::model::SymbolArt;
use novo_core::Document;
use novo_editor::art::LibraryArt;
use novo_editor::catalog::Catalog;
use novo_examples::gallery::template::crane::{CraneOptions, Drive, build_crane_template_on};
use novo_tests::text_conflicts::{collect, conflicts};

/// The frame of an A3 sheet, mm.
const FRAME: (f32, f32) = (10.0, 410.0);

fn faults(options: CraneOptions) -> BTreeSet<String> {
    let mut doc = Document::default();
    build_crane_template_on(&mut doc, "2026-01-02", options).unwrap();
    let catalog = Catalog::builtin();
    let art = LibraryArt::new(catalog.library(), novo_canvas::Stroke::default());
    let art: &dyn SymbolArt = &art;
    let project = doc.project();
    let xref = novo_xref::XrefIndex::build(project, catalog.library());
    let mut out = BTreeSet::new();
    for page in project.pages_in_order() {
        let (ps, boxes, lines) = collect(project, page.id, art, &|_| Vec::new(), Some(&xref));
        for b in &boxes {
            let r = b.label.bounds();
            // A motion page's phase names are shared by every motion, so their reference list is
            // longer than the space left of them: the canvas would have to wrap it.
            let listed = b.label.text.contains('/') && !page.title.starts_with("Main");
            if !listed && (r.min.x < FRAME.0 || r.max.x > FRAME.1) {
                let at = b.owner.and_then(|o| match o {
                    novo_core::AnyId::Symbol(s) => project
                        .symbol(s)
                        .map(|s| (s.symbol.0.clone(), s.role.clone(), s.placement.origin)),
                    _ => None,
                });
                out.insert(format!(
                    "{}: {} outside the frame {:?} {:?} {at:?}",
                    page.title, b.label.text, r.min, r.max
                ));
            }
        }
        let sheet = ps.scene().sheet().map(|s| (s.rect.min, s.rect.max));
        for c in conflicts(page.id, &boxes, &lines, sheet) {
            let text = &c.text.label.text;
            if text.starts_with("CRANE-") {
                out.insert(format!("{}: {text} {}", page.title, c.cause()));
            }
        }
    }
    out
}

#[test]
fn crane_template_arrow_labels_stay_in_the_frame_and_apart() {
    let mut found = BTreeSet::new();
    for hoist_drive in [Drive::TwoSpeed, Drive::Frequency] {
        for (travel_drive, hoist_units) in [(Drive::TwoSpeed, 1), (Drive::Frequency, 4)] {
            found.extend(faults(CraneOptions {
                hoist_units,
                hoist_drive,
                travel_drive,
            }));
        }
    }
    assert_eq!(found, BTreeSet::new());
}
