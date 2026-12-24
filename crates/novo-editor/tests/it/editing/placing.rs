//! Placing devices, rows and terminal strips.

use crate::editing::common::*;

#[test]
fn ten_contactors_take_ten_clicks_and_get_unique_tags() {
    let (mut doc, page, mut editor) = setup();
    // I, Enter on the top match: the search ranks the coil first for "con".
    let hit = &editor.catalog.search("con")[0];
    assert!(editor.begin_place(&hit.symbol.clone(), None));
    for i in 0..10 {
        let clicked = editor.click(&mut doc, page, p(40.0 + 24.0 * f64::from(i), 100.0), TOL);
        assert_eq!(clicked, Clicked::Edited);
    }
    assert_eq!(
        tags(&doc),
        [
            "-K1", "-K2", "-K3", "-K4", "-K5", "-K6", "-K7", "-K8", "-K9", "-K10"
        ]
    );
    // Each placement is one undo step, and the tool stays active.
    assert_eq!(doc.undo_depth(), 11);
    assert!(matches!(editor.tool(), Tool::Place(_)));
    doc.undo().unwrap();
    assert_eq!(tags(&doc).len(), 9);
    // The placed device is offered to the properties panel.
    assert!(editor.take_selection().is_some());
}

#[test]
fn child_contacts_join_their_coil_with_the_next_numbers() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 160.0), TOL);
    let hit = editor.catalog.search("K1 no")[0].clone();
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    editor.click(&mut doc, page, p(100.0, 60.0), TOL);
    editor.click(&mut doc, page, p(120.0, 60.0), TOL);
    let hit = editor.catalog.search("K1 nc")[0].clone();
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    editor.click(&mut doc, page, p(140.0, 60.0), TOL);

    assert_eq!(tags(&doc), ["-K1"]);
    let k1 = doc.project().devices().next().unwrap().id;
    let mut contacts: Vec<String> = doc
        .project()
        .symbols_of_device(k1)
        .iter()
        .filter(|s| matches!(s.role, SymbolRole::Device { main: false, .. }))
        .map(|s| {
            s.pins
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    contacts.sort();
    assert_eq!(contacts, ["13-14", "23-24", "31-32"]);
}

#[test]
fn tenth_and_later_contacts_of_one_coil_get_their_own_numbers() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 160.0), TOL);
    for i in 0..14 {
        let hit = editor.catalog.search("K1 no")[0].clone();
        editor.begin_place(&hit.symbol, hit.parent.as_deref());
        editor.click(&mut doc, page, p(100.0 + 20.0 * f64::from(i), 60.0), TOL);
    }
    let k1 = doc.project().devices().next().unwrap().id;
    let mut contacts: Vec<String> = doc
        .project()
        .symbols_of_device(k1)
        .iter()
        .filter(|s| matches!(s.role, SymbolRole::Device { main: false, .. }))
        .map(|s| {
            s.pins
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("-")
        })
        .collect();
    contacts.sort();
    contacts.dedup();
    assert_eq!(contacts.len(), 14, "{contacts:?}");
    assert!(contacts.contains(&"103-104".to_owned()));
    assert!(contacts.contains(&"143-144".to_owned()));
}

#[test]
fn a_contact_without_a_parent_gets_its_own_device() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 60.0), TOL);
    assert_eq!(tags(&doc), ["-K1"]);
    let s = doc.project().symbols().next().unwrap();
    assert!(matches!(s.role, SymbolRole::Device { main: false, .. }));
}

#[test]
fn coil_k1_places_the_coil_of_the_existing_device() {
    let (mut doc, page, mut editor) = setup();
    // A contact placed first makes -K1 without a coil.
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 60.0), TOL);
    assert_eq!(tags(&doc), ["-K1"]);
    let k1 = doc.project().devices().next().unwrap().id;

    // `coil K1` gives -K1 its coil instead of making -K2.
    let hit = editor.catalog.search("coil K1")[0].clone();
    assert_eq!(hit.parent.as_deref(), Some("-K1"));
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    assert_eq!(
        editor.click(&mut doc, page, p(40.0, 160.0), TOL),
        Clicked::Edited
    );
    assert_eq!(tags(&doc), ["-K1"]);
    let mains = |doc: &Document| {
        doc.project()
            .symbols_of_device(k1)
            .iter()
            .filter(|s| matches!(s.role, SymbolRole::Device { main: true, .. }))
            .count()
    };
    assert_eq!(mains(&doc), 1);

    // A second coil for -K1 is refused with a notice; nothing changes.
    let depth = doc.undo_depth();
    assert_eq!(
        editor.click(&mut doc, page, p(80.0, 160.0), TOL),
        Clicked::Refused
    );
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(mains(&doc), 1);
    let notice = editor.notice().unwrap_or_default().to_string();
    assert!(
        notice.contains("-K1 already has its main function"),
        "{notice}"
    );

    // A tag that names no device yet places a new device with that tag.
    let hit = editor.catalog.search("coil K7")[0].clone();
    editor.begin_place(&hit.symbol, hit.parent.as_deref());
    editor.click(&mut doc, page, p(120.0, 160.0), TOL);
    assert_eq!(tags(&doc), ["-K1", "-K7"]);
}

#[test]
fn scripts_cannot_give_a_device_a_second_main_function() {
    let (mut doc, page, editor) = setup();
    let coil = editor.catalog.get("iec/coils/relay").unwrap().clone();
    let options = PlaceOptions {
        parent: Some("-K1".parse().unwrap()),
        ..PlaceOptions::new()
    };
    let place = |doc: &mut Document, x: f64| {
        doc.transact("Place", |tx| {
            edit::place(
                tx,
                page,
                &coil,
                novo_core::Placement::at(p(x, 40.0)),
                &options,
            )
        })
    };
    let (first, _) = place(&mut doc, 40.0).unwrap();
    let k1 = doc.project().devices().next().unwrap().id;
    assert_eq!(edit::main_symbol(doc.project(), k1), Some(first));
    let depth = doc.undo_depth();
    assert_eq!(
        place(&mut doc, 80.0).unwrap_err(),
        novo_core::ModelError::AlreadyExists(first.into())
    );
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(doc.project().symbols().count(), 1);
}

/// Places the Gate 1 main circuit in one column: fuses, contactor,
/// overload and motor stacked 8 mm apart line up pin for pin.
fn main_circuit(doc: &mut Document, page: PageId, editor: &mut Editor, gap: f64) -> [Point; 4] {
    let origins = [
        p(60.0, 40.0),
        p(60.0, 56.0 + gap),
        p(60.0, 72.0 + 2.0 * gap),
        p(60.0, 88.0 + 3.0 * gap),
    ];
    for (symbol, at) in [
        "iec/protection/fuse_3p",
        "iec/contactors/main_3p",
        "iec/protection/overload_relay",
        "iec/motors/motor_3ph",
    ]
    .iter()
    .zip(origins)
    {
        editor.begin_place(symbol, None);
        assert_eq!(editor.click(doc, page, at, TOL), Clicked::Edited);
        // Facing pins are proposed; Enter takes each.
        while editor.accept_proposal(doc) {}
    }
    origins
}

#[test]
fn stacked_three_pole_devices_wire_themselves() {
    let (mut doc, page, mut editor) = setup();
    let [f, k, ol, m] = main_circuit(&mut doc, page, &mut editor, 16.0);
    let (f, k, ol, m) = (
        symbol_at(&doc, page, f),
        symbol_at(&doc, page, k),
        symbol_at(&doc, page, ol),
        symbol_at(&doc, page, m),
    );
    // Facing free pins on one line are proposed and accepted: 9 wires.
    assert_eq!(doc.project().wires().count(), 9);
    for (a, b) in [("2", "1"), ("4", "3"), ("6", "5")] {
        assert!(connected(&doc, pin(&doc, f, a), pin(&doc, k, b)));
        assert!(connected(&doc, pin(&doc, k, a), pin(&doc, ol, b)));
    }
    assert!(connected(&doc, pin(&doc, ol, "2"), pin(&doc, m, "U1")));
    assert!(connected(&doc, pin(&doc, ol, "6"), pin(&doc, m, "W1")));
    assert!(doc.project().wires().all(|w| w.route.is_empty()));
    assert_eq!(tags(&doc), ["-F1", "-F2", "-K1", "-M1"]);
}

#[test]
fn the_tip_of_an_interruption_arrow_picks_its_only_pin() {
    let (mut doc, page, mut editor) = setup();
    let jump = doc
        .transact("Place", |tx| {
            let jump = tx.place_symbol(
                page,
                "iec/connectivity/interruption",
                novo_core::Placement::at(p(100.0, 100.0)),
                vec![novo_core::Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption { name: "5".into() },
            )?;
            Ok(jump)
        })
        .unwrap()
        .0;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(100.0, 140.0), TOL);
    let other = symbol_at(&doc, page, p(100.0, 140.0));
    let other_pin = pin_pos(&doc, other, "13");
    let pick = |at: Point| novo_editor::geometry::target_at(doc.project(), page, at, TOL);
    // On the pin, halfway down the arrow and at its tip: the one pin.
    for y in [100.0, 103.5, 107.0] {
        assert!(
            matches!(pick(p(100.0, y)), Some(Target::Endpoint(e, at)) if e == Endpoint::pin(jump, 0) && at == p(100.0, 100.0)),
            "y = {y}"
        );
    }
    // Past the tip, or beside the arrow, nothing; another symbol's pin still wins.
    assert!(pick(p(100.0, 112.0)).is_none());
    assert!(pick(p(106.0, 103.0)).is_none());
    assert!(matches!(pick(other_pin), Some(Target::Endpoint(e, _)) if e == pin(&doc, other, "13")));
}

#[test]
fn a_contact_dropped_on_a_wire_is_inserted_in_series() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 20.0), TOL);
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    let top = symbol_at(&doc, page, p(40.0, 20.0));
    let coil = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, top, "14");
    click_pin(&mut editor, &mut doc, page, coil, "A1");
    assert_eq!(doc.project().wires().count(), 1);

    editor.auto_connect = true;
    let hit = editor.catalog.search("pbnc")[0].clone();
    editor.begin_place(&hit.symbol, None);
    editor.click(&mut doc, page, p(40.0, 64.0), TOL);
    let stop = symbol_at(&doc, page, p(40.0, 64.0));
    let s = doc.project().symbol(stop).unwrap();
    let (s_top, s_bottom) = (Endpoint::pin(stop, 0), Endpoint::pin(stop, 1));
    assert_eq!(s.pins.len(), 2);
    assert_eq!(doc.project().wires().count(), 2);
    assert!(connected(&doc, pin(&doc, top, "14"), s_top));
    assert!(connected(&doc, s_bottom, pin(&doc, coil, "A1")));
    assert!(!connected(
        &doc,
        pin(&doc, top, "14"),
        pin(&doc, coil, "A1")
    ));
}

#[test]
fn terminals_number_themselves_on_the_strip_in_use() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/terminals/terminal", None);
    for x in [40.0, 48.0, 56.0] {
        editor.click(&mut doc, page, p(x, 40.0), TOL);
    }
    editor.begin_place("iec/terminals/terminal_pe", None);
    editor.click(&mut doc, page, p(64.0, 40.0), TOL);
    let names: Vec<String> = doc
        .project()
        .terminals()
        .map(|t| doc.project().terminal_designation(t.id).unwrap())
        .collect();
    assert_eq!(names, ["-X1:1", "-X1:2", "-X1:3", "-X1:PE"]);
    assert_eq!(tags(&doc), ["-X1"]);
}

#[test]
fn status_bar_says_what_the_next_click_does() {
    let (mut doc, page, mut editor) = setup();
    // Quiet with nothing in hand.
    assert_eq!(editor.status(&doc, page), "");
    editor.begin_place("iec/coils/relay", None);
    assert!(editor.status(&doc, page).contains("as -K1"));
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    assert!(editor.status(&doc, page).contains("as -K2"));
    editor.begin_wire();
    assert!(editor.status(&doc, page).contains("start a wire"));
}

#[test]
fn scripts_can_place_without_auto_connect() {
    let (mut doc, page, editor) = setup();
    let symbol = editor.catalog.get("iec/contacts/no").unwrap().clone();
    let (id, _) = doc
        .transact("Script", |tx| {
            edit::place(
                tx,
                page,
                &symbol,
                novo_core::Placement::at(p(40.0, 40.0)),
                &PlaceOptions::default(),
            )
        })
        .unwrap();
    assert!(doc.project().symbol(id).is_some());
}

#[test]
fn a_row_drag_places_evenly_spaced_symbols_as_one_undo_step() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(p(200.0, 44.0), 8.0);
    let depth = doc.undo_depth();
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    assert_eq!(doc.undo_depth(), depth + 1);
    let mut xs: Vec<f64> = doc
        .project()
        .symbols()
        .map(|s| s.placement.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.len() >= 3, "{xs:?}");
    assert_eq!(xs[0], 40.0);
    let pitch = xs[1] - xs[0];
    assert!(pitch > 0.0 && xs.windows(2).all(|w| (w[1] - w[0] - pitch).abs() < 1e-9));
    assert!(*xs.last().unwrap() <= 200.0);
    // Contacts of one drag are one device (-K1), not one device each.
    assert_eq!(tags(&doc).len(), 1);
    doc.undo().unwrap();
    assert_eq!(doc.project().symbols().count(), 0);
    // The symbol is still on the pointer.
    assert!(matches!(editor.tool(), Tool::Place(_)));
}

#[test]
fn a_row_stops_before_another_device_and_a_short_drag_places_one() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(120.0, 40.0), TOL);
    editor.leave_tool();
    editor.begin_place("iec/contacts/no", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    editor.begin_row();
    editor.row_follow(p(300.0, 40.0), 8.0);
    editor.end_row(&mut doc, page);
    let mut xs: Vec<f64> = doc
        .project()
        .symbols()
        .map(|s| s.placement.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.iter().filter(|&&x| x >= 120.0).count() == 1, "{xs:?}");
    // A drag that never passes one pitch is the single symbol.
    let n = doc.project().symbols().count();
    editor.hover(&doc, page, p(40.0, 100.0), TOL);
    editor.begin_row();
    editor.row_follow(p(42.0, 100.0), 8.0);
    editor.end_row(&mut doc, page);
    assert_eq!(doc.project().symbols().count(), n + 1);
    // Esc cancels the drag and keeps the symbol in hand.
    editor.hover(&doc, page, p(40.0, 160.0), TOL);
    editor.begin_row();
    editor.row_follow(p(200.0, 160.0), 8.0);
    assert!(editor.cancel_step());
    assert!(matches!(editor.tool(), Tool::Place(_)));
    assert_eq!(doc.project().symbols().count(), n + 1);
}

#[test]
fn a_row_of_terminals_takes_the_pitch_of_the_strip_it_joins() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(56.0, 40.0), TOL);
    // The strip is 16 mm apart; a row dragged out after it matches.
    editor.hover(&doc, page, p(72.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(p(160.0, 40.0), 8.0);
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    let mut xs: Vec<f64> = doc
        .project()
        .symbols()
        .map(|s| s.placement.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert_eq!(xs.len(), 2 + 6, "{xs:?}");
    assert!(
        xs.windows(2).all(|w| (w[1] - w[0] - 16.0).abs() < 1e-9),
        "{xs:?}"
    );
    // One strip all along.
    assert_eq!(strip_tags(&doc), ["-X1"]);
}

fn strip_tags(doc: &Document) -> Vec<String> {
    let mut t: Vec<String> = doc
        .project()
        .devices()
        .filter(|d| d.kind == novo_core::DeviceKind::TerminalStrip)
        .map(|d| d.tag.to_string())
        .collect();
    t.sort_by(|a, b| novo_core::natural_cmp(a, b));
    t
}

#[test]
fn a_terminal_next_to_a_strip_joins_it_and_one_elsewhere_starts_the_next_strip() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    // Next to it, and directly left of it: both join -X1.
    editor.click(&mut doc, page, p(48.0, 40.0), TOL);
    editor.click(&mut doc, page, p(32.0, 40.0), TOL);
    assert_eq!(strip_tags(&doc), ["-X1"]);
    // Far away: a new strip with the next free number, not -X1 again.
    editor.click(&mut doc, page, p(140.0, 40.0), TOL);
    assert_eq!(strip_tags(&doc), ["-X1", "-X2"]);
    // Out of line with -X1 is not adjacent either.
    editor.click(&mut doc, page, p(40.0, 90.0), TOL);
    assert_eq!(strip_tags(&doc), ["-X1", "-X2", "-X3"]);
    // Next to the second strip joins that one.
    editor.click(&mut doc, page, p(148.0, 40.0), TOL);
    assert_eq!(strip_tags(&doc).len(), 3);
}

#[test]
fn dragging_a_one_pole_breaker_places_one_multi_pole_device() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/protection/mcb_1p", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    // 20 mm along: poles at 0, 8 and 16 mm, so a 3-pole breaker.
    editor.row_follow(p(60.0, 41.0), 8.0);
    let depth = doc.undo_depth();
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    assert_eq!(doc.undo_depth(), depth + 1);
    let symbols: Vec<_> = doc.project().symbols().collect();
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].symbol.0, "iec/protection/mcb_3p");
    assert_eq!(symbols[0].placement.origin, p(40.0, 40.0));
    // Past four poles it stops at four; backwards it grows to the left.
    editor.hover(&doc, page, p(200.0, 100.0), TOL);
    editor.begin_row();
    editor.row_follow(p(120.0, 100.0), 8.0);
    editor.end_row(&mut doc, page);
    let four = doc
        .project()
        .symbols()
        .find(|s| s.symbol.0 == "iec/protection/mcb_4p")
        .expect("a 4-pole breaker");
    assert_eq!(four.placement.origin, p(176.0, 100.0));
}

#[test]
fn placing_proposes_by_default_and_draws_nothing_on_its_own() {
    use novo_editor::tool::ConnectMode;
    let (mut doc, page, mut editor) = setup();
    assert_eq!(editor.connect_mode(), ConnectMode::Ask);
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(
        doc.project().wires().count(),
        0,
        "no wire without accepting"
    );
    assert!(
        !editor.proposals().is_empty(),
        "the facing pins are proposed"
    );
}

#[test]
fn a_device_is_not_placed_on_top_of_another_and_the_refusal_says_which() {
    let (mut doc, page, mut editor) = setup();
    let hit = &editor.catalog.search("con")[0];
    assert!(editor.begin_place(&hit.symbol.clone(), None));
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 100.0), TOL),
        Clicked::Edited
    );
    let before = doc.project().page_contents(page).symbols.len();
    // Four millimetres lower: the bodies overlap.
    assert_eq!(
        editor.click(&mut doc, page, p(100.0, 104.0), TOL),
        Clicked::Refused
    );
    assert_eq!(
        doc.project().page_contents(page).symbols.len(),
        before,
        "nothing placed"
    );
    assert_eq!(
        doc.project().devices().count(),
        1,
        "no device was made either"
    );
    let notice = editor.notice().unwrap_or_default().to_owned();
    assert!(notice.contains("would lie on"), "{notice}");
    // Well clear of it, it is placed.
    assert_eq!(
        editor.click(&mut doc, page, p(160.0, 100.0), TOL),
        Clicked::Edited
    );
}

/// The lesson page: L1 above, N below, and a breaker dropped under L1 whose
/// output is wired straight on to N (facing pins, drawn with the drop).
fn lesson_line() -> (Document, PageId, Editor, novo_core::SymbolId) {
    use novo_core::{Pin, Placement, Rotation};
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(novo_editor::tool::ConnectMode::Draw);
    doc.transact("Feeds", |tx| {
        let l1 = tx.add_potential("L1", PotentialKind::Line)?;
        let n = tx.add_potential("N", PotentialKind::Neutral)?;
        let mut bottom = Placement::at(p(80.0, 140.0));
        bottom.rotation = Rotation::R180;
        for (pl, pot) in [(Placement::at(p(80.0, 20.0)), l1), (bottom, n)] {
            tx.place_symbol(
                page,
                potential::FEED_SYMBOL,
                pl,
                vec![Pin::new("1", 0.0, 8.0)],
                SymbolRole::PotentialFeed { potential: pot },
            )?;
        }
        Ok(())
    })
    .unwrap();
    editor.begin_place("iec/protection/mcb_1p", None);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    editor.leave_tool();
    let f1 = symbol_at(&doc, page, p(80.0, 40.0));
    // The facing wire from the breaker's output on to N.
    let n = doc
        .project()
        .page_contents(page)
        .symbols
        .into_iter()
        .find(|&s| doc.project().symbol(s).unwrap().placement.origin == p(80.0, 140.0))
        .unwrap();
    doc.transact("Wire", |tx| {
        tx.connect(Endpoint::pin(f1, 1), Endpoint::pin(n, 0))?;
        Ok(())
    })
    .unwrap();
    (doc, page, editor, f1)
}

#[test]
fn a_part_dropped_with_one_pin_on_a_wire_end_and_one_inside_interrupts_the_wire() {
    // Straight under the breaker: the button's top pin lands on the breaker's
    // output, its bottom pin inside the wire running on to N. The wire must
    // not keep running past the button.
    for y in [56.0, 60.0, 72.0] {
        let (mut doc, page, mut editor, f1) = lesson_line();
        editor.begin_place("iec/operators/pushbutton_no", None);
        editor.click(&mut doc, page, p(80.0, y), TOL);
        editor.leave_tool();
        let s1 = symbol_at(&doc, page, p(80.0, y));
        let (top, bottom) = (Endpoint::pin(s1, 0), Endpoint::pin(s1, 1));
        let f1_out = Endpoint::pin(f1, 1);
        assert!(connected(&doc, f1_out, top), "y = {y}: breaker to button");
        assert!(
            !connected(&doc, f1_out, bottom),
            "y = {y}: a wire runs past the button and shorts it"
        );
        assert!(
            doc.project()
                .wires()
                .all(|w| w.from != w.to && !(w.from == top && w.to == bottom)),
            "y = {y}"
        );
        assert_eq!(doc.project().wires_at(bottom).count(), 1, "y = {y}");
    }
}

#[test]
fn a_dragged_row_of_feeds_shows_the_names_the_drop_gives() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/connectivity/potential_feed", None);
    editor.hover(&doc, page, p(40.0, 40.0), TOL);
    assert!(editor.begin_row());
    editor.row_follow(p(56.0, 40.0), 8.0);
    let ghost: Vec<String> = editor
        .preview(&doc, page)
        .names
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    assert_eq!(
        doc.project().symbols().count(),
        0,
        "looking changes nothing"
    );
    assert_eq!(editor.end_row(&mut doc, page), Clicked::Edited);
    let mut dropped: Vec<(f64, String)> = doc
        .project()
        .symbols()
        .filter_map(|s| match s.role {
            novo_core::SymbolRole::PotentialFeed { potential } => Some((
                s.placement.origin.x,
                doc.project().potential(potential).unwrap().name.clone(),
            )),
            _ => None,
        })
        .collect();
    dropped.sort_by(|a, b| a.0.total_cmp(&b.0));
    let dropped: Vec<String> = dropped.into_iter().map(|(_, n)| n).collect();
    assert!(ghost.len() >= 2, "{ghost:?}");
    assert_eq!(ghost, dropped);
}
