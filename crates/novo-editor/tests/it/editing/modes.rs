//! The wiring modes (DESIGN.md §4): Corners and Lines.

use crate::editing::common::*;

#[test]
fn corners_is_the_default_and_the_toggle_keeps_the_points() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    assert_eq!(editor.wire_mode(), WiringMode::Corners);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    // A corner in Corners, then the mode changes mid-wire.
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.key(&mut doc, EditorKey::WireMode, &[]);
    assert_eq!(editor.wire_mode(), WiringMode::Lines);
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert_eq!(w.corners, vec![p(40.0, 72.0)]);
    // The next click follows Lines: locked to the axis, so 80,72.
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 73.0), TOL),
        Clicked::Step
    );
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, b, "14"),
        Clicked::Edited
    );
    assert_eq!(only_wire_route(&doc), vec![p(40.0, 72.0), p(80.0, 72.0)]);
    // Switching back changes no wire.
    editor.toggle_wire_mode();
    assert_eq!(only_wire_route(&doc), vec![p(40.0, 72.0), p(80.0, 72.0)]);
}

#[test]
fn backspace_takes_back_the_last_line_then_the_start() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    let corners = |e: &Editor| match e.tool() {
        Tool::Wire(w) => (w.start.is_some(), w.corners.len()),
        _ => panic!("not wiring"),
    };
    assert_eq!(corners(&editor), (true, 2));
    assert!(editor.key(&mut doc, EditorKey::Back, &[]));
    assert_eq!(corners(&editor), (true, 1));
    assert!(editor.key(&mut doc, EditorKey::Back, &[]));
    assert!(editor.key(&mut doc, EditorKey::Back, &[]));
    assert_eq!(corners(&editor), (false, 0));
    // Nothing to take back now; the model was never touched.
    assert!(!editor.key(&mut doc, EditorKey::Back, &[]));
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn r_flips_the_elbow_in_corners_and_does_nothing_in_lines() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    editor.begin_wire();
    let from = click_pin(&mut editor, &mut doc, page, a, "14");
    assert_eq!(from, Clicked::Step);
    let start = pin_pos(&doc, a, "14");
    // Without R the wire leaves the pin along its own axis (down) and turns
    // after; R makes it go across first. On the 2.5 mm grid, so the click is
    // not snapped.
    let to = p(start.x + 60.0, start.y + 25.0 - 1.0);
    editor.key(&mut doc, EditorKey::Rotate, &[]);
    editor.click(&mut doc, page, to, TOL);
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    // Flipped: across first, then down, then the clicked corner.
    assert_eq!(w.corners, vec![p(to.x, start.y), to]);
    assert!(!w.flip);
    // In Lines, R is consumed and flips nothing.
    editor.set_wire_mode(WiringMode::Lines);
    assert!(editor.key(&mut doc, EditorKey::Rotate, &[]));
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert!(!w.flip);
}

#[test]
fn enter_finishes_on_a_last_point_that_lies_on_a_pin() {
    let (mut doc, page, mut editor, [a, _, c]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    let (from, to) = (pin_pos(&doc, a, "14"), pin_pos(&doc, c, "13"));
    // Along y to above the third contact, then down with the pointer well
    // to the side of the pin: the vertical lock lands exactly on it.
    editor.click(&mut doc, page, p(to.x, from.y + 1.0), TOL);
    editor.click(&mut doc, page, p(to.x + 5.0, to.y), TOL);
    assert_eq!(doc.project().wires().count(), 0);
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    assert_eq!(doc.project().wires().count(), 1);
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "13")));
    assert_eq!(only_wire_route(&doc), vec![p(to.x, from.y)]);
    // And Enter with nothing under the last point explains itself.
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(from.x, from.y + 15.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    assert_eq!(
        editor.notice(),
        Some("The last point is not on a pin or a wire")
    );
}

#[test]
fn a_mode_switch_from_a_diagonal_corners_point_still_ends_orthogonal_on_a_pin() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    // A free Corners point off both axes of the pin, then Lines.
    editor.click(&mut doc, page, p(60.0, 80.0), TOL);
    editor.key(&mut doc, EditorKey::WireMode, &[]);
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, b, "14"),
        Clicked::Edited
    );
    let wire = doc.project().wires().next().unwrap();
    let mut points = vec![pin_pos(&doc, a, "14")];
    points.extend(wire.route.iter().copied());
    points.push(pin_pos(&doc, b, "14"));
    assert!(
        points
            .windows(2)
            .all(|s| { (s[0].x - s[1].x).abs() < 1e-9 || (s[0].y - s[1].y).abs() < 1e-9 })
    );
    assert!(points.contains(&p(60.0, 80.0)));
}

#[test]
fn dragging_an_inner_run_slides_both_its_corners_across_it() {
    use novo_editor::edit::PartKind;
    let (mut doc, _page, mut editor, [a, b, _]) = three_contacts();
    let from = doc.project().symbol(a).unwrap().pin_position(0).unwrap();
    let to = doc.project().symbol(b).unwrap().pin_position(0).unwrap();
    // Up, across, down: the middle run is vertical-free, horizontal here.
    let route = vec![p(from.x, 20.0), p(to.x, 20.0)];
    let (wire, _) = doc
        .transact("Wire", |tx| {
            let wire = tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
            tx.update::<novo_core::Wire>(wire, |w| w.route = route.clone())?;
            Ok(wire)
        })
        .unwrap();
    let run = PartKind::Segment(1);
    // Dragged up and sideways, the run only slides up: it stays level.
    let delta = editor.part_delta(&doc, wire, run, p(60.0, 20.0), p(75.0, 10.0));
    assert_eq!(delta.x, 0.0);
    assert!(delta.y < 0.0);
    let depth = doc.undo_depth();
    assert!(editor.move_wire_part(&mut doc, wire, run, delta));
    assert_eq!(doc.undo_depth(), depth + 1);
    let moved = &doc.project().wire(wire).unwrap().route;
    assert_eq!(moved[0], p(from.x, 20.0 + delta.y));
    assert_eq!(moved[1], p(to.x, 20.0 + delta.y));
    let square = |doc: &Document| {
        let w = doc.project().wire(wire).unwrap();
        let mut pts = vec![from];
        pts.extend(w.route.iter().copied());
        pts.push(to);
        pts.windows(2)
            .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6)
    };
    assert!(square(&doc));
    // A dragged corner keeps both stretches at it straight: an elbow joins
    // the fixed side.
    let kick = editor.part_delta(&doc, wire, PartKind::Corner(0), p(0.0, 0.0), p(10.0, -10.0));
    assert!(editor.move_wire_part(&mut doc, wire, PartKind::Corner(0), kick));
    assert!(square(&doc));
    assert!(doc.project().wire(wire).unwrap().route.len() >= 2);
    doc.undo().unwrap();
    // A corner is free; the run next to an end only follows itself.
    let free = editor.part_delta(&doc, wire, PartKind::Corner(0), p(0.0, 0.0), p(10.0, 10.0));
    assert!(free.x > 0.0 && free.y > 0.0);
    let end = editor.part_delta(&doc, wire, PartKind::Segment(0), p(0.0, 0.0), p(10.0, 10.0));
    assert_eq!(end.x, 0.0);
    doc.undo().unwrap();
    assert_eq!(doc.project().wire(wire).unwrap().route, route);
}

#[test]
fn dragging_a_corner_of_a_slanted_wire_squares_it_in_corners_mode_only() {
    use novo_editor::edit::PartKind;
    for lines in [false, true] {
        let (mut doc, _page, mut editor, [a, b, _]) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        let from = doc.project().symbol(a).unwrap().pin_position(0).unwrap();
        let to = doc.project().symbol(b).unwrap().pin_position(0).unwrap();
        let (wire, _) = doc
            .transact("Wire", |tx| {
                let wire = tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
                tx.update::<novo_core::Wire>(wire, |w| w.route = vec![p(from.x + 7.0, 13.0)])?;
                Ok(wire)
            })
            .unwrap();
        let delta = p(5.0, -5.0);
        assert!(editor.move_wire_part(&mut doc, wire, PartKind::Corner(0), delta));
        let w = doc.project().wire(wire).unwrap();
        let mut pts = vec![from];
        pts.extend(w.route.iter().copied());
        pts.push(to);
        let square = pts
            .windows(2)
            .all(|s| (s[0].x - s[1].x).abs() < 1e-6 || (s[0].y - s[1].y).abs() < 1e-6);
        assert_eq!(square, !lines, "{pts:?}");
    }
}

#[test]
fn corners_preview_shows_the_corner_and_t_piece_with_their_arms() {
    use novo_core::Direction;
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "13");
    editor.leave_tool();
    let (top, bottom) = (pin_pos(&doc, a, "14"), pin_pos(&doc, b, "13"));

    // A second wire from the lower pin of the first device, pointer off to
    // one side: the elbow is a corner with an arm back and an arm onwards.
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "13");
    editor.hover(&doc, page, p(top.x + 40.0, top.y - 20.0), TOL);
    let piece = editor.preview(&doc, page).piece.expect("a corner piece");
    assert_eq!(piece.arms.len(), 2);
    assert_ne!(piece.arms[0].vector(), -piece.arms[1].vector());

    // On the first wire it is a T: the branch back, the wire's two ways on.
    let mid = (top.y + bottom.y) / 2.0;
    editor.hover(&doc, page, p(top.x, mid), TOL);
    let t = editor.preview(&doc, page).piece.expect("a T piece");
    assert_eq!(t.arms.len(), 3);
    assert!(t.arms.contains(&Direction::Up) && t.arms.contains(&Direction::Down));
}

#[test]
fn a_pin_drag_shows_no_corner_piece() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let from = pin_pos(&doc, a, "14");
    editor.hover(&doc, page, from, TOL);
    editor.leave_tool();
    editor.hover(&doc, page, from, TOL);
    assert!(editor.begin_drag());
    editor.hover(&doc, page, p(from.x + 40.0, from.y - 20.0), TOL);
    assert!(editor.preview(&doc, page).wire.len() >= 3);
    assert!(editor.preview(&doc, page).piece.is_none());
}

#[test]
fn r_still_flips_the_elbow_when_the_pointer_has_left_the_part_after_a_pin_click() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/contactor", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let before = doc.project().symbol(coil).unwrap().placement;
    click_pin(&mut editor, &mut doc, page, coil, "A1");
    editor.hover(&doc, page, p(120.0, 120.0), TOL);
    let used = editor.key(&mut doc, EditorKey::Rotate, &[AnyId::Symbol(coil)]);
    let after = doc.project().symbol(coil).unwrap().placement;
    assert!(used);
    assert_eq!(before.rotation, after.rotation, "the part must not turn");
    match editor.tool() {
        novo_editor::Tool::Wire(w) => assert!(w.flip, "the elbow flips"),
        other => panic!("the wire must stay: {other:?}"),
    }
}
