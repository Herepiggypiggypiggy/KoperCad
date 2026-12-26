//! Part of the former single-file `terminals.rs`; no behaviour change.

use super::*;

#[test]
fn the_side_with_a_strip_is_the_cabinet_and_dismissals_stick() {
    let mut doc = Document::default();
    let (wires, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            // A big field skid with more devices than the small cabinet.
            let k1 = tx.add_device(tag("+CAB-K1"), "")?;
            tx.add_terminal_strip(tag("+CAB-X5"))?;
            let mut field = Vec::new();
            for i in 1..=4 {
                field.push(tx.add_device(tag(&format!("+SKID-M{i}")), "")?);
            }
            let ks = row_of_pins(tx, page, k1, &["2", "4"], 40.0, 20.0)?;
            let m1 = row_of_pins(tx, page, field[0], &["U1", "V1"], 40.0, 100.0)?;
            let a = tx.connect(Endpoint::pin(m1, 0), Endpoint::pin(ks, 0))?;
            let b = tx.connect(Endpoint::pin(m1, 1), Endpoint::pin(ks, 1))?;
            Ok([a, b])
        })
        .unwrap();
    let suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 2);
    assert_eq!(suggestions[0].strip.to_string(), "+CAB-X5");
    assert_eq!(
        doc.project()
            .device(suggestions[0].internal)
            .unwrap()
            .tag
            .to_string(),
        "+CAB-K1"
    );
    doc.transact("Decline", |tx| dismiss_suggestion(tx, wires[0]))
        .unwrap();
    let left = suggest_terminals(doc.project());
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].wire, wires[1]);
    doc.undo().unwrap();
    assert_eq!(suggest_terminals(doc.project()).len(), 2);
    // A decline from an older file (a wire property) still counts, and
    // restoring clears it.
    doc.transact("Old decline", |tx| {
        tx.set_property(wires[0], DISMISS_KEY, Some(Value::Bool(false)))
    })
    .unwrap();
    assert_eq!(suggest_terminals(doc.project()).len(), 1);
    doc.transact("Restore", |tx| restore_suggestion(tx, wires[0]))
        .unwrap();
    assert_eq!(suggest_terminals(doc.project()).len(), 2);
    // Migrating moves it onto a Dismissal record and drops the property.
    doc.transact("Old decline", |tx| {
        tx.set_property(wires[0], DISMISS_KEY, Some(Value::Bool(false)))
    })
    .unwrap();
    let (changed, _) = doc.transact("Migrate", migrate_legacy_dismissals).unwrap();
    assert!(changed);
    let w = doc.project().wire(wires[0]).unwrap();
    assert!(!w.properties.contains_key(DISMISS_KEY));
    assert!(
        doc.project()
            .is_dismissed(DISMISS_KEY, &[novo_core::AnyId::from(wires[0])])
    );
    assert_eq!(suggest_terminals(doc.project()).len(), 1);
    let (changed, _) = doc.transact("Migrate", migrate_legacy_dismissals).unwrap();
    assert!(!changed);
}

#[test]
fn rule_sentence_summary_and_rename_by_pattern() {
    let mut doc = Document::default();
    assert_eq!(
        rule_sentence(rules(doc.project())),
        "Terminals with the same name are one terminal, joined with connectors."
    );
    assert_eq!(
        rule_sentence(TerminalRules::default()),
        "Terminals with the same name are separate terminals; the checker lists them."
    );
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let (strip, _) = doc
        .transact("T", |tx| {
            let strip = strip_by_tag(tx, "X1")?;
            let d = drops(&motor.wires[..3], 60.0, tx.project());
            for (i, drop) in d.into_iter().enumerate() {
                place_named(tx, strip, drop, &format!("A{}", i + 1), None)?;
            }
            Ok(strip)
        })
        .unwrap();
    let preview = rename_preview(doc.project(), strip, "A", "B");
    assert_eq!(preview.len(), 3);
    assert!(preview.iter().all(|c| c.problem.is_none()));
    let (n, _) = doc
        .transact("Rename", |tx| rename(tx, strip, "A", "B"))
        .unwrap();
    assert_eq!(n, 3);
    let names: Vec<_> = strip_view(doc.project(), strip)
        .rows
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(names, ["B1", "B2", "B3"]);
    doc.undo().unwrap();
    assert_eq!(strip_view(doc.project(), strip).rows[0].name, "A1");
}

/// Review item 1: a kind change redraws with the new symbol and refits its
/// connection points, so the drawn point still meets the wire.
#[test]
fn a_kind_change_refits_the_connection_points() {
    let mut doc = Document::default();
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    let ((strip, placed), _) = doc
        .transact("T", |tx| {
            let strip = strip_by_tag(tx, "-X1")?;
            let p = place_named(tx, strip, drop_at(pages[0].1), "1", None)?;
            Ok((strip, p))
        })
        .unwrap();
    let pin2 = |doc: &Document| {
        let s = doc.project().symbol(placed.symbol).unwrap();
        (s.symbol.0.clone(), s.pin_position(1).unwrap())
    };
    let wire_end = |doc: &Document| {
        let w = doc.project().wire(placed.external_wire).unwrap();
        doc.project().endpoint_position(w.from).unwrap()
    };
    assert_eq!(pin2(&doc).1, Point::new(40.0, 64.0));
    doc.transact("Kind", |tx| {
        set_kind(tx, placed.terminal, TerminalKind::Fuse)
    })
    .unwrap();
    let (symbol, at) = pin2(&doc);
    assert_eq!(symbol, "iec/terminals/terminal_fused");
    assert_eq!(at, Point::new(40.0, 72.0));
    assert_eq!(wire_end(&doc), at);
    assert_eq!(
        strip_view(doc.project(), strip).rows[0].state(),
        State::Through
    );
    // And back.
    doc.transact("Kind", |tx| {
        set_kind(tx, placed.terminal, TerminalKind::Feedthrough)
    })
    .unwrap();
    assert_eq!(pin2(&doc).1, Point::new(40.0, 64.0));
    assert_eq!(wire_end(&doc), Point::new(40.0, 64.0));
    // The geometry comes from the library for every built-in kind.
    for kind in [
        TerminalKind::Feedthrough,
        TerminalKind::ProtectiveEarth,
        TerminalKind::Neutral,
        TerminalKind::Fuse,
        TerminalKind::Disconnect,
    ] {
        let key = novo_core::SymbolKey(default_symbol(kind).into());
        assert_eq!(symbol_length(&key).unwrap(), terminal_length(kind));
    }
}

/// Review item 1: when the wire leaves no room for the longer symbol, the
/// change is refused and nothing moves.
#[test]
fn a_kind_change_without_room_is_refused() {
    let mut doc = Document::default();
    let (terminal, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let k = tx.add_device(tag("-K1"), "")?;
            let m = tx.add_device(tag("-M1"), "")?;
            let ks = row_of_pins(tx, page, k, &["14"], 40.0, 20.0)?;
            let ms = row_of_pins(tx, page, m, &["1"], 40.0, 42.0)?;
            let strip = strip_by_tag(tx, "X1")?;
            let t = tx.add_terminal(strip, "1")?;
            let s = tx.place_symbol(
                page,
                default_symbol(TerminalKind::Feedthrough),
                Placement::at(Point::new(40.0, 30.0)),
                terminal_pins(8.0),
                SymbolRole::Terminal { terminals: vec![t] },
            )?;
            tx.connect(Endpoint::pin(ks, 0), Endpoint::pin(s, 0))?;
            // Only 4 mm below the terminal: a fuse terminal needs 8 more.
            tx.connect(Endpoint::pin(s, 1), Endpoint::pin(ms, 0))?;
            Ok(t)
        })
        .unwrap();
    let before = doc.project().clone();
    assert!(
        doc.transact("Kind", |tx| set_kind(tx, terminal, TerminalKind::Fuse))
            .is_err()
    );
    assert_eq!(snapshot(doc.project()), snapshot(&before));
}

/// Review item 2: find and replace refuses empty names and names that are
/// taken, and the preview shows why before anything is applied.
#[test]
fn rename_refuses_empty_and_taken_names() {
    let mut doc = Document::default();
    let ((strip, ids), _) = doc
        .transact("Spares", |tx| {
            let strip = strip_by_tag(tx, "X1")?;
            let ids = add_spares(tx, strip, 3)?;
            tx.update::<novo_core::Terminal>(ids[2], |t| t.name = "21".into())?;
            Ok((strip, ids))
        })
        .unwrap();
    // "1" -> "" empties terminal 1 and turns 21 into 2, which is taken.
    let preview = rename_preview(doc.project(), strip, "1", "");
    let problems: Vec<_> = preview
        .iter()
        .map(|c| (c.old.as_str(), c.problem))
        .collect();
    assert_eq!(
        problems,
        [
            ("1", Some(RenameProblem::Empty)),
            ("21", Some(RenameProblem::Taken(ids[1]))),
        ]
    );
    assert_eq!(
        strings::rename_problem("2", RenameProblem::Taken(ids[1]), "-X1:2"),
        "2 is already used by -X1:2."
    );
    let before = doc.project().clone();
    let err = doc
        .transact("Rename", |tx| rename(tx, strip, "1", ""))
        .unwrap_err();
    assert!(
        matches!(err, ModelError::InvalidValue { field: "name", .. }),
        "{err:?}"
    );
    assert_eq!(snapshot(doc.project()), snapshot(&before));
    let err = doc
        .transact("Rename", |tx| rename(tx, strip, "21", "2"))
        .unwrap_err();
    assert_eq!(err, ModelError::AlreadyExists(ids[1].into()));
    // Two renamed terminals may not end up with the same name either.
    let ((x2, other), _) = doc
        .transact("Strip", |tx| {
            let x2 = strip_by_tag(tx, "X2")?;
            let ids = add_spares(tx, x2, 2)?;
            tx.update::<novo_core::Terminal>(ids[0], |t| t.name = "aa1".into())?;
            tx.update::<novo_core::Terminal>(ids[1], |t| t.name = "a1".into())?;
            Ok((x2, ids))
        })
        .unwrap();
    let preview = rename_preview(doc.project(), x2, "a", "");
    assert_eq!(preview[0].problem, Some(RenameProblem::Taken(other[1])));
    assert_eq!(preview[1].problem, Some(RenameProblem::Taken(other[0])));
    let before = doc.project().clone();
    assert!(
        doc.transact("Rename", |tx| rename(tx, x2, "a", ""))
            .is_err()
    );
    assert_eq!(snapshot(doc.project()), snapshot(&before));
    // A clean rename still works.
    doc.transact("Rename", |tx| rename(tx, strip, "21", "5"))
        .unwrap();
    assert_eq!(doc.project().terminal(ids[2]).unwrap().name, "5");
}

/// Review item 2: `set_level` refuses level 0, a name already on that
/// level, and more levels than a multi-level drawing has.
#[test]
fn set_level_refuses_duplicates_and_missing_levels() {
    let mut doc = Document::default();
    let ((a, b), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let strip = strip_by_tag(tx, "X1")?;
            let a = tx.add_terminal(strip, "1")?;
            let b = tx.add_terminal(strip, "1")?;
            tx.update::<novo_core::Terminal>(b, |t| t.level = 2)?;
            let s = tx.place_symbol(
                page,
                "iec/terminals/terminal_2level",
                Placement::at(Point::new(40.0, 30.0)),
                vec![
                    Pin::new("1", 0.0, 0.0),
                    Pin::new("2", 0.0, 8.0),
                    Pin::new("3", 8.0, 0.0),
                    Pin::new("4", 8.0, 8.0),
                ],
                SymbolRole::Terminal { terminals: vec![a] },
            )?;
            tx.update::<novo_core::SymbolInstance>(s, |s| {
                s.role = SymbolRole::Terminal {
                    terminals: vec![a, b],
                };
                s.bridges = vec![vec![0, 1], vec![2, 3]];
            })?;
            Ok((a, b))
        })
        .unwrap();
    let before = doc.project().clone();
    let err = doc.transact("Level", |tx| set_level(tx, a, 0)).unwrap_err();
    assert!(matches!(
        err,
        ModelError::InvalidValue { field: "level", .. }
    ));
    let err = doc.transact("Level", |tx| set_level(tx, a, 2)).unwrap_err();
    assert_eq!(err, ModelError::AlreadyExists(b.into()));
    let err = doc.transact("Level", |tx| set_level(tx, b, 3)).unwrap_err();
    assert!(matches!(
        err,
        ModelError::InvalidValue { field: "level", .. }
    ));
    assert_eq!(snapshot(doc.project()), snapshot(&before));
}

/// Review item 3: the rule lives in novo-core's typed rule; projects saved
/// with the former property keys are migrated onto it.
#[test]
fn legacy_rule_properties_are_migrated_to_the_core_rule() {
    let mut doc = Document::new(Project::default());
    doc.transact("Old file", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert(LEGACY_SAME_NAME_KEY.into(), "refuse".into());
            i.properties
                .insert(LEGACY_JOIN_LINK_KEY.into(), "jumper".into());
        })
    })
    .unwrap();
    let (changed, _) = doc.transact("Migrate", migrate_legacy_rules).unwrap();
    assert!(changed);
    assert_eq!(
        rules(doc.project()),
        TerminalRules {
            same_name: SameName::Refuse,
            join_link: JoinLink::Jumper,
        }
    );
    assert!(doc.project().info().properties.is_empty());
    let (changed, _) = doc.transact("Migrate", migrate_legacy_rules).unwrap();
    assert!(!changed);
    // One undo step brings the old properties back.
    doc.undo().unwrap();
    assert_eq!(rules(doc.project()).same_name, SameName::Off);
}

#[test]
fn a_pen_wire_gets_a_pe_terminal_named_pen() {
    let mut doc = Document::default();
    let (wire, _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let pen = tx.add_potential("PEN", PotentialKind::Pen)?;
            let m = tx.add_device(tag("-M1"), "")?;
            let f = feed(tx, page, pen, 40.0, 20.0)?;
            let ms = row_of_pins(tx, page, m, &["PEN"], 40.0, 100.0)?;
            tx.connect(Endpoint::pin(f, 0), Endpoint::pin(ms, 0))
        })
        .unwrap();
    let (placed, _) = doc
        .transact("T", |tx| {
            let strip = strip_by_tag(tx, "X1")?;
            place_terminals(tx, strip, &[drop_at(wire)])
        })
        .unwrap();
    let t = doc.project().terminal(placed[0].terminal).unwrap();
    assert_eq!(t.name, "PEN");
    assert_eq!(t.kind, TerminalKind::ProtectiveEarth);
    assert_eq!(
        doc.project().symbol(placed[0].symbol).unwrap().symbol.0,
        "iec/terminals/terminal_pe"
    );
    assert!(check(doc.project(), &doc.project().netlist()).is_empty());
    // A PEN conductor on a feed-through terminal is flagged.
    doc.transact("Kind", |tx| {
        set_kind(tx, placed[0].terminal, TerminalKind::Feedthrough)
    })
    .unwrap();
    let issues = check(doc.project(), &doc.project().netlist());
    assert!(issues.iter().any(|i| matches!(
        &i.kind,
        IssueKind::PotentialDiffersFromKind { potential } if potential == "PEN"
    )));
}

/// PW-A-084: a strip that states its width on the plate grows with its spares.
#[test]
fn spares_widen_a_strip_with_a_stated_width() {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Strip", |tx| {
            let strip = strip_by_tag(tx, "X1")?;
            add_spares(tx, strip, 1)?;
            tx.update::<novo_core::Device>(strip, |d| {
                d.properties
                    .insert("width_mm".into(), novo_core::Value::Float(25.2));
            })?;
            add_spares(tx, strip, 2)?;
            Ok(strip)
        })
        .unwrap();
    let width = &doc.project().device(strip).unwrap().properties["width_mm"];
    assert_eq!(*width, novo_core::Value::Float(35.6));
}
