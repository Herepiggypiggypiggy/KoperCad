//! Moving, rotating and dragging.

use crate::editing::common::*;

#[test]
fn placement_snaps_to_the_grid_and_rotates() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, p(41.3, 98.9), TOL);
    assert_eq!(editor.cursor(), Some(p(40.0, 100.0)));
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[]));
    assert!(editor.key(&mut doc, EditorKey::Mirror, &[]));
    editor.click(&mut doc, page, p(41.3, 98.9), TOL);
    let s = doc.project().symbols().next().unwrap();
    assert_eq!(s.placement.origin, p(40.0, 100.0));
    assert_eq!(s.placement.rotation, novo_core::Rotation::R90);
    assert!(s.placement.mirrored);
}

#[test]
fn move_and_rotate_keep_wires_connected_and_orthogonal() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();

    // Shift+M picks the contact up with its wires, the pointer carries it,
    // a click drops it.
    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::MoveWithWires, &[AnyId::Symbol(b)]));
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    let preview = editor.preview(&doc, page);
    assert_eq!(preview.symbols[0].placement.origin, p(120.0, 120.0));
    let dropped = editor.click(&mut doc, page, p(120.0, 120.0), TOL);
    assert_eq!(dropped, Clicked::Edited, "{:?}", editor.notice());
    assert_eq!(
        doc.project().symbol(b).unwrap().placement.origin,
        p(120.0, 120.0)
    );

    assert!(editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(b)]));
    assert_eq!(
        doc.project().symbol(b).unwrap().placement.rotation,
        novo_core::Rotation::R90
    );
    let w = doc.project().wires().next().unwrap().id;
    let pts = novo_editor::geometry::wire_points(doc.project(), w).unwrap();
    assert_eq!(pts[0], pin_pos(&doc, a, "14"));
    assert_eq!(*pts.last().unwrap(), pin_pos(&doc, b, "13"));
    for s in pts.windows(2) {
        assert!(
            s[0].x == s[1].x || s[0].y == s[1].y,
            "not orthogonal: {pts:?}"
        );
    }
}

#[test]
fn turning_a_moved_coil_connects_where_it_lands_not_where_it_was() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(240.0, 140.0), TOL);
    editor.leave_tool();
    let t1 = symbol_at(&doc, page, p(40.0, 100.0));
    let t2 = symbol_at(&doc, page, p(240.0, 140.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, t1, "2");
    click_pin(&mut editor, &mut doc, page, t2, "1");
    editor.leave_tool();
    let before = doc.project().wires().count();
    let wire = doc.project().wires().next().unwrap().id;
    // The wire's horizontal run, and a grid point in the middle of it.
    let pts = edit_points(&doc, wire);
    let (a, b) = pts
        .windows(2)
        .map(|s| (s[0], s[1]))
        .filter(|(a, b)| (a.y - b.y).abs() < 1e-6)
        .max_by(|x, y| (x.1.x - x.0.x).abs().total_cmp(&(y.1.x - y.0.x).abs()))
        .unwrap();
    let wire_y = a.y;
    let mid_x = ((a.x + b.x) / 2.0 / 4.0).round() * 4.0;
    editor.auto_connect = true;
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(100.0, 200.0), TOL);
    editor.leave_tool();
    let coil = AnyId::Symbol(symbol_at(&doc, page, p(100.0, 200.0)));
    editor.hover(&doc, page, p(100.0, 200.0), TOL);
    assert!(editor.begin_move(&[coil]));
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[coil]));
    // Unturned, the coil (vertical, pins above and below its origin) at
    // this x would sit on the horizontal wire's line with its pins off it;
    // drop it with its origin on the wire line, 4 mm off the wire's x span
    // so only the turn decides.
    editor.click(&mut doc, page, p(mid_x, wire_y), TOL);
    // Turned horizontal on the wire: inserted in series, so the wire
    // was split by the turned pins.
    assert_eq!(doc.project().wires().count(), before + 1);
}

#[test]
fn dragging_a_label_moves_only_the_text_in_one_undo_step() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    let symbol_origin = doc.project().symbol(a).unwrap().placement.origin;
    let depth = doc.undo_depth();

    // A tag the canvas draws by itself gets a record at the place it is
    // drawn, then moves by the distance dragged (grid-snapped).
    let drawn = LabelSource::Drawn {
        owner: AnyId::Symbol(a),
        content: TextContent::DeviceTag,
        at: p(48.0, 40.0),
        anchor: TextAnchor::MiddleLeft,
    };
    let delta = editor.label_delta(p(48.2, 40.1), p(60.1, 52.2));
    assert_eq!(delta, p(12.0, 12.0));
    assert!(editor.move_label(&mut doc, page, &drawn, delta));
    assert_eq!(doc.undo_depth(), depth + 1);
    let record = doc
        .project()
        .texts_of(a)
        .into_iter()
        .next()
        .expect("a record");
    assert_eq!(doc.project().text_position(record), Some(p(60.0, 52.0)));
    assert_eq!(
        doc.project().symbol(a).unwrap().placement.origin,
        symbol_origin
    );

    // The record then moves in place.
    let again = LabelSource::Record(record);
    assert!(editor.move_label(&mut doc, page, &again, p(-4.0, 2.0)));
    assert_eq!(doc.project().text_position(record), Some(p(56.0, 54.0)));
    assert_eq!(doc.project().texts_of(a).len(), 1);
    assert!(!editor.move_label(&mut doc, page, &again, Point::ZERO));

    doc.undo().unwrap();
    doc.undo().unwrap();
    assert!(doc.project().texts_of(a).is_empty());
}

/// Two contacts joined by a wire, nothing selected.
fn wired_pair() -> (Document, PageId, Editor, [novo_core::SymbolId; 2]) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    (doc, page, editor, [a, b])
}

#[test]
fn moving_both_ends_of_a_wire_together_keeps_it_connected_and_leaves_nothing_open() {
    let (mut doc, page, mut editor, [a, b]) = wired_pair();
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    let both = [AnyId::Symbol(a), AnyId::Symbol(b)];
    assert!(editor.begin_move(&both));
    // Nothing stays behind, so the status says nothing about open ends.
    assert!(!editor.status(&doc, page).contains("open"));
    editor.hover(&doc, page, p(60.0, 60.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 60.0), TOL),
        Clicked::Edited
    );
    assert_eq!(novo_editor::edit::open_end_count(doc.project()), 0);
    assert!(!editor.status(&doc, page).contains("left open"));
    let w = doc.project().wires().next().unwrap();
    assert!(matches!(w.from, Endpoint::Pin { .. }) && matches!(w.to, Endpoint::Pin { .. }));
    let pts = novo_editor::geometry::wire_points(doc.project(), w.id).unwrap();
    assert_eq!(pts[0], pin_pos(&doc, a, "14"));
    assert_eq!(*pts.last().unwrap(), pin_pos(&doc, b, "13"));
}

#[test]
fn a_plain_move_says_how_many_ends_stay_behind_and_how_many_were_left_open() {
    let (mut doc, page, mut editor, [_, b]) = wired_pair();
    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(b)]));
    let status = editor.status(&doc, page);
    assert!(
        status.contains("1 wire end stays behind open") && status.contains("Shift"),
        "{status}"
    );
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(120.0, 120.0), TOL),
        Clicked::Edited
    );
    assert_eq!(novo_editor::edit::open_end_count(doc.project()), 1);
    assert!(
        editor.status(&doc, page).contains("1 wire end left open"),
        "{}",
        editor.status(&doc, page)
    );
}

#[test]
fn shift_at_the_drop_takes_the_wires_along_and_leaves_nothing_open() {
    let (mut doc, page, mut editor, [_, b]) = wired_pair();
    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(b)]));
    editor.set_move_carry(true);
    assert!(!editor.status(&doc, page).contains("stays behind"));
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    editor.click(&mut doc, page, p(120.0, 120.0), TOL);
    assert_eq!(novo_editor::edit::open_end_count(doc.project()), 0);
    assert!(!editor.status(&doc, page).contains("left open"));
}

#[test]
fn carrying_a_contact_over_a_coil_says_it_will_link() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let contact = symbol_at(&doc, page, p(120.0, 40.0));
    editor.hover(&doc, page, p(120.0, 40.0), TOL);
    assert!(editor.begin_move(&[contact.into()]));
    let before = editor.status(&doc, page);
    editor.hint_link(doc.project(), &[contact.into()], Some(coil.into()));
    let status = editor.status(&doc, page);
    assert!(status.starts_with("Link to "), "{status}");
    assert_ne!(status, before);
    // Over anything else the ordinary hint returns.
    editor.hint_link(doc.project(), &[contact.into()], Some(contact.into()));
    assert_eq!(editor.status(&doc, page), before);
}

#[test]
fn moving_a_device_leaves_its_wires_behind_as_open_ends() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    let w = doc.project().wires().next().unwrap().id;
    let was = pin_pos(&doc, b, "13");
    let depth = doc.undo_depth();

    editor.hover(&doc, page, p(80.0, 100.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::Move, &[AnyId::Symbol(b)]));
    editor.hover(&doc, page, p(200.0, 160.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(200.0, 160.0), TOL),
        Clicked::Edited,
        "{:?}",
        editor.notice()
    );
    assert_eq!(doc.undo_depth(), depth + 1);
    // The device moved alone; the wire still starts at the first device and
    // now ends in the air where the pin was.
    let wire = doc.project().wire(w).unwrap();
    assert_eq!(wire.from, Endpoint::pin(a, 1));
    assert_eq!(wire.to, Endpoint::Free { at: was });
    assert_ne!(pin_pos(&doc, b, "13"), was);
}

/// Where no clear route exists for a turned part's wires, R still turns it
/// (one undo step) and says so, instead of refusing.
#[test]
fn rotating_a_part_whose_wires_cannot_keep_clear_still_turns_it() {
    let json = include_str!("../../../../../assets/lessons/design-checks/project.json");
    let mut doc = Document::new(novo_core::Project::from_json(json).unwrap());
    let mut editor = Editor::default();
    let fuse = doc
        .project()
        .symbols()
        .find(|s| s.symbol == novo_core::SymbolKey::from("iec/protection/fuse_3p"))
        .map(|s| s.id)
        .expect("a three pole fuse");
    let before = doc.project().symbol(fuse).unwrap().placement;
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(fuse)]));
    assert_ne!(doc.project().symbol(fuse).unwrap().placement, before);
    doc.undo().unwrap();
    assert_eq!(doc.project().symbol(fuse).unwrap().placement, before);
}

#[cfg(feature = "art")]
#[test]
fn a_note_offset_is_one_undo_step_and_reset_clears_it() {
    use novo_canvas::model::{NOTE_DX, NOTE_DY};
    let (mut doc, _page, mut editor, [a, b, _]) = three_contacts();
    let depth = doc.undo_depth();
    assert!(editor.set_note_offset(&mut doc, a, Some(p(7.0, -3.0))));
    assert_eq!(doc.undo_depth(), depth + 1);
    let props = &doc.project().symbol(a).unwrap().properties;
    assert_eq!(props.get(NOTE_DX), Some(&novo_core::Value::Float(7.0)));
    assert_eq!(props.get(NOTE_DY), Some(&novo_core::Value::Float(-3.0)));

    // Reset only touches selected symbols that were moved.
    assert!(!editor.reset_notes(&mut doc, &[AnyId::Symbol(b)]));
    assert_eq!(
        editor.notice(),
        Some("No moved note on the selection"),
        "says why nothing happened"
    );
    assert!(editor.reset_notes(&mut doc, &[AnyId::Symbol(a), AnyId::Symbol(b)]));
    assert!(
        !doc.project()
            .symbol(a)
            .unwrap()
            .properties
            .contains_key(NOTE_DX)
    );
    doc.undo().unwrap();
    assert!(
        doc.project()
            .symbol(a)
            .unwrap()
            .properties
            .contains_key(NOTE_DX)
    );
    assert!(editor.set_note_offset(&mut doc, a, None));
    assert!(
        !doc.project()
            .symbol(a)
            .unwrap()
            .properties
            .contains_key(NOTE_DY)
    );
}

#[test]
fn r_on_free_text_and_a_symbol_turns_the_text_once_and_the_symbol_about_its_pivot() {
    use novo_core::{Rotation, TextContent, TextPlacement};
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(100.0, 100.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    let (text, _) = doc
        .transact("Text", |tx| {
            tx.add_text(
                page,
                TextContent::Literal {
                    text: "note".into(),
                },
                TextPlacement {
                    offset: p(160.0, 40.0),
                    ..Default::default()
                },
                None,
            )
        })
        .unwrap();
    let before_text = doc.project().text(text).unwrap().placement;
    assert_eq!(before_text.rotation, Rotation::R0);
    let selection = [AnyId::Symbol(coil), AnyId::Text(text)];
    assert!(editor.key(&mut doc, EditorKey::Rotate, &selection));
    let after = doc.project().text(text).unwrap().placement;
    assert_eq!(after.rotation, Rotation::R90, "turned exactly once");
    assert_eq!(
        after.offset, before_text.offset,
        "the text stays where it is"
    );
    let turned = doc.project().symbol(coil).unwrap().placement;
    assert_ne!(turned.rotation, before.rotation, "the symbol turned");
    assert_eq!(turned.origin, before.origin, "about its own pivot");
    // A text alone turns too, and four turns come back.
    for _ in 0..3 {
        assert!(editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Text(text)]));
    }
    assert_eq!(
        doc.project().text(text).unwrap().placement.rotation,
        Rotation::R0
    );
}

#[test]
fn a_device_moved_onto_another_goes_back_with_a_reason() {
    let (mut doc, page, mut editor) = setup();
    let hit = &editor.catalog.search("con")[0];
    assert!(editor.begin_place(&hit.symbol.clone(), None));
    for x in [100.0, 160.0] {
        assert_eq!(
            editor.click(&mut doc, page, p(x, 100.0), TOL),
            Clicked::Edited
        );
    }
    let moving = symbol_at(&doc, page, p(160.0, 100.0));
    editor.hover(&doc, page, p(160.0, 100.0), TOL);
    assert!(editor.begin_move(&[AnyId::Symbol(moving)]));
    editor.hover(&doc, page, p(104.0, 100.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(104.0, 100.0), TOL),
        Clicked::Refused
    );
    assert_eq!(
        doc.project().symbol(moving).unwrap().placement.origin,
        p(160.0, 100.0),
        "it stayed where it was"
    );
    let notice = editor.notice().unwrap_or_default().to_owned();
    assert!(notice.contains("would lie on"), "{notice}");
}

#[test]
fn r_turns_a_contactor_coil_and_a_coil_with_wires() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]));
    let after = doc.project().symbol(coil).unwrap().placement;
    assert_ne!(before.rotation, after.rotation, "R left the coil as it was");
}

#[test]
fn r_turns_a_wired_contactor_coil_with_a_contact() {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    editor.begin_place("iec/contacts/no", Some("K1"));
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    let before = doc.project().symbol(coil).unwrap().placement;
    let turned = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(
        turned && before.rotation != after.rotation,
        "turned {turned}, notice {:?}, wires {}",
        editor.notice(),
        doc.project().wires().count()
    );
}

#[test]
fn r_turns_a_coil_selected_as_its_device() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let device = doc.project().symbol(coil).unwrap().device().unwrap();
    let before = doc.project().symbol(coil).unwrap().placement;
    let turned = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Device(device)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(
        turned && before.rotation != after.rotation,
        "turned {turned}, notice {:?}",
        editor.notice()
    );
}

#[test]
fn r_turns_a_selected_coil_when_the_pick_landed_on_its_pin_and_started_a_wire() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    // The pick falls within reach of a pin: a wire starts there, the coil stays selected.
    click_pin(&mut editor, &mut doc, page, coil, "A1");
    assert!(matches!(editor.tool(), novo_editor::Tool::Wire(_)));
    let turned = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(turned && before.rotation != after.rotation);
    assert!(matches!(editor.tool(), novo_editor::Tool::Select));
}
