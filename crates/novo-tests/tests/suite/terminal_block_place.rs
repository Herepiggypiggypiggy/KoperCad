//! A terminal block saved in the configurator is drawn from its definition
//! and placed with the definition and the level's positions set, in one
//! undo step.

use novo_core::{Document, PageId, Placement, Point, TerminalBlockId};
use novo_editor::edit::{self, PlaceOptions};
use novo_terminals::configurator::{
    Draft, Preset, def_of_symbol_id, library_of, positions_of_level, symbol_id_of,
};

fn bench(preset: Preset) -> (Document, PageId, TerminalBlockId) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("page", |tx| tx.add_page("1")).unwrap();
    let (id, _) = doc
        .transact("block", |tx| Draft::from_preset(preset).save(tx))
        .unwrap();
    (doc, page, id)
}

fn place_block(doc: &mut Document, page: PageId, id: TerminalBlockId) -> usize {
    let defs = doc.project().block_defs();
    let (lib, problems) = library_of(&defs);
    assert!(problems.is_empty(), "{problems:?}");
    let def = doc.project().block_def(id).unwrap();
    let symbol = lib
        .get(&symbol_id_of(&def))
        .expect("the symbol exists")
        .clone();
    let before = doc.project().terminals().count();
    doc.transact("place", |tx| {
        edit::place(
            tx,
            page,
            &symbol,
            Placement::at(Point::new(100.0, 100.0)),
            &PlaceOptions::new(),
        )
    })
    .unwrap();
    doc.project().terminals().count() - before
}

#[test]
fn every_shape_places_with_its_definition_and_positions() {
    for (preset, records) in [
        (Preset::Comb(7), 1),
        (Preset::Bar(4), 1),
        (Preset::Chain(3), 1),
        (Preset::Stack5, 5),
    ] {
        let (mut doc, page, id) = bench(preset);
        let made = place_block(&mut doc, page, id);
        assert_eq!(made, records, "{preset:?}");
        let def = doc.project().block_def(id).unwrap();
        let used = doc.project().terminals_with_block(id);
        assert_eq!(used.len(), records, "{preset:?}");
        for t in used {
            let t = doc.project().terminal(t).unwrap();
            let level = usize::from(t.level.max(1)) - 1;
            assert_eq!(t.positions, positions_of_level(&def, level), "{preset:?}");
        }
        assert_eq!(def_of_symbol_id(&symbol_id_of(&def)), Some(id));
        // One undo takes the whole block away again.
        doc.undo().unwrap();
        assert!(doc.project().terminals_with_block(id).is_empty());
    }
}
