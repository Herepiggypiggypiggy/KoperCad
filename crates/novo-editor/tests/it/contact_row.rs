//! A drag of contacts places one device with that many contacts, named by
//! the first one; Alt-drag keeps one device per contact.

use novo_core::{Document, PageId, Point, SymbolRole};
use novo_editor::Editor;

const TOL: f64 = 1.5;

fn setup() -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.auto_connect = false;
    (doc, page, editor)
}

fn drag(separate: bool) -> (Document, PageId) {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/contacts/nc", None);
    editor.hover(&doc, page, Point::new(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(Point::new(200.0, 40.0), 8.0);
    editor.end_row_as(&mut doc, page, separate);
    (doc, page)
}

#[test]
fn four_dragged_nc_contacts_are_one_device_with_four_contacts() {
    let (doc, page) = drag(false);
    let p = doc.project();
    let symbols = p.page_contents(page).symbols.len();
    assert!(symbols >= 3, "{symbols} contacts placed");
    assert_eq!(p.devices().count(), 1, "one device for the whole drag");
    let dev = p.devices().next().unwrap();
    assert_eq!(dev.tag.to_string(), "-K1");
    let mut pins: Vec<String> = p
        .symbols()
        .flat_map(|s| s.pins.iter().map(|pin| pin.name.clone()))
        .collect();
    pins.sort();
    assert_eq!(pins.len(), symbols * 2);
    assert!(
        pins.contains(&"11".to_string()) && pins.contains(&"22".to_string()),
        "{pins:?}"
    );
    assert!(
        p.symbols()
            .all(|s| matches!(s.role, SymbolRole::Device { main: false, .. }))
    );
    // One undo step.
    let mut doc = doc;
    doc.undo().unwrap();
    assert_eq!(doc.project().symbols().count(), 0);
}

#[test]
fn alt_drag_keeps_a_device_per_contact() {
    let (doc, page) = drag(true);
    let n = doc.project().page_contents(page).symbols.len();
    assert!(n >= 3);
    assert_eq!(doc.project().devices().count(), n);
}
