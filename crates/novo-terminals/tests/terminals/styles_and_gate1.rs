//! Part of the former single-file `terminals.rs`; no behaviour change.

use super::*;

#[test]
fn one_style_per_kind_changes_every_terminal() {
    let mut doc = Document::default();
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let ((strip, part), _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_in_use(tx, motor.page)?;
            let d = drops(&motor.wires[..3], 60.0, tx.project());
            place_terminals(tx, strip, &d)?;
            let part = tx.add_part("Phoenix Contact", "3209510")?;
            Ok((strip, part))
        })
        .unwrap();
    // A symbol the library does not know is refused.
    let unknown = Style {
        symbol: "iec/terminals/terminal_2".into(),
        part: Some(part),
    };
    assert!(
        doc.transact("Style", |tx| {
            set_strip_style(tx, strip, TerminalKind::Feedthrough, &unknown)
        })
        .is_err()
    );
    // A longer symbol: the connection points are refitted, pin 2 moves down
    // the wire and the wire still ends on it.
    let style = Style {
        symbol: "iec/terminals/terminal_disconnect".into(),
        part: Some(part),
    };
    doc.transact("Style", |tx| {
        set_strip_style(tx, strip, TerminalKind::Feedthrough, &style)
    })
    .unwrap();
    let view = strip_view(doc.project(), strip);
    for row in &view.rows {
        assert_eq!(row.part, Some(part));
        let s = doc.project().symbol(row.occurrences[0].symbol).unwrap();
        assert_eq!(s.symbol.0, "iec/terminals/terminal_disconnect");
        assert_eq!(s.pin_position(0).unwrap().y, 56.0);
        assert_eq!(s.pin_position(1).unwrap().y, 72.0);
        let ext = doc
            .project()
            .wire(row.occurrences[0].external.wires[0])
            .unwrap();
        assert_eq!(doc.project().endpoint_position(ext.from).unwrap().y, 72.0);
    }
    assert!(overrides(doc.project(), strip).is_empty());
    // One terminal overridden on purpose is listed, and the check says so.
    let one = view.rows[1].terminals[0];
    doc.transact("Override", |tx| {
        tx.set_property(one, "symbol", Some("x/odd".into()))
    })
    .unwrap();
    assert_eq!(overrides(doc.project(), strip), [one]);
    let issues = check(doc.project(), &doc.project().netlist());
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].kind, IssueKind::StyleOverride);
    assert_eq!(issues[0].severity, Severity::Info);
    doc.transact("Clear", |tx| clear_override(tx, one)).unwrap();
    assert!(overrides(doc.project(), strip).is_empty());
    // A terminal's own article is the core `Terminal.part`: it overrides
    // the strip's part, is listed as an override and is cleared with it.
    let other = view.rows[2].terminals[0];
    let (own, _) = doc
        .transact("Own part", |tx| {
            let own = tx.add_part("Weidmüller", "1020000000")?;
            tx.update::<novo_core::Terminal>(other, |t| t.part = Some(own))?;
            Ok(own)
        })
        .unwrap();
    assert_eq!(style_of(doc.project(), other).unwrap().part, Some(own));
    assert_eq!(terminal_part(doc.project(), other), Some(own));
    assert_eq!(overrides(doc.project(), strip), [other]);
    doc.transact("Clear", |tx| clear_override(tx, other))
        .unwrap();
    assert_eq!(doc.project().terminal(other).unwrap().part, None);
    // A part property left by an older script is tidied away too.
    doc.transact("Old part", |tx| {
        tx.set_property(other, "part", Some(Value::Int(1)))
    })
    .unwrap();
    doc.transact("Clear", |tx| clear_override(tx, other))
        .unwrap();
    assert!(
        !doc.project()
            .terminal(other)
            .unwrap()
            .properties
            .contains_key("part")
    );
    assert_eq!(terminal_part(doc.project(), other), Some(part));
    assert!(overrides(doc.project(), strip).is_empty());
}

#[test]
fn jumpers_and_reorder() {
    let mut doc = Document::default();
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let (strip, _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_in_use(tx, motor.page)?;
            let d = drops(&motor.wires[..3], 60.0, tx.project());
            place_terminals(tx, strip, &d)?;
            Ok(strip)
        })
        .unwrap();
    let ids: Vec<_> = doc
        .project()
        .terminals_of_strip(strip)
        .iter()
        .map(|t| t.id)
        .collect();
    doc.transact("Reorder", |tx| reorder(tx, strip, &[ids[2], ids[0]]))
        .unwrap();
    let names: Vec<_> = strip_view(doc.project(), strip)
        .rows
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(names, ["3", "1", "2"]);
    let j = free_jumper(doc.project(), strip);
    doc.transact("Jumper", |tx| set_jumper(tx, &ids[..2], Some(j)))
        .unwrap();
    assert!(
        explain(doc.project(), ids[0])
            .iter()
            .any(|l| l == "Jumpered to 2 (jumper 1).")
    );
    assert_eq!(free_jumper(doc.project(), strip), 2);
}

#[test]
fn terminal_symbol_geometry_matches_the_library() {
    let library = novo_symbols::Library::builtin().unwrap();
    for kind in [
        TerminalKind::Feedthrough,
        TerminalKind::ProtectiveEarth,
        TerminalKind::Neutral,
        TerminalKind::Fuse,
        TerminalKind::Disconnect,
    ] {
        let symbol = library.get(default_symbol(kind)).unwrap();
        let pins = terminal_pins(terminal_length(kind));
        assert_eq!(symbol.connections.len(), pins.len(), "{kind:?}");
        for (c, p) in symbol.connections.iter().zip(&pins) {
            assert_eq!(c.id, p.name);
            assert_eq!((c.at[0], c.at[1]), (p.offset.x, p.offset.y), "{kind:?}");
        }
    }
}

#[test]
fn gate1_terminal_screen_generates_with_no_manual_drawing() {
    let mut doc = Document::default();
    let starter = novo_tests::motor_starter(&mut doc).unwrap();
    let project = doc.project();
    assert_eq!(strips(project), [starter.x1]);
    let s = screen(project, starter.x1);
    assert_eq!(s.tag, "=A1+CAB-X1");
    let rows: Vec<_> = s
        .rows
        .iter()
        .map(|r| {
            (
                r.internal.join(","),
                r.terminal.as_str(),
                r.external.join(","),
                r.cables.join(","),
            )
        })
        .collect();
    assert_eq!(
        rows[0],
        (
            "=A1+CAB-F2:2".into(),
            "1",
            "=A1+FLD-M1:U1".into(),
            "=A1-W1 BK".into()
        )
    );
    assert_eq!(rows[3].1, "PE");
    assert_eq!(rows[3].0, "PE");
    assert_eq!(rows[3].2, "=A1+FLD-M1:PE");
    let text = s.to_text();
    assert!(text.starts_with("Terminal strip =A1+CAB-X1\n"), "{text}");
    assert_eq!(text.lines().count(), 2 + 1 + 4);
}

#[test]
fn gate1_checks_are_clean() {
    let mut doc = Document::default();
    let starter = novo_tests::motor_starter(&mut doc).unwrap();
    // The fixture's X1:PE is a protective earth terminal, so nothing is
    // flagged.
    let pe = &doc.project().terminals_of_strip(starter.x1)[3];
    assert_eq!(pe.kind, TerminalKind::ProtectiveEarth);
    let issues = check(doc.project(), &doc.project().netlist());
    let messages: Vec<_> = issues.iter().map(|i| &i.message).collect();
    assert!(issues.is_empty(), "{messages:?}");
}
