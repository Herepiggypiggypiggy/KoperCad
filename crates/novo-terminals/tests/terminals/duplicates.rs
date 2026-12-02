//! Part of the former single-file `terminals.rs`; no behaviour change.

use super::*;

pub(super) fn drop_at(wire: WireId) -> Drop {
    Drop {
        wire,
        at: Point::new(40.0, 60.0),
    }
}

#[test]
fn refuse_rule_refuses_a_second_record_and_flags_a_second_drawing() {
    let mut doc = Document::default();
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    let ((strip, first), _) = doc
        .transact("Terminals", |tx| {
            set_rules(
                tx,
                TerminalRules {
                    same_name: SameName::Refuse,
                    join_link: JoinLink::Jumper,
                },
            )?;
            let strip = strip_by_tag(tx, "-X2")?;
            let first = place_named(tx, strip, drop_at(pages[0].1), "1", None)?;
            Ok((strip, first))
        })
        .unwrap();
    assert_eq!(rules(doc.project()).same_name, SameName::Refuse);
    assert_eq!(
        rule_sentence(rules(doc.project())),
        "Each terminal name may be used once per strip."
    );
    // A second record with the name is refused by novo-core; nothing changes.
    let before = doc.project().clone();
    let err = doc
        .transact("Again", |tx| {
            place_named(tx, strip, drop_at(pages[1].1), "1", None)
        })
        .unwrap_err();
    assert!(matches!(err, ModelError::DuplicateTerminal(_)), "{err:?}");
    assert_eq!(doc.project().terminals().count(), 1);
    assert_eq!(doc.project().wires().count(), before.wires().count());
    // Drawing the same record a second time is connected but flagged.
    doc.transact("Copy", |tx| {
        tx.place_symbol(
            pages[1].0,
            "iec/terminals/terminal",
            Placement::at(Point::new(120.0, 40.0)),
            terminal_pins(8.0),
            SymbolRole::Terminal {
                terminals: vec![first.terminal],
            },
        )
    })
    .unwrap();
    let issues = check(doc.project(), &doc.project().netlist());
    let duplicates: Vec<_> = issues
        .iter()
        .filter(|i| i.kind == IssueKind::DuplicateName)
        .collect();
    assert_eq!(duplicates.len(), 1, "{issues:?}");
    assert_eq!(duplicates[0].terminal, first.terminal);
    assert_ne!(duplicates[0].symbol, Some(first.symbol));
    let why = explain(doc.project(), first.terminal).join(" ");
    assert!(
        why.contains("All drawings are this one terminal and are connected"),
        "{why}"
    );
    assert!(!why.contains("only the first counts"), "{why}");
}

#[test]
fn duplicate_records_follow_the_core_rule() {
    // A project without a rule (an old file): same-named records are
    // separate terminals and the checker lists them.
    let mut doc = Document::new(Project::default());
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    assert_eq!(rules(doc.project()).same_name, SameName::Off);
    let (strip, _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_by_tag(tx, "-X2")?;
            for (_, wire) in pages {
                let placed = place_named(tx, strip, drop_at(wire), "7", None)?;
                assert!(!placed.joined);
            }
            Ok(strip)
        })
        .unwrap();
    let view = strip_view(doc.project(), strip);
    assert_eq!(view.rows.len(), 2);
    let issues = check(doc.project(), &doc.project().netlist());
    assert_eq!(
        issues.iter().map(|i| &i.kind).collect::<Vec<_>>(),
        [&IssueKind::DuplicateName]
    );
    assert_eq!(issues[0].severity, Severity::Warning);
    assert_eq!(issues[0].terminal, view.rows[1].terminals[0]);
    let symbols: Vec<_> = view.rows.iter().map(|r| r.occurrences[0].symbol).collect();
    let connected = |doc: &Document| {
        doc.project()
            .netlist()
            .connected(Endpoint::pin(symbols[0], 0), Endpoint::pin(symbols[1], 0))
    };
    assert!(!connected(&doc));
    assert!(
        explain(doc.project(), view.rows[0].terminals[0])
            .iter()
            .any(|l| l.contains("not connected"))
    );

    // Join: the netlist joins the records; one row, no finding.
    doc.transact("Join rule", |tx| {
        set_rules(
            tx,
            TerminalRules {
                same_name: SameName::Join,
                join_link: JoinLink::Connector,
            },
        )
    })
    .unwrap();
    assert!(connected(&doc));
    let view = strip_view(doc.project(), strip);
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].terminals.len(), 2);
    assert_eq!(view.rows[0].build.clamps, 2);
    assert!(check(doc.project(), &doc.project().netlist()).is_empty());

    // Refuse is refused while the strip has two records with the name.
    let refuse = TerminalRules {
        same_name: SameName::Refuse,
        join_link: JoinLink::Connector,
    };
    let err = doc
        .transact("Refuse rule", |tx| set_rules(tx, refuse))
        .unwrap_err();
    assert!(matches!(err, ModelError::DuplicateTerminal(_)), "{err:?}");

    // Merging the records keeps them connected and makes Refuse possible.
    let (removed, _) = doc
        .transact("Join", |tx| join_duplicates(tx, strip))
        .unwrap();
    assert_eq!(removed.len(), 1);
    assert_eq!(doc.project().terminals_of_strip(strip).len(), 1);
    assert!(connected(&doc));
    doc.transact("Refuse rule", |tx| set_rules(tx, refuse))
        .unwrap();
    // Under Refuse the one record drawn twice is still flagged once.
    let issues = check(doc.project(), &doc.project().netlist());
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!(issues[0].kind, IssueKind::DuplicateName);
    assert_eq!(issues[0].symbol, Some(symbols[1]));
}

#[test]
fn join_duplicates_carries_jumper_part_and_properties_over() {
    let mut doc = Document::new(Project::default());
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    let ((strip, keep, gone, part), _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_by_tag(tx, "-X2")?;
            let a = place_named(tx, strip, drop_at(pages[0].1), "7", None)?.terminal;
            let b = place_named(tx, strip, drop_at(pages[1].1), "7", None)?.terminal;
            let part = tx.add_part("Phoenix Contact", "3209510")?;
            tx.update::<novo_core::Terminal>(b, |t| {
                t.jumper = Some(3);
                t.part = Some(part);
            })?;
            tx.set_property(b, "note", Some("from b".into()))?;
            Ok((strip, a, b, part))
        })
        .unwrap();
    let (removed, _) = doc
        .transact("Join", |tx| join_duplicates(tx, strip))
        .unwrap();
    assert_eq!(removed, [gone]);
    let t = doc.project().terminal(keep).unwrap();
    assert_eq!(t.jumper, Some(3));
    assert_eq!(t.part, Some(part));
    assert_eq!(t.properties.get("note"), Some(&Value::from("from b")));
}

#[test]
fn single_sided_and_unwired_terminals_are_visible() {
    let mut doc = Document::default();
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    let ((strip, placed), _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_by_tag(tx, "-X3")?;
            let p = place_named(
                tx,
                strip,
                Drop {
                    wire: pages[0].1,
                    at: Point::new(40.0, 60.0),
                },
                "1",
                Some(TerminalKind::Fuse),
            )?;
            Ok((strip, p))
        })
        .unwrap();
    assert_eq!(
        doc.project().symbol(placed.symbol).unwrap().symbol.0,
        "iec/terminals/terminal_fused"
    );
    assert_eq!(
        strip_view(doc.project(), strip).rows[0].state(),
        State::Through
    );
    doc.transact("Cut field side", |tx| tx.remove(placed.external_wire))
        .unwrap();
    let row = &strip_view(doc.project(), strip).rows[0];
    assert_eq!(row.state(), State::InternalEnd);
    let issues = check(doc.project(), &doc.project().netlist());
    assert_eq!(issues[0].kind, IssueKind::SingleSided);
    doc.transact("Cut cabinet side", |tx| tx.remove(placed.internal_wire))
        .unwrap();
    let issues = check(doc.project(), &doc.project().netlist());
    assert_eq!(issues[0].kind, IssueKind::Unwired);
    assert!(explain(doc.project(), placed.terminal)[0].contains("fuse terminal, not wired"));
}

#[test]
fn a_wire_on_a_pe_named_terminal_gets_a_pe_terminal() {
    let mut doc = Document::default();
    let ((strip, wire), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
            let x4 = strip_by_tag(tx, "X4")?;
            let pe = tx.add_terminal(x4, "PE")?;
            tx.update::<novo_core::Terminal>(pe, |t| t.kind = TerminalKind::ProtectiveEarth)?;
            let t = tx.place_symbol(
                page,
                "iec/terminals/terminal_pe",
                Placement::at(Point::new(40.0, 10.0)),
                terminal_pins(8.0),
                SymbolRole::Terminal {
                    terminals: vec![pe],
                },
            )?;
            let m = tx.add_device(tag("-M1"), "")?;
            let ms = row_of_pins(tx, page, m, &["GND"], 40.0, 100.0)?;
            let wire = tx.connect(Endpoint::pin(t, 1), Endpoint::pin(ms, 0))?;
            Ok((strip_by_tag(tx, "X5")?, wire))
        })
        .unwrap();
    assert_eq!(
        kind_for_name(doc.project(), "PE"),
        Some(TerminalKind::ProtectiveEarth)
    );
    // With novo-core's rule off, the name defines nothing.
    doc.transact("Rule off", |tx| {
        tx.set_info(|i| i.rules.potentials.from_terminal_names = false)
    })
    .unwrap();
    assert_eq!(kind_for_name(doc.project(), "PE"), None);
    let (placed, _) = doc
        .transact("T", |tx| {
            place_terminals(
                tx,
                strip,
                &[Drop {
                    wire,
                    at: Point::new(40.0, 60.0),
                }],
            )
        })
        .unwrap();
    let t = doc.project().terminal(placed[0].terminal).unwrap();
    assert_eq!(t.kind, TerminalKind::Feedthrough);
    assert_eq!(t.name, "1");
    doc.undo().unwrap();
    doc.undo().unwrap();
    let (placed, _) = doc
        .transact("T", |tx| {
            place_terminals(
                tx,
                strip,
                &[Drop {
                    wire,
                    at: Point::new(40.0, 60.0),
                }],
            )
        })
        .unwrap();
    let t = doc.project().terminal(placed[0].terminal).unwrap();
    assert_eq!(t.kind, TerminalKind::ProtectiveEarth);
    assert_eq!(t.name, "PE");
}

#[test]
fn horizontal_wires_and_no_room() {
    let mut doc = Document::default();
    let (wires, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let a = tx.add_device(tag("-A1"), "")?;
            let b = tx.add_device(tag("-A2"), "")?;
            let sa = row_of_pins(tx, page, a, &["1"], 10.0, 50.0)?;
            let sb = row_of_pins(tx, page, b, &["1", "2"], 50.0, 50.0)?;
            let long = tx.connect(Endpoint::pin(sb, 0), Endpoint::pin(sa, 0))?;
            let short = tx.connect(Endpoint::pin(sb, 1), Endpoint::pin(sb, 0))?;
            Ok((long, short))
        })
        .unwrap();
    let (placed, _) = doc
        .transact("T", |tx| {
            let strip = strip_by_tag(tx, "X1")?;
            place_terminals(
                tx,
                strip,
                &[Drop {
                    wire: wires.0,
                    at: Point::new(12.0, 51.0),
                }],
            )
        })
        .unwrap();
    let s = doc.project().symbol(placed[0].symbol).unwrap();
    // Pushed inwards so both pins fit; pin 1 on the left.
    assert_eq!(s.pin_position(0), Some(Point::new(10.0, 50.0)));
    assert_eq!(s.pin_position(1), Some(Point::new(18.0, 50.0)));
    // The wire ran right to left, so the internal (left) part is the new one.
    let int = doc.project().wire(placed[0].internal_wire).unwrap();
    assert_eq!(int.from, Endpoint::pin(placed[0].symbol, 0));
    assert!(
        doc.transact("T", |tx| {
            let strip = strip_by_tag(tx, "X1")?;
            place_terminals(
                tx,
                strip,
                &[Drop {
                    wire: wires.1,
                    at: Point::new(54.0, 50.0),
                }],
            )
        })
        .is_err()
    );
}
