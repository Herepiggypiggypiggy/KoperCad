//! Symbols stand on the grid, and moving, copying and the repair command
//! put them there when they do not: pins that miss the grid miss every wire
//! and every facing pin, so auto-connect finds nothing and wires get a dog leg.

use crate::editing::common::*;
use novo_core::SymbolInstance;

const GRID: f64 = novo_symbols::GRID;

fn on_grid(v: f64) -> bool {
    ((v / GRID).round() * GRID - v).abs() < 1e-9
}

/// Every pin of every symbol, and its origin, is on the grid.
fn all_on_grid(doc: &Document) -> bool {
    doc.project().symbols().all(|s| {
        on_grid(s.placement.origin.x)
            && on_grid(s.placement.origin.y)
            && (0..s.pins.len()).all(|i| {
                let at = s.pin_position(i as u16).unwrap();
                on_grid(at.x) && on_grid(at.y)
            })
    })
}

/// A contact placed on the grid, then pushed off it by `by`, as a macro drawn
/// at odd coordinates or an older project leaves it.
fn off_grid(doc: &mut Document, id: novo_core::SymbolId, by: Point) {
    doc.transact("push off the grid", |tx| {
        tx.update::<SymbolInstance>(id, |s| s.placement.origin = s.placement.origin + by)
    })
    .unwrap();
}

#[test]
fn dragging_an_off_grid_symbol_puts_it_on_the_grid() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    off_grid(&mut doc, a, p(2.0, 2.0));
    assert!(!all_on_grid(&doc));

    editor.hover(&doc, page, p(42.0, 42.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(a)]));
    editor.hover(&doc, page, p(82.0, 82.0), TOL);
    // The ghost is drawn where the drop leaves the symbol.
    let preview = editor.preview(&doc, page);
    assert!(on_grid(preview.symbols[0].placement.origin.x));
    assert!(on_grid(preview.symbols[0].placement.origin.y));
    editor.click(&mut doc, page, p(82.0, 82.0), TOL);
    assert!(all_on_grid(&doc));
}

#[test]
fn an_arrow_key_move_puts_an_off_grid_symbol_on_the_grid() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    off_grid(&mut doc, a, p(1.0, -1.0));
    assert!(editor.move_selection(&mut doc, &[AnyId::Symbol(a)], p(GRID, 0.0)));
    assert!(all_on_grid(&doc));
    off_grid(&mut doc, a, p(1.0, 1.0));
    assert!(editor.nudge_selection(&mut doc, &[AnyId::Symbol(a)], p(0.0, GRID), true));
    assert!(all_on_grid(&doc));
}

/// Two devices that stand off the grid by the same amount, wired with a
/// route that follows them: snapping puts both on the grid, the wire stays
/// straight and connected, and nothing changes the connection.
#[test]
fn the_repair_command_puts_two_wired_devices_on_the_grid_without_a_dog_leg() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(40.0, 80.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(40.0, 80.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    let before = doc.project().wires().count();
    off_grid(&mut doc, a, p(2.0, 2.0));
    off_grid(&mut doc, b, p(2.0, 2.0));
    assert!(!all_on_grid(&doc));
    let depth = doc.undo_depth();

    let done = editor.snap_selection_to_grid(&mut doc, page, &[]);
    assert_eq!(done.symbols, 2);
    assert!(all_on_grid(&doc));
    assert_eq!(doc.project().wires().count(), before);
    assert_eq!(doc.undo_depth(), depth + 1, "one undo step");
    for w in doc.project().wires() {
        for s in edit_points(&doc, w.id).windows(2) {
            assert!(s[0].x == s[1].x || s[0].y == s[1].y, "dog leg: {s:?}");
        }
    }
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, b, "13")));
    // Nothing left to do: no second undo step.
    let again = editor.snap_selection_to_grid(&mut doc, page, &[]);
    assert!(again.is_empty());
    assert_eq!(doc.undo_depth(), depth + 1);
    // And it undoes.
    assert!(doc.undo().expect("undo").is_some());
    assert!(!all_on_grid(&doc));
}

#[test]
fn the_repair_command_with_a_selection_leaves_the_rest_alone() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 40.0));
    off_grid(&mut doc, a, p(2.0, 2.0));
    off_grid(&mut doc, b, p(2.0, 2.0));
    let done = editor.snap_selection_to_grid(&mut doc, page, &[AnyId::Symbol(a)]);
    assert_eq!(done.symbols, 1);
    assert!(on_grid(doc.project().symbol(a).unwrap().placement.origin.x));
    assert!(!on_grid(
        doc.project().symbol(b).unwrap().placement.origin.x
    ));
}

/// With auto-connect on, the repair joins pins that now face each other: the
/// "auto connection does not work" half of the report.
#[test]
fn after_the_repair_facing_pins_auto_connect() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    // 14 of the upper contact is at y = 56, 13 of the lower at y = 56.
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(40.0, 56.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(40.0, 56.0));
    assert_eq!(pin_pos(&doc, a, "14"), pin_pos(&doc, b, "13"));
    off_grid(&mut doc, a, p(2.0, 2.0));
    off_grid(&mut doc, b, p(2.0, 2.0));
    editor.auto_connect = true;
    editor.snap_selection_to_grid(&mut doc, page, &[]);
    assert!(all_on_grid(&doc));
    assert!(
        connected(&doc, pin(&doc, a, "14"), pin(&doc, b, "13")),
        "pins that face each other join once they are on the grid"
    );
}
