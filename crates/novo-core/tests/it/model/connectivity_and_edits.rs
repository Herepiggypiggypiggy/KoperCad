//! Part of the former single-file `model.rs`; no behaviour change.

use super::*;

#[test]
fn starter_connectivity() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let p = doc.project();
    let net = p.netlist();

    // A terminal conducts end to end, so L reaches the stop button.
    assert_eq!(net.potential_of(Endpoint::pin(s.stop, 0)), Some(s.l));
    assert!(net.connected(Endpoint::pin(s.x1_1, 0), Endpoint::pin(s.x1_1, 1)));
    // Contacts do not conduct in the netlist: stop 11 and 12 are separate.
    assert!(!net.connected(Endpoint::pin(s.stop, 0), Endpoint::pin(s.stop, 1)));
    // Start and self-hold are in parallel.
    assert!(net.connected(Endpoint::pin(s.start, 0), Endpoint::pin(s.self_hold, 0)));
    assert!(net.connected(Endpoint::pin(s.start, 1), Endpoint::pin(s.self_hold, 1)));
    // The interruption point carries the net to the coil on page 2.
    let a1 = net.net_of(Endpoint::pin(s.coil, 0)).unwrap();
    assert!(net.connected(Endpoint::pin(s.start, 1), Endpoint::pin(s.coil, 0)));
    assert_eq!(net.pages_of_net(p, a1), vec![s.page1, s.page2]);
    assert_eq!(net.potential_of(Endpoint::pin(s.coil, 1)), Some(s.n));
    assert_eq!(net.potential_conflicts().count(), 0);
    assert_eq!(
        net.devices_on_net(p, a1),
        vec![s.k1, p.symbol(s.start).unwrap().device().unwrap()]
    );
    assert_eq!(net.nets_with_potential(s.l).count(), 1);
    assert!(net.is_current(p));

    // Every pin of the circuit is wired.
    assert!(p.unconnected_pins().is_empty());

    // Cross-reference style queries.
    let k1_symbols = p.symbols_of_device(s.k1);
    assert_eq!(k1_symbols.len(), 2);
    assert_eq!(k1_symbols[0].id, s.coil, "main function comes first");
    assert_eq!(
        p.pin_designation(PinRef::new(s.self_hold, 1)).as_deref(),
        Some("=A1-K1:14")
    );
    assert_eq!(
        p.pin_designation(PinRef::new(s.x1_1, 0)).as_deref(),
        Some("=A1-X1:1")
    );
    let contents = p.page_contents(s.page2);
    assert_eq!(contents.symbols.len(), 3);
    assert_eq!(contents.wires.len(), 2);
    assert!(contents.junctions.is_empty());
    assert_eq!(
        p.wires_at(Endpoint::pin(s.start, 1)).collect::<Vec<_>>(),
        vec![s.w_start_coil]
    );
}

#[test]
fn shorting_two_potentials_is_reported() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    // Wire L straight across to N on page 2 by bridging the coil.
    doc.transact("Short", |tx| {
        tx.update::<SymbolInstance>(s.coil, |c| c.bridges = vec![vec![0, 1]])
    })
    .unwrap();
    let net = doc.project().netlist();
    // Not a short yet: the stop and start contacts are open in the netlist.
    assert_eq!(net.potential_conflicts().count(), 0);
    doc.transact("Bypass", |tx| {
        tx.update::<SymbolInstance>(s.stop, |c| c.bridges = vec![vec![0, 1]])?;
        tx.update::<SymbolInstance>(s.start, |c| c.bridges = vec![vec![0, 1]])
    })
    .unwrap();
    let net = doc.project().netlist();
    let conflicts: Vec<_> = net.potential_conflicts().collect();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].potentials, vec![s.l, s.n]);
    assert_eq!(conflicts[0].potential(), None);
}

#[test]
fn undo_and_redo_restore_exact_states() {
    let mut doc = Document::default();
    let empty = state(doc.project());
    let s = build_starter(&mut doc);
    let built = doc.project().to_json();

    doc.transact("Rename and move", |tx| {
        tx.set_tag(s.k1, tag("=A1-K7"))?;
        tx.move_symbol(s.coil, at(50.0, 50.0))?;
        tx.remove(s.stop)
    })
    .unwrap();
    let edited = doc.project().to_json();
    assert_ne!(edited, built);
    assert_eq!(doc.undo_label(), Some("Rename and move"));

    doc.undo().unwrap();
    assert_eq!(doc.project().to_json(), built);
    doc.undo().unwrap();
    assert_eq!(state(doc.project()), empty);
    assert_eq!(doc.undo().unwrap(), None);

    doc.redo().unwrap();
    assert_eq!(doc.project().to_json(), built);
    doc.redo().unwrap();
    assert_eq!(doc.project().to_json(), edited);
    assert_eq!(doc.redo().unwrap(), None);
}

#[test]
fn ids_are_never_reused() {
    let mut doc = Document::default();
    let (first, _) = doc.transact("a", |tx| tx.add_page("1")).unwrap();
    doc.undo().unwrap();
    let (second, _) = doc.transact("b", |tx| tx.add_page("1")).unwrap();
    assert_ne!(first, second);
    assert!(!doc.can_redo(), "a new edit clears redo");
}

#[test]
fn failed_edit_leaves_nothing_behind() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let before = state(doc.project());
    let revision = doc.project().revision();
    let depth = doc.undo_depth();

    let err = doc
        .transact("Bad", |tx| {
            tx.add_page("3")?;
            tx.remove(s.coil)?;
            // Pin 9 does not exist on the self-hold contact.
            tx.connect(Endpoint::pin(s.self_hold, 9), Endpoint::pin(s.start, 0))
        })
        .unwrap_err();
    assert_eq!(
        err,
        ModelError::InvalidPin {
            symbol: s.self_hold,
            pin: 9
        }
    );
    assert_eq!(state(doc.project()), before);
    assert_eq!(doc.project().revision(), revision);
    assert_eq!(doc.undo_depth(), depth);
}

#[test]
fn integrity_rules() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);

    // Wires stay on one page.
    let err = doc
        .transact("x", |tx| {
            tx.connect(Endpoint::pin(s.coil, 0), Endpoint::pin(s.start, 0))
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::WrongPage { .. }));

    // No wire from a pin to itself.
    let err = doc
        .transact("x", |tx| {
            tx.connect(Endpoint::pin(s.coil, 0), Endpoint::pin(s.coil, 0))
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::SelfConnection(_)));

    // A symbol cannot move to another page while wired.
    let err = doc
        .transact("x", |tx| {
            tx.update::<SymbolInstance>(s.coil, |c| c.page = s.page1)
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::WrongPage { .. }));

    // A wired pin cannot be dropped from a symbol.
    let err = doc
        .transact("x", |tx| {
            tx.update::<SymbolInstance>(s.coil, |c| c.pins.truncate(1))
        })
        .unwrap_err();
    assert_eq!(
        err,
        ModelError::InvalidPin {
            symbol: s.coil,
            pin: 1
        }
    );

    // Bridges must name existing pins.
    let err = doc
        .transact("x", |tx| {
            tx.update::<SymbolInstance>(s.coil, |c| c.bridges = vec![vec![0, 5]])
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::InvalidPin { pin: 5, .. }));

    // Terminals only live on terminal strips.
    let err = doc
        .transact("x", |tx| tx.add_terminal(s.k1, "1"))
        .unwrap_err();
    assert_eq!(err, ModelError::NotATerminalStrip(s.k1));
    let err = doc
        .transact("x", |tx| {
            tx.update::<Device>(s.x1, |d| d.kind = DeviceKind::General)
        })
        .unwrap_err();
    assert_eq!(err, ModelError::NotATerminalStrip(s.x1));

    // References must exist.
    let err = doc
        .transact("x", |tx| tx.assign_part(s.k1, PartId(9999)))
        .unwrap_err();
    assert_eq!(err, ModelError::NotFound(PartId(9999).into()));

    // Ids cannot be changed through an update.
    let err = doc
        .transact("x", |tx| {
            tx.update::<Device>(s.k1, |d| d.id = DeviceId(4242))
        })
        .unwrap_err();
    assert!(matches!(
        err,
        ModelError::NotFound(_) | ModelError::IdChanged(_)
    ));
    assert!(doc.project().device(s.k1).is_some());
}

#[test]
fn deleting_cascades_and_detaches() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let (part, _) = doc
        .transact("Parts", |tx| {
            let part = tx.add_part("Siemens", "3RT2016-1AP01")?;
            tx.assign_part(s.k1, part)?;
            tx.assign_part(s.k1, part)?; // assigning twice keeps one entry
            Ok(part)
        })
        .unwrap();
    assert_eq!(doc.project().device(s.k1).unwrap().parts, vec![part]);

    // Removing a part unassigns it but keeps the device.
    doc.transact("x", |tx| tx.remove(part)).unwrap();
    assert!(doc.project().device(s.k1).unwrap().parts.is_empty());

    // Removing a device removes its symbols and their wires.
    let wires_before = doc.project().wires().count();
    doc.transact("x", |tx| tx.remove(s.k1)).unwrap();
    let p = doc.project();
    assert!(p.symbol(s.coil).is_none());
    assert!(p.symbol(s.self_hold).is_none());
    assert_eq!(p.wires().count(), wires_before - 4);

    // Removing a page removes what is drawn on it.
    doc.transact("x", |tx| tx.remove(s.page1)).unwrap();
    let p = doc.project();
    assert!(p.symbol(s.start).is_none());
    assert!(p.junctions().next().is_none());
    // The terminal strip and its terminal are not drawn things; they stay.
    assert_eq!(p.terminals_of_strip(s.x1).len(), 1);

    // Primitive removal of a referenced object is refused.
    let mut project = doc.into_project();
    let (_, t) = project
        .transact("x", |tx| {
            let strip = tx.add_terminal_strip(tag("-X9"))?;
            tx.add_terminal(strip, "1")?;
            Ok(strip)
        })
        .unwrap();
    let strip = t.ops.iter().find_map(|op| match op {
        Op::Insert {
            record: Record::Device(d),
        } => Some(d.clone()),
        _ => None,
    });
    let err = project
        .apply(&Transaction {
            label: "raw".into(),
            ops: vec![Op::Remove {
                record: Record::Device(strip.unwrap()),
            }],
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::StillReferenced { .. }));
}

#[test]
fn terminals_and_jumpers() {
    let mut doc = Document::default();
    let ((t1s, t2s, t3s), _) = doc
        .transact("Strip", |tx| {
            let page = tx.add_page("1")?;
            let x2 = tx.add_terminal_strip(tag("-X2"))?;
            let names = ["10", "2", "1"];
            let mut syms = Vec::new();
            for (i, name) in names.into_iter().enumerate() {
                let t = tx.add_terminal(x2, name)?;
                tx.update::<Terminal>(t, |t| t.jumper = (name != "10").then_some(1))?;
                syms.push(tx.place_symbol(
                    page,
                    "iec/terminal",
                    at(20.0 * i as f64, 0.0),
                    two_pins(),
                    SymbolRole::Terminal { terminals: vec![t] },
                )?);
            }
            let order: Vec<String> = tx
                .project()
                .terminals_of_strip(x2)
                .iter()
                .map(|t| t.name.clone())
                .collect();
            assert_eq!(order, ["1", "2", "10"]);
            Ok((syms[0], syms[1], syms[2]))
        })
        .unwrap();
    let net = doc.project().netlist();
    // "2" and "1" share jumper group 1; "10" has no jumper.
    assert!(net.connected(Endpoint::pin(t2s, 0), Endpoint::pin(t3s, 1)));
    assert!(!net.connected(Endpoint::pin(t1s, 0), Endpoint::pin(t2s, 0)));
}

#[test]
fn cables_carry_wires() {
    let mut doc = Document::default();
    let s = build_starter(&mut doc);
    let (w1, _) = doc
        .transact("Cable", |tx| {
            let cores = vec![
                CableCore::new("BK"),
                CableCore::new("BU"),
                CableCore::new("GNYE"),
            ];
            let w1 = tx.add_cable(tag("=A1-W1"), cores)?;
            tx.assign_core(w1, 0, Some(s.w_start_coil))?;
            Ok(w1)
        })
        .unwrap();
    assert_eq!(doc.project().core_of_wire(s.w_start_coil), Some((w1, 0)));

    // One wire, one core.
    let err = doc
        .transact("x", |tx| tx.assign_core(w1, 1, Some(s.w_start_coil)))
        .unwrap_err();
    assert!(matches!(err, ModelError::WireAlreadyOnCore { .. }));
    let err = doc
        .transact("x", |tx| {
            let w2 = tx.add_cable(tag("-W2"), vec![CableCore::new("1")])?;
            tx.assign_core(w2, 0, Some(s.w_start_coil))
        })
        .unwrap_err();
    assert_eq!(
        err,
        ModelError::WireAlreadyOnCore {
            wire: s.w_start_coil,
            cable: w1
        }
    );
    let err = doc
        .transact("x", |tx| tx.assign_core(w1, 7, None))
        .unwrap_err();
    assert_eq!(err, ModelError::InvalidCore { cable: w1, core: 7 });

    // Deleting the wire frees the core.
    doc.transact("x", |tx| tx.remove(s.w_start_coil)).unwrap();
    assert_eq!(doc.project().cable(w1).unwrap().cores[0].wire, None);
    doc.undo().unwrap();
    assert_eq!(
        doc.project().cable(w1).unwrap().cores[0].wire,
        Some(s.w_start_coil)
    );
}

#[test]
fn split_wire_makes_a_t_junction() {
    let mut doc = Document::default();
    let ((a, b, wire), _) = doc
        .transact("x", |tx| {
            let page = tx.add_page("1")?;
            let a = tx.place_symbol(page, "s", at(0.0, 0.0), two_pins(), SymbolRole::Unassigned)?;
            let b = tx.place_symbol(
                page,
                "s",
                at(100.0, 0.0),
                two_pins(),
                SymbolRole::Unassigned,
            )?;
            // a:2 at (0,5) -> bend (0,50) -> (100,50) -> b:1 at (100,-5)
            let wire = tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
            tx.update::<Wire>(wire, |w| {
                w.route = vec![Point::new(0.0, 50.0), Point::new(100.0, 50.0)];
                w.number = Some("101".into());
            })?;
            Ok((a, b, wire))
        })
        .unwrap();
    let outcome = doc
        .execute(Command::SplitWire {
            wire,
            at: Point::new(40.0, 50.0),
        })
        .unwrap();
    let [AnyId::Junction(j), AnyId::Wire(second)] = outcome.created[..] else {
        panic!("unexpected {:?}", outcome.created);
    };
    let p = doc.project();
    let first = p.wire(wire).unwrap();
    let second = p.wire(second).unwrap();
    assert_eq!(first.to, Endpoint::junction(j));
    assert_eq!(first.route, vec![Point::new(0.0, 50.0)]);
    assert_eq!(second.from, Endpoint::junction(j));
    assert_eq!(second.to, Endpoint::pin(b, 0));
    assert_eq!(second.route, vec![Point::new(100.0, 50.0)]);
    assert_eq!(first.number.as_deref(), Some("101"));
    assert_eq!(second.number, None, "wire numbers are not duplicated");
    assert!(
        p.netlist()
            .connected(Endpoint::pin(a, 1), Endpoint::pin(b, 0))
    );
}
