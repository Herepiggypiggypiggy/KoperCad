//! Part of the former single-file `terminals.rs`; no behaviour change.

use super::*;

#[test]
fn a_drag_across_motor_wires_places_a_numbered_strip_in_one_step() {
    let mut doc = Document::default();
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let before = doc.project().clone();
    let (strip, _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_in_use(tx, motor.page)?;
            let d = drops(&motor.wires, 60.0, tx.project());
            place_terminals(tx, strip, &d)?;
            Ok(strip)
        })
        .unwrap();
    let view = strip_view(doc.project(), strip);
    assert_eq!(view.tag, "-X1");
    let names: Vec<_> = view.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["1", "2", "3", "PE"]);
    let kinds: Vec<_> = view.rows.iter().map(|r| r.kind).collect();
    assert_eq!(kinds[..3], [TerminalKind::Feedthrough; 3]);
    assert_eq!(kinds[3], TerminalKind::ProtectiveEarth);
    for (row, (int, ext)) in view.rows.iter().zip([
        ("-K1:2", "-M1:U1"),
        ("-K1:4", "-M1:V1"),
        ("-K1:6", "-M1:W1"),
        ("PE", "-M1:PE"),
    ]) {
        assert_eq!(row.state(), State::Through, "{}", row.name);
        assert_eq!(row.external_targets()[0].designation, ext);
        assert_eq!(row.internal_targets()[0].designation, int);
        assert_eq!(row.build.clamps, 1);
    }
    // The PE terminal is drawn with the PE symbol.
    let pe_symbol = &view.rows[3].occurrences[0].symbol;
    assert_eq!(
        doc.project().symbol(*pe_symbol).unwrap().symbol.0,
        "iec/terminals/terminal_pe"
    );
    // Contactor and motor are still connected, now through the terminals.
    let net = doc.project().netlist();
    let k = doc
        .project()
        .symbols()
        .find(|s| s.symbol.0 == "test/block")
        .unwrap()
        .id;
    let m = doc
        .project()
        .symbols()
        .filter(|s| s.symbol.0 == "test/block")
        .last()
        .unwrap()
        .id;
    assert!(net.connected(Endpoint::pin(k, 0), Endpoint::pin(m, 0)));
    // The pins sit exactly on the old wire line.
    for row in &view.rows {
        let s = doc.project().symbol(row.occurrences[0].symbol).unwrap();
        let p1 = s.pin_position(0).unwrap();
        let p2 = s.pin_position(1).unwrap();
        assert_eq!(p1.x, p2.x);
        assert_eq!(p1.y, 56.0);
        assert_eq!(p2.y, 64.0);
    }
    // One undo step removes all of it.
    doc.undo().unwrap();
    assert_eq!(doc.project().terminals().count(), 0);
    assert_eq!(doc.project().wires().count(), before.wires().count());
}

#[test]
fn a_terminal_dropped_near_the_far_end_keeps_its_sides() {
    // The motor wires run 80 mm down from -K1 to -M1; a drop close to the
    // motor still has -K1 on pin 1 (internal) and -M1 on pin 2 (external),
    // and no wire runs through the terminal.
    let mut doc = Document::default();
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let ((strip, placed), _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_in_use(tx, motor.page)?;
            let d = drops(&motor.wires, 92.0, tx.project());
            Ok((strip, place_terminals(tx, strip, &d)?))
        })
        .unwrap();
    let p = doc.project();
    let view = strip_view(p, strip);
    for (row, (int, ext)) in view.rows.iter().zip([
        ("-K1:2", "-M1:U1"),
        ("-K1:4", "-M1:V1"),
        ("-K1:6", "-M1:W1"),
        ("PE", "-M1:PE"),
    ]) {
        assert_eq!(row.internal_targets()[0].designation, int);
        assert_eq!(row.external_targets()[0].designation, ext);
    }
    for t in &placed {
        let s = p.symbol(t.symbol).unwrap();
        let (top, bottom) = (s.pin_position(0).unwrap(), s.pin_position(1).unwrap());
        assert!(top.y < bottom.y);
        // Each wire ends on the pin it reaches without crossing the symbol.
        let int = p.wire(t.internal_wire).unwrap();
        assert_eq!(int.to, Endpoint::pin(t.symbol, 0));
        assert!(p.endpoint_position(int.from).unwrap().y <= top.y);
        let ext = p.wire(t.external_wire).unwrap();
        assert_eq!(ext.from, Endpoint::pin(t.symbol, 1));
        assert!(p.endpoint_position(ext.to).unwrap().y >= bottom.y);
    }
}

#[test]
fn numbers_stay_unique_and_continuous() {
    let mut doc = Document::default();
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let (strip, _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_by_tag(tx, "X2")?;
            let d = drops(&motor.wires[..3], 60.0, tx.project());
            place_terminals(tx, strip, &d)?;
            Ok(strip)
        })
        .unwrap();
    // Remove terminal 2; the next one fills the gap.
    let two = doc
        .project()
        .terminals_of_strip(strip)
        .iter()
        .find(|t| t.name == "2")
        .unwrap()
        .id;
    doc.transact("Remove", |tx| tx.remove(two)).unwrap();
    assert_eq!(next_free_number(doc.project(), strip), "2");
    doc.transact("Spares", |tx| add_spares(tx, strip, 2))
        .unwrap();
    let view = strip_view(doc.project(), strip);
    let names: Vec<_> = view.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["1", "3", "2", "4"]);
    assert!(view.rows[2].is_spare());
    // Renumber in strip order.
    doc.transact("Renumber", |tx| renumber(tx, strip)).unwrap();
    let view = strip_view(doc.project(), strip);
    let names: Vec<_> = view.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["1", "2", "3", "4"]);
    assert_eq!(view.rows[1].external_targets()[0].designation, "-M1:W1");
}

/// Two pages, each with one wire from `-K1` / `-K2` down to `-M1` / `-M2`.
pub(super) fn two_pages(tx: &mut Tx<'_>) -> Result<[(PageId, WireId); 2]> {
    let mut out = Vec::new();
    for i in 1..=2 {
        let page = tx.add_page(i.to_string())?;
        let k = tx.add_device(tag(&format!("-K{i}")), "")?;
        let m = tx.add_device(tag(&format!("-M{i}")), "")?;
        let ks = row_of_pins(tx, page, k, &["14"], 40.0, 20.0)?;
        let ms = row_of_pins(tx, page, m, &["1"], 40.0, 100.0)?;
        out.push((
            page,
            tx.connect(Endpoint::pin(ks, 0), Endpoint::pin(ms, 0))?,
        ));
    }
    Ok(out.try_into().unwrap())
}

#[test]
fn same_name_on_two_pages_joins_into_one_terminal() {
    let mut doc = Document::default();
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    let (placed, _) = doc
        .transact("Terminals", |tx| {
            let strip = strip_by_tag(tx, "-X2")?;
            let a = place_named(
                tx,
                strip,
                Drop {
                    wire: pages[0].1,
                    at: Point::new(40.0, 60.0),
                },
                "1",
                None,
            )?;
            let b = place_named(
                tx,
                strip,
                Drop {
                    wire: pages[1].1,
                    at: Point::new(40.0, 60.0),
                },
                "1",
                None,
            )?;
            Ok((strip, a, b))
        })
        .unwrap();
    let (strip, a, b) = placed;
    assert!(!a.joined);
    assert!(b.joined);
    assert_eq!(a.terminal, b.terminal);
    let view = strip_view(doc.project(), strip);
    assert_eq!(view.rows.len(), 1);
    let row = &view.rows[0];
    assert_eq!(row.occurrences.len(), 2);
    let int: Vec<_> = row
        .internal_targets()
        .iter()
        .map(|t| t.designation.clone())
        .collect();
    let ext: Vec<_> = row
        .external_targets()
        .iter()
        .map(|t| t.designation.clone())
        .collect();
    assert_eq!(int, ["-K1:14", "-K2:14"]);
    assert_eq!(ext, ["-M1:1", "-M2:1"]);
    // Built from two 1-in/1-out clamps and a connector.
    assert_eq!(
        row.build,
        Build {
            clamps: 2,
            links: 1,
            link: JoinLink::Connector
        }
    );
    // Electrically one node across the pages.
    let net = doc.project().netlist();
    assert!(net.connected(Endpoint::pin(a.symbol, 0), Endpoint::pin(b.symbol, 1)));
    // The rule is spelled out.
    let why = explain(doc.project(), a.terminal).join(" ");
    assert!(why.contains("drawn 2 times (pages 1, 2)"), "{why}");
    assert!(why.contains("2 clamps linked by 1 connector"), "{why}");
    assert!(
        check(doc.project(), &net).is_empty(),
        "{:?}",
        check(doc.project(), &net)
    );
    // The screen shows it as one line.
    let text = screen(doc.project(), strip).to_text();
    assert!(
        text.contains("-K1:14, -K2:14 | 1        | -M1:1, -M2:1"),
        "{text}"
    );
    assert_eq!(
        screen(doc.project(), strip).rows[0].build,
        "2 clamps + 1 connector"
    );
}
