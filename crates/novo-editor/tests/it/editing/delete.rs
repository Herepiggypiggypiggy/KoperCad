//! Deleting devices, wires and corners.

use crate::editing::common::*;

#[test]
fn deleting_a_device_removes_its_wires_and_tidies_junctions() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    for (x, y) in [(40.0, 40.0), (80.0, 100.0), (120.0, 40.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 100.0));
    let c = symbol_at(&doc, page, p(120.0, 40.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, c, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    // The connecting wire leaves both downward-facing pins by one grid
    // step before crossing between them.
    editor.click(&mut doc, page, p(80.0, 56.0 + novo_symbols::GRID), TOL);
    assert_eq!(doc.project().junctions().count(), 1);
    editor.leave_tool();

    assert!(editor.key(&mut doc, EditorKey::Delete, &[AnyId::Symbol(b)]));
    // The branch went with the contact, and the junction joined the rest.
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 1);
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "14")));
    // Its device went too, since nothing else draws it.
    assert_eq!(tags(&doc), ["-K1", "-K3"]);
    doc.undo().unwrap();
    assert_eq!(tags(&doc).len(), 3);
}

#[test]
fn deleting_two_branches_of_a_t_leaves_no_dot_on_a_stub() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 40.0), (40.0, 160.0), (120.0, 100.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let top = symbol_at(&doc, page, p(40.0, 40.0));
    let bottom = symbol_at(&doc, page, p(40.0, 160.0));
    let side = symbol_at(&doc, page, p(120.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, top, "A2");
    click_pin(&mut editor, &mut doc, page, bottom, "A1");
    // T off the middle of that wire to the side coil.
    let mid = Point::new(pin_pos(&doc, top, "A2").x, 100.0);
    editor.click(&mut doc, page, mid, TOL);
    click_pin(&mut editor, &mut doc, page, side, "A1");
    editor.leave_tool();
    assert_eq!(doc.project().junctions().count(), 1);
    let j = Endpoint::junction(doc.project().junctions().next().unwrap().id);
    let branches: Vec<AnyId> = doc
        .project()
        .wires_at(j)
        .filter(|&w| {
            let wire = doc.project().wire(w).unwrap();
            !wire.ends().contains(&pin(&doc, top, "A2"))
        })
        .map(AnyId::Wire)
        .collect();
    assert_eq!(branches.len(), 2);
    assert!(editor.delete(&mut doc, &branches));
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 0);
}

/// The review's steps: a wire W from -K1:A2 to -K2:A1, then a second wire
/// from -K1:A2 to a point on W. The junction that splits W has two wires
/// back to -K1:A2 and one on to -K2.
fn loop_back_to_one_pin() -> (Document, PageId, Editor) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 40.0), (40.0, 160.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let k1 = symbol_at(&doc, page, p(40.0, 40.0));
    let k2 = symbol_at(&doc, page, p(40.0, 160.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, k1, "A2");
    click_pin(&mut editor, &mut doc, page, k2, "A1");
    click_pin(&mut editor, &mut doc, page, k1, "A2");
    // A corner off the wire first: running straight down W's own line would
    // be a second copy of its first stretch and is refused.
    let a2 = pin_pos(&doc, k1, "A2");
    assert_eq!(
        editor.click(&mut doc, page, Point::new(a2.x + 20.0, a2.y + 20.0), TOL),
        Clicked::Step
    );
    let on_w = Point::new(a2.x, 100.0);
    assert_eq!(editor.click(&mut doc, page, on_w, TOL), Clicked::Edited);
    editor.leave_tool();
    assert_eq!(doc.project().junctions().count(), 1);
    assert_eq!(doc.project().wires().count(), 3);
    (doc, page, editor)
}

#[test]
fn deleting_the_far_symbol_of_a_loop_back_finishes_and_leaves_no_stub() {
    let (mut doc, page, mut editor) = loop_back_to_one_pin();
    let k1 = symbol_at(&doc, page, p(40.0, 40.0));
    let k2 = symbol_at(&doc, page, p(40.0, 160.0));
    assert!(editor.delete(&mut doc, &[AnyId::Symbol(k2)]));
    // The two wires left both run from -K1:A2 to a dot that reaches nothing
    // else: a dead loop, so it goes with its dot. -K1 stays.
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 0);
    assert!(doc.project().symbol(k1).is_some());
    assert_eq!(tags(&doc), ["-K1"]);
    // One undo step brings it all back.
    doc.undo().unwrap();
    assert_eq!(doc.project().junctions().count(), 1);
    assert_eq!(doc.project().wires().count(), 3);
}

#[test]
fn deleting_the_wire_on_to_the_far_symbol_of_a_loop_back_finishes() {
    let (mut doc, page, mut editor) = loop_back_to_one_pin();
    let k2 = symbol_at(&doc, page, p(40.0, 160.0));
    let w2 = doc.project().wires_at(pin(&doc, k2, "A1")).next().unwrap();
    assert!(editor.delete(&mut doc, &[AnyId::Wire(w2)]));
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(tags(&doc), ["-K1", "-K2"]);
}

#[test]
fn deleting_tidies_only_the_junctions_it_touches() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 40.0), (200.0, 40.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let k1 = symbol_at(&doc, page, p(40.0, 40.0));
    let k2 = symbol_at(&doc, page, p(200.0, 40.0));
    // A wire from -K1:A2 to a lone dot, made by a script.
    let end = Point::new(pin_pos(&doc, k1, "A2").x, 100.0);
    let a2 = pin(&doc, k1, "A2");
    doc.transact("Stub", |tx| {
        let j = tx.add_junction(page, end)?;
        tx.connect(a2, Endpoint::junction(j))
    })
    .unwrap();
    assert!(editor.delete(&mut doc, &[AnyId::Symbol(k2)]));
    assert_eq!(doc.project().junctions().count(), 1);
    assert_eq!(doc.project().wires().count(), 1);
}

/// A wire between two open ends with the given bends.
fn bent_wire(
    doc: &mut Document,
    page: PageId,
    ends: (Point, Point),
    route: Vec<Point>,
) -> novo_core::WireId {
    doc.transact("Wire", |tx| {
        let wire = tx.connect_on(
            page,
            Endpoint::Free { at: ends.0 },
            Endpoint::Free { at: ends.1 },
        )?;
        tx.update::<novo_core::Wire>(wire, |w| w.route = route)?;
        Ok(wire)
    })
    .unwrap()
    .0
}

fn right_angles(doc: &Document, wire: novo_core::WireId) -> bool {
    let points = novo_editor::geometry::wire_points(doc.project(), wire).unwrap();
    points
        .windows(2)
        .all(|w| (w[0].x - w[1].x).abs() < 1e-6 || (w[0].y - w[1].y).abs() < 1e-6)
}

#[test]
fn deleting_a_corner_of_a_u_bend_straightens_it_and_drops_both_corners() {
    let (mut doc, page, _) = setup();
    let wire = bent_wire(
        &mut doc,
        page,
        (p(0.0, 0.0), p(40.0, 0.0)),
        vec![p(0.0, 20.0), p(40.0, 20.0)],
    );
    let depth = doc.undo_depth();
    doc.transact("Delete corner", |tx| edit::remove_corner(tx, wire, 1))
        .unwrap();
    assert!(doc.project().wire(wire).unwrap().route.is_empty());
    assert!(right_angles(&doc, wire));
    assert_eq!(doc.undo_depth(), depth + 1);
}

#[test]
fn deleting_a_corner_whose_neighbours_line_up_runs_straight_between_them() {
    let (mut doc, page, _) = setup();
    // Out, a bump up and back: the middle two corners are the bump.
    let wire = bent_wire(
        &mut doc,
        page,
        (p(0.0, 0.0), p(60.0, 0.0)),
        vec![p(20.0, 0.0), p(20.0, 10.0), p(40.0, 10.0), p(40.0, 0.0)],
    );
    doc.transact("Delete corner", |tx| edit::remove_corner(tx, wire, 0))
        .unwrap();
    let route = doc.project().wire(wire).unwrap().route.clone();
    assert!(route.len() < 4, "corners dropped: {route:?}");
    assert!(right_angles(&doc, wire));
}

#[test]
fn deleting_a_corner_the_wire_needs_is_refused_and_changes_nothing() {
    let (mut doc, page, _) = setup();
    // A lone L-bend and a Z-bend cannot lose a corner and stay orthogonal.
    for (end, route) in [
        (p(40.0, 30.0), vec![p(0.0, 30.0)]),
        (p(10.0, 10.0), vec![p(5.0, 0.0), p(5.0, 10.0)]),
    ] {
        let wire = bent_wire(&mut doc, page, (p(0.0, 0.0), end), route.clone());
        let depth = doc.undo_depth();
        let refused = doc.transact("Delete corner", |tx| edit::remove_corner(tx, wire, 0));
        assert!(refused.is_err(), "refused for {route:?}");
        assert_eq!(doc.project().wire(wire).unwrap().route, route, "unchanged");
        assert_eq!(doc.undo_depth(), depth, "no empty undo step");
        assert!(right_angles(&doc, wire));
    }
}
