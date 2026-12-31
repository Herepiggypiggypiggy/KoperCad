//! The guide lines that show while a symbol is in hand.

use novo_core::{AnyId, Document, PageId, Pin, Placement, Point, SymbolId, SymbolRole};
use novo_editor::tool::guides;

fn page_with(at: &[(f64, f64)]) -> (Document, PageId, Vec<SymbolId>) {
    let mut doc = Document::default();
    let ((page, ids), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let mut ids = Vec::new();
            for &(x, y) in at {
                ids.push(tx.place_symbol(
                    page,
                    "iec/coils/relay",
                    Placement::at(Point::new(x, y)),
                    vec![Pin::new("A1", 0.0, -8.0), Pin::new("A2", 0.0, 8.0)],
                    SymbolRole::Unassigned,
                )?);
            }
            Ok((page, ids))
        })
        .unwrap();
    (doc, page, ids)
}

/// The symbol `id` as a ghost at another place.
fn ghost(doc: &Document, id: SymbolId, x: f64, y: f64) -> novo_core::SymbolInstance {
    let mut ghost = doc.project().symbol(id).unwrap().clone();
    ghost.placement.origin = Point::new(x, y);
    ghost
}

#[test]
fn a_pin_above_a_pin_and_equal_gaps_in_the_row_get_a_line() {
    let (doc, page, ids) = page_with(&[(40.0, 100.0), (80.0, 100.0), (120.0, 40.0), (0.0, 200.0)]);
    let hand = ids[3];
    let moving = [AnyId::Symbol(hand)];
    let show = |x, y| guides::guides(doc.project(), page, &[ghost(&doc, hand, x, y)], &moving);
    let found = show(120.0, 100.0);
    assert_eq!(found.len(), 2, "{found:?}");
    // From its upper pin to the lower pin of the symbol above.
    assert_eq!((found[0].from.y, found[0].to.y), (92.0, 48.0));
    assert_eq!(found[0].gap_mm, None);
    // 40 mm from the next one, which is 40 mm from the one after.
    assert_eq!((found[1].gap_mm, found[1].equal), (Some(40.0), true));
    // Another gap is named without the sign.
    let found = show(128.0, 100.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].gap_mm, found[0].equal), (Some(48.0), false));
    // In the middle between two.
    let found: Vec<_> = show(60.0, 100.0);
    assert!(
        found.len() == 2 && found.iter().all(|g| g.equal),
        "{found:?}"
    );
    // Where nothing lines up there is nothing to show, not even with itself.
    assert_eq!(show(4.0, 204.0), []);
}
