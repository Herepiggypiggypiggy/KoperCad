//! Wire and placement guards from the schematic feature tests: no second
//! wire between two pins, no wire across one device, symbols stay on the
//! sheet and off the title block, terminals do not stack.

use novo_core::{Document, Endpoint, PageId, Point, SymbolId};
use novo_editor::Editor;
use novo_editor::tool::Clicked;

const TOL: f64 = 1.5;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn setup() -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.auto_connect = false;
    (doc, page, editor)
}

fn symbol_at(doc: &Document, page: PageId, origin: Point) -> Option<SymbolId> {
    doc.project()
        .page_contents(page)
        .symbols
        .into_iter()
        .find(|&s| doc.project().symbol(s).unwrap().placement.origin == origin)
}

fn pin_at(doc: &Document, sym: SymbolId, index: u16) -> Point {
    doc.project()
        .endpoint_position(Endpoint::pin(sym, index))
        .unwrap()
}

fn two_lamps() -> (Document, PageId, Editor, SymbolId, SymbolId) {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/signalling/lamp", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.click(&mut doc, page, p(160.0, 100.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(100.0, 100.0)).expect("lamp 1");
    let b = symbol_at(&doc, page, p(160.0, 100.0)).expect("lamp 2");
    (doc, page, editor, a, b)
}

fn wire(
    editor: &mut Editor,
    doc: &mut Document,
    page: PageId,
    from: Point,
    to: Point,
) -> (Clicked, Option<String>) {
    editor.begin_wire();
    editor.click(doc, page, from, TOL);
    let r = editor.click(doc, page, to, TOL);
    let notice = editor.notice().map(str::to_owned);
    editor.leave_tool();
    (r, notice)
}

#[test]
fn a_second_wire_between_the_same_two_pins_is_refused_with_a_reason() {
    let (mut doc, page, mut editor, a, b) = two_lamps();
    let (from, to) = (pin_at(&doc, a, 1), pin_at(&doc, b, 0));
    wire(&mut editor, &mut doc, page, from, to);
    assert_eq!(doc.project().wires().count(), 1);
    let (again, notice) = wire(&mut editor, &mut doc, page, from, to);
    assert_eq!(again, Clicked::Refused);
    assert_eq!(doc.project().wires().count(), 1);
    assert_eq!(
        notice.as_deref(),
        Some("These pins are already wired together")
    );
    // The other way round is the same pair.
    wire(&mut editor, &mut doc, page, to, from);
    assert_eq!(doc.project().wires().count(), 1);
}

#[test]
fn a_wire_across_one_lamp_is_refused() {
    let (mut doc, page, mut editor, a, _) = two_lamps();
    let (from, to) = (pin_at(&doc, a, 0), pin_at(&doc, a, 1));
    let (r, notice) = wire(&mut editor, &mut doc, page, from, to);
    assert_eq!(r, Clicked::Refused);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(
        notice.as_deref(),
        Some("A wire across one device would short it")
    );
}

#[test]
fn symbols_stay_on_the_sheet_and_off_the_title_block() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/signalling/lamp", None);
    // A3 landscape is 420 x 297 mm.
    for at in [
        p(-64.0, 100.0),
        p(4.0, 4.0),
        p(300.0, 268.0),
        p(160.0, 304.0),
        p(500.0, 100.0),
    ] {
        let r = editor.click(&mut doc, page, at, TOL);
        assert_eq!(r, Clicked::Refused, "{at:?}");
    }
    assert_eq!(doc.project().symbols().count(), 0);
    assert!(
        editor
            .notice()
            .is_some_and(|n| n.contains("sheet") || n.contains("title block"))
    );
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 100.0), TOL),
        Clicked::Edited
    );
}

#[test]
fn terminals_do_not_stack() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/terminals/terminal", None);
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 100.0), TOL),
        Clicked::Edited
    );
    let again = editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    assert_eq!(again, Clicked::Refused);
    assert_eq!(doc.project().symbols().count(), 1);
}
