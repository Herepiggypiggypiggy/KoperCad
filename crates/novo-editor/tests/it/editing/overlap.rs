//! Wires that would lie over each other: the router, refusals and what they say.

use crate::editing::common::*;

#[test]
fn a_pin_on_a_crossing_joins_only_the_wire_it_runs_along() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    // Two coils left and right, two coils above and below: a + of wires.
    editor.begin_place("iec/coils/relay", None);
    for (x, y) in [(40.0, 80.0), (200.0, 80.0)] {
        editor.click(&mut doc, page, p(x, y), TOL);
    }
    editor.leave_tool();
    let a = symbol_at(&doc, page, p(40.0, 80.0));
    let b = symbol_at(&doc, page, p(200.0, 80.0));
    editor.begin_wire();
    // A2 of the left coil to A2 of the right coil.
    click_pin(&mut editor, &mut doc, page, a, "A2");
    click_pin(&mut editor, &mut doc, page, b, "A2");
    editor.leave_tool();
    let horizontal = doc.project().wires().next().unwrap().id;
    let pts = edit_points(&doc, horizontal);
    // A vertical wire crossing it: between two terminals above and below.
    let cross_x = 120.0;
    let y = pts.iter().map(|p| p.y).fold(f64::NAN, f64::max);
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(cross_x, y - 40.0), TOL);
    editor.click(&mut doc, page, p(cross_x, y + 40.0), TOL);
    editor.leave_tool();
    let t1 = symbol_at(&doc, page, p(cross_x, y - 40.0));
    let t2 = symbol_at(&doc, page, p(cross_x, y + 40.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, t1, "2");
    click_pin(&mut editor, &mut doc, page, t2, "1");
    editor.leave_tool();
    assert_eq!(doc.project().wires().count(), 2);
    // A one-pin feed dropped right on the crossing joins one wire only.
    editor.auto_connect = true;
    let feed = doc.transact("feed", |tx| {
        let lib = novo_symbols::Library::builtin().unwrap();
        let sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
        edit::place(
            tx,
            page,
            &sym,
            novo_core::Placement::at(p(cross_x, y - 8.0)),
            &PlaceOptions::new(),
        )
    });
    assert!(feed.is_ok());
    // It split one wire (3 wires now), and the two nets stay apart.
    assert_eq!(doc.project().wires().count(), 3);
    assert!(!connected(&doc, pin(&doc, a, "A2"), pin(&doc, t1, "2")));
    assert!(!connected(&doc, pin(&doc, b, "A2"), pin(&doc, t2, "1")));
}

#[test]
fn a_router_leg_that_would_overlap_is_moved_a_step() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    doc.transact("w2", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), b, "14"),
            &[],
            target(tx.project(), d, "13"),
        )
    })
    .unwrap();
    assert_eq!(doc.project().wires().count(), 2);
    // The second wire's cross-over left the halfway line the first one uses.
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    let second = doc.project().wires().last().unwrap().id;
    let pts = novo_editor::geometry::wire_points(doc.project(), second).unwrap();
    assert!(
        pts.iter()
            .skip(1)
            .take(pts.len() - 2)
            .all(|q| (q.y - mid).abs() > 1.0)
    );
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_clicked_corner_that_would_overlap_is_refused_and_nothing_changes() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    let depth = doc.undo_depth();
    let result = doc.transact("w2", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), b, "14"),
            &[p(50.0, mid)],
            target(tx.project(), d, "13"),
        )
    });
    assert!(result.is_err());
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(doc.project().wires().count(), 1);
}

#[test]
fn crossing_wires_are_not_an_overlap() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    // a to d and b to c cross between the rows.
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), d, "13"),
        )
    })
    .unwrap();
    doc.transact("w2", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), b, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    assert_eq!(doc.project().wires().count(), 2);
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn wires_from_one_pin_may_share_only_the_stretch_before_they_part() {
    let (mut doc, page, [a, _b, c, d]) = two_rows();
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    // A leaves a.14, goes down, left, down to the middle line and across it.
    doc.transact("A", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[p(40.0, 70.0), p(30.0, 70.0), p(30.0, mid), p(100.0, mid)],
            target(tx.project(), d, "13"),
        )
    })
    .unwrap();
    // B starts at the same pin and its default Z route would run along A's
    // horizontal at `mid` after the two have parted: it must be moved clear.
    doc.transact("B", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    let overlaps = novo_editor::overlap::page_overlaps(doc.project(), page);
    let pin = pin_pos(&doc, a, "14");
    // Only the stretch that starts at the shared pin may be shared.
    assert!(
        overlaps
            .iter()
            .all(|(_, o)| o.from.approx_eq(pin, 1e-6) || o.to.approx_eq(pin, 1e-6)),
        "{overlaps:?}"
    );
}

#[test]
fn lines_stores_what_was_drawn_and_corners_lets_the_router_join_the_points() {
    for mode in [WiringMode::Corners, WiringMode::Lines] {
        let (mut doc, page, mut editor, [a, _, c]) = three_contacts();
        editor.set_wire_mode(mode);
        editor.begin_wire();
        click_pin(&mut editor, &mut doc, page, a, "14");
        assert_eq!(
            click_pin(&mut editor, &mut doc, page, c, "13"),
            Clicked::Edited
        );
        let route = only_wire_route(&doc);
        let (from, to) = (pin_pos(&doc, a, "14"), pin_pos(&doc, c, "13"));
        match mode {
            // Down, across, down: the router's Z.
            WiringMode::Corners => assert_eq!(route.len(), 2),
            // Along the longer axis first, then one right angle onto the pin.
            WiringMode::Lines => assert_eq!(route, vec![p(to.x, from.y)]),
        }
        // Either way the model is the same kind of wire: connected, one step.
        assert!(connected(&doc, pin(&doc, a, "14"), pin(&doc, c, "13")));
        doc.undo().unwrap();
        assert_eq!(doc.project().wires().count(), 0);
    }
}

#[test]
fn a_line_over_another_wire_is_refused_and_changes_nothing() {
    let (mut doc, page, mut editor, [a, b, _]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    click_pin(&mut editor, &mut doc, page, b, "14");
    assert_eq!(doc.project().wires().count(), 1);
    // Start on the wire, then draw along it.
    editor.click(&mut doc, page, p(60.0, 72.0), TOL);
    let before = doc.undo_label().map(str::to_owned);
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 75.0), TOL),
        Clicked::Refused
    );
    assert_eq!(editor.notice(), Some("Overlaps another wire"));
    assert_eq!(doc.undo_label().map(str::to_owned), before);
    assert_eq!(doc.project().wires().count(), 1);
    // The preview keeps the wire up to the last legal point and marks the
    // clash.
    editor.hover(&doc, page, p(100.0, 75.0), TOL);
    let preview = editor.preview(&doc, page);
    assert!(!preview.blocked.is_empty());
    assert_eq!(preview.wire, vec![p(60.0, 72.0)]);
    assert!(
        editor
            .status(&doc, page)
            .starts_with("Overlaps another wire")
    );
    // Crossing it is fine: a line from above straight down through the wire.
    editor.cancel_step();
    editor.click(&mut doc, page, p(60.0, 72.0), TOL);
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 90.0), TOL),
        Clicked::Step
    );
}

/// F15-4: the last click in Lines bends along the longer axis; when that bend lies over a wire
/// the other bend is taken instead of refusing the click.
#[test]
fn a_last_line_takes_the_other_bend_when_the_usual_one_lies_over_a_wire() {
    let (mut doc, page, mut editor, [a, b, c]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 80.0), TOL);
    editor.click(&mut doc, page, p(80.0, 80.0), TOL);
    click_pin(&mut editor, &mut doc, page, b, "14");
    assert_eq!(doc.project().wires().count(), 1);
    let from = pin_pos(&doc, c, "13");
    assert_eq!(from, p(120.0, 80.0), "level with the wire's lower run");
    // From -c's upper pin to the wire's left leg: along the row first would run over the wire.
    click_pin(&mut editor, &mut doc, page, c, "13");
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 60.0), TOL),
        Clicked::Edited
    );
    assert_eq!(
        doc.project().wires().count(),
        2 + 1,
        "the wire it meets is split"
    );
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_refusal_comes_back_as_data_naming_the_other_wire_and_the_stretch() {
    let (mut doc, page, [a, b, c, d]) = two_rows();
    let mid = (pin_pos(&doc, a, "14").y + pin_pos(&doc, c, "13").y) / 2.0;
    let (w1, _) = doc
        .transact("w1", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), a, "14"),
                &[],
                target(tx.project(), c, "13"),
            )
        })
        .unwrap();
    let refusal = edit::check_draw(
        doc.project(),
        page,
        target(doc.project(), b, "14"),
        &[p(50.0, mid)],
        target(doc.project(), d, "13"),
    )
    .unwrap_err();
    assert_eq!(refusal.other, w1);
    assert!((refusal.from.y - mid).abs() < 1e-6 && (refusal.to.y - mid).abs() < 1e-6);
    assert!(refusal.from.distance(refusal.to) > 1.0);
    // Without the clicked corner the router can clear it, so no refusal.
    assert!(
        edit::check_draw(
            doc.project(),
            page,
            target(doc.project(), b, "14"),
            &[],
            target(doc.project(), d, "13"),
        )
        .is_ok()
    );
}

/// Two straight vertical wires, one at x = 40 and one at x = 80 that a move
/// of its two contacts by -40 would lay over the first.
fn two_columns() -> (Document, PageId, Vec<AnyId>) {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    for at in [p(40.0, 40.0), p(40.0, 120.0), p(80.0, 40.0), p(80.0, 120.0)] {
        editor.click(&mut doc, page, at, TOL);
    }
    let s = |x: f64, y: f64| symbol_at(&doc, page, p(x, y));
    let (a, e, g, f) = (s(40.0, 40.0), s(40.0, 120.0), s(80.0, 40.0), s(80.0, 120.0));
    for (top, low) in [(a, e), (g, f)] {
        doc.transact("wire", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), top, "14"),
                &[],
                target(tx.project(), low, "13"),
            )
        })
        .unwrap();
    }
    (doc, page, vec![g.into(), f.into()])
}

#[test]
fn an_interactive_move_onto_another_wire_is_refused_whole() {
    let (mut doc, page, moving) = two_columns();
    let depth = doc.undo_depth();
    let result = doc.transact("Move", |tx| {
        edit::transform_interactive(tx, &moving, edit::Transform::Move(p(-40.0, 0.0)))
    });
    assert!(result.is_err());
    assert_eq!(doc.undo_depth(), depth);
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_move_that_cannot_ask_is_accepted_and_the_overlap_is_reportable() {
    let (mut doc, page, moving) = two_columns();
    doc.transact("Move", |tx| {
        edit::transform(tx, &moving, edit::Transform::Move(p(-40.0, 0.0)))
    })
    .unwrap();
    assert!(!page_has_no_overlaps(&doc, page));
}

#[test]
fn moving_one_end_reroutes_clear_or_is_refused_when_its_pin_lies_on_another_wire() {
    // The lower contact moves away: the re-routed wire is clear.
    let (mut doc, page, moving) = two_columns();
    let lower = vec![moving[1]];
    doc.transact("Move", |tx| {
        edit::transform_interactive(tx, &lower, edit::Transform::Move(p(40.0, 0.0)))
    })
    .unwrap();
    assert!(page_has_no_overlaps(&doc, page));
    // Moved onto the other wire's line, its last stretch runs along that wire
    // whatever the cross-over does, so an interactive move is refused.
    let (mut doc, _, moving) = two_columns();
    let lower = vec![moving[1]];
    let depth = doc.undo_depth();
    let result = doc.transact("Move", |tx| {
        edit::transform_interactive(tx, &lower, edit::Transform::Move(p(-40.0, 0.0)))
    });
    assert!(result.is_err());
    assert_eq!(doc.undo_depth(), depth);
}

#[test]
fn a_refused_final_click_keeps_the_wire_in_progress() {
    let (mut doc, page, mut editor, [a, b, c]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    click_pin(&mut editor, &mut doc, page, b, "14");
    assert_eq!(doc.project().wires().count(), 1);
    // A second wire from the third contact: down the side, then onto the
    // first wire's horizontal run, which it would then lie along.
    let top = pin_pos(&doc, c, "13");
    click_pin(&mut editor, &mut doc, page, c, "13");
    editor.click(&mut doc, page, p(top.x, 72.0), TOL);
    let depth = doc.undo_depth();
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 72.0), TOL),
        Clicked::Refused
    );
    assert_eq!(editor.notice(), Some("Overlaps another wire"));
    // Nothing was stored and the wire in hand still has its start and point.
    assert_eq!(doc.undo_depth(), depth);
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert!(w.start.is_some());
    assert_eq!(w.corners, vec![p(top.x, 72.0)]);
    // Back up one point and finish somewhere clear.
    editor.key(&mut doc, EditorKey::Back, &[]);
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 90.0), TOL),
        Clicked::Step
    );
}

#[test]
fn a_line_cannot_run_back_over_the_wire_being_drawn() {
    let (mut doc, page, mut editor, [a, _, _]) = three_contacts();
    editor.set_wire_mode(WiringMode::Lines);
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    editor.click(&mut doc, page, p(40.0, 72.0), TOL);
    editor.click(&mut doc, page, p(80.0, 72.0), TOL);
    // Back along the leg just drawn.
    assert_eq!(
        editor.click(&mut doc, page, p(60.0, 72.0), TOL),
        Clicked::Refused
    );
    assert_eq!(
        editor.notice(),
        Some("A line cannot run back over the wire")
    );
    let Tool::Wire(w) = editor.tool() else {
        panic!("still wiring")
    };
    assert_eq!(w.corners.len(), 2);
    // The preview marks it and keeps the wire up to the last legal point.
    editor.hover(&doc, page, p(60.0, 72.0), TOL);
    let preview = editor.preview(&doc, page);
    assert!(!preview.blocked.is_empty());
    assert_eq!(preview.wire.last(), Some(&p(80.0, 72.0)));
}

#[test]
fn dropping_a_moved_selection_onto_another_wire_is_refused_in_the_editor() {
    let (mut doc, page, moving) = two_columns();
    let mut editor = Editor::default();
    editor.hover(&doc, page, p(80.0, 40.0), TOL);
    assert!(editor.begin_move(&moving));
    let depth = doc.undo_depth();
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 40.0), TOL),
        Clicked::Refused
    );
    assert!(editor.notice().is_some());
    assert_eq!(doc.undo_depth(), depth);
    assert!(page_has_no_overlaps(&doc, page));
}

#[test]
fn a_refusal_names_the_other_wire_and_says_why() {
    let (mut doc, page, [a, _b, c, d]) = two_rows();
    doc.transact("w1", |tx| {
        edit::draw_wire(
            tx,
            page,
            target(tx.project(), a, "14"),
            &[],
            target(tx.project(), c, "13"),
        )
    })
    .unwrap();
    // A clicked corner on the first wire's vertical run makes the new wire
    // run along it.
    let err = doc
        .transact("w2", |tx| {
            edit::draw_wire(
                tx,
                page,
                target(tx.project(), d, "13"),
                &[p(40.0, 72.0)],
                target(tx.project(), c, "14"),
            )
        })
        .unwrap_err()
        .to_string();
    assert!(err.contains("would run along the wire from"), "{err}");
    assert!(err.contains("run along"), "{err}");
    assert!(!err.contains("out of range"), "{err}");
}

/// The lesson "Placing parts fast" tells the user to select the push button
/// and press R. The wires on its pins re-route; the wire being re-routed must
/// not count its own old straight line as another wire.
#[test]
fn rotating_a_wired_part_is_not_refused_by_its_own_wire() {
    let json = include_str!("../../../../../assets/lessons/placing-parts/finished.json");
    let mut doc = Document::new(novo_core::Project::from_json(json).unwrap());
    let mut editor = Editor::default();
    let s1 = doc
        .project()
        .symbols()
        .find(|s| s.symbol == novo_core::SymbolKey::from("iec/operators/pushbutton_no"))
        .map(|s| s.id)
        .expect("the lesson has its push button");
    let page = doc.project().symbol(s1).unwrap().page;
    let before = doc.project().symbol(s1).unwrap().placement;
    let wires_before: Vec<_> = doc
        .project()
        .wires()
        .map(|w| (w.id, w.route.clone()))
        .collect();
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(s1)]));
    assert_ne!(doc.project().symbol(s1).unwrap().placement, before);
    assert!(
        novo_editor::overlap::page_overlaps(doc.project(), page).is_empty(),
        "rotating must leave no wire along another"
    );
    doc.undo().unwrap();
    assert_eq!(doc.project().symbol(s1).unwrap().placement, before);
    let wires_after: Vec<_> = doc
        .project()
        .wires()
        .map(|w| (w.id, w.route.clone()))
        .collect();
    assert_eq!(wires_before, wires_after);
}
