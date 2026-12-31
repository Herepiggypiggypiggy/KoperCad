//! The placing passes keep the changed places of a drawing by grid cell and skip the question
//! where every note was just drawn. Both are only shortcuts: on real example pages everything
//! must stand exactly where it stands when the changes are looked through one by one.
//!
//! `PLACES_ALL=1` compares every shipped example instead of the few named here (some minutes).

use novo_canvas::geom::use_plain_changed_boxes;
use novo_canvas::model::{PageScene, SymbolArt};
use novo_core::{Document, PageId, Placement, Point};
use novo_editor::art::LibraryArt;
use novo_editor::catalog::Catalog;
use novo_tests::text_conflicts::note_of;

const EXAMPLES: [&str; 4] = [
    "motor-starter",
    "plc-cabinet",
    "roller-door",
    "pump-station",
];

/// Every label and line of the page, in item order.
fn places(ps: &PageScene) -> Vec<String> {
    let mut out: Vec<String> = ps
        .scene()
        .iter()
        .map(|(id, item)| {
            let lines: Vec<_> = item.primitives.iter().map(|p| p.shape.bounds()).collect();
            format!("{:?} {:?} {lines:?}", ps.model_id(id), item.labels)
        })
        .collect();
    out.sort();
    out
}

/// The page as the app draws it: built, given its cross references, and then with a symbol moved.
fn drawn(doc: &mut Document, page: PageId, art: &dyn SymbolArt, catalog: &Catalog) -> Vec<String> {
    let mut ps = PageScene::new(doc.project(), page, art);
    let notes: Vec<_> = novo_xref::XrefIndex::build(doc.project(), catalog.library())
        .labels_on_page(page)
        .into_iter()
        .map(note_of)
        .collect();
    ps.set_notes(doc.project(), notes.clone(), art);
    let mut out = places(&ps);
    // A symbol in the middle of the page: it has neighbours on all sides.
    let symbols = doc.project().page_contents(page).symbols;
    if let Some(&symbol) = symbols.get(symbols.len() / 2) {
        let at = doc.project().symbol(symbol).unwrap().placement.origin;
        let (_, changes) = doc
            .transact("move", |tx| {
                tx.move_symbol(symbol, Placement::at(Point::new(at.x + 4.0, at.y)))
            })
            .unwrap();
        ps.apply(doc.project(), &changes, art);
        out.extend(places(&ps));
        let changes = doc.undo().unwrap().unwrap();
        ps.apply(doc.project(), &changes, art);
    }
    // Other notes for some symbols only: the rest must be asked one by one.
    let some: Vec<_> = notes.into_iter().step_by(2).collect();
    ps.set_notes(doc.project(), some, art);
    out.extend(places(&ps));
    out
}

#[test]
fn notes_stand_where_they_stand_with_a_plain_list_of_changes() {
    let catalog = Catalog::builtin();
    let art = LibraryArt::new(catalog.library(), novo_canvas::Stroke::default());
    let all = std::env::var_os("PLACES_ALL").is_some();
    let mut compared = 0;
    let mut noted = 0;
    for spec in novo_examples::registry() {
        if !all && !EXAMPLES.contains(&spec.id) {
            continue;
        }
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let pages: Vec<PageId> = doc.project().pages().map(|p| p.id).collect();
        let index = novo_xref::XrefIndex::build(doc.project(), catalog.library());
        for page in pages {
            noted += index.labels_on_page(page).len();
            use_plain_changed_boxes(true);
            let plain = drawn(&mut doc, page, &art, &catalog);
            use_plain_changed_boxes(false);
            let now = drawn(&mut doc, page, &art, &catalog);
            assert_eq!(plain.len(), now.len(), "{}", spec.id);
            for (a, b) in plain.iter().zip(&now) {
                assert_eq!(a, b, "{}", spec.id);
            }
            compared += 1;
        }
        eprintln!("{}: same", spec.id);
    }
    assert!(
        compared >= 10 && noted > 20,
        "{compared} pages, {noted} notes"
    );
}
