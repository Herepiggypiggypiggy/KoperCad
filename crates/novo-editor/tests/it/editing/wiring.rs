//! Drawing wires: starts, ends, proposals and junctions.

use crate::editing::common::*;

#[test]
fn wiring_three_phases_takes_one_plus_six_actions() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(60.0, 40.0), TOL);
    editor.begin_place("iec/protection/overload_relay", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.leave_tool();
    let k = symbol_at(&doc, page, p(60.0, 40.0));
    let f = symbol_at(&doc, page, p(100.0, 100.0));
    let before = doc.undo_depth();

    // W, then two clicks per wire.
    assert!(editor.key(&mut doc, EditorKey::Wire, &[]));
    for (a, b) in [("2", "1"), ("4", "3"), ("6", "5")] {
        assert_eq!(click_pin(&mut editor, &mut doc, page, k, a), Clicked::Step);
        assert_eq!(
            click_pin(&mut editor, &mut doc, page, f, b),
            Clicked::Edited
        );
        assert!(connected(&doc, pin(&doc, k, a), pin(&doc, f, b)));
    }
    assert_eq!(doc.undo_depth(), before + 3);
    // Pin to pin between two downward/upward pins: a Z route, orthogonal.
    for w in doc.project().wires() {
        assert_eq!(w.route.len(), 2);
        let pts = novo_editor::geometry::wire_points(doc.project(), w.id).unwrap();
        for s in pts.windows(2) {
            assert!(
                s[0].x == s[1].x || s[0].y == s[1].y,
                "not orthogonal: {pts:?}"
            );
        }
    }
}

#[test]
fn ending_on_a_wire_makes_a_t_junction_without_asking() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.click(&mut doc, page, p(120.0, 80.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 40.0));
    let c = symbol_at(&doc, page, p(120.0, 80.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    // A corner in empty space, then the other pin: 40,72 -> 80,72 -> 80,56.
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 72.0), TOL),
        Clicked::Step
    );
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 72.0), TOL),
        Clicked::Step
    );
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, b, "14"),
        Clicked::Edited
    );
    // From the third contact's top pin onto the side of the vertical run
    // (arriving along the wire would be an overlap, which is refused).
    click_pin(&mut editor, &mut doc, page, c, "13");
    assert_eq!(
        editor.click(&mut doc, page, p(80.3, 64.0), TOL),
        Clicked::Edited
    );

    assert_eq!(doc.project().junctions().count(), 1);
    let j = doc.project().junctions().next().unwrap();
    assert_eq!(j.position, p(80.0, 64.0));
    assert_eq!(doc.project().wires_at(Endpoint::junction(j.id)).count(), 3);
    assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "13")));
    assert!(connected(&doc, pin(&doc, b, "14"), pin(&doc, c, "13")));
    // One undo removes the branch and the junction together.
    doc.undo().unwrap();
    assert_eq!(doc.project().junctions().count(), 0);
    assert_eq!(doc.project().wires().count(), 1);
}

#[test]
fn a_wire_never_starts_on_nothing() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_wire();
    assert_eq!(
        editor.click(&mut doc, page, p(10.0, 10.0), TOL),
        Clicked::Refused
    );
    assert!(editor.notice().is_some());
    assert_eq!(doc.project().wires().count(), 0);
}

/// Wires between facing pins are drawn only where the preview showed them.
fn wire_ends(doc: &Document) -> Vec<(Point, Point)> {
    let mut ends: Vec<(Point, Point)> = doc
        .project()
        .wires()
        .map(|w| {
            let a = doc.project().endpoint_position(w.from).unwrap();
            let b = doc.project().endpoint_position(w.to).unwrap();
            if (a.x, a.y) <= (b.x, b.y) {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    ends.sort_by(|x, y| x.0.x.total_cmp(&y.0.x));
    ends
}

fn preview_ends(editor: &Editor, doc: &Document, page: PageId) -> Vec<(Point, Point)> {
    let mut ends: Vec<(Point, Point)> = editor
        .preview(doc, page)
        .proposals
        .into_iter()
        .map(|(a, b)| {
            if (a.x, a.y) <= (b.x, b.y) {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    ends.sort_by(|x, y| x.0.x.total_cmp(&y.0.x));
    ends
}

fn proposal_ends(editor: &Editor) -> Vec<(Point, Point)> {
    let mut ends: Vec<(Point, Point)> = editor
        .proposals()
        .iter()
        .map(|f| {
            if (f.a.x, f.a.y) <= (f.b.x, f.b.y) {
                (f.a, f.b)
            } else {
                (f.b, f.a)
            }
        })
        .collect();
    ends.sort_by(|x, y| x.0.x.total_cmp(&y.0.x));
    ends
}

#[test]
fn facing_pins_are_proposed_as_previewed_and_enter_accepts_them() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.hover(&doc, page, p(40.0, 120.0), TOL);
    let shown = preview_ends(&editor, &doc, page);
    assert_eq!(shown.len(), 3);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    // Proposed, not connected.
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(proposal_ends(&editor), shown);
    assert_eq!(editor.preview(&doc, page).current, Some(0));
    // Enter accepts one at a time, each its own undo step; Tab moves on.
    let depth = doc.undo_depth();
    assert!(editor.accept_proposal(&mut doc));
    assert!(editor.next_proposal());
    assert!(editor.accept_proposal(&mut doc));
    assert!(editor.accept_proposal(&mut doc));
    assert!(!editor.accept_proposal(&mut doc));
    assert_eq!(doc.undo_depth(), depth + 3);
    assert_eq!(wire_ends(&doc), shown);
}

#[test]
fn moving_connects_nothing_the_preview_did_not_show() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(80.0, 120.0), TOL);
    editor.leave_tool();
    let k = AnyId::Symbol(symbol_at(&doc, page, p(80.0, 120.0)));
    // A move with no preview (arrow keys, scripts) proposes nothing.
    assert!(editor.move_selection(&mut doc, &[k], p(-40.0, 0.0)));
    assert!(editor.proposals().is_empty());
    assert!(editor.move_selection(&mut doc, &[k], p(40.0, 0.0)));
    // The move tool shows the proposals while dragging; the drop keeps them.
    editor.hover(&doc, page, p(80.0, 120.0), TOL);
    assert!(editor.begin_move(&[k]));
    editor.hover(&doc, page, p(40.0, 120.0), TOL);
    let shown = preview_ends(&editor, &doc, page);
    assert_eq!(shown.len(), 3);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(proposal_ends(&editor), shown);
}

#[test]
fn a_symbol_body_in_between_blocks_a_proposal() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    // A lamp off to the side whose body covers the column but whose pins
    // are not on it.
    editor.begin_place("iec/signalling/lamp", None);
    editor.click(&mut doc, page, p(48.0, 88.0), TOL);
    let lamp = symbol_at(&doc, page, p(48.0, 88.0));
    editor.begin_place("iec/contactors/main_3p", None);
    editor.hover(&doc, page, p(40.0, 140.0), TOL);
    let shown = preview_ends(&editor, &doc, page);
    let body = editor.body(doc.project().symbol(lamp).unwrap()).unwrap();
    for (a, b) in shown {
        let x = a.x;
        let crosses =
            x > body.0.x && x < body.1.x && a.y.min(b.y) < body.1.y && a.y.max(b.y) > body.0.y;
        assert!(!crosses, "a proposal runs through the lamp at x = {x}");
    }
}

#[test]
fn touching_pins_connect_on_drop() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let f = symbol_at(&doc, page, p(40.0, 40.0));
    // Put the contactor's pin 1 exactly on the fuse's pin 2.
    let at = pin_pos(&doc, f, "2");
    editor.begin_place("iec/contactors/main_3p", None);
    editor.hover(&doc, page, p(40.0, 120.0), TOL);
    let ghost = editor.preview(&doc, page).symbols[0].clone();
    let i = ghost.pin_index("1").unwrap();
    let offset = at - ghost.pin_position(i).unwrap();
    editor.click(&mut doc, page, p(40.0 + offset.x, 120.0 + offset.y), TOL);
    let k = symbol_at(&doc, page, p(40.0 + offset.x, 120.0 + offset.y));
    assert!(connected(&doc, pin(&doc, f, "2"), pin(&doc, k, "1")));
    assert!(connected(&doc, pin(&doc, f, "6"), pin(&doc, k, "5")));
}

#[test]
fn turning_or_moving_the_selection_drops_the_proposals() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    let k = AnyId::Symbol(symbol_at(&doc, page, p(40.0, 120.0)));
    assert!(editor.rotate_selection(&mut doc, &[k]));
    assert!(editor.proposals().is_empty());
    assert!(!editor.accept_proposal(&mut doc));
    assert_eq!(doc.project().wires().count(), 0);
    // Leaving the tool drops them too.
    doc.undo().unwrap();
    editor.click(&mut doc, page, p(120.0, 120.0), TOL);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    assert!(!editor.proposals().is_empty());
    editor.leave_tool();
    assert!(editor.proposals().is_empty());
}

#[test]
fn a_proposal_whose_pin_moved_is_dropped_on_enter() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    // Something other than the editor (a script) moves the contactor.
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    doc.transact("Script move", |tx| {
        edit::transform(tx, &[AnyId::Symbol(k)], edit::Transform::Move(p(8.0, 0.0)))
    })
    .unwrap();
    let depth = doc.undo_depth();
    // Enter draws nothing the preview did not show; the proposal goes.
    assert!(!editor.accept_proposal(&mut doc));
    assert_eq!(editor.proposals().len(), 2);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(doc.undo_depth(), depth);
}

#[test]
fn a_declined_proposal_does_not_return() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    let declined = editor.proposals()[editor.highlighted().unwrap()];
    let depth = doc.undo_depth();
    assert!(editor.decline_proposal(&mut doc));
    // One undo step, no wire, the other two still proposed.
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(doc.project().wires().count(), 0);
    assert_eq!(editor.proposals().len(), 2);
    // Proposing the same symbols again (after a move, say) leaves it out,
    // from either side.
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    let f = symbol_at(&doc, page, p(40.0, 40.0));
    for s in [k, f] {
        let sym = doc.project().symbol(s).unwrap().clone();
        let again = edit::facing_wires(doc.project(), &[sym], &|s| editor.outline(s));
        assert_eq!(again.len(), 2);
        assert!(again.iter().all(|w| {
            let pair = [w.from, w.to];
            !(pair.contains(&declined.from) && pair.contains(&declined.to))
        }));
    }
    // Undo forgets the decline.
    doc.undo().unwrap();
    let sym = doc.project().symbol(k).unwrap().clone();
    assert_eq!(
        edit::facing_wires(doc.project(), &[sym], &|s| editor.outline(s)).len(),
        3
    );
}

#[test]
fn connecting_a_pin_onto_the_side_of_another_wire_is_allowed() {
    let (mut doc, page, [a, b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    let pts = novo_editor::geometry::wire_points(doc.project(), w1).unwrap();
    // The middle of the first vertical stretch of the first wire.
    let (p0, p1) = (pts[0], pts[1]);
    let at = p((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
    let start = target(doc.project(), b, "14");
    let end = novo_editor::geometry::Target::Wire(w1, at);
    let checked = edit::check_draw(doc.project(), page, start, &[], end);
    assert!(checked.is_ok(), "{checked:?} pts {pts:?} at {at:?}");
    doc.transact("w2", |tx| edit::draw_wire(tx, page, start, &[], end))
        .unwrap();
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_pin_beside_a_horizontal_stretch_ends_on_its_side() {
    let (mut doc, page, [a, b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    // The horizontal stretch of w1 is y = 88 from x = 40 to 60; b is to its
    // right, so a route arriving along it would share its length.
    let end = novo_editor::geometry::Target::Wire(w1, p(50.0, 88.0));
    let start = target(doc.project(), b, "14");
    assert!(edit::check_draw(doc.project(), page, start, &[], end).is_ok());
    doc.transact("w2", |tx| edit::draw_wire(tx, page, start, &[], end))
        .unwrap();
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_click_on_a_pin_starts_a_wire_with_no_tool_switch() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    assert!(!editor.tool_active());
    let pa = pin_pos(&doc, a, "14");
    let pb = pin_pos(&doc, b, "14");
    assert_eq!(editor.click(&mut doc, page, pa, TOL), Clicked::Step);
    let Tool::Wire(w) = editor.tool() else {
        panic!("wiring")
    };
    assert!(w.start.is_some() && !w.drag);
    // The next click on a pin finishes it.
    assert_eq!(editor.click(&mut doc, page, pb, TOL), Clicked::Edited);
    assert_eq!(doc.project().wires().count(), 1);
    // A click on empty canvas starts nothing.
    editor.leave_tool();
    assert_eq!(
        editor.click(&mut doc, page, p(300.0, 300.0), TOL),
        Clicked::Unhandled
    );
}

#[test]
fn a_double_click_on_nothing_ends_the_wire_as_an_open_end_in_both_modes() {
    for lines in [false, true] {
        let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        editor.begin_wire();
        let pa = pin_pos(&doc, a, "14");
        click_pin(&mut editor, &mut doc, page, a, "14");
        // The first click of the double click is the last corner.
        let end = p(pa.x, pa.y + 40.0);
        editor.click(&mut doc, page, end, TOL);
        assert!(editor.key(&mut doc, EditorKey::FinishOpen, &[]));
        let wire = doc.project().wires().next().expect("a wire is stored");
        assert!(
            matches!(wire.to, Endpoint::Free { at } if at == end),
            "{:?}",
            wire.to
        );
        assert!(wire.route.is_empty(), "no extra corner: {:?}", wire.route);
        assert!(
            !editor.tool_active() || matches!(editor.tool(), Tool::Wire(w) if w.start.is_none())
        );
    }
}

#[test]
fn a_double_click_on_empty_canvas_starts_a_wire_open_at_that_end() {
    for lines in [false, true] {
        let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        editor.begin_wire();
        let at = p(200.0, 200.0);
        // The first click of the double click starts nothing.
        editor.click(&mut doc, page, at, TOL);
        assert!(matches!(editor.tool(), Tool::Wire(w) if w.start.is_none()));
        assert!(editor.key(&mut doc, EditorKey::StartFree, &[]));
        let Tool::Wire(w) = editor.tool() else {
            panic!("wiring")
        };
        assert!(matches!(
            w.start,
            Some(Target::Endpoint(Endpoint::Free { .. }, _))
        ));
        // It goes on like any wire and ends on a pin.
        assert_eq!(
            click_pin(&mut editor, &mut doc, page, a, "14"),
            Clicked::Edited
        );
        let wire = doc.project().wires().next().expect("a wire is stored");
        assert!(
            matches!(wire.from, Endpoint::Free { at: f } if f == at),
            "{:?}",
            wire.from
        );
    }
}

#[test]
fn facing_pins_are_wired_with_the_drop_by_default() {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let depth = doc.undo_depth();
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    // Three wires, no proposals, and the drop is still one undo step.
    assert_eq!(doc.project().wires().count(), 3);
    assert!(editor.proposals().is_empty());
    assert_eq!(doc.undo_depth(), depth + 1);
    doc.undo().unwrap();
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn never_mode_draws_and_proposes_nothing() {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Never);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(doc.project().wires().count(), 0);
    assert!(editor.proposals().is_empty());
}

#[test]
fn joining_a_wire_lands_on_the_grid_not_where_the_pointer_crosses() {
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
    let x = pin_pos(&doc, a, "14").x;
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, b, "13").y) / 2.0;

    editor.begin_wire();
    editor.hover(&doc, page, p(x + 0.3, mid + 1.37), TOL);
    let at = editor.cursor().unwrap();
    assert_eq!(at.x, x);
    assert_eq!(at.y % editor.grid, 0.0, "{at:?} is off the grid");
}

/// A drop in Draw mode with a lamp between a fuse and the contactor, the
/// lamp's centre at `x`: how many of the three wires are drawn.
fn wires_past_a_lamp_at(x: f64) -> usize {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/signalling/lamp", None);
    editor.click(&mut doc, page, p(x, 88.0), TOL);
    let before = doc.project().wires().count();
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 140.0), TOL);
    doc.project().wires().count() - before
}

#[test]
fn a_wire_through_the_drawn_lines_of_another_device_is_not_made() {
    // A lamp between the poles at x = 40 and 48 has its drawn lines across
    // those two columns: only the third pole is wired.
    assert_eq!(wires_past_a_lamp_at(44.0), 1);
}

#[test]
fn a_wire_past_only_the_bounding_box_of_a_device_is_made() {
    // Far from the column the lamp is out of the way entirely: all three.
    assert_eq!(wires_past_a_lamp_at(400.0), 3);
}

#[test]
fn tab_cycles_the_pins_of_a_part_and_q_ends_the_wire_there() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/mcb_3p", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(120.0, 100.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 100.0));
    let b = symbol_at(&doc, page, p(120.0, 100.0));
    let pins_b = doc.project().symbol(b).unwrap().pins.len();
    assert!(pins_b >= 4, "a three pole breaker has several pins");

    // Start a wire on a pin of A, then move over the middle of B.
    editor.begin_wire();
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, a, "1"),
        Clicked::Step
    );
    let body = doc.project().symbol(b).unwrap().placement.origin;
    editor.hover(&doc, page, p(body.x + 4.0, body.y + 4.0), TOL);

    // Tab picks a pin, and each further Tab moves to a different one.
    let mut seen = Vec::new();
    for _ in 0..pins_b {
        assert!(editor.key(&mut doc, EditorKey::NextPin, &[]));
        let Some(novo_editor::geometry::Target::Endpoint(Endpoint::Pin { symbol, pin }, _)) =
            editor.target()
        else {
            panic!("Tab aims at a pin");
        };
        assert_eq!(symbol, b);
        seen.push(pin);
    }
    let mut unique = seen.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), pins_b, "a full round visits every pin once");

    // Q ends the wire on the pin Tab last picked: one wire, one undo step.
    let aimed = *seen.last().unwrap();
    let depth = doc.undo_depth();
    assert!(editor.key(&mut doc, EditorKey::EndOnPart, &[]));
    assert_eq!(doc.undo_depth(), depth + 1);
    assert!(connected(&doc, pin(&doc, a, "1"), Endpoint::pin(b, aimed)));

    // With nothing in progress the keys do nothing.
    assert!(!editor.key(&mut doc, EditorKey::EndOnPart, &[]));
    assert!(!editor.key(&mut doc, EditorKey::NextPin, &[]));
}

#[test]
fn tab_then_enter_ends_the_wire_on_the_pin_tab_picked() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/mcb_3p", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(120.0, 100.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 100.0));
    let b = symbol_at(&doc, page, p(120.0, 100.0));
    editor.begin_wire();
    assert_eq!(
        click_pin(&mut editor, &mut doc, page, a, "1"),
        Clicked::Step
    );
    let body = doc.project().symbol(b).unwrap().placement.origin;
    editor.hover(&doc, page, p(body.x + 4.0, body.y + 4.0), TOL);
    // Enter with no pin picked and no corner finishes nothing.
    let wires = doc.project().wires().count();
    editor.key(&mut doc, EditorKey::Finish, &[]);
    assert_eq!(doc.project().wires().count(), wires);
    assert!(editor.is_wiring());
    // Tab picks a pin, Enter ends the wire there: one wire, one undo step.
    assert!(editor.key(&mut doc, EditorKey::NextPin, &[]));
    let Some(novo_editor::geometry::Target::Endpoint(Endpoint::Pin { symbol, pin: aimed }, _)) =
        editor.target()
    else {
        panic!("Tab aims at a pin");
    };
    assert_eq!(symbol, b);
    let depth = doc.undo_depth();
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(doc.project().wires().count(), wires + 1);
    assert!(connected(&doc, pin(&doc, a, "1"), Endpoint::pin(b, aimed)));
}

#[test]
fn a_cable_line_collects_the_wires_it_touches() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/mcb_3p", None);
    editor.click(&mut doc, page, p(40.0, 100.0), TOL);
    editor.click(&mut doc, page, p(160.0, 100.0), TOL);
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 100.0));
    let b = symbol_at(&doc, page, p(160.0, 100.0));
    editor.begin_wire();
    for (from, to) in [("2", "1"), ("4", "3"), ("6", "5")] {
        click_pin(&mut editor, &mut doc, page, a, from);
        click_pin(&mut editor, &mut doc, page, b, to);
    }
    editor.leave_tool();
    let wires: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    assert_eq!(wires.len(), 3);

    // C, a line down through all of them, Enter.
    editor.begin_cable();
    let (x, top, bottom) = (100.0, 60.0, 160.0);
    assert_eq!(editor.click(&mut doc, page, p(x, top), TOL), Clicked::Step);
    assert_eq!(
        editor.click(&mut doc, page, p(x, bottom), TOL),
        Clicked::Step
    );
    assert!(editor.in_progress());
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    let mut got = editor.take_cable_request().expect("the line touched wires");
    got.sort();
    let mut want = wires.clone();
    want.sort();
    assert_eq!(got, want);
    assert!(editor.take_cable_request().is_none(), "taken once");
    assert!(!editor.in_progress(), "the next line starts clean");

    // A short line over one run takes the whole feed: the other wires
    // between the same two parts are its cores.
    editor.click(&mut doc, page, p(96.0, 108.0), TOL);
    editor.click(&mut doc, page, p(104.0, 108.0), TOL);
    assert!(editor.key(&mut doc, EditorKey::Finish, &[]));
    let mut got = editor.take_cable_request().expect("a request");
    got.sort();
    assert_eq!(got, want, "one touched wire brings its sibling cores");

    // A line over nothing makes no request and says so.
    editor.click(&mut doc, page, p(300.0, 20.0), TOL);
    editor.click(&mut doc, page, p(300.0, 40.0), TOL);
    assert!(!editor.key(&mut doc, EditorKey::Finish, &[]));
    assert!(editor.take_cable_request().is_none());
    assert!(editor.notice().is_some());
}

#[test]
fn joining_a_wire_never_glides_along_it_off_the_grid() {
    use novo_editor::geometry::{snap_along_wire, wire_points};
    let (mut doc, page, [a, _b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    let pts = wire_points(doc.project(), w1).unwrap();
    // The horizontal stretch y = 88 runs x = 40..60. With a 15 mm grid the
    // only grid line inside it is x = 45; the pointer sweeps the whole
    // stretch, including the part nearest the end at x = 60 whose own grid
    // line is the wire end, and always lands on 45.
    assert!(pts.iter().any(|q| (q.y - 88.0).abs() < 1e-6));
    let mut x = 40.5;
    while x < 59.6 {
        let at = snap_along_wire(doc.project(), w1, p(x, 88.0), 15.0);
        assert_eq!(at, p(45.0, 88.0), "pointer at x = {x}");
        x += 0.5;
    }
    // A fine grid still picks the nearest line, as before.
    assert_eq!(
        snap_along_wire(doc.project(), w1, p(52.4, 88.0), 5.0),
        p(50.0, 88.0)
    );
    // No grid line inside the stretch: nothing to snap to, the point stays.
    assert_eq!(
        snap_along_wire(doc.project(), w1, p(52.4, 88.0), 40.0),
        p(52.4, 88.0)
    );
}

#[test]
fn two_wires_drawn_open_to_one_point_join_there_with_no_loose_end() {
    for lines in [false, true] {
        let (mut doc, page, mut editor, _) = three_contacts();
        if lines {
            editor.toggle_wire_mode();
        }
        editor.begin_wire();
        let (s, corner, e) = (p(200.0, 200.0), p(240.0, 200.0), p(240.0, 240.0));
        let (corner2, back) = (p(200.0, 240.0), p(200.0, 200.0));
        // Half a square: a double click starts, a corner, a double click ends.
        editor.hover(&doc, page, s, TOL);
        editor.click(&mut doc, page, s, TOL);
        assert!(editor.key(&mut doc, EditorKey::StartFree, &[]));
        editor.hover(&doc, page, corner, TOL);
        editor.click(&mut doc, page, corner, TOL);
        editor.hover(&doc, page, e, TOL);
        editor.click(&mut doc, page, e, TOL);
        assert!(editor.key(&mut doc, EditorKey::FinishOpen, &[]));
        // The other half starts at that end and runs back to the first start.
        editor.hover(&doc, page, e, TOL);
        editor.click(&mut doc, page, e, TOL);
        // The click on the open end starts the wire from that exact point; the double
        // click's second half has nothing more to start.
        editor.key(&mut doc, EditorKey::StartFree, &[]);
        editor.hover(&doc, page, corner2, TOL);
        editor.click(&mut doc, page, corner2, TOL);
        editor.hover(&doc, page, back, TOL);
        editor.click(&mut doc, page, back, TOL);
        // The click on the first start's open end already ended the wire there.
        editor.key(&mut doc, EditorKey::FinishOpen, &[]);
        let wires: Vec<_> = doc.project().wires().map(|w| (w.from, w.to)).collect();
        assert_eq!(wires.len(), 2, "{wires:?}");
        assert!(
            wires
                .iter()
                .all(|(f, t)| !matches!(f, Endpoint::Free { .. })
                    && !matches!(t, Endpoint::Free { .. })),
            "a loose end is left: {wires:?}"
        );
    }
}

#[test]
fn a_wire_corner_is_a_node_that_takes_a_three_way_junction_exactly() {
    use novo_editor::geometry::{Target, wire_points};
    let (mut doc, page, [a, _b, c, _d]) = two_rows();
    let w1 = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap()
        .0;
    let pts = wire_points(doc.project(), w1).unwrap();
    assert!(pts.len() >= 4, "{pts:?}");
    let corner = pts[1];
    // Near the corner (not on it) the target is the corner itself, and the grid snap
    // does not move it to a free spot along one of the runs.
    let near = p(corner.x + 0.4, corner.y + 0.4);
    let Some(Target::Wire(w, q)) = novo_editor::geometry::target_at(doc.project(), page, near, 2.0)
    else {
        panic!("no wire target near the corner");
    };
    assert_eq!(w, w1);
    assert_eq!(q, corner);
    assert_eq!(
        novo_editor::geometry::snap_along_wire(doc.project(), w1, q, 15.0),
        corner
    );
    // Splitting there leaves two clean wires meeting on the corner: no stub, no repeat.
    let (j, second) = doc
        .transact("split", |tx| tx.split_wire(w1, corner))
        .unwrap()
        .0;
    let at = doc.project().junction(j).unwrap().position;
    assert_eq!(at, corner);
    let first = wire_points(doc.project(), w1).unwrap();
    let rest = wire_points(doc.project(), second).unwrap();
    assert_eq!(first.last(), Some(&corner));
    assert_eq!(rest.first(), Some(&corner));
    for run in [&first, &rest] {
        assert!(run.windows(2).all(|s| s[0] != s[1]), "{run:?}");
    }
    assert_eq!(first.len() + rest.len(), pts.len() + 1);
}
