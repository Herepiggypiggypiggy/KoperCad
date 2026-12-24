//! Renaming devices and pages, tags and the structure they follow.

use crate::editing::common::*;

#[test]
fn rename_keeps_structure_moves_contacts_and_refuses_duplicates() {
    let (mut doc, page, mut editor) = setup();
    doc.transact("Structure", |tx| {
        tx.update::<novo_core::Page>(page, |p| p.structure = "=A1+CAB1".parse().unwrap())
    })
    .unwrap();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", Some("=A1+CAB1-K1"));
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    assert_eq!(tags(&doc), ["=A1+CAB1-K1", "=A1+CAB1-K2"]);
    let k1 = doc
        .project()
        .devices_by_tag(&"=A1+CAB1-K1".parse().unwrap())[0];

    assert!(
        editor
            .rename(&mut doc, k1, "-K2")
            .unwrap_err()
            .contains("already used")
    );
    assert!(editor.check_rename(&doc, k1, "-K 2!").is_err());
    let depth = doc.undo_depth();
    editor.rename(&mut doc, k1, "-K10").unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(tags(&doc), ["=A1+CAB1-K2", "=A1+CAB1-K10"]);
    // Its contact follows: it points at the device, not at the old text.
    let contact = symbol_at(&doc, page, p(120.0, 40.0));
    assert_eq!(doc.project().symbol(contact).unwrap().device(), Some(k1));
}

#[test]
fn k1_no_finds_k1_in_the_pages_structure_and_refuses_a_missing_parent() {
    let (mut doc, page, mut editor) = setup();
    doc.transact("structure", |tx| {
        tx.update::<novo_core::Page>(page, |p| {
            p.structure = novo_core::DeviceTag::parse("=A1+CAB1").unwrap();
        })
    })
    .unwrap();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", Some("-K1"));
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 40.0), TOL),
        Clicked::Edited
    );
    assert_eq!(tags(&doc), ["=A1+CAB1-K1"]);
    editor.begin_place("iec/contacts/no", Some("-K7"));
    assert_eq!(
        editor.click(&mut doc, page, p(120.0, 40.0), TOL),
        Clicked::Refused
    );
    assert!(editor.notice().unwrap().contains("-K7"));
    assert_eq!(tags(&doc), ["=A1+CAB1-K1"]);
}

#[test]
fn renaming_a_page_refuses_a_dot_without_an_undo_step() {
    let (mut doc, page, mut editor) = setup();
    assert!(!editor.rename_page(&mut doc, page, "1.1"));
    assert_eq!(
        editor.notice(),
        Some("a dot is reserved for page.column references")
    );
    assert_eq!(doc.undo_label(), Some("Add page"));
    assert!(editor.rename_page(&mut doc, page, "1a"));
    assert_eq!(editor.notice(), None);
    assert_eq!(doc.project().page(page).unwrap().name, "1a");
    assert_eq!(doc.undo_label(), Some("Rename page"));
}

#[test]
fn renaming_a_contact_to_its_coils_tag_links_it_and_two_coils_are_refused() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    assert_eq!(tags(&doc).len(), 3);
    let contact = symbol_at(&doc, page, p(120.0, 40.0));
    let own = doc.project().symbol(contact).unwrap().device().unwrap();
    let k1 = doc.project().devices_by_tag(&"-K1".parse().unwrap())[0];
    let k2 = doc.project().devices_by_tag(&"-K2".parse().unwrap())[0];

    // Two coils with one tag stay refused, in plain words.
    let reason = editor.rename(&mut doc, k2, "-K1").unwrap_err();
    assert!(reason.contains("already used") && reason.contains("coil"));
    assert_eq!(tags(&doc).len(), 3);

    // The contact takes its coil's device: one undo step, no confirm.
    assert!(editor.check_rename(&doc, own, "-K1").is_ok());
    let depth = doc.undo_depth();
    editor.rename(&mut doc, own, "-K1").unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(doc.project().symbol(contact).unwrap().device(), Some(k1));
    assert_eq!(tags(&doc), ["-K1", "-K2"]);
    assert_eq!(editor.notice(), Some("Linked to -K1"));
    doc.undo().unwrap();
    assert_eq!(tags(&doc).len(), 3);
}

#[test]
fn clearing_a_tag_joins_the_device_on_the_left_in_one_step() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    assert_eq!(tags(&doc), ["-K1", "-K2", "-K3"]);
    let dev = |doc: &Document, at| {
        let s = symbol_at(doc, page, at);
        doc.project().symbol(s).unwrap().device().unwrap()
    };
    let (k1, k2, k3) = (
        dev(&doc, p(40.0, 40.0)),
        dev(&doc, p(80.0, 40.0)),
        dev(&doc, p(120.0, 40.0)),
    );
    let depth = doc.undo_depth();
    assert!(editor.check_rename(&doc, k2, "  ").is_ok());
    editor.rename(&mut doc, k2, "").unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(dev(&doc, p(80.0, 40.0)), k1);
    // K3 now has K2's contact on its left, which belongs to K1.
    editor.rename(&mut doc, k3, "").unwrap();
    assert_eq!(dev(&doc, p(120.0, 40.0)), k1);
    assert_eq!(tags(&doc), ["-K1"]);
    // The contacts of the K1 family do not repeat connection names.
    let mut names: Vec<String> = doc
        .project()
        .symbols_of_device(k1)
        .iter()
        .flat_map(|s| s.pins.iter().map(|p| p.name.clone()))
        .collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all, "{names:?}");
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert_eq!(tags(&doc), ["-K1", "-K2", "-K3"]);
    assert_eq!(dev(&doc, p(80.0, 40.0)), k2);
}

#[test]
fn clearing_a_tag_with_nothing_on_the_left_is_refused_and_changes_nothing() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    // Another device to the right and another to the left on a different row.
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(20.0, 120.0), TOL);
    editor.leave_tool();
    let k1 = doc.project().devices_by_tag(&"-K1".parse().unwrap())[0];
    let depth = doc.undo_depth();
    let err = editor.rename(&mut doc, k1, "").unwrap_err();
    assert!(err.contains("no device on its left"), "{err}");
    assert!(editor.check_rename(&doc, k1, "").is_err());
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(tags(&doc).len(), 3);
}
