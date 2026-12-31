use novo_core::{
    Document, Endpoint, Pin, Placement, Point, PotentialKind, SymbolId, SymbolRole, Tx, WireId,
};
use novo_sim::{Live, PoleState, solve};

fn symbol(tx: &mut Tx<'_>, page: novo_core::PageId, y: f64, role: SymbolRole) -> SymbolId {
    tx.place_symbol(
        page,
        "test/block",
        Placement::at(Point::new(0.0, y)),
        vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
        role,
    )
    .unwrap()
}

/// Feed L1 -> contact -> load net. Returns (contact, wire to the load).
fn circuit(doc: &mut Document) -> (SymbolId, WireId, novo_core::PotentialId) {
    let (out, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let contact = symbol(tx, page, 40.0, SymbolRole::Unassigned);
            tx.update::<novo_core::SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
            let load = symbol(tx, page, 80.0, SymbolRole::Unassigned);
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(contact, 0))?;
            let to_load = tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(load, 0))?;
            Ok((contact, to_load, l1))
        })
        .unwrap();
    out
}

#[test]
fn a_potential_follows_the_contact_state() {
    let mut doc = Document::default();
    let (contact, to_load, l1) = circuit(&mut doc);
    let netlist = doc.project().netlist();
    let wire = doc.project().wire(to_load).unwrap();
    let net = netlist.net_of_wire(wire).unwrap();

    let open = solve(doc.project(), &netlist, &PoleState::all_open());
    assert_eq!(open.net(net), &Live::Dead);

    let mut state = PoleState::all_open();
    state.set_all(doc.project(), contact, true);
    let closed = solve(doc.project(), &netlist, &state);
    assert_eq!(closed.net(net).potential(), Some(l1));
    // The declared view is untouched: the netlist already says L1 can reach it.
    assert_eq!(netlist.net(net).carried, vec![l1]);

    state.set(contact, 0, false);
    assert_eq!(solve(doc.project(), &netlist, &state).net(net), &Live::Dead);
}

#[test]
fn a_net_with_its_own_potential_keeps_it() {
    let mut doc = Document::default();
    let (contact, to_load, l1) = circuit(&mut doc);
    let (l2, _) = doc
        .transact("Second feed", |tx| {
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let page = tx.project().pages().next().unwrap().id;
            let feed = symbol(tx, page, 120.0, SymbolRole::PotentialFeed { potential: l2 });
            let load = tx
                .project()
                .wire(to_load)
                .map(|w| w.to)
                .expect("wire has an end");
            tx.connect(Endpoint::pin(feed, 1), load)?;
            Ok(l2)
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let net = netlist
        .net_of_wire(doc.project().wire(to_load).unwrap())
        .unwrap();
    // The load net now defines L2 itself, so L1 cannot enter it.
    let mut state = PoleState::all_open();
    state.set_all(doc.project(), contact, true);
    let live = solve(doc.project(), &netlist, &state);
    assert_eq!(live.net(net).potential(), Some(l2));
    assert_ne!(Some(l1), live.net(net).potential());
}

#[test]
fn two_potentials_meeting_through_closed_poles_are_shorted() {
    let mut doc = Document::default();
    let ((c1, c2, load_net, l1, l2), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let f1 = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let f2 = symbol(tx, page, 20.0, SymbolRole::PotentialFeed { potential: l2 });
            let c1 = symbol(tx, page, 40.0, SymbolRole::Unassigned);
            let c2 = symbol(tx, page, 60.0, SymbolRole::Unassigned);
            for c in [c1, c2] {
                tx.update::<novo_core::SymbolInstance>(c, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            let load = symbol(tx, page, 80.0, SymbolRole::Unassigned);
            tx.connect(Endpoint::pin(f1, 1), Endpoint::pin(c1, 0))?;
            tx.connect(Endpoint::pin(f2, 1), Endpoint::pin(c2, 0))?;
            tx.connect(Endpoint::pin(c1, 1), Endpoint::pin(load, 0))?;
            tx.connect(Endpoint::pin(c2, 1), Endpoint::pin(load, 0))?;
            Ok((c1, c2, Endpoint::pin(load, 0), l1, l2))
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let mut state = PoleState::all_open();
    state.set_all(doc.project(), c1, true);
    let one = solve(doc.project(), &netlist, &state);
    assert_eq!(one.of(&netlist, load_net).potential(), Some(l1));
    state.set_all(doc.project(), c2, true);
    let both = solve(doc.project(), &netlist, &state);
    let Live::Shorted(mut meet) = both.of(&netlist, load_net).clone() else {
        panic!("expected a short")
    };
    meet.sort();
    let mut want = vec![l1, l2];
    want.sort();
    assert_eq!(meet, want);
}

/// Terminal -> first device -> breaker -> the name `L1`, and `L1` used again on a load elsewhere:
/// no name stands before the switch. Returns (switch, breaker, both named nets' wires).
fn unnamed_incoming(doc: &mut Document, first: &str) -> (SymbolId, SymbolId, [WireId; 2]) {
    let (out, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let terminal = symbol(tx, page, 0.0, SymbolRole::Unassigned);
            let switch = tx.place_symbol(
                page,
                first,
                Placement::at(Point::new(0.0, 20.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                SymbolRole::Unassigned,
            )?;
            let breaker = symbol(tx, page, 40.0, SymbolRole::Unassigned);
            for s in [switch, breaker] {
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            let name = symbol(tx, page, 60.0, SymbolRole::PotentialFeed { potential: l1 });
            tx.connect(Endpoint::pin(terminal, 1), Endpoint::pin(switch, 0))?;
            tx.connect(Endpoint::pin(switch, 1), Endpoint::pin(breaker, 0))?;
            let here = tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(name, 0))?;
            let again = symbol(tx, page, 100.0, SymbolRole::PotentialFeed { potential: l1 });
            let load = symbol(tx, page, 120.0, SymbolRole::Unassigned);
            let there = tx.connect(Endpoint::pin(again, 1), Endpoint::pin(load, 0))?;
            Ok((switch, breaker, [here, there]))
        })
        .unwrap();
    out
}

fn powered(doc: &Document, wires: [WireId; 2], closed: &[SymbolId]) -> [bool; 2] {
    let netlist = doc.project().netlist();
    let mut state = PoleState::all_open();
    for &s in closed {
        state.set_all(doc.project(), s, true);
    }
    let solution = solve(doc.project(), &netlist, &state);
    wires.map(|w| {
        let net = netlist.net_of_wire(doc.project().wire(w).unwrap()).unwrap();
        solution.net(net) != &Live::Dead
    })
}

#[test]
fn a_main_switch_cuts_a_supply_that_has_no_name_before_it() {
    let mut doc = Document::default();
    let (switch, breaker, wires) = unnamed_incoming(&mut doc, "iec/switches/main_switch_1p");
    assert_eq!(powered(&doc, wires, &[switch, breaker]), [true, true]);
    assert_eq!(powered(&doc, wires, &[breaker]), [false, false]);
    assert_eq!(powered(&doc, wires, &[switch]), [false, false]);
}

#[test]
fn without_a_main_switch_an_unnamed_line_side_leaves_the_name_a_supply() {
    let mut doc = Document::default();
    let (_, _, wires) = unnamed_incoming(&mut doc, "test/block");
    assert_eq!(powered(&doc, wires, &[]), [true, true]);
}

#[test]
fn a_name_behind_a_fuse_after_a_transformer_goes_with_the_transformer_supply() {
    let mut doc = Document::default();
    let ((breaker, fuse, wire), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let cc = tx.add_potential("CC", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let breaker = symbol(tx, page, 20.0, SymbolRole::Unassigned);
            let transformer = tx.place_symbol(
                page,
                "iec/transformers/transformer_1ph",
                Placement::at(Point::new(0.0, 40.0)),
                vec![
                    Pin::new("1.1", 0.0, 0.0),
                    Pin::new("1.2", 4.0, 0.0),
                    Pin::new("L+", 0.0, 8.0),
                    Pin::new("L-", 4.0, 8.0),
                ],
                SymbolRole::Unassigned,
            )?;
            let fuse = symbol(tx, page, 60.0, SymbolRole::Unassigned);
            for s in [breaker, fuse] {
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            let name = symbol(tx, page, 80.0, SymbolRole::PotentialFeed { potential: cc });
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(breaker, 0))?;
            tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(transformer, 0))?;
            tx.connect(Endpoint::pin(transformer, 2), Endpoint::pin(fuse, 0))?;
            let wire = tx.connect(Endpoint::pin(fuse, 1), Endpoint::pin(name, 0))?;
            Ok((breaker, fuse, wire))
        })
        .unwrap();
    assert!(powered(&doc, [wire, wire], &[breaker, fuse])[0]);
    assert!(!powered(&doc, [wire, wire], &[fuse])[0]);
    assert!(!powered(&doc, [wire, wire], &[breaker])[0]);
}

/// `N` through a contactor pole out to a terminal named `N` (a switched heater): that terminal
/// labels its own run of wire. It must not become where the rest of the drawing gets `N` from.
#[test]
fn a_terminal_name_behind_a_contact_does_not_take_over_the_supply() {
    let mut doc = Document::default();
    let ((contact, elsewhere, heater), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let n = tx.add_potential("N", PotentialKind::Neutral)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: n });
            let contact = symbol(tx, page, 20.0, SymbolRole::Unassigned);
            tx.update::<novo_core::SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
            let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse("-X1")?)?;
            let terminal = tx.add_terminal(strip, "N")?;
            let block = symbol(
                tx,
                page,
                40.0,
                SymbolRole::Terminal {
                    terminals: vec![terminal],
                },
            );
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(contact, 0))?;
            let heater = tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(block, 0))?;
            let again = symbol(tx, page, 100.0, SymbolRole::PotentialFeed { potential: n });
            let load = symbol(tx, page, 120.0, SymbolRole::Unassigned);
            let elsewhere = tx.connect(Endpoint::pin(again, 1), Endpoint::pin(load, 0))?;
            Ok((contact, elsewhere, heater))
        })
        .unwrap();
    let wires = [elsewhere, heater];
    assert_eq!(powered(&doc, wires, &[]), [true, false]);
    assert_eq!(powered(&doc, wires, &[contact]), [true, true]);
}

/// An incoming strip can be the only thing that says where `N` comes from (no feed symbol).
/// Its names must still feed the drawing, and a switch behind it must still cut them.
#[test]
fn terminals_feed_a_name_that_has_no_other_source() {
    let mut doc = Document::default();
    let ((contact, elsewhere, behind), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            tx.add_potential("N", PotentialKind::Neutral)?;
            // A strip each: same-named terminals of one strip are one point.
            let terminal = |tx: &mut Tx<'_>, y, tag| {
                let strip = tx.add_terminal_strip(novo_core::DeviceTag::parse(tag)?)?;
                let terminal = tx.add_terminal(strip, "N")?;
                let role = SymbolRole::Terminal {
                    terminals: vec![terminal],
                };
                Ok::<_, novo_core::ModelError>(symbol(tx, page, y, role))
            };
            let incoming = terminal(tx, 0.0, "-X1")?;
            let outgoing = terminal(tx, 40.0, "-X2")?;
            let far = terminal(tx, 100.0, "-X3")?;
            let contact = symbol(tx, page, 20.0, SymbolRole::Unassigned);
            tx.update::<novo_core::SymbolInstance>(contact, |s| s.pass_through = vec![vec![0, 1]])?;
            let load = symbol(tx, page, 120.0, SymbolRole::Unassigned);
            tx.connect(Endpoint::pin(incoming, 1), Endpoint::pin(contact, 0))?;
            let behind = tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(outgoing, 0))?;
            let elsewhere = tx.connect(Endpoint::pin(far, 1), Endpoint::pin(load, 0))?;
            Ok((contact, elsewhere, behind))
        })
        .unwrap();
    let wires = [elsewhere, behind];
    assert_eq!(powered(&doc, wires, &[]), [false, false]);
    assert_eq!(powered(&doc, wires, &[contact]), [true, true]);
}

#[test]
fn a_distribution_block_behind_a_main_switch_does_not_cut_the_supply() {
    let mut doc = Document::default();
    let ((switch, wire), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let terminal = symbol(tx, page, 0.0, SymbolRole::Unassigned);
            let mut placed = Vec::new();
            for (kind, y) in [
                ("iec/switches/main_switch_1p", 20.0),
                ("iec/modules/module_box_6", 40.0),
            ] {
                let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
                let at = Placement::at(Point::new(0.0, y));
                let id = tx.place_symbol(page, kind, at, pins, SymbolRole::Unassigned)?;
                tx.update::<novo_core::SymbolInstance>(id, |s| s.pass_through = vec![vec![0, 1]])?;
                placed.push(id);
            }
            let (switch, block) = (placed[0], placed[1]);
            let name = symbol(tx, page, 60.0, SymbolRole::PotentialFeed { potential: l1 });
            tx.connect(Endpoint::pin(terminal, 1), Endpoint::pin(switch, 0))?;
            tx.connect(Endpoint::pin(switch, 1), Endpoint::pin(block, 0))?;
            let wire = tx.connect(Endpoint::pin(block, 1), Endpoint::pin(name, 0))?;
            Ok((switch, wire))
        })
        .unwrap();
    // Nothing closes a block: the name behind it follows the main switch alone.
    assert_eq!(powered(&doc, [wire, wire], &[switch]), [true, true]);
    assert_eq!(powered(&doc, [wire, wire], &[]), [false, false]);
}

#[test]
fn a_supply_behind_a_block_nothing_closes_still_goes_with_the_transformer() {
    let mut doc = Document::default();
    let ((breaker, fuse, wire), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let cc = tx.add_potential("CC", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let breaker = symbol(tx, page, 20.0, SymbolRole::Unassigned);
            let transformer = tx.place_symbol(
                page,
                "iec/transformers/transformer_1ph",
                Placement::at(Point::new(0.0, 40.0)),
                vec![
                    Pin::new("1.1", 0.0, 0.0),
                    Pin::new("1.2", 4.0, 0.0),
                    Pin::new("L+", 0.0, 8.0),
                    Pin::new("L-", 4.0, 8.0),
                ],
                SymbolRole::Unassigned,
            )?;
            let block = tx.place_symbol(
                page,
                "iec/modules/module_box_6",
                Placement::at(Point::new(0.0, 60.0)),
                vec![
                    Pin::new("1", 0.0, 0.0),
                    Pin::new("2", 4.0, 0.0),
                    Pin::new("3", 8.0, 0.0),
                ],
                SymbolRole::Unassigned,
            )?;
            tx.update::<novo_core::SymbolInstance>(block, |s| {
                s.pass_through = vec![vec![0, 1, 2]];
            })?;
            let fuse = symbol(tx, page, 80.0, SymbolRole::Unassigned);
            for s in [breaker, fuse] {
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            let name = symbol(tx, page, 100.0, SymbolRole::PotentialFeed { potential: cc });
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(breaker, 0))?;
            tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(transformer, 0))?;
            tx.connect(Endpoint::pin(transformer, 2), Endpoint::pin(block, 0))?;
            tx.connect(Endpoint::pin(block, 1), Endpoint::pin(fuse, 0))?;
            let wire = tx.connect(Endpoint::pin(fuse, 1), Endpoint::pin(name, 0))?;
            Ok((breaker, fuse, wire))
        })
        .unwrap();
    // The block itself is never closed, as in the live view.
    assert!(powered(&doc, [wire, wire], &[breaker, fuse])[0]);
    assert!(!powered(&doc, [wire, wire], &[fuse])[0]);
    assert!(!powered(&doc, [wire, wire], &[breaker])[0]);
}

#[test]
fn a_name_past_a_terminal_goes_with_the_contactor_before_it() {
    let mut doc = Document::default();
    let ((contact, wire), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let motor = tx.add_potential("M1_U", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let contact = symbol(tx, page, 20.0, SymbolRole::Unassigned);
            let terminal = tx.place_symbol(
                page,
                "iec/terminals/terminal",
                Placement::at(Point::new(0.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                SymbolRole::Unassigned,
            )?;
            for s in [contact, terminal] {
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            let name = symbol(
                tx,
                page,
                60.0,
                SymbolRole::PotentialFeed { potential: motor },
            );
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(contact, 0))?;
            tx.connect(Endpoint::pin(contact, 1), Endpoint::pin(terminal, 0))?;
            let wire = tx.connect(Endpoint::pin(terminal, 1), Endpoint::pin(name, 0))?;
            Ok((contact, wire))
        })
        .unwrap();
    assert!(powered(&doc, [wire, wire], &[contact])[0]);
    assert!(!powered(&doc, [wire, wire], &[])[0]);
}

/// A block whose pins are all joined, such as a junction column.
fn junction(tx: &mut Tx<'_>, page: novo_core::PageId, y: f64) -> SymbolId {
    let block = tx
        .place_symbol(
            page,
            "test/junction",
            Placement::at(Point::new(0.0, y)),
            vec![
                Pin::new("1", 0.0, 0.0),
                Pin::new("2", 4.0, 0.0),
                Pin::new("3", 8.0, 0.0),
            ],
            SymbolRole::Unassigned,
        )
        .unwrap();
    tx.update::<novo_core::SymbolInstance>(block, |s| s.pass_through = vec![vec![0, 1, 2]])
        .unwrap();
    block
}

#[test]
fn a_name_past_a_junction_block_goes_with_either_of_two_contactors_fed_through_one() {
    let mut doc = Document::default();
    let ((first, second, wire), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let motor = tx.add_potential("M1_U", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let before = junction(tx, page, 20.0);
            let first = symbol(tx, page, 40.0, SymbolRole::Unassigned);
            let second = symbol(tx, page, 60.0, SymbolRole::Unassigned);
            for s in [first, second] {
                tx.update::<novo_core::SymbolInstance>(s, |s| s.pass_through = vec![vec![0, 1]])?;
            }
            let after = junction(tx, page, 80.0);
            let name = symbol(
                tx,
                page,
                100.0,
                SymbolRole::PotentialFeed { potential: motor },
            );
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(before, 0))?;
            tx.connect(Endpoint::pin(before, 1), Endpoint::pin(first, 0))?;
            tx.connect(Endpoint::pin(before, 2), Endpoint::pin(second, 0))?;
            tx.connect(Endpoint::pin(first, 1), Endpoint::pin(after, 0))?;
            tx.connect(Endpoint::pin(second, 1), Endpoint::pin(after, 1))?;
            let wire = tx.connect(Endpoint::pin(after, 2), Endpoint::pin(name, 0))?;
            Ok((first, second, wire))
        })
        .unwrap();
    // The junctions are joined for good, as drawn; only the contactors switch.
    let netlist = doc.project().netlist();
    let junctions: Vec<SymbolId> = doc
        .project()
        .symbols()
        .filter(|s| s.symbol.0 == "test/junction")
        .map(|s| s.id)
        .collect();
    let live = |closed: &[SymbolId]| {
        let on: Vec<SymbolId> = junctions.iter().chain(closed).copied().collect();
        powered(&doc, [wire, wire], &on)[0]
    };
    assert!(
        netlist
            .net_of_wire(doc.project().wire(wire).unwrap())
            .is_some()
    );
    assert!(live(&[first]));
    assert!(live(&[second]));
    assert!(!live(&[]));
}

/// L1 named at the feed and again behind a main switch, and an L2 load. Returns the switch, the
/// L2 load pin and the wires before and behind the switch and on a second page.
fn named_twice(doc: &mut Document) -> (SymbolId, Endpoint, [WireId; 3], novo_core::PotentialId) {
    let (out, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let tap = symbol(tx, page, 20.0, SymbolRole::Unassigned);
            let pins = vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
            let at = Placement::at(Point::new(0.0, 40.0));
            let switch = tx.place_symbol(
                page,
                "iec/switches/main_switch_1p",
                at,
                pins,
                SymbolRole::Unassigned,
            )?;
            tx.update::<novo_core::SymbolInstance>(switch, |s| s.pass_through = vec![vec![0, 1]])?;
            let name = symbol(tx, page, 60.0, SymbolRole::PotentialFeed { potential: l1 });
            let other = symbol(tx, page, 80.0, SymbolRole::PotentialFeed { potential: l2 });
            let load = symbol(tx, page, 100.0, SymbolRole::Unassigned);
            let before = tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(tap, 0))?;
            tx.connect(Endpoint::pin(tap, 0), Endpoint::pin(switch, 0))?;
            let behind = tx.connect(Endpoint::pin(switch, 1), Endpoint::pin(name, 0))?;
            tx.connect(Endpoint::pin(other, 1), Endpoint::pin(load, 0))?;
            let next = tx.add_page("2")?;
            let again = symbol(tx, next, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let end = symbol(tx, next, 20.0, SymbolRole::Unassigned);
            let further = tx.connect(Endpoint::pin(again, 1), Endpoint::pin(end, 0))?;
            Ok((
                switch,
                Endpoint::pin(load, 0),
                [before, behind, further],
                l1,
            ))
        })
        .unwrap();
    out
}

/// A live L2 pin shorted to the lost L1: the incoming side carries L2, the side behind the
/// switch only with the switch closed; an output fed from L1 gives nothing.
#[test]
fn a_short_to_a_lost_supply_stops_at_an_open_switch() {
    let mut doc = Document::default();
    let (switch, load, wires, l1) = named_twice(&mut doc);
    let netlist = doc.project().netlist();
    let mut defects = novo_sim::Defects::default();
    defects.lost.insert(l1);
    let live = |state: &PoleState, defects: &novo_sim::Defects, drives: &[_]| {
        let solution = novo_sim::solve_with(doc.project(), &netlist, state, drives, defects);
        wires.map(|w| {
            let net = netlist.net_of_wire(doc.project().wire(w).unwrap()).unwrap();
            !matches!(solution.net(net), Live::Dead)
        })
    };
    let open = PoleState::all_open();
    let mut closed = PoleState::all_open();
    closed.set_all(doc.project(), switch, true);
    assert_eq!(live(&closed, &defects, &[]), [false, false, false]);
    // An output fed from the lost supply puts nothing on the wire.
    let behind = Endpoint::pin(switch, 1);
    assert_eq!(
        live(&open, &defects, &[(behind, l1)]),
        [false, false, false]
    );
    defects.leaks.push((load, l1));
    assert_eq!(live(&open, &defects, &[]), [true, false, false]);
    assert_eq!(live(&closed, &defects, &[]), [true, true, true]);
}

/// A converter's output and the same name further down are one conductor: a short to it feeds
/// both.
#[test]
fn a_short_to_a_lost_converter_output_feeds_the_whole_conductor() {
    let mut doc = Document::default();
    let ((load, wires, cc), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let cc = tx.add_potential("CC", PotentialKind::Line)?;
            let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential: l1 });
            let transformer = tx.place_symbol(
                page,
                "iec/transformers/transformer_1ph",
                Placement::at(Point::new(0.0, 20.0)),
                vec![
                    Pin::new("1.1", 0.0, 0.0),
                    Pin::new("1.2", 4.0, 0.0),
                    Pin::new("L+", 0.0, 8.0),
                    Pin::new("L-", 4.0, 8.0),
                ],
                SymbolRole::Unassigned,
            )?;
            tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(transformer, 0))?;
            let mut wires = Vec::new();
            for y in [40.0, 80.0] {
                let name = symbol(tx, page, y, SymbolRole::PotentialFeed { potential: cc });
                let end = symbol(tx, page, y + 20.0, SymbolRole::Unassigned);
                wires.push(tx.connect(Endpoint::pin(name, 1), Endpoint::pin(end, 0))?);
            }
            let first = tx.project().wire(wires[0]).unwrap().from;
            tx.connect(Endpoint::pin(transformer, 2), first)?;
            let other = symbol(tx, page, 120.0, SymbolRole::PotentialFeed { potential: l2 });
            let load = symbol(tx, page, 140.0, SymbolRole::Unassigned);
            tx.connect(Endpoint::pin(other, 1), Endpoint::pin(load, 0))?;
            Ok((Endpoint::pin(load, 0), [wires[0], wires[1]], cc))
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let mut defects = novo_sim::Defects::default();
    defects.lost.insert(cc);
    let live = |defects: &novo_sim::Defects| {
        let state = PoleState::all_open();
        let solution = novo_sim::solve_with(doc.project(), &netlist, &state, &[], defects);
        wires.map(|w| {
            let net = netlist.net_of_wire(doc.project().wire(w).unwrap()).unwrap();
            !matches!(solution.net(net), Live::Dead)
        })
    };
    assert_eq!(live(&defects), [false, false]);
    defects.leaks.push((load, cc));
    assert_eq!(live(&defects), [true, true]);
}

/// One short has one answer, whichever end it is written from: here the live line is brought to
/// the lost conductor's own pin, and the other page carrying the name is fed too.
#[test]
fn a_live_line_brought_to_a_lost_conductor_feeds_every_page_of_it() {
    let mut doc = Document::default();
    let ((pin, wires, l1, l2), _) = doc
        .transact("Draw", |tx| {
            let l1 = tx.add_potential("L1", PotentialKind::Line)?;
            let l2 = tx.add_potential("L2", PotentialKind::Line)?;
            let mut wires = Vec::new();
            let mut pins = Vec::new();
            for (number, potential) in [("1", l1), ("2", l1), ("3", l2)] {
                let page = tx.add_page(number)?;
                let feed = symbol(tx, page, 0.0, SymbolRole::PotentialFeed { potential });
                let load = symbol(tx, page, 20.0, SymbolRole::Unassigned);
                wires.push(tx.connect(Endpoint::pin(feed, 1), Endpoint::pin(load, 0))?);
                pins.push(Endpoint::pin(load, 0));
            }
            Ok((pins[0], [wires[0], wires[1]], l1, l2))
        })
        .unwrap();
    let netlist = doc.project().netlist();
    let mut defects = novo_sim::Defects::default();
    defects.lost.insert(l1);
    let live = |defects: &novo_sim::Defects| {
        let state = PoleState::all_open();
        let solution = novo_sim::solve_with(doc.project(), &netlist, &state, &[], defects);
        wires.map(|w| {
            let net = netlist.net_of_wire(doc.project().wire(w).unwrap()).unwrap();
            !matches!(solution.net(net), Live::Dead)
        })
    };
    assert_eq!(live(&defects), [false, false]);
    defects.leaks.push((pin, l2));
    assert_eq!(live(&defects), [true, true]);
}
