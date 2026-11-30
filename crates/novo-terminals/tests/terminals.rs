//! WS-11 acceptance: WORKFLOW.md J5 plus the "Lessons from EPLAN" rows on
//! terminals.

use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, JoinLink, ModelError, PageId, Pin, Placement, Point,
    PotentialKind, Project, Result, SameName, SymbolId, SymbolRole, TerminalKind, TerminalRules,
    Tx, Value, WireId,
};
use novo_terminals::*;

/// The records an edit could touch, to show a refused edit changed nothing.
fn snapshot(
    p: &Project,
) -> (
    Vec<novo_core::Terminal>,
    Vec<novo_core::SymbolInstance>,
    Vec<novo_core::Wire>,
) {
    (
        p.terminals().cloned().collect(),
        p.symbols().cloned().collect(),
        p.wires().cloned().collect(),
    )
}

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

/// A device symbol with pins in a row at `y`, 8 mm apart.
fn row_of_pins(
    tx: &mut Tx<'_>,
    page: PageId,
    device: DeviceId,
    names: &[&str],
    x: f64,
    y: f64,
) -> Result<SymbolId> {
    let pins = names
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, 8.0 * i as f64, 0.0))
        .collect();
    tx.place_symbol(
        page,
        "test/block",
        Placement::at(Point::new(x, y)),
        pins,
        SymbolRole::Device { device, main: true },
    )
}

fn feed(
    tx: &mut Tx<'_>,
    page: PageId,
    potential: novo_core::PotentialId,
    x: f64,
    y: f64,
) -> Result<SymbolId> {
    tx.place_symbol(
        page,
        "iec/connectivity/potential_feed",
        Placement::at(Point::new(x, y)),
        vec![Pin::new("1", 0.0, 0.0)],
        SymbolRole::PotentialFeed { potential },
    )
}

struct Motor {
    page: PageId,
    wires: Vec<WireId>,
}

/// Contactor `-K1` at y = 20 wired straight down to motor `-M1` at y = 100:
/// L1, L2, L3 and PE, x = 40, 48, 56, 64.
fn motor_circuit(tx: &mut Tx<'_>) -> Result<Motor> {
    let page = tx.add_page("1")?;
    let pe = tx.add_potential("PE", PotentialKind::ProtectiveEarth)?;
    let l1 = tx.add_potential("L1", PotentialKind::Line)?;
    let k1 = tx.add_device(tag("-K1"), "Contactor")?;
    let m1 = tx.add_device(tag("-M1"), "Motor")?;
    let k = row_of_pins(tx, page, k1, &["2", "4", "6"], 40.0, 20.0)?;
    let m = row_of_pins(tx, page, m1, &["U1", "V1", "W1", "PE"], 40.0, 100.0)?;
    let pe_feed = feed(tx, page, pe, 64.0, 20.0)?;
    let l1_feed = feed(tx, page, l1, 40.0, 10.0)?;
    tx.connect(Endpoint::pin(l1_feed, 0), Endpoint::pin(k, 0))?;
    let mut wires = Vec::new();
    for i in 0..3u16 {
        wires.push(tx.connect(Endpoint::pin(k, i), Endpoint::pin(m, i))?);
    }
    wires.push(tx.connect(Endpoint::pin(pe_feed, 0), Endpoint::pin(m, 3))?);
    Ok(Motor { page, wires })
}

fn drops(wires: &[WireId], y: f64, project: &Project) -> Vec<Drop> {
    wires
        .iter()
        .map(|&w| {
            let x = project
                .endpoint_position(project.wire(w).unwrap().from)
                .unwrap()
                .x;
            Drop {
                wire: w,
                at: Point::new(x, y),
            }
        })
        .collect()
}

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
fn two_pages(tx: &mut Tx<'_>) -> Result<[(PageId, WireId); 2]> {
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

fn drop_at(wire: WireId) -> Drop {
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

#[test]
fn wires_crossing_a_location_boundary_get_suggested_terminals() {
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
        let k2 = tx.add_device(tag("=A1+CAB-K2"), "")?;
        let m1 = tx.add_device(tag("=A1+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["2", "4"], 40.0, 20.0)?;
        let k2s = row_of_pins(tx, page, k2, &["A1"], 80.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["U1", "V1"], 40.0, 100.0)?;
        tx.connect(Endpoint::pin(ks, 0), Endpoint::pin(ms, 0))?;
        tx.connect(Endpoint::pin(ms, 1), Endpoint::pin(ks, 1))?;
        // Inside the cabinet: no terminal needed.
        tx.connect(Endpoint::pin(ks, 1), Endpoint::pin(k2s, 0))?;
        Ok(())
    })
    .unwrap();
    let suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 2);
    assert!(
        suggestions
            .iter()
            .all(|s| s.strip.to_string() == "=A1+CAB-X1")
    );
    assert_eq!(suggestions[0].at, Point::new(40.0, 60.0));
    assert_eq!(
        summarize_suggestions(&suggestions),
        "2 terminals on =A1+CAB-X1"
    );
    let (placed, _) = doc
        .transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    assert_eq!(placed.len(), 2);
    let strip = strips(doc.project())[0];
    let s = screen(doc.project(), strip);
    let rows: Vec<_> = s
        .rows
        .iter()
        .map(|r| {
            (
                r.internal.join(","),
                r.terminal.clone(),
                r.external.join(","),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("=A1+CAB-K1:2".into(), "1".into(), "=A1+FLD-M1:U1".into()),
            ("=A1+CAB-K1:4".into(), "2".into(), "=A1+FLD-M1:V1".into()),
        ]
    );
    // Accepted terminals end the suggestions.
    assert!(suggest_terminals(doc.project()).is_empty());
}

#[test]
fn wires_through_junctions_get_one_terminal_where_they_leave() {
    // One cabinet contact feeds two field motors through a junction: the
    // terminal goes on the wire from the contact to the junction, once.
    let mut doc = Document::default();
    let (feed, k1, m1, back, k2, through, out, k5, m3) = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
            let m1 = tx.add_device(tag("=A1+FLD-M1"), "")?;
            let m2 = tx.add_device(tag("=A1+FLD-M2"), "")?;
            let ks = row_of_pins(tx, page, k1, &["2"], 40.0, 20.0)?;
            let m1s = row_of_pins(tx, page, m1, &["U1"], 40.0, 100.0)?;
            let m2s = row_of_pins(tx, page, m2, &["U1"], 80.0, 100.0)?;
            let j = tx.add_junction(page, Point::new(40.0, 60.0))?;
            let feed = tx.connect(Endpoint::pin(ks, 0), Endpoint::junction(j))?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(m1s, 0))?;
            tx.connect(Endpoint::junction(j), Endpoint::pin(m2s, 0))?;
            // Two cabinet contacts joined at a junction, one wire out to
            // the field: the terminal goes on the wire that leaves.
            let k2 = tx.add_device(tag("=A1+CAB-K2"), "")?;
            let k3 = tx.add_device(tag("=A1+CAB-K3"), "")?;
            let k2s = row_of_pins(tx, page, k2, &["4"], 120.0, 20.0)?;
            let k3s = row_of_pins(tx, page, k3, &["4"], 160.0, 20.0)?;
            let m1v = row_of_pins(tx, page, m1, &["V1"], 120.0, 100.0)?;
            let j2 = tx.add_junction(page, Point::new(120.0, 40.0))?;
            tx.connect(Endpoint::pin(k2s, 0), Endpoint::junction(j2))?;
            tx.connect(Endpoint::pin(k3s, 0), Endpoint::junction(j2))?;
            let back = tx.connect(Endpoint::junction(j2), Endpoint::pin(m1v, 0))?;
            // Cabinet only, through a junction: nothing to suggest.
            let k4 = tx.add_device(tag("=A1+CAB-K4"), "")?;
            let k4s = row_of_pins(tx, page, k4, &["A1"], 200.0, 20.0)?;
            let j3 = tx.add_junction(page, Point::new(200.0, 40.0))?;
            tx.connect(Endpoint::pin(k4s, 0), Endpoint::junction(j3))?;
            tx.connect(Endpoint::junction(j3), Endpoint::pin(k3s, 0))?;
            // A junction with just two wires passes the connection
            // through: still one terminal, on the cabinet side.
            let k5 = tx.add_device(tag("=A1+CAB-K5"), "")?;
            let m3 = tx.add_device(tag("=A1+FLD-M3"), "")?;
            let k5s = row_of_pins(tx, page, k5, &["2"], 240.0, 20.0)?;
            let m3s = row_of_pins(tx, page, m3, &["U1"], 240.0, 100.0)?;
            let j4 = tx.add_junction(page, Point::new(240.0, 60.0))?;
            let through = tx.connect(Endpoint::pin(k5s, 0), Endpoint::junction(j4))?;
            let out = tx.connect(Endpoint::junction(j4), Endpoint::pin(m3s, 0))?;
            Ok((feed, k1, m1, back, k2, through, out, k5, m3))
        })
        .unwrap()
        .0;
    let suggestions = suggest_terminals(doc.project());
    let found: Vec<_> = suggestions
        .iter()
        .map(|s| (s.wire, s.internal, s.external, s.strip.to_string()))
        .collect();
    let m2 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string() == "=A1+FLD-M2")
        .unwrap()
        .id;
    assert_eq!(
        found,
        [
            (feed, k1, m1.min(m2), "=A1+CAB-X1".into()),
            (back, k2, m1, "=A1+CAB-X1".into()),
            (through, k5, m3, "=A1+CAB-X1".into()),
        ]
    );
    // Declining it declines the connection: the field-side wire does not
    // take its place.
    doc.transact("Decline", |tx| dismiss_suggestion(tx, through))
        .unwrap();
    assert!(
        suggest_terminals(doc.project())
            .iter()
            .all(|s| s.internal != k5)
    );
    assert!(
        doc.project()
            .is_dismissed(DISMISS_KEY, &[novo_core::AnyId::from(through)])
    );
    doc.undo().unwrap();
    // A decline on any wire of the connection counts, so one recorded on
    // the field-side wire (an edit may change which wire is chosen) holds.
    doc.transact("Decline", |tx| dismiss_suggestion(tx, out))
        .unwrap();
    assert!(
        suggest_terminals(doc.project())
            .iter()
            .all(|s| s.internal != k5)
    );
    // Restoring from another wire of the connection (the chosen one, as a
    // list of declines would) brings the connection back.
    doc.transact("Restore", |tx| restore_suggestion(tx, through))
        .unwrap();
    assert_eq!(suggest_terminals(doc.project()), suggestions);
    assert_eq!(doc.project().dismissals().count(), 0);
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    assert!(suggest_terminals(doc.project()).is_empty());
}

#[test]
fn accepting_all_numbers_terminals_in_drawing_order() {
    // Wires drawn right to left, and suggestions handed over in reverse:
    // the terminals are still numbered left to right.
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
        let m1 = tx.add_device(tag("=A1+FLD-M1"), "")?;
        let ks = row_of_pins(tx, page, k1, &["2", "4", "6"], 40.0, 20.0)?;
        let ms = row_of_pins(tx, page, m1, &["U1", "V1", "W1"], 40.0, 100.0)?;
        for i in [2u16, 0, 1] {
            tx.connect(Endpoint::pin(ks, i), Endpoint::pin(ms, i))?;
        }
        Ok(())
    })
    .unwrap();
    let mut suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 3);
    suggestions.reverse();
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    let strip = strips(doc.project())[0];
    let rows: Vec<(String, String)> = screen(doc.project(), strip)
        .rows
        .iter()
        .map(|r| (r.terminal.clone(), r.external.join(",")))
        .collect();
    assert_eq!(
        rows,
        [
            ("1", "=A1+FLD-M1:U1"),
            ("2", "=A1+FLD-M1:V1"),
            ("3", "=A1+FLD-M1:W1"),
        ]
        .map(|(t, e)| (t.to_string(), e.to_string()))
    );
}

#[test]
fn accepting_all_numbers_horizontal_wires_of_any_length_top_to_bottom() {
    // Review of #64: a column of horizontal wires to field devices at
    // different distances numbered by the wires' midpoints (2, 1, 3).
    let mut doc = Document::default();
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("=A1+CAB-K1"), "")?;
        let ks = tx.place_symbol(
            page,
            "test/block",
            Placement::at(Point::new(40.0, 20.0)),
            vec![
                Pin::new("2", 0.0, 0.0),
                Pin::new("4", 0.0, 8.0),
                Pin::new("6", 0.0, 16.0),
            ],
            SymbolRole::Device {
                device: k1,
                main: true,
            },
        )?;
        for (i, x) in [200.0, 180.0, 220.0].into_iter().enumerate() {
            let m = tx.add_device(tag(&format!("=A1+FLD-M{}", i + 1)), "")?;
            let y = 20.0 + 8.0 * i as f64;
            let ms = row_of_pins(tx, page, m, &["1"], x, y)?;
            tx.connect(Endpoint::pin(ks, i as u16), Endpoint::pin(ms, 0))?;
        }
        Ok(())
    })
    .unwrap();
    let suggestions = suggest_terminals(doc.project());
    assert_eq!(suggestions.len(), 3);
    doc.transact("Accept", |tx| accept_suggestions(tx, &suggestions))
        .unwrap();
    let strip = strips(doc.project())[0];
    let rows: Vec<(String, String)> = screen(doc.project(), strip)
        .rows
        .iter()
        .map(|r| (r.terminal.clone(), r.internal.join(",")))
        .collect();
    assert_eq!(
        rows,
        [
            ("1", "=A1+CAB-K1:2"),
            ("2", "=A1+CAB-K1:4"),
            ("3", "=A1+CAB-K1:6"),
        ]
        .map(|(t, i)| (t.to_string(), i.to_string()))
    );
}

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

#[test]
fn jumpers_stay_on_one_strip_and_strips_sort_by_number() {
    let mut doc = Document::default();
    let ((x2, x10), _) = doc
        .transact("Strips", |tx| {
            let x10 = strip_by_tag(tx, "X10")?;
            let x2 = strip_by_tag(tx, "X2")?;
            Ok((x2, x10))
        })
        .unwrap();
    assert_eq!(strips(doc.project()), [x2, x10]);
    let (ids, _) = doc
        .transact("Spares", |tx| {
            let mut ids = add_spares(tx, x2, 1)?;
            ids.extend(add_spares(tx, x10, 1)?);
            Ok(ids)
        })
        .unwrap();
    assert!(
        doc.transact("Jumper", |tx| set_jumper(tx, &ids, Some(1)))
            .is_err()
    );
    // Removing jumpers needs no common strip.
    doc.transact("Jumper", |tx| set_jumper(tx, &ids, None))
        .unwrap();
}

/// Sets the Refuse rule and returns strip `-X1`.
fn refuse_strip(tx: &mut Tx<'_>) -> Result<DeviceId> {
    set_rules(
        tx,
        TerminalRules {
            same_name: SameName::Refuse,
            join_link: JoinLink::Jumper,
        },
    )?;
    strip_by_tag(tx, "X1")
}

fn names_of(project: &Project, strip: DeviceId) -> Vec<String> {
    strip_view(project, strip)
        .rows
        .iter()
        .map(|r| r.name.clone())
        .collect()
}

/// Review of PR #30: under Refuse, novo-core checks each terminal update on
/// its own. Renumbering `[1, 3, 2, 4]` must not stop at `3 -> 2` while the
/// record named `2` still exists.
#[test]
fn renumber_after_a_gap_works_under_refuse() {
    let mut doc = Document::default();
    let (motor, _) = doc.transact("Draw", motor_circuit).unwrap();
    let (strip, _) = doc
        .transact("Terminals", |tx| {
            let strip = refuse_strip(tx)?;
            let d = drops(&motor.wires[..3], 60.0, tx.project());
            place_terminals(tx, strip, &d)?;
            Ok(strip)
        })
        .unwrap();
    let two = doc
        .project()
        .terminals_of_strip(strip)
        .iter()
        .find(|t| t.name == "2")
        .unwrap()
        .id;
    doc.transact("Remove", |tx| tx.remove(two)).unwrap();
    doc.transact("Spares", |tx| add_spares(tx, strip, 2))
        .unwrap();
    assert_eq!(names_of(doc.project(), strip), ["1", "3", "2", "4"]);
    let depth = doc.undo_depth();
    doc.transact("Renumber", |tx| renumber(tx, strip)).unwrap();
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(names_of(doc.project(), strip), ["1", "2", "3", "4"]);
    assert_eq!(
        strip_view(doc.project(), strip).rows[1].external_targets()[0].designation,
        "-M1:W1"
    );
    // One undo step restores every name.
    doc.undo().unwrap();
    assert_eq!(names_of(doc.project(), strip), ["1", "3", "2", "4"]);
}

/// Swapping two numbers is a cycle: no order of single updates avoids an
/// in-between duplicate.
#[test]
fn renumber_swaps_two_terminals_under_refuse() {
    let mut doc = Document::default();
    let ((strip, ids), _) = doc
        .transact("Spares", |tx| {
            let strip = refuse_strip(tx)?;
            let ids = add_spares(tx, strip, 3)?;
            Ok((strip, ids))
        })
        .unwrap();
    doc.transact("Reorder", |tx| reorder(tx, strip, &[ids[1], ids[0]]))
        .unwrap();
    assert_eq!(names_of(doc.project(), strip), ["2", "1", "3"]);
    doc.transact("Renumber", |tx| renumber(tx, strip)).unwrap();
    assert_eq!(names_of(doc.project(), strip), ["1", "2", "3"]);
    let name = |id| doc.project().terminal(id).unwrap().name.clone();
    assert_eq!([name(ids[0]), name(ids[1]), name(ids[2])], ["2", "1", "3"]);
    doc.undo().unwrap();
    assert_eq!(names_of(doc.project(), strip), ["2", "1", "3"]);
}

/// A rename whose new name is another renamed record's old name (`X -> XX`
/// while `XX -> XXXX`) is fine at the end but clashes in between.
#[test]
fn rename_into_a_name_being_renamed_works_under_refuse() {
    let mut doc = Document::default();
    let (strip, _) = doc
        .transact("Spares", |tx| {
            let strip = refuse_strip(tx)?;
            let ids = add_spares(tx, strip, 3)?;
            for (id, name) in ids.into_iter().zip(["X", "XX", "XXX"]) {
                tx.update::<novo_core::Terminal>(id, |t| t.name = name.into())?;
            }
            Ok(strip)
        })
        .unwrap();
    let preview = rename_preview(doc.project(), strip, "X", "XX");
    assert!(preview.iter().all(|c| c.problem.is_none()));
    let depth = doc.undo_depth();
    let (n, _) = doc
        .transact("Rename", |tx| rename(tx, strip, "X", "XX"))
        .unwrap();
    assert_eq!(n, 3);
    assert_eq!(doc.undo_depth(), depth + 1);
    assert_eq!(names_of(doc.project(), strip), ["XX", "XXXX", "XXXXXX"]);
    doc.undo().unwrap();
    assert_eq!(names_of(doc.project(), strip), ["X", "XX", "XXX"]);
}

#[test]
fn kind_change_leaves_a_terminal_with_its_own_symbol_drawn_as_it_is() {
    // A terminal drawn with its own symbol, here one the built-in library
    // does not know (a user or newer library symbol), keeps that drawing
    // when its kind changes; only the kind changes.
    let mut doc = Document::default();
    let (pages, _) = doc.transact("Draw", two_pages).unwrap();
    let (placed, _) = doc
        .transact("T", |tx| {
            let strip = strip_by_tag(tx, "-X1")?;
            let p = place_named(tx, strip, drop_at(pages[0].1), "1", None)?;
            tx.set_property(
                p.terminal,
                "symbol",
                Some(Value::Text("user/my_terminal".into())),
            )?;
            Ok(p)
        })
        .unwrap();
    let before = doc.project().symbol(placed.symbol).unwrap().clone();
    doc.transact("Kind", |tx| {
        set_kind(tx, placed.terminal, TerminalKind::Fuse)
    })
    .unwrap();
    let t = doc.project().terminal(placed.terminal).unwrap();
    assert_eq!(t.kind, TerminalKind::Fuse);
    assert_eq!(doc.project().symbol(placed.symbol).unwrap(), &before);
}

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
