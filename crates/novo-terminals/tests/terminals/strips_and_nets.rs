//! Part of the former single-file `terminals.rs`; no behaviour change.

use super::*;

#[test]
fn enclosures_decide_the_cabinet_side() {
    // The field has more devices than the cabinet, but +CAB is marked as an
    // enclosure: its side gets the strip. A door inside the cabinet is the
    // same enclosure, so a wire from the door to the cabinet needs no
    // terminal, and a wire from the door to the field gets one on the
    // cabinet's strip.
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            tx.add_structure(tag("+CAB"), "Cabinet", true)?;
            let page = tx.add_page("1")?;
            let k1 = tx.add_device(tag("+CAB-K1"), "")?;
            let s1 = tx.add_device(tag("+CAB+DOOR-S1"), "")?;
            let m: Vec<DeviceId> = (1..=3)
                .map(|i| tx.add_device(tag(&format!("+FLD-M{i}")), ""))
                .collect::<Result<_>>()?;
            let ks = row_of_pins(tx, page, k1, &["2", "4"], 40.0, 20.0)?;
            let ss = row_of_pins(tx, page, s1, &["13", "14"], 120.0, 20.0)?;
            let ms = row_of_pins(tx, page, m[0], &["U1", "V1"], 40.0, 100.0)?;
            row_of_pins(tx, page, m[1], &["U1"], 200.0, 100.0)?;
            row_of_pins(tx, page, m[2], &["U1"], 240.0, 100.0)?;
            let to_field = tx.connect(Endpoint::pin(ks, 0), Endpoint::pin(ms, 0))?;
            let door = tx.connect(Endpoint::pin(ks, 1), Endpoint::pin(ss, 0))?;
            let door_field = tx.connect(Endpoint::pin(ss, 1), Endpoint::pin(ms, 1))?;
            Ok((k1, s1, m[0], to_field, door, door_field))
        })
        .unwrap();
    let (k1, s1, m1, to_field, door, door_field) = ids;
    let found: Vec<_> = suggest_terminals(doc.project())
        .iter()
        .map(|s| (s.wire, s.internal, s.external, s.strip.to_string()))
        .collect();
    assert_eq!(
        found,
        [
            (to_field, k1, m1, "+CAB-X1".into()),
            (door_field, s1, m1, "+CAB-X1".into()),
        ]
    );
    assert!(found.iter().all(|f| f.0 != door));
}

#[test]
fn parallel_wires_restore_from_either_and_doors_count_for_their_cabinet() {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Draw", |tx| {
            tx.add_structure(tag("+CAB1"), "", true)?;
            tx.add_structure(tag("+CAB2"), "", true)?;
            let page = tx.add_page("1")?;
            // +CAB1 has one device of its own and two on its door; +CAB2
            // has two. Counted with the door, +CAB1 is the bigger cabinet.
            let k1 = tx.add_device(tag("+CAB1-K1"), "")?;
            tx.add_device(tag("+CAB1+DOOR-S1"), "")?;
            tx.add_device(tag("+CAB1+DOOR-S2"), "")?;
            let k2 = tx.add_device(tag("+CAB2-K2"), "")?;
            tx.add_device(tag("+CAB2-K3"), "")?;
            let a = row_of_pins(tx, page, k1, &["2"], 40.0, 20.0)?;
            let b = row_of_pins(tx, page, k2, &["1"], 40.0, 100.0)?;
            // Two wires between the same two pins: one connection.
            let first = tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))?;
            let second = tx.connect(Endpoint::pin(b, 0), Endpoint::pin(a, 0))?;
            Ok((k1, first, second))
        })
        .unwrap();
    let (k1, first, second) = ids;
    let found = suggest_terminals(doc.project());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].internal, k1);
    assert_eq!(found[0].strip.to_string(), "+CAB1-X1");
    doc.transact("Decline", |tx| dismiss_suggestion(tx, first))
        .unwrap();
    assert!(suggest_terminals(doc.project()).is_empty());
    doc.transact("Restore", |tx| restore_suggestion(tx, second))
        .unwrap();
    assert_eq!(suggest_terminals(doc.project()).len(), 1);
}

#[test]
fn up_moves_terminals_to_the_next_strip_and_ctrl_up_to_the_lowest_free() {
    let mut doc = Document::default();
    let (ids, _) = doc
        .transact("Strips", |tx| {
            let x1 = strip_by_tag(tx, "-X1")?;
            let x3 = strip_by_tag(tx, "-X3")?;
            let a = tx.add_terminal(x1, "1")?;
            let b = tx.add_terminal(x1, "2")?;
            let c = tx.add_terminal(x1, "3")?;
            // -X3 already uses the name 1.
            tx.add_terminal(x3, "1")?;
            Ok((a, b, c))
        })
        .unwrap();
    let (a, b, c) = ids;
    let name_of = |doc: &Document, t| doc.project().terminal(t).unwrap().name.clone();
    let strip_of = |doc: &Document, t| {
        let s = doc.project().terminal(t).unwrap().strip;
        doc.project().device(s).unwrap().tag.to_string()
    };
    // Up: -X1 to -X2, which does not exist yet and is created.
    doc.transact("Up", |tx| move_to_strip(tx, &[a, b], MoveTo::NextNumber))
        .unwrap();
    assert_eq!(strip_of(&doc, a), "-X2");
    assert_eq!(strip_of(&doc, b), "-X2");
    assert_eq!(strip_of(&doc, c), "-X1");
    // Up again: -X3 already has a terminal 1, so the arrivals take the next free numbers 2 and 3.
    doc.transact("Up", |tx| move_to_strip(tx, &[a, b], MoveTo::NextNumber))
        .unwrap();
    assert_eq!(strip_of(&doc, a), "-X3");
    assert_eq!(name_of(&doc, a), "2");
    assert_eq!(name_of(&doc, b), "3");
    // Down: -X3 back to -X2; below -X1 is refused.
    doc.transact("Down", |tx| move_to_strip(tx, &[a], MoveTo::PreviousNumber))
        .unwrap();
    assert_eq!(strip_of(&doc, a), "-X2");
    doc.transact("Up", |tx| move_to_strip(tx, &[a], MoveTo::NextNumber))
        .unwrap();
    assert!(
        doc.transact("Down", |tx| move_to_strip(tx, &[c], MoveTo::PreviousNumber))
            .is_err()
    );
    // -X2 had nothing left and is gone, so the lowest free number is 2.
    assert!(doc.project().devices().all(|d| d.tag.to_string() != "-X2"));
    doc.transact("Ctrl+Up", |tx| move_to_strip(tx, &[c], MoveTo::LowestFree))
        .unwrap();
    // -X1 is used (by c itself), so the lowest free number is 2.
    assert_eq!(strip_of(&doc, c), "-X2");
    // One undo undoes one move.
    doc.undo().unwrap();
    doc.transact("Ctrl+Up", |tx| move_to_strip(tx, &[a], MoveTo::LowestFree))
        .unwrap();
    assert_eq!(strip_of(&doc, a), "-X2");
    // Terminals of two strips are refused.
    assert!(
        doc.transact("Mixed", |tx| move_to_strip(tx, &[a, c], MoveTo::NextNumber))
            .is_err()
    );
}

#[test]
fn connecting_terminals_jumpers_them_and_changes_their_symbol() {
    use novo_core::SymbolKey;
    let mut doc = Document::default();
    let (ts, _) = doc
        .transact("Strip", |tx| {
            let page = tx.add_page("1")?;
            let strip = strip_by_tag(tx, "-X1")?;
            let mut out = Vec::new();
            for i in 0..3u32 {
                let t = tx.add_terminal(strip, (i + 1).to_string())?;
                let end = SymbolKey("iec/terminals/terminal_end".into());
                let pins = if i == 2 {
                    symbol_pins(&SymbolKey("iec/terminals/terminal".into()))?
                } else {
                    vec![Pin::new("1", 0.0, 0.0)]
                };
                let symbol = if i == 2 {
                    SymbolKey("iec/terminals/terminal".into())
                } else {
                    end
                };
                let s = tx.place_symbol(
                    page,
                    symbol,
                    Placement::at(Point::new(40.0 + 8.0 * f64::from(i), 40.0)),
                    pins,
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                out.push((t, s));
            }
            Ok(out)
        })
        .unwrap();
    let key = |doc: &Document, s| doc.project().symbol(s).unwrap().symbol.0.clone();
    assert!(
        doc.transact("Connect", |tx| connect_terminals(tx, &[ts[0].0]))
            .is_err()
    );
    let (group, _) = doc
        .transact("Connect", |tx| {
            connect_terminals(tx, &[ts[0].0, ts[1].0, ts[2].0])
        })
        .unwrap();
    for (t, _) in &ts {
        assert_eq!(doc.project().terminal(*t).unwrap().jumper, Some(group));
    }
    // One-ended and two-ended drawings each get their connected variant.
    assert_eq!(key(&doc, ts[0].1), "iec/terminals/terminal_end_bridged");
    assert_eq!(key(&doc, ts[2].1), "iec/terminals/terminal_bridged");
    assert_eq!(doc.project().symbol(ts[0].1).unwrap().pins.len(), 1);
    // Disconnecting restores the plain symbols, in one undo step each.
    doc.transact("Disconnect", |tx| {
        set_jumper(tx, &[ts[0].0, ts[1].0, ts[2].0], None)
    })
    .unwrap();
    assert_eq!(key(&doc, ts[0].1), "iec/terminals/terminal_end");
    assert_eq!(key(&doc, ts[2].1), "iec/terminals/terminal");
    // A kind change keeps a one-ended drawing one-ended.
    doc.transact("PE", |tx| {
        set_kind(tx, ts[1].0, TerminalKind::ProtectiveEarth)
    })
    .unwrap();
    assert_eq!(key(&doc, ts[1].1), "iec/terminals/terminal_pe_end");
}

#[test]
fn terminals_on_an_earthed_net_become_pe_and_toggle_back() {
    let mut doc = Document::default();
    let ((a, b, c), _) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
            let x1 = strip_by_tag(tx, "X1")?;
            let mut ids = Vec::new();
            for (i, name) in ["1", "2", "3"].iter().enumerate() {
                let t = tx.add_terminal(x1, *name)?;
                let s = tx.place_symbol(
                    page,
                    "iec/terminals/terminal",
                    Placement::at(Point::new(20.0 * i as f64, 10.0)),
                    terminal_pins(8.0),
                    SymbolRole::Terminal { terminals: vec![t] },
                )?;
                ids.push((t, s));
            }
            let earth = tx.place_symbol(
                page,
                "iec/earth/protective_earth",
                Placement::at(Point::new(0.0, 60.0)),
                vec![Pin::new("PE", 0.0, 0.0)],
                SymbolRole::Unassigned,
            )?;
            tx.connect(Endpoint::pin(ids[0].1, 1), Endpoint::pin(earth, 0))?;
            // Terminal 3 is wired to a PE-defined wire instead.
            let m = tx.add_device(tag("-M1"), "")?;
            let ms = row_of_pins(tx, page, m, &["GND"], 40.0, 100.0)?;
            let wire = tx.connect(Endpoint::pin(ids[2].1, 1), Endpoint::pin(ms, 0))?;
            let pe = named_potential(tx.project(), "PE").unwrap().id;
            tx.set_wire_potential(wire, Some(pe))?;
            Ok((ids[0].0, ids[1].0, ids[2].0))
        })
        .unwrap();
    let (changed, _) = doc.transact("Auto PE", mark_earthed).unwrap();
    assert_eq!(changed, vec![a, c]);
    let kind = |doc: &Document, id| doc.project().terminal(id).unwrap().kind;
    assert_eq!(kind(&doc, a), TerminalKind::ProtectiveEarth);
    assert_eq!(kind(&doc, b), TerminalKind::Feedthrough);
    // The toggle flips a mixed selection to PE, then all back.
    let (k, _) = doc.transact("T", |tx| toggle_pe(tx, &[a, b])).unwrap();
    assert_eq!(k, TerminalKind::ProtectiveEarth);
    let (k, _) = doc.transact("T", |tx| toggle_pe(tx, &[a, b])).unwrap();
    assert_eq!(k, TerminalKind::Feedthrough);
    assert_eq!(kind(&doc, a), TerminalKind::Feedthrough);
    // A toggled-back terminal is an override and stays feed-through.
    assert!(has_pe_override(doc.project(), a));
    let (again, _) = doc.transact("Auto PE", mark_earthed).unwrap();
    assert!(!again.contains(&a));
    // Reset hands it back to the automatic rule, which decides right away.
    doc.transact("Reset", |tx| reset_pe_override(tx, &[a]))
        .unwrap();
    assert_eq!(kind(&doc, a), TerminalKind::ProtectiveEarth);
    let (again, _) = doc.transact("Auto PE", mark_earthed).unwrap();
    assert!(again.is_empty());
}

#[test]
fn connecting_keeps_existing_jumper_groups_and_merges_them() {
    let mut doc = Document::default();
    let (ts, _) = doc
        .transact("Strip", |tx| {
            let strip = strip_by_tag(tx, "-X1")?;
            (1..=5)
                .map(|i| tx.add_terminal(strip, i.to_string()))
                .collect::<Result<Vec<_>>>()
        })
        .unwrap();
    let jumper = |doc: &Document, t| doc.project().terminal(t).unwrap().jumper;
    // 1+2 and 4+5 are already bridged.
    doc.transact("Bridge", |tx| set_jumper(tx, &[ts[0], ts[1]], Some(1)))
        .unwrap();
    doc.transact("Bridge", |tx| set_jumper(tx, &[ts[3], ts[4]], Some(2)))
        .unwrap();
    // Connecting 2 and 3 grows group 1: 1 stays bridged to 2, and 3 joins.
    doc.transact("Connect", |tx| connect_terminals(tx, &[ts[1], ts[2]]))
        .unwrap();
    assert_eq!(
        [0, 1, 2, 3, 4].map(|i| jumper(&doc, ts[i])),
        [Some(1), Some(1), Some(1), Some(2), Some(2)]
    );
    // Connecting 3 and 4 merges the two groups into the lower one.
    doc.transact("Connect", |tx| connect_terminals(tx, &[ts[2], ts[3]]))
        .unwrap();
    assert!((0..5).all(|i| jumper(&doc, ts[i]) == Some(1)));
}

/// Four wires leave the cabinet: L1, +24 V, PE and one with no potential.
fn boundary_with_potentials(doc: &mut Document) {
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("+CAB-K1"), "")?;
        let m1 = tx.add_device(tag("+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["1", "2", "3", "4"], 40.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["U", "V", "W", "PE"], 40.0, 100.0)?;
        let wires: Vec<WireId> = (0..4)
            .map(|i| tx.connect(Endpoint::pin(ks, i), Endpoint::pin(ms, i)))
            .collect::<Result<_>>()?;
        tx.assign_potentials(
            &wires[..3],
            vec![
                novo_core::PotentialSpec::new("L1", PotentialKind::Line, Some(400.0)),
                novo_core::PotentialSpec::new("+24V", PotentialKind::DcPositive, Some(24.0)),
                novo_core::PotentialSpec::new("PE", PotentialKind::ProtectiveEarth, None),
            ],
        )?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn proposals_split_by_power_control_and_earth_per_location() {
    let mut doc = Document::default();
    boundary_with_potentials(&mut doc);
    assert_eq!(grouping(doc.project()), Grouping::ByClass);
    let suggestions = suggest_terminals(doc.project());
    let by_class: Vec<(StripClass, String)> = suggestions
        .iter()
        .map(|s| (s.class, s.strip.to_string()))
        .collect();
    assert_eq!(
        by_class,
        vec![
            (StripClass::Power, "+CAB-X1".into()),
            (StripClass::Control, "+CAB-X2".into()),
            (StripClass::Earth, "+CAB-X4".into()),
            // No potential yet: stays on the first strip.
            (StripClass::Unassigned, "+CAB-X1".into()),
        ]
    );
    assert_eq!(
        summarize_suggestions(&suggestions),
        "2 terminals on +CAB-X1, 1 terminal on +CAB-X2, 1 terminal on +CAB-X4"
    );
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    let names: Vec<(String, Vec<String>)> = strips(doc.project())
        .into_iter()
        .map(|s| {
            let tag = doc.project().device(s).unwrap().tag.to_string();
            (tag, names_of(doc.project(), s))
        })
        .collect();
    assert!(names.contains(&("+CAB-X4".into(), vec!["PE".into()])));
    assert!(names.contains(&("+CAB-X2".into(), vec!["1".into()])));
}

#[test]
fn the_single_strip_setting_keeps_one_strip_and_is_one_undo_step() {
    let mut doc = Document::default();
    boundary_with_potentials(&mut doc);
    doc.transact("Grouping", |tx| set_grouping(tx, Grouping::Single))
        .unwrap();
    assert_eq!(grouping(doc.project()), Grouping::Single);
    let suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 4);
    assert!(suggestions.iter().all(|s| s.strip.to_string() == "+CAB-X1"));
    // The explicit variant ignores the saved setting.
    assert_eq!(
        suggest_terminals_with(doc.project(), Grouping::ByClass)
            .iter()
            .map(|s| s.strip.to_string())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3
    );
    doc.undo().unwrap();
    assert_eq!(grouping(doc.project()), Grouping::ByClass);
}

#[test]
fn an_extra_low_voltage_signal_potential_is_control_and_a_high_one_is_power() {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("+CAB-K1"), "")?;
        let m1 = tx.add_device(tag("+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["1", "2", "3"], 40.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["1", "2", "3"], 40.0, 100.0)?;
        let wires: Vec<WireId> = (0..3)
            .map(|i| tx.connect(Endpoint::pin(ks, i), Endpoint::pin(ms, i)))
            .collect::<Result<_>>()?;
        tx.assign_potentials(
            &wires,
            vec![
                novo_core::PotentialSpec::new("S230", PotentialKind::Signal, Some(230.0)),
                novo_core::PotentialSpec::new("S24", PotentialKind::Signal, Some(24.0)),
                novo_core::PotentialSpec::new("IO", PotentialKind::Signal, None),
            ],
        )?;
        Ok(())
    })
    .unwrap();
    let classes: Vec<StripClass> = suggest_terminals(doc.project())
        .iter()
        .map(|s| s.class)
        .collect();
    assert_eq!(
        classes,
        vec![StripClass::Power, StripClass::Control, StripClass::Signal]
    );
}

#[test]
fn a_dc_rail_above_120_volts_is_power_and_one_without_voltage_is_control() {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("+CAB-K1"), "")?;
        let m1 = tx.add_device(tag("+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["1", "2", "3", "4"], 40.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["1", "2", "3", "4"], 40.0, 100.0)?;
        let wires: Vec<WireId> = (0..4)
            .map(|i| tx.connect(Endpoint::pin(ks, i), Endpoint::pin(ms, i)))
            .collect::<Result<_>>()?;
        tx.assign_potentials(
            &wires,
            vec![
                novo_core::PotentialSpec::new("+230V", PotentialKind::DcPositive, Some(230.0)),
                novo_core::PotentialSpec::new("-600V", PotentialKind::DcNegative, Some(-600.0)),
                novo_core::PotentialSpec::new("+24V", PotentialKind::DcPositive, Some(24.0)),
                novo_core::PotentialSpec::new("DC", PotentialKind::DcPositive, None),
            ],
        )?;
        Ok(())
    })
    .unwrap();
    let classes: Vec<StripClass> = suggest_terminals(doc.project())
        .iter()
        .map(|s| s.class)
        .collect();
    assert_eq!(
        classes,
        vec![
            StripClass::Power,
            StripClass::Power,
            StripClass::Control,
            StripClass::Control
        ]
    );
}
