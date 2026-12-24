//! "Convert to 3-pole": three one-pole contacts of one device become one
//! 3-pole power contact symbol, tag and wires kept, in one undo step. An
//! emptied tag on contacts that are one device already is not an error.

use novo_core::{Document, Endpoint, PageId, Point, Wire};
use novo_editor::Editor;
use novo_editor::edit::{pole_candidates, power_contacts_id, to_poles};
use novo_editor::naming::Numbering;

const TOL: f64 = 1.5;

fn three_contacts() -> (Document, PageId, Editor) {
    let mut doc = Document::default();
    let (page, _) = doc.transact("Add page", |tx| tx.add_page("1")).unwrap();
    let mut editor = Editor::default();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, Point::new(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(Point::new(58.0, 40.0), 8.0);
    editor.end_row(&mut doc, page);
    (doc, page, editor)
}

#[test]
fn three_one_pole_contacts_become_one_three_pole_device() {
    let (mut doc, page, editor) = three_contacts();
    let device = doc.project().devices().next().unwrap().id;
    let contacts = pole_candidates(doc.project(), device, page);
    assert_eq!(contacts.len(), 3);
    // A wire from each contact's lower pin to a junction below it.
    let wires: Vec<_> = doc
        .transact("Wires", |tx| {
            let mut out = Vec::new();
            for &c in &contacts {
                let at = tx.project().symbol(c).unwrap().pin_position(1).unwrap();
                let j = tx.add_junction(page, Point::new(at.x, at.y + 20.0))?;
                out.push(tx.connect_on(page, Endpoint::pin(c, 1), Endpoint::junction(j))?);
            }
            Ok(out)
        })
        .unwrap()
        .0;
    let target = editor
        .catalog
        .get(power_contacts_id("iec/contacts/no"))
        .unwrap()
        .clone();
    let depth = doc.undo_depth();
    doc.transact("Convert", |tx| {
        to_poles(tx, &contacts, &target, Numbering::default())
    })
    .unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    let p = doc.project();
    assert_eq!(p.devices().count(), 1);
    assert_eq!(p.devices().next().unwrap().tag.to_string(), "-K1");
    let syms: Vec<_> = p.symbols().collect();
    assert_eq!(syms.len(), 1);
    assert_eq!(syms[0].symbol.0, "iec/contactors/main_3p");
    let names: Vec<_> = syms[0].pins.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["1", "2", "3", "4", "5", "6"]);
    // Each wire follows its contact to pin 2, 4 and 6.
    for (i, w) in wires.iter().enumerate() {
        let w: &Wire = p.wire(*w).expect("wire kept");
        let pins: Vec<_> = w
            .ends()
            .into_iter()
            .filter_map(|e| match e {
                Endpoint::Pin { symbol, pin } if symbol == syms[0].id => Some(pin),
                _ => None,
            })
            .collect();
        assert_eq!(pins, [u16::try_from(i * 2 + 1).unwrap()]);
    }
    doc.undo().unwrap();
    assert_eq!(doc.project().symbols().count(), 3);
}

#[test]
fn an_emptied_tag_on_contacts_that_are_one_device_is_not_an_error() {
    let (mut doc, page, mut editor) = three_contacts();
    let device = doc.project().devices().next().unwrap().id;
    assert!(pole_candidates(doc.project(), device, page).len() >= 3);
    assert!(editor.check_rename(&doc, device, "").is_ok());
    assert_eq!(editor.rename(&mut doc, device, ""), Ok(()));
    assert_eq!(doc.project().devices().count(), 1);
}

#[test]
fn three_contacts_can_become_a_three_pole_overload_relay() {
    let (mut doc, page, editor) = three_contacts();
    let device = doc.project().devices().next().unwrap().id;
    let contacts = pole_candidates(doc.project(), device, page);
    let target = editor
        .catalog
        .get(novo_editor::edit::overload_relay_id("iec/contacts/no"))
        .unwrap()
        .clone();
    doc.transact("Convert", |tx| {
        to_poles(tx, &contacts, &target, Numbering::default())
    })
    .unwrap();
    let p = doc.project();
    assert_eq!(p.symbols().count(), 1);
    assert_eq!(p.devices().count(), 1, "the contacts' old device is gone");
    assert_eq!(p.devices().next().unwrap().tag.to_string(), "-F1");
    doc.undo().unwrap();
    assert_eq!(doc.project().symbols().count(), 3);
    assert_eq!(
        doc.project().devices().next().unwrap().tag.to_string(),
        "-K1"
    );
}
