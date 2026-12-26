//! Potentials: feeds, PE, overrides and the menus that set them.

use crate::editing::common::*;

#[test]
fn escape_mid_wire_drops_only_the_unfinished_wire() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/contacts/no", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.click(&mut doc, page, p(80.0, 40.0), TOL);
    let a = symbol_at(&doc, page, p(40.0, 40.0));
    let b = symbol_at(&doc, page, p(80.0, 40.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "14");
    click_pin(&mut editor, &mut doc, page, b, "14");
    click_pin(&mut editor, &mut doc, page, a, "13");
    let depth = doc.undo_depth();
    // First rung: the wire in progress; second: the tool; then nothing.
    assert!(editor.cancel_step());
    assert!(matches!(editor.tool(), Tool::Wire(w) if w.start.is_none()));
    assert!(!editor.cancel_step());
    assert!(editor.leave_tool());
    assert!(!editor.leave_tool());
    assert_eq!(doc.undo_depth(), depth);
    assert_eq!(doc.project().wires().count(), 1);
    // Repeat-last-tool brings the wire tool back.
    assert!(editor.key(&mut doc, EditorKey::Repeat, &[]));
    assert!(matches!(editor.tool(), Tool::Wire(_)));
}

/// Three horizontal wires from a three-pole source to a three-pole load.
fn three_wires(doc: &mut Document, page: PageId, editor: &mut Editor) -> Vec<novo_core::WireId> {
    editor.auto_connect = false;
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(doc, page, p(40.0, 120.0), TOL);
    let f = symbol_at(doc, page, p(40.0, 40.0));
    let k = symbol_at(doc, page, p(40.0, 120.0));
    editor.begin_wire();
    for (a, b) in [("2", "1"), ("4", "3"), ("6", "5")] {
        editor.click(doc, page, pin_pos(doc, f, a), TOL);
        editor.click(doc, page, pin_pos(doc, k, b), TOL);
    }
    editor.leave_tool();
    doc.project().wires().map(|w| w.id).collect()
}

#[test]
fn three_wires_suggest_three_phase_and_get_l1_l2_l3_in_page_order() {
    let (mut doc, page, mut editor) = setup();
    let mut wires = three_wires(&mut doc, page, &mut editor);
    wires.reverse(); // selection order must not matter
    let selection: Vec<AnyId> = wires.iter().map(|&w| AnyId::Wire(w)).collect();
    let menu = editor.potential_menu(&doc, &selection);
    assert_eq!(menu.carried, None);
    assert_eq!(
        menu.declare[0].label,
        "Declare source: 3~ 400 V (L1, L2, L3)"
    );
    let depth = doc.undo_depth();
    assert!(editor.assign_potentials(&mut doc, &menu.wires, &menu.declare[0]));
    assert_eq!(doc.undo_depth(), depth + 1);

    let f = symbol_at(&doc, page, p(40.0, 40.0));
    let netlist = doc.project().netlist();
    let name = |e: Endpoint| {
        let pot = netlist.potential_of(e).expect("a potential");
        doc.project().potential(pot).unwrap().name.clone()
    };
    assert_eq!(name(pin(&doc, f, "2")), "L1");
    assert_eq!(name(pin(&doc, f, "4")), "L2");
    assert_eq!(name(pin(&doc, f, "6")), "L3");
    let l1 = doc.project().potentials().find(|p| p.name == "L1").unwrap();
    assert_eq!(l1.kind, PotentialKind::Line);
    assert_eq!(l1.voltage, Some(400.0));
    // Still three nets, each still one wire end to end electrically.
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    assert!(connected(&doc, pin(&doc, f, "2"), pin(&doc, k, "1")));
    assert!(
        doc.project()
            .netlist()
            .potential_conflicts()
            .next()
            .is_none()
    );
}

#[test]
fn changing_a_wires_potential_changes_its_whole_net() {
    let (mut doc, page, mut editor) = setup();
    let wires = three_wires(&mut doc, page, &mut editor);
    let ordered = potential::page_order(doc.project(), &wires);
    let menu = editor.potential_menu(
        &doc,
        &ordered.iter().map(|&w| AnyId::Wire(w)).collect::<Vec<_>>(),
    );
    editor.assign_potentials(&mut doc, &ordered, &menu.declare[0]);

    // Now take the first phase's wire (whichever piece of it) and make it N.
    let f = symbol_at(&doc, page, p(40.0, 40.0));
    let first = doc.project().wires_at(pin(&doc, f, "2")).next().unwrap();
    // Its source sits on this wire, so the menu shows what it carries and
    // offers to change the source.
    let single = editor.potential_menu(&doc, &[AnyId::Wire(first)]);
    assert_eq!(single.carried.as_deref(), Some("Carries L1"));
    assert!(single.declare[0].label.starts_with("Change source: "));
    let n = single
        .declare
        .iter()
        .find(|s| s.specs[0].name == "N")
        .unwrap()
        .clone();
    assert!(editor.assign_potentials(&mut doc, &[first], &n));
    let netlist = doc.project().netlist();
    let k = symbol_at(&doc, page, p(40.0, 120.0));
    let pot = netlist.potential_of(pin(&doc, k, "1")).unwrap();
    assert_eq!(doc.project().potential(pot).unwrap().name, "N");
    // The old L1 feed was replaced, not stacked: no conflict.
    assert!(netlist.potential_conflicts().next().is_none());
}

#[test]
fn a_wire_to_a_pe_terminal_is_pe_by_rule_without_a_choice() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal_pe", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(60.0, 100.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let m = symbol_at(&doc, page, p(60.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, x, "2");
    click_pin(&mut editor, &mut doc, page, m, "PE");
    let wire = doc.project().wires().next().unwrap().id;
    let designation = doc
        .project()
        .pin_designation(pin(&doc, x, "2").as_pin().unwrap())
        .unwrap();
    assert_eq!(designation, "-X1:PE");
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert_eq!(menu.carried.as_deref(), Some("Carries PE (by name)"));
    assert!(menu.declare.is_empty());
    // With the rule switched off it is an ordinary unassigned wire.
    editor.supply_names = false;
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert_eq!(menu.carried, None);
    assert_eq!(menu.declare[0].label, "Declare source: PE");
}

#[test]
fn escape_or_clicking_elsewhere_leaves_proposals_unaccepted() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    assert_eq!(editor.proposals().len(), 3);
    // Escape's first rung drops the proposals and keeps the tool.
    assert!(editor.cancel_step());
    assert!(editor.proposals().is_empty());
    assert!(editor.tool_active());
    editor.click(&mut doc, page, p(40.0, 200.0), TOL);
    assert!(!editor.proposals().is_empty());
    editor.leave_tool();
    editor.click(&mut doc, page, p(150.0, 150.0), TOL);
    assert!(editor.proposals().is_empty());
    assert_eq!(doc.project().wires().count(), 0);
}

#[test]
fn set_potential_on_selected_feeds_is_one_undo_step() {
    use novo_core::{Pin, Placement};
    let (mut doc, page, _) = setup();
    let (feeds, _) = doc
        .transact("Feeds", |tx| {
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let mut ids = Vec::new();
            for (i, pot) in [l1, l2].into_iter().enumerate() {
                ids.push(tx.place_symbol(
                    page,
                    potential::FEED_SYMBOL,
                    Placement::at(p(10.0 * i as f64, 0.0)),
                    vec![Pin::new("1", 0.0, 8.0)],
                    SymbolRole::PotentialFeed { potential: pot },
                )?);
            }
            Ok(ids)
        })
        .unwrap();
    let spec = potential::PotentialSpec::new("N", PotentialKind::Neutral, Some(0.0));
    let (changed, _) = doc
        .transact("Set potential", |tx| {
            potential::set_feed_potential(
                tx,
                &feeds,
                &spec,
                &potential::FeedSymbols {
                    line: potential::FEED_SYMBOL.into(),
                    earth: potential::FEED_PE_SYMBOL.into(),
                },
            )
        })
        .unwrap();
    assert_eq!(changed, feeds);
    for f in &feeds {
        let SymbolRole::PotentialFeed { potential } = doc.project().symbol(*f).unwrap().role else {
            panic!("still a feed")
        };
        assert_eq!(doc.project().potential(potential).unwrap().name, "N");
    }
    doc.undo().unwrap();
    let SymbolRole::PotentialFeed { potential } = doc.project().symbol(feeds[0]).unwrap().role
    else {
        panic!()
    };
    assert_eq!(doc.project().potential(potential).unwrap().name, "L1");
}

#[test]
fn the_feed_menu_sets_every_selected_feed_in_one_step() {
    use novo_core::{AnyId, Pin, Placement};
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    let (feeds, _) = doc
        .transact("Feeds", |tx| {
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let mut ids = Vec::new();
            for (i, pot) in [l1, l2].into_iter().enumerate() {
                ids.push(tx.place_symbol(
                    page,
                    potential::FEED_SYMBOL,
                    Placement::at(p(10.0 * i as f64, 0.0)),
                    vec![Pin::new("1", 0.0, 8.0)],
                    SymbolRole::PotentialFeed { potential: pot },
                )?);
            }
            Ok(ids)
        })
        .unwrap();
    let selection: Vec<AnyId> = feeds.iter().map(|&f| AnyId::Symbol(f)).collect();
    let menu = potential_menu::feed_menu(doc.project(), &selection).unwrap();
    assert_eq!(menu.current, None, "L1 and L2 differ");
    let names: Vec<_> = menu.chips.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["L1", "L2", "L3", "N", "PE", "+24 V", "0 V"]);
    let depth = doc.undo_depth();
    let pe = menu.chips[4].clone();
    assert!(editor.set_feed_potential(&mut doc, &menu.feeds, &pe));
    assert_eq!(doc.undo_depth(), depth + 1);
    let menu = potential_menu::feed_menu(doc.project(), &selection).unwrap();
    assert_eq!(menu.current.as_deref(), Some("PE"));
    // Not a feed: no menu.
    assert!(potential_menu::feed_menu(doc.project(), &[]).is_none());
}

#[test]
fn the_pe_menu_shows_the_state_and_the_override() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let sel = [AnyId::Symbol(x)];
    let menu = potential_menu::pe_menu(doc.project(), &sel).unwrap();
    assert!(!menu.all_pe && !menu.overridden);
    let terminals = menu.terminals.clone();
    doc.transact("pe", |tx| novo_terminals::toggle_pe(tx, &terminals))
        .unwrap();
    let menu = potential_menu::pe_menu(doc.project(), &sel).unwrap();
    assert!(menu.all_pe && menu.overridden);
}

#[test]
fn a_wire_override_is_one_step_and_removable() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(60.0, 100.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let m = symbol_at(&doc, page, p(60.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, x, "2");
    click_pin(&mut editor, &mut doc, page, m, "U1");
    let wire = doc.project().wires().next().unwrap().id;
    let sel = [AnyId::Wire(wire)];
    let menu = potential_menu::wire_override_menu(doc.project(), &sel).unwrap();
    assert!(!menu.overridden);
    let depth = doc.undo_depth();
    assert!(editor.override_wire_potential(&mut doc, &menu.wires, Some(&menu.chips[1])));
    assert_eq!(doc.undo_depth(), depth + 1);
    let menu = potential_menu::wire_override_menu(doc.project(), &sel).unwrap();
    assert!(menu.overridden);
    assert!(editor.override_wire_potential(&mut doc, &menu.wires, None));
    assert!(
        !potential_menu::wire_override_menu(doc.project(), &sel)
            .unwrap()
            .overridden
    );
}

#[test]
fn show_where_it_goes_finds_the_wires_and_terminals_on_the_potential() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/terminals/terminal", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(60.0, 100.0), TOL);
    let x = symbol_at(&doc, page, p(40.0, 40.0));
    let m = symbol_at(&doc, page, p(60.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, x, "2");
    click_pin(&mut editor, &mut doc, page, m, "U1");
    let wire = doc.project().wires().next().unwrap().id;
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert!(editor.assign_potentials(&mut doc, &menu.wires, &menu.declare[0]));
    let feed = doc
        .project()
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
        .expect("a feed was placed")
        .id;
    let found = potential_menu::where_it_goes(doc.project(), page, feed);
    assert!(found.contains(&AnyId::Symbol(x)), "the terminal on the net");
    assert!(
        found.iter().any(|id| matches!(id, AnyId::Wire(_))),
        "the wire on the net"
    );
    assert!(
        !found.contains(&AnyId::Symbol(m)),
        "a motor is not a terminal"
    );
}

#[test]
fn new_potential_feeds_count_up_from_l1_on_the_page() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let mut names = Vec::new();
    for i in 0..4 {
        let (id, _) = doc
            .transact("feed", |tx| {
                edit::place(
                    tx,
                    page,
                    &sym,
                    novo_core::Placement::at(p(40.0 * i as f64, 0.0)),
                    &PlaceOptions::new(),
                )
            })
            .unwrap();
        let SymbolRole::PotentialFeed { potential } = doc.project().symbol(id).unwrap().role else {
            panic!("a feed")
        };
        names.push(doc.project().potential(potential).unwrap().name.clone());
    }
    assert_eq!(names, ["L1", "L2", "L3", "L4"]);
    // An explicit potential is kept as given.
    let l2 = doc
        .project()
        .potentials()
        .find(|p| p.name == "L2")
        .unwrap()
        .id;
    let (id, _) = doc
        .transact("feed", |tx| {
            let options = PlaceOptions {
                potential: Some(l2),
                ..PlaceOptions::new()
            };
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement::at(p(400.0, 0.0)),
                &options,
            )
        })
        .unwrap();
    assert!(matches!(
        doc.project().symbol(id).unwrap().role,
        SymbolRole::PotentialFeed { potential } if potential == l2
    ));
}

#[test]
fn a_placed_earth_feed_is_pe_not_the_next_line() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let place = |doc: &mut Document, key: &str, x: f64| {
        let sym = lib.get(key).unwrap().clone();
        doc.transact("feed", |tx| {
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement::at(p(x, 0.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap()
        .0
    };
    place(&mut doc, potential::FEED_SYMBOL, 0.0);
    let earth = place(&mut doc, potential::FEED_PE_SYMBOL, 40.0);
    let SymbolRole::PotentialFeed { potential } = doc.project().symbol(earth).unwrap().role else {
        panic!("a feed")
    };
    let pot = doc.project().potential(potential).unwrap();
    assert_eq!(pot.name, "PE");
    assert_eq!(pot.kind, PotentialKind::ProtectiveEarth);
    // The next line feed is still L2.
    assert_eq!(edit::next_feed_name(doc.project(), page), "L2");
}

#[test]
fn changing_the_source_of_a_short_wire_keeps_the_wire_and_its_feed() {
    let (mut doc, page, mut editor) = setup();
    editor.auto_connect = false;
    editor.begin_place("iec/protection/fuse_3p", None);
    editor.click(&mut doc, page, p(40.0, 80.0), TOL);
    let f = symbol_at(&doc, page, p(40.0, 80.0));
    // A feed standing right under the fuse, turned half way round, with a
    // short wire from its pin to the fuse pin.
    let lib = novo_symbols::Library::builtin().unwrap();
    let sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let (feed, _) = doc
        .transact("feed", |tx| {
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement::at(p(40.0, 56.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap();
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(feed)]));
    assert!(editor.rotate_selection(&mut doc, &[AnyId::Symbol(feed)]));
    let feed_pin = pin(&doc, feed, "1");
    let (a, b) = (
        doc.project().endpoint_position(feed_pin).unwrap(),
        pin_pos(&doc, f, "1"),
    );
    editor.begin_wire();
    editor.click(&mut doc, page, a, TOL);
    editor.click(&mut doc, page, b, TOL);
    editor.leave_tool();
    let wire = doc.project().wires().next().expect("the short wire").id;
    let menu = editor.potential_menu(&doc, &[AnyId::Wire(wire)]);
    assert!(menu.declare[0].label.starts_with("Change source: "));
    let n = menu
        .declare
        .iter()
        .find(|s| s.specs[0].name == "N")
        .unwrap()
        .clone();
    let wires_before = doc.project().wires().count();
    let symbols_before = doc.project().page_contents(page).symbols.len();
    editor.assign_potentials(&mut doc, &[wire], &n);
    assert_eq!(doc.project().wires().count(), wires_before, "wire kept");
    assert_eq!(
        doc.project().page_contents(page).symbols.len(),
        symbols_before,
        "feed kept"
    );
    assert!(connected(&doc, pin(&doc, feed, "1"), pin(&doc, f, "1")));
    let netlist = doc.project().netlist();
    let pot = netlist.potential_of(pin(&doc, f, "1")).unwrap();
    assert_eq!(doc.project().potential(pot).unwrap().name, "N");
    assert!(netlist.potential_conflicts().next().is_none());
}

#[test]
fn a_feed_dropped_on_a_coils_low_side_is_neutral_and_the_high_side_is_l1() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let coil_sym = lib.get("iec/coils/relay").unwrap().clone();
    let feed_sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let (coil, _) = doc
        .transact("coil", |tx| {
            edit::place(
                tx,
                page,
                &coil_sym,
                novo_core::Placement::at(p(40.0, 60.0)),
                &PlaceOptions::new(),
            )
        })
        .unwrap();
    let feed_at = |doc: &mut Document, pin_name: &str, rotation| {
        let at = pin_pos(doc, coil, pin_name);
        let sym = feed_sym.clone();
        doc.transact("feed", |tx| {
            edit::place(
                tx,
                page,
                &sym,
                novo_core::Placement {
                    origin: p(at.x, at.y + if rotation { 8.0 } else { -8.0 }),
                    rotation: if rotation {
                        novo_core::Rotation::R180
                    } else {
                        novo_core::Rotation::R0
                    },
                    mirrored: false,
                },
                &PlaceOptions::new(),
            )
        })
        .unwrap()
        .0
    };
    let high = feed_at(&mut doc, "A1", false);
    let low = feed_at(&mut doc, "A2", true);
    let name = |doc: &Document, feed| {
        let SymbolRole::PotentialFeed { potential } = doc.project().symbol(feed).unwrap().role
        else {
            panic!("a feed")
        };
        doc.project().potential(potential).unwrap().name.clone()
    };
    assert!(connected(&doc, pin(&doc, high, "1"), pin(&doc, coil, "A1")));
    assert!(connected(&doc, pin(&doc, low, "1"), pin(&doc, coil, "A2")));
    assert_eq!(name(&doc, high), "L1");
    assert_eq!(name(&doc, low), "N");
}

/// L8-08: a feed dropped on the lower pin of a coil hangs below it, its arrow clear of the coil.
#[test]
fn a_feed_dropped_on_a_lower_pin_is_turned_to_hang_below_it() {
    let (mut doc, page, _) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let coil_sym = lib.get("iec/coils/relay").unwrap().clone();
    let feed_sym = lib.get(potential::FEED_SYMBOL).unwrap().clone();
    let (coil, _) = doc
        .transact("coil", |tx| {
            let at = novo_core::Placement::at(p(40.0, 60.0));
            edit::place(tx, page, &coil_sym, at, &PlaceOptions::new())
        })
        .unwrap();
    for (pin_name, turned) in [
        ("A1", novo_core::Rotation::R0),
        ("A2", novo_core::Rotation::R180),
    ] {
        let at = pin_pos(&doc, coil, pin_name);
        // Dropped on the pin itself, and drawn with its own pin on it (8 mm above).
        for drop in [at, p(at.x, at.y - 8.0)] {
            let drop = novo_core::Placement::at(drop);
            let placement = edit::feed_onto_pin(doc.project(), page, &feed_sym, drop);
            assert_eq!(placement.rotation, turned, "{pin_name} from {drop:?}");
            let own = placement.apply(p(0.0, 8.0));
            assert!(
                own.approx_eq(at, 1e-3),
                "{pin_name}: {own:?} is not on {at:?}"
            );
        }
    }
}

/// The picker's one-ended "Terminal" clicked into the middle of a vertical wire is the
/// feed-through one (PW-A-034); at the end of a wire it stays one-ended.
#[test]
fn a_one_ended_terminal_in_a_through_wire_is_feed_through() {
    let (mut doc, page, mut editor) = setup();
    doc.transact("wire", |tx| {
        tx.insert(|id| novo_core::Wire {
            id,
            from: Endpoint::free(p(80.0, 40.0)),
            to: Endpoint::free(p(80.0, 120.0)),
            route: vec![],
            hand_drawn: false,
            number: None,
            potential: None,
            cross_section_mm2: None,
            color: None,
            page,
            properties: Default::default(),
        })
    })
    .unwrap();
    for at in [p(80.0, 72.0), p(80.0, 120.0)] {
        editor.begin_place("iec/terminals/terminal_end", None);
        editor.click(&mut doc, page, at, TOL);
        editor.leave_tool();
    }
    let ids = |at| {
        let s = doc.project().symbol(symbol_at(&doc, page, at)).unwrap();
        s.symbol.0.clone()
    };
    assert_eq!(ids(p(80.0, 72.0)), "iec/terminals/terminal");
    let through = symbol_at(&doc, page, p(80.0, 72.0));
    assert_eq!(doc.project().wires_at(Endpoint::pin(through, 0)).count(), 1);
    assert_eq!(doc.project().wires_at(Endpoint::pin(through, 1)).count(), 1);
    assert_eq!(doc.project().page_contents(page).wires.len(), 2);
    assert_eq!(ids(p(80.0, 120.0)), "iec/terminals/terminal_end");
}

/// A feed clicked on a wire (or just beside it) lands its pin on that wire and taps it
/// (PW-A-036: it hung 8 mm past the wire, looking connected).
#[test]
fn a_feed_clicked_on_a_wire_taps_it() {
    for off in [0.0, 4.0, -4.0] {
        let (mut doc, page, mut editor) = setup();
        doc.transact("wire", |tx| {
            tx.insert(|id| novo_core::Wire {
                id,
                from: Endpoint::free(p(40.0, 100.0)),
                to: Endpoint::free(p(120.0, 100.0)),
                route: vec![],
                hand_drawn: false,
                number: None,
                potential: None,
                cross_section_mm2: None,
                color: None,
                page,
                properties: Default::default(),
            })
        })
        .unwrap();
        editor.begin_place("iec/connectivity/potential_feed", None);
        editor.click(&mut doc, page, p(80.0, 100.0 + off), TOL);
        editor.leave_tool();
        let project = doc.project();
        let feed = project
            .symbols()
            .find(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
            .unwrap();
        assert!(
            feed.pin_position(0)
                .unwrap()
                .approx_eq(p(80.0, 100.0), 1e-3),
            "{off}"
        );
        assert_eq!(
            project.wires_at(Endpoint::pin(feed.id, 0)).count(),
            2,
            "{off}"
        );
    }
}

/// PW-A-036: a feed clicked on a wire ends with its pin on that wire and joins it.
#[test]
fn a_feed_dropped_on_a_wire_is_connected_to_it() {
    let (mut doc, page, mut editor) = setup();
    let lib = novo_symbols::Library::builtin().unwrap();
    let coil_sym = lib.get("iec/coils/relay").unwrap().clone();
    for at in [p(40.0, 100.0), p(120.0, 100.0)] {
        doc.transact("coil", |tx| {
            let at = novo_core::Placement::at(at);
            edit::place(tx, page, &coil_sym, at, &PlaceOptions::new())
        })
        .unwrap();
    }
    let a = symbol_at(&doc, page, p(40.0, 100.0));
    let b = symbol_at(&doc, page, p(120.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, a, "A2");
    click_pin(&mut editor, &mut doc, page, b, "A2");
    editor.leave_tool();
    let wire = doc.project().wires().next().unwrap().clone();
    let pin = wire.route[0];
    let drop = p(80.0, wire.route.iter().map(|q| q.y).fold(pin.y, f64::max));
    editor.begin_place(potential::FEED_SYMBOL, None);
    editor.click(&mut doc, page, drop, TOL);
    editor.leave_tool();
    let feed = doc
        .project()
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
        .unwrap();
    let own = feed.pin_position(0).unwrap();
    assert!(own.approx_eq(drop, 1e-3), "{own:?} is not on {drop:?}");
    let netlist = doc.project().netlist();
    assert_eq!(
        netlist.net_of(Endpoint::pin(feed.id, 0)),
        netlist.net_of(Endpoint::pin(a, 1)),
    );
}

/// The release probe: breaker, motor, then the contactor's power contacts
/// dropped on the three feed wires. Each wire is split by the contacts, so
/// L1, L2 and L3 run breaker pin to contact pin to motor pin.
#[test]
fn power_contacts_dropped_on_the_feed_land_on_all_three_wires() {
    let (mut doc, page, mut editor) = setup();
    for (id, at) in [
        ("iec/protection/mcb_3p", p(100.0, 40.0)),
        ("iec/motors/motor_3ph", p(100.0, 200.0)),
    ] {
        editor.begin_place(id, None);
        editor.click(&mut doc, page, at, TOL);
        editor.leave_tool();
    }
    let breaker = symbol_at(&doc, page, p(100.0, 40.0));
    let motor = symbol_at(&doc, page, p(100.0, 200.0));
    for (a, b) in [("2", "U1"), ("4", "V1"), ("6", "W1")] {
        editor.begin_wire();
        click_pin(&mut editor, &mut doc, page, breaker, a);
        click_pin(&mut editor, &mut doc, page, motor, b);
        editor.leave_tool();
    }
    editor.auto_connect = true;
    editor.begin_place("iec/contactors/main_3p", None);
    editor.click(&mut doc, page, p(100.0, 100.0), TOL);
    editor.leave_tool();
    let contacts = symbol_at(&doc, page, p(100.0, 100.0));
    for (feed, top, bottom, load) in [
        ("2", "1", "2", "U1"),
        ("4", "3", "4", "V1"),
        ("6", "5", "6", "W1"),
    ] {
        let net = |a: Endpoint, b: Endpoint| connected(&doc, a, b);
        assert!(
            net(pin(&doc, breaker, feed), pin(&doc, contacts, top)),
            "{feed}"
        );
        assert!(
            net(pin(&doc, contacts, bottom), pin(&doc, motor, load)),
            "{load}"
        );
        assert!(
            !net(pin(&doc, breaker, feed), pin(&doc, motor, load)),
            "{feed} bypasses the contacts"
        );
    }
}

#[test]
fn a_feed_dropped_with_its_pin_on_a_breakers_output_pin_is_connected_in_either_mode() {
    for mode in [
        novo_editor::tool::ConnectMode::Draw,
        novo_editor::tool::ConnectMode::Ask,
    ] {
        feed_on_a_pin(mode);
    }
}

fn feed_on_a_pin(mode: novo_editor::tool::ConnectMode) {
    for gap in [0.0, 5.0] {
        feed_below_a_pin(mode, gap);
    }
}

/// A potential feed turned to face up and dropped below a fuse's output pin,
/// `gap` mm from it (0: the pins touch).
fn feed_below_a_pin(mode: novo_editor::tool::ConnectMode, gap: f64) {
    let (mut doc, page, mut editor) = setup();
    editor.set_connect_mode(mode);
    editor.begin_place("iec/protection/fuse", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    let fuse = symbol_at(&doc, page, p(40.0, 40.0));
    let at = pin_pos(&doc, fuse, "2");
    editor.begin_place(potential::FEED_SYMBOL, None);
    editor.key(&mut doc, EditorKey::Rotate, &[]);
    editor.key(&mut doc, EditorKey::Rotate, &[]);
    let hover = p(at.x, at.y + 30.0);
    editor.hover(&doc, page, hover, TOL);
    let ghost = editor.preview(&doc, page).symbols[0].clone();
    let offset = at - ghost.pin_position(0).unwrap();
    let origin = p(hover.x + offset.x, hover.y + gap + offset.y);
    editor.hover(&doc, page, origin, TOL);
    editor.click(&mut doc, page, origin, TOL);
    let feed = doc
        .project()
        .page_contents(page)
        .symbols
        .into_iter()
        .find(|&s| s != fuse)
        .expect("the feed");
    if mode == novo_editor::tool::ConnectMode::Ask && gap > 0.0 {
        // Proposed, and Enter takes it.
        assert_eq!(editor.proposals().len(), 1, "gap {gap}");
        editor.accept_proposal(&mut doc);
    }
    editor.leave_tool();
    assert!(
        connected(&doc, pin(&doc, fuse, "2"), Endpoint::pin(feed, 0)),
        "{mode:?} gap {gap}: the feed's pin faces the fuse's output pin and is joined to it"
    );
}

#[test]
fn an_earth_placed_with_the_tool_and_wired_by_clicks_gives_the_net_pe() {
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/coils/relay", None);
    editor.click(&mut doc, page, p(40.0, 40.0), TOL);
    editor.leave_tool();
    editor.begin_place("iec/earth/earth", None);
    editor.click(&mut doc, page, p(40.0, 120.0), TOL);
    editor.leave_tool();
    let coil = symbol_at(&doc, page, p(40.0, 40.0));
    let earth = symbol_at(&doc, page, p(40.0, 120.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, earth, "1");
    click_pin(&mut editor, &mut doc, page, coil, "A2");
    editor.leave_tool();
    let net = doc.project().netlist();
    let potential = net
        .potential_of(pin(&doc, coil, "A2"))
        .expect("a potential");
    assert_eq!(doc.project().potential(potential).unwrap().name, "PE");
}

#[test]
fn a_feed_dropped_on_a_breaker_pin_carries_its_potential_through_the_breaker() {
    use novo_editor::potential_menu;
    let (mut doc, page, mut editor) = setup();
    editor.begin_place("iec/protection/mcb_3p", None);
    editor.click(&mut doc, page, p(80.0, 52.0), TOL);
    editor.begin_place("iec/motors/motor_3ph", None);
    editor.click(&mut doc, page, p(80.0, 100.0), TOL);
    let q = symbol_at(&doc, page, p(80.0, 52.0));
    let m = symbol_at(&doc, page, p(80.0, 100.0));
    editor.begin_wire();
    click_pin(&mut editor, &mut doc, page, q, "2");
    click_pin(&mut editor, &mut doc, page, m, "U1");
    // The feed's pin lands exactly on pin 1 of the breaker.
    editor.begin_place("iec/connectivity/potential_feed", None);
    editor.click(&mut doc, page, p(80.0, 52.0), TOL);
    let feed = doc
        .project()
        .symbols()
        .find(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
        .expect("a feed was placed")
        .id;
    let found = potential_menu::where_it_goes(doc.project(), page, feed);
    assert!(
        found.iter().any(|id| matches!(id, AnyId::Wire(_))),
        "the wire below the breaker is on the feed's potential: {found:?}"
    );
}
