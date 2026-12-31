//! One test per check on small hand-built projects.

use novo_checks::{Problem, ProblemKind, Severity, Summary, check, quick_fix};
use novo_core::*;

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

fn two_pin(a: &str, b: &str) -> Vec<Pin> {
    vec![Pin::new(a, 0.0, 0.0), Pin::new(b, 0.0, 16.0)]
}

fn device_role(device: DeviceId, main: bool) -> SymbolRole {
    SymbolRole::Device { device, main }
}

/// A project with rules off (as an old file loads), built in one edit.
fn build<R>(edit: impl FnOnce(&mut Tx<'_>) -> Result<R>) -> (Project, R) {
    let mut project = Project::default();
    let (r, _) = project.transact("build", edit).unwrap();
    (project, r)
}

fn of_kind(problems: &[Problem], kind: ProblemKind) -> Vec<&Problem> {
    problems.iter().filter(|p| p.kind == kind).collect()
}

/// A lamp `-H1` with a part, wired between two feeds so nothing is free.
fn wired_lamp(tx: &mut Tx<'_>, page: PageId, x: f64) -> Result<SymbolId> {
    let h1 = tx.add_device(tag(&format!("-H{}", x as u32)), "Lamp")?;
    let part = tx.add_part("Acme", format!("LAMP-{x}"))?;
    tx.assign_part(h1, part)?;
    let lamp = tx.place_symbol(
        page,
        "iec/signals/lamp",
        Placement::at(Point::new(x, 40.0)),
        two_pin("X1", "X2"),
        device_role(h1, true),
    )?;
    for (pin, y) in [(0u16, 20.0), (1, 70.0)] {
        let j = tx.add_junction(page, Point::new(x, y))?;
        tx.connect(Endpoint::pin(lamp, pin), Endpoint::junction(j))?;
    }
    Ok(lamp)
}

#[test]
fn empty_and_clean_projects_have_no_problems() {
    assert!(check(&Project::new("x")).is_empty());
    let (project, _) = build(|tx| {
        let page = tx.add_page("1")?;
        wired_lamp(tx, page, 40.0)
    });
    let problems = check(&project);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn unconnected_pins_one_problem_per_symbol() {
    let (project, (lamp, k1)) = build(|tx| {
        let page = tx.add_page("1")?;
        let lamp = wired_lamp(tx, page, 40.0)?;
        // Free both ends of the lamp's second wire by removing it.
        let wire = tx
            .project()
            .wires_at(Endpoint::pin(lamp, 1))
            .next()
            .unwrap();
        tx.remove(wire)?;
        let k1 = tx.add_device(tag("-K1"), "")?;
        let coil = tx.place_symbol(
            page,
            "iec/coils/relay",
            Placement::at(Point::new(80.0, 40.0)),
            two_pin("A1", "A2"),
            device_role(k1, true),
        )?;
        Ok((lamp, coil))
    });
    let problems = check(&project);
    let free = of_kind(&problems, ProblemKind::UnconnectedPin);
    assert_eq!(free.len(), 2, "{free:#?}");
    assert_eq!(free[0].at, vec![AnyId::from(lamp)]);
    assert_eq!(free[0].message, "-H40: X2 not connected");
    // One open pin of two: the triangle goes to it. Both open: no one pin.
    assert!(free[0].mark_at.is_some());
    assert!(free[1].mark_at.is_none());
    assert_eq!(free[0].severity, Severity::Warning);
    assert_eq!(free[1].at, vec![AnyId::from(k1)]);
    assert_eq!(free[1].message, "-K1: A1, A2 not connected");
}

#[test]
fn touching_pins_without_a_wire_are_reported_as_such() {
    let (project, (a, b)) = build(|tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("-K1"), "")?;
        let k2 = tx.add_device(tag("-K2"), "")?;
        let a = tx.place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(Point::new(0.0, 0.0)),
            two_pin("13", "14"),
            device_role(k1, true),
        )?;
        // -K2's 13 sits exactly on -K1's 14.
        let b = tx.place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(Point::new(0.0, 16.0)),
            two_pin("13", "14"),
            device_role(k2, true),
        )?;
        Ok((a, b))
    });
    let free = check(&project);
    let free = of_kind(&free, ProblemKind::UnconnectedPin);
    assert_eq!(free.len(), 2);
    assert_eq!(free[0].at, vec![AnyId::from(a)]);
    assert_eq!(
        free[0].message,
        "-K1: 13 not connected; 14 touches another point but no wire joins them"
    );
    assert_eq!(free[1].at, vec![AnyId::from(b)]);
}

#[test]
fn the_free_side_of_a_wired_terminal_is_an_info_not_an_open_end() {
    let (project, (wired, unjoined)) = build(|tx| {
        let page = tx.add_page("1")?;
        let x1 = tx.add_terminal_strip(tag("-X1"))?;
        let t1 = tx.add_terminal(x1, "1")?;
        let t2 = tx.add_terminal(x1, "2")?;
        let pins = || vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)];
        let wired = tx.place_symbol(
            page,
            "iec/terminals/terminal",
            Placement::at(Point::new(0.0, 0.0)),
            pins(),
            SymbolRole::Terminal {
                terminals: vec![t1],
            },
        )?;
        tx.update::<SymbolInstance>(wired, |s| s.bridges = vec![vec![0, 1]])?;
        let j = tx.add_junction(page, Point::new(0.0, -10.0))?;
        tx.connect(Endpoint::pin(wired, 0), Endpoint::junction(j))?;
        // The same shape without the inside link: its second pin is open.
        let unjoined = tx.place_symbol(
            page,
            "iec/terminals/terminal",
            Placement::at(Point::new(40.0, 0.0)),
            pins(),
            SymbolRole::Terminal {
                terminals: vec![t2],
            },
        )?;
        let j2 = tx.add_junction(page, Point::new(40.0, -10.0))?;
        tx.connect(Endpoint::pin(unjoined, 0), Endpoint::junction(j2))?;
        Ok((wired, unjoined))
    });
    let problems = check(&project);
    let free = of_kind(&problems, ProblemKind::UnconnectedPin);
    let side = free
        .iter()
        .find(|p| p.at == vec![AnyId::from(wired)])
        .expect("the free side is still reported");
    assert_eq!(side.severity, Severity::Info, "{}", side.message);
    assert!(
        side.message
            .contains("is the free side of a wired terminal")
    );
    let open = free
        .iter()
        .find(|p| p.at == vec![AnyId::from(unjoined)])
        .expect("an unjoined pin is an open end");
    assert_eq!(open.severity, Severity::Warning);
    assert!(open.message.ends_with("2 not connected"));
}

#[test]
fn duplicate_tags_once_per_tag() {
    let (project, (lamp, k1b, w1)) = build(|tx| {
        let page = tx.add_page("1")?;
        let lamp = wired_lamp(tx, page, 40.0)?;
        let k1b = tx.add_device(tag("-H40"), "unplaced twin")?;
        let w1 = tx.add_cable(tag("-H40"), vec![])?;
        Ok((lamp, k1b, w1))
    });
    let problems = check(&project);
    let dup = of_kind(&problems, ProblemKind::DuplicateTag);
    assert_eq!(dup.len(), 1);
    assert_eq!(dup[0].severity, Severity::Error);
    assert_eq!(
        dup[0].at,
        vec![AnyId::from(lamp), AnyId::from(k1b), AnyId::from(w1)]
    );
    assert_eq!(dup[0].message, "-H40 is used by 2 devices and 1 cable");
    assert_eq!(dup[0].page, project.symbol(lamp).map(|s| s.page));
}

#[test]
fn duplicate_terminals_only_when_the_rule_is_off() {
    let make = |same_name: SameName| {
        build(|tx| {
            tx.set_info(|i| i.rules.terminals.same_name = same_name)?;
            let x1 = tx.add_terminal_strip(tag("-X1"))?;
            tx.add_terminal(x1, "1")?;
            tx.add_terminal(x1, "1")?;
            tx.add_terminal(x1, "2")?;
            Ok(())
        })
        .0
    };
    let off = check(&make(SameName::Off));
    let dup = of_kind(&off, ProblemKind::DuplicateTerminal);
    assert_eq!(dup.len(), 1);
    assert_eq!(dup[0].at.len(), 2);
    assert_eq!(
        dup[0].message,
        "-X1:1 is on its strip 2 times as separate terminals"
    );
    let join = check(&make(SameName::Join));
    assert!(of_kind(&join, ProblemKind::DuplicateTerminal).is_empty());
}

#[test]
fn device_functions_no_main_several_mains_and_contact_limits() {
    let (project, (contact, coils, extra)) = build(|tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("-K1"), "contacts only")?;
        let k2 = tx.add_device(tag("-K2"), "two coils")?;
        let k3 = tx.add_device(tag("-K3"), "one NO available")?;
        tx.set_property(k3, "contacts.no", Some(1i64.into()))?;
        tx.set_property(k3, "contacts.nc", Some(5i64.into()))?;
        let place = |tx: &mut Tx<'_>, key: &str, x: f64, role| {
            tx.place_symbol(
                page,
                key,
                Placement::at(Point::new(x, 0.0)),
                two_pin("1", "2"),
                role,
            )
        };
        let contact = place(tx, "iec/contacts/no", 0.0, device_role(k1, false))?;
        let c1 = place(tx, "iec/coils/relay", 10.0, device_role(k2, true))?;
        let c2 = place(tx, "iec/coils/relay", 20.0, device_role(k2, true))?;
        place(tx, "iec/coils/relay", 30.0, device_role(k3, true))?;
        let n1 = place(tx, "iec/contacts/no", 40.0, device_role(k3, false))?;
        let n2 = place(tx, "iec/contacts/no", 50.0, device_role(k3, false))?;
        place(tx, "iec/contacts/nc", 60.0, device_role(k3, false))?;
        Ok((contact, vec![c1, c2], vec![n1, n2]))
    });
    let problems = check(&project);
    let no_main = of_kind(&problems, ProblemKind::NoMainFunction);
    assert_eq!(no_main.len(), 1);
    assert_eq!(no_main[0].at, vec![AnyId::from(contact)]);
    assert_eq!(
        no_main[0].message,
        "-K1 is drawn without its main function (coil)"
    );
    let several = of_kind(&problems, ProblemKind::SeveralMainFunctions);
    assert_eq!(several.len(), 1);
    assert_eq!(
        several[0].at,
        coils.into_iter().map(AnyId::from).collect::<Vec<_>>()
    );
    let over = of_kind(&problems, ProblemKind::TooManyContacts);
    assert_eq!(over.len(), 1, "NC is within its limit");
    assert_eq!(over[0].severity, Severity::Error);
    assert_eq!(
        over[0].at,
        extra.into_iter().map(AnyId::from).collect::<Vec<_>>()
    );
    assert_eq!(over[0].message, "-K3: 2 NO contacts drawn, 1 available");
}

#[test]
fn contact_limits_are_skipped_without_data() {
    let (project, _) = build(|tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("-K1"), "")?;
        for x in [0.0, 10.0, 20.0] {
            tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(x, 0.0)),
                two_pin("13", "14"),
                device_role(k1, x == 0.0),
            )?;
        }
        Ok(())
    });
    assert!(of_kind(&check(&project), ProblemKind::TooManyContacts).is_empty());
}

#[test]
fn lone_interruption_points() {
    let (project, lone) = build(|tx| {
        let p1 = tx.add_page("1")?;
        let p2 = tx.add_page("2")?;
        let point = |tx: &mut Tx<'_>, page, name: &str| {
            tx.place_symbol(
                page,
                "iec/connectivity/interruption",
                Placement::at(Point::new(0.0, 0.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption { name: name.into() },
            )
        };
        point(tx, p1, "A")?;
        point(tx, p2, "A")?;
        point(tx, p2, "B")
    });
    let problems = check(&project);
    let lonely = of_kind(&problems, ProblemKind::LoneInterruption);
    assert_eq!(lonely.len(), 1);
    assert_eq!(lonely[0].at, vec![AnyId::from(lone)]);
    assert_eq!(lonely[0].message, "Interruption point B has no partner");
}

#[test]
fn potential_conflicts_mark_what_defines_them() {
    let (project, (feed, wire)) = build(|tx| {
        let page = tx.add_page("1")?;
        let l1 = tx.add_potential("L1", PotentialKind::Line)?;
        let n = tx.add_potential("N", PotentialKind::Neutral)?;
        let feed = tx.place_symbol(
            page,
            "iec/connectivity/potential_feed",
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 8.0)],
            SymbolRole::PotentialFeed { potential: l1 },
        )?;
        let j = tx.add_junction(page, Point::new(0.0, 20.0))?;
        let wire = tx.connect(Endpoint::pin(feed, 0), Endpoint::junction(j))?;
        tx.set_wire_potential(wire, Some(n))?;
        Ok((feed, wire))
    });
    let problems = check(&project);
    let shorts = of_kind(&problems, ProblemKind::PotentialConflict);
    assert_eq!(shorts.len(), 1);
    assert_eq!(shorts[0].at, vec![AnyId::from(feed), AnyId::from(wire)]);
    assert_eq!(
        shorts[0].message,
        "L1 and N are defined on one net: a short"
    );
}

#[test]
fn zero_length_wires_except_touching_pins() {
    let (project, bad) = build(|tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("-K1"), "")?;
        let k2 = tx.add_device(tag("-K2"), "")?;
        let a = tx.place_symbol(
            page,
            "iec/coils/relay",
            Placement::at(Point::new(0.0, 0.0)),
            two_pin("A1", "A2"),
            device_role(k1, true),
        )?;
        let b = tx.place_symbol(
            page,
            "iec/coils/relay",
            Placement::at(Point::new(0.0, 16.0)),
            two_pin("A1", "A2"),
            device_role(k2, true),
        )?;
        // Touching pins: fine.
        tx.connect(Endpoint::pin(a, 1), Endpoint::pin(b, 0))?;
        // A junction on top of a pin: zero length, flagged.
        let j = tx.add_junction(page, Point::new(0.0, 0.0))?;
        let bad = tx.connect(Endpoint::junction(j), Endpoint::pin(a, 0))?;
        let j2 = tx.add_junction(page, Point::new(0.0, 40.0))?;
        tx.connect(Endpoint::pin(b, 1), Endpoint::junction(j2))?;
        Ok(bad)
    });
    let problems = check(&project);
    let zero = of_kind(&problems, ProblemKind::ZeroLengthWire);
    assert_eq!(zero.len(), 1, "{problems:#?}");
    assert_eq!(zero[0].at, vec![AnyId::from(bad)]);
    assert_eq!(
        zero[0].message,
        "The wire from a junction to -K1:A1 has zero length"
    );
}

#[test]
fn missing_parts_are_info() {
    let (project, (k1, x1_sym, w1)) = build(|tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("-K1"), "unplaced")?;
        let x1 = tx.add_terminal_strip(tag("-X1"))?;
        let t = tx.add_terminal(x1, "1")?;
        let sym = tx.place_symbol(
            page,
            "iec/terminals/terminal",
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("1", 0.0, 0.0)],
            SymbolRole::Terminal { terminals: vec![t] },
        )?;
        let j = tx.add_junction(page, Point::new(0.0, 10.0))?;
        tx.connect(Endpoint::pin(sym, 0), Endpoint::junction(j))?;
        let w1 = tx.add_cable(tag("-W1"), vec![])?;
        Ok((k1, sym, w1))
    });
    let problems = check(&project);
    assert!(problems.iter().all(|p| p.kind == ProblemKind::MissingPart));
    assert!(problems.iter().all(|p| p.severity == Severity::Info));
    // Drawn first (the strip, through its terminal), then the undrawn ones.
    let at: Vec<&[AnyId]> = problems.iter().map(|p| p.at.as_slice()).collect();
    assert_eq!(
        at,
        vec![
            &[AnyId::from(x1_sym)][..],
            &[AnyId::from(k1)][..],
            &[AnyId::from(w1)][..]
        ]
    );
    assert_eq!(problems[1].page, None);
    let summary = Summary::of(&problems);
    assert_eq!((summary.errors, summary.warnings, summary.infos), (0, 0, 3));
    assert_eq!(summary.pill_text(), "No issues");
}

#[test]
fn problems_come_in_reading_order() {
    let (project, order) = build(|tx| {
        // Page "10" sorts after page "2".
        let p10 = tx.add_page("10")?;
        let p2 = tx.add_page("2")?;
        let mut order = Vec::new();
        for (page, x, y, name) in [
            (p10, 0.0, 0.0, "A"),
            (p2, 50.0, 0.0, "B"),
            (p2, 10.0, 90.0, "C"),
            (p2, 10.0, 5.0, "D"),
        ] {
            let s = tx.place_symbol(
                page,
                "iec/connectivity/interruption",
                Placement::at(Point::new(x, y)),
                vec![],
                SymbolRole::Interruption { name: name.into() },
            )?;
            order.push(s);
        }
        Ok(order)
    });
    let problems = check(&project);
    let marked: Vec<AnyId> = problems.iter().map(|p| p.at[0]).collect();
    let expected: Vec<AnyId> = [order[3], order[2], order[1], order[0]]
        .into_iter()
        .map(AnyId::from)
        .collect();
    assert_eq!(marked, expected);
    assert_eq!(problems[0].position, Some(Point::new(10.0, 5.0)));
    // The same project checks the same way every time.
    assert_eq!(check(&project), problems);
}

#[test]
fn spare_points_may_stay_free_but_not_touch() {
    let (project, coil) = build(|tx| {
        let page = tx.add_page("1")?;
        let k1 = tx.add_device(tag("-K1"), "")?;
        let part = tx.add_part("Acme", "RELAY")?;
        tx.assign_part(k1, part)?;
        // A1 wired, A2 wired, a spare PE clamp left free.
        let coil = tx.place_symbol(
            page,
            "iec/coils/relay",
            Placement::at(Point::new(40.0, 40.0)),
            vec![
                Pin::new("A1", 0.0, 0.0),
                Pin::new("A2", 0.0, 16.0),
                Pin::new("PE", 8.0, 16.0).optional(),
            ],
            device_role(k1, true),
        )?;
        for (pin, y) in [(0u16, 20.0), (1, 70.0)] {
            let j = tx.add_junction(page, Point::new(40.0, y))?;
            tx.connect(Endpoint::pin(coil, pin), Endpoint::junction(j))?;
        }
        Ok(coil)
    });
    assert!(check(&project).is_empty(), "{:#?}", check(&project));

    // The same spare clamp lying on a junction without a wire is reported.
    let mut project = project;
    project
        .transact("junction", |tx| {
            tx.add_junction(project_page(tx), Point::new(48.0, 56.0))
        })
        .unwrap();
    let problems = check(&project);
    let free = of_kind(&problems, ProblemKind::UnconnectedPin);
    assert_eq!(free.len(), 1);
    assert_eq!(free[0].at, vec![AnyId::from(coil)]);
    assert!(
        free[0].message.contains("PE touches"),
        "{}",
        free[0].message
    );
}

fn project_page(tx: &Tx<'_>) -> PageId {
    tx.project().pages_in_order()[0].id
}

#[test]
fn shorts_mark_pin_and_terminal_feeds() {
    let (project, (supply, strip_symbol)) = build(|tx| {
        let page = tx.add_page("1")?;
        let l1 = tx.add_potential("L1", PotentialKind::Line)?;
        let n = tx.add_potential("N", PotentialKind::Neutral)?;
        // A supply whose output pin feeds L1.
        let g1 = tx.add_device(tag("-G1"), "Supply")?;
        let supply = tx.place_symbol(
            page,
            "iec/sources/ac",
            Placement::at(Point::new(0.0, 0.0)),
            vec![Pin::new("L", 0.0, 8.0)],
            device_role(g1, true),
        )?;
        tx.set_pin_feed(supply, 0, Some(l1))?;
        // A supply terminal feeding N into the same net.
        let x1 = tx.add_terminal_strip(tag("-X1"))?;
        let part = tx.add_part("Acme", "STRIP")?;
        tx.assign_part(x1, part)?;
        let t = tx.add_terminal(x1, "1")?;
        tx.set_terminal_feed(t, Some(n))?;
        let terminal = tx.place_symbol(
            page,
            "iec/terminals/feedthrough",
            Placement::at(Point::new(0.0, 30.0)),
            two_pin("1", "2"),
            SymbolRole::Terminal { terminals: vec![t] },
        )?;
        tx.connect(Endpoint::pin(supply, 0), Endpoint::pin(terminal, 0))?;
        Ok((supply, terminal))
    });
    let problems = check(&project);
    let shorts = of_kind(&problems, ProblemKind::PotentialConflict);
    assert_eq!(shorts.len(), 1, "{problems:#?}");
    assert_eq!(
        shorts[0].at,
        vec![AnyId::from(supply), AnyId::from(strip_symbol)]
    );
    assert_eq!(
        shorts[0].message,
        "L1 and N are defined on one net: a short"
    );
}

/// A breaker of `key` for `-F1` rated `amps` (on its part), feeding a wire
/// of `mm2` (`None`: through a cable core of 1.5 mm²).
fn breaker_with_wire(key: &str, amps: f64, mm2: Option<f64>) -> (Project, (SymbolId, WireId)) {
    build(|tx| {
        let page = tx.add_page("1")?;
        let f1 = tx.add_device(tag("-F1"), "Breaker")?;
        let part = tx.add_part("Acme", "MCB")?;
        tx.update::<Part>(part, |p| {
            p.properties
                .insert(RATED_CURRENT_A.into(), Value::Float(amps));
        })?;
        tx.assign_part(f1, part)?;
        let breaker = tx.place_symbol(
            page,
            key,
            Placement::at(Point::new(0.0, 0.0)),
            two_pin("1", "2"),
            device_role(f1, true),
        )?;
        let j = tx.add_junction(page, Point::new(0.0, 40.0))?;
        let wire = tx.connect(Endpoint::pin(breaker, 1), Endpoint::junction(j))?;
        match mm2 {
            Some(mm2) => tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(mm2))?,
            None => {
                let mut core = CableCore::new("1");
                core.cross_section_mm2 = Some(1.5);
                core.wire = Some(wire);
                let w1 = tx.add_cable(tag("-W1"), vec![core])?;
                let cable_part = tx.add_part("Acme", "CABLE")?;
                tx.update::<Cable>(w1, |c| c.part = Some(cable_part))?;
            }
        }
        Ok((breaker, wire))
    })
}

#[test]
fn undersized_wires_on_protective_devices() {
    // 16 A on 1.5 mm² (about 12.2 A): flagged on the breaker and the wire.
    let (project, (breaker, wire)) = breaker_with_wire("iec/protection/mcb_1p", 16.0, Some(1.5));
    let problems = check(&project);
    let thin = of_kind(&problems, ProblemKind::UndersizedWire);
    assert_eq!(thin.len(), 1, "{problems:#?}");
    assert_eq!(thin[0].severity, Severity::Warning);
    assert_eq!(thin[0].at, vec![AnyId::from(breaker), AnyId::from(wire)]);
    assert_eq!(
        thin[0].message,
        "-F1 is rated 16 A, but a 1.5 mm² wire on it carries about 12.2 A in the basic table (planning value)"
    );

    // 10 A on 1.5 mm² is fine; 16 A on 2.5 mm² is fine.
    for (amps, mm2) in [(10.0, 1.5), (16.0, 2.5)] {
        let (project, _) = breaker_with_wire("iec/protection/mcb_1p", amps, Some(mm2));
        assert!(
            of_kind(&check(&project), ProblemKind::UndersizedWire).is_empty(),
            "{amps} A on {mm2} mm²"
        );
    }
    // A thin control wire scales down from 0.75 mm².
    let (project, _) = breaker_with_wire("iec/protection/fuse", 6.0, Some(0.5));
    let thin = check(&project);
    let thin = of_kind(&thin, ProblemKind::UndersizedWire);
    assert_eq!(
        thin[0].message,
        "-F1 is rated 6 A, but a 0.5 mm² wire on it carries about 5.07 A in the basic table (planning value)"
    );
    // A cable core's cross-section counts for its wire.
    let (project, _) = breaker_with_wire("iec/protection/mcb_3p", 16.0, None);
    assert_eq!(
        of_kind(&check(&project), ProblemKind::UndersizedWire).len(),
        1
    );
    // A residual-current device does not protect against overload.
    let (project, _) = breaker_with_wire("iec/protection/rcd_2p", 40.0, Some(1.5));
    assert!(of_kind(&check(&project), ProblemKind::UndersizedWire).is_empty());
}

/// The rows above 35 mm² are calculated by us (see AMPACITY_B2): 50 mm² 99 A, 70 mm² 125 A. A
/// board someone drew with 50 mm² behind 125 A gets the warning when it is opened; a wire thicker
/// than the table is not judged and the check says so.
#[test]
fn rows_above_35_mm2_judge_old_boards_and_beyond_the_table_is_said_not_judged() {
    use novo_checks::ampacity;
    assert_eq!(ampacity(50.0), Some(99.0));
    assert_eq!(ampacity(70.0), Some(125.0));
    assert_eq!(ampacity(95.0), None);
    // 125 A on 50 mm²: flagged, with the note that the row is ours.
    let (project, _) = breaker_with_wire("iec/protection/mcb_3p", 125.0, Some(50.0));
    let thin = check(&project);
    let thin = of_kind(&thin, ProblemKind::UndersizedWire);
    assert_eq!(thin.len(), 1, "{thin:#?}");
    assert_eq!(thin[0].severity, Severity::Warning);
    assert!(
        thin[0].message.contains("carries about 99 A"),
        "{}",
        thin[0].message
    );
    assert!(
        thin[0].message.contains("calculated by us"),
        "{}",
        thin[0].message
    );
    // 125 A on 70 mm² and 80 A on 50 mm² are fine.
    for (amps, mm2) in [(125.0, 70.0), (100.0, 70.0), (80.0, 50.0)] {
        let (project, _) = breaker_with_wire("iec/protection/mcb_3p", amps, Some(mm2));
        assert!(
            of_kind(&check(&project), ProblemKind::UndersizedWire).is_empty(),
            "{amps} A on {mm2} mm²"
        );
    }
    // 100 A on 50 mm² (99 A) is flagged.
    let (project, _) = breaker_with_wire("iec/protection/mcb_3p", 100.0, Some(50.0));
    assert_eq!(
        of_kind(&check(&project), ProblemKind::UndersizedWire).len(),
        1
    );
    // 95 mm² behind 100 or 125 A is simply thicker than needed: the 70 mm² row carries 125 A.
    for amps in [100.0, 125.0] {
        let (project, _) = breaker_with_wire("iec/protection/mcb_3p", amps, Some(95.0));
        assert!(
            of_kind(&check(&project), ProblemKind::UndersizedWire).is_empty(),
            "95 mm² behind {amps} A"
        );
    }
    // 42.4 mm² is judged with the 35 mm² row (IEC 60204-1): flagged behind 90 A, without the
    // note that the row is ours; 50 mm² is judged with our row and says so.
    let (project, _) = breaker_with_wire("iec/protection/mcb_3p", 90.0, Some(42.4));
    let found = check(&project);
    let thin = of_kind(&found, ProblemKind::UndersizedWire);
    assert_eq!(thin.len(), 1, "{found:#?}");
    assert!(
        thin[0].message.contains("carries about 83 A"),
        "{}",
        thin[0].message
    );
    assert!(
        !thin[0].message.contains("calculated by us"),
        "{}",
        thin[0].message
    );
    // 95 mm² is beyond the table: an information line that it is not judged, never "fine".
    let (project, _) = breaker_with_wire("iec/protection/mcb_3p", 160.0, Some(95.0));
    let found = check(&project);
    let beyond = of_kind(&found, ProblemKind::UndersizedWire);
    assert_eq!(beyond.len(), 1, "{found:#?}");
    assert_eq!(beyond[0].severity, Severity::Info);
    assert!(
        beyond[0].message.contains("not judged"),
        "{}",
        beyond[0].message
    );
}

#[test]
fn undersized_wires_are_found_past_terminals_on_the_load_side() {
    // -F1 (16 A) -> 2.5 mm² -> -X1:1 -> 1.0 mm² -> -H1. The far wire is
    // protected by -F1 too; a 1.0 mm² wire beyond -H1 is not -F1's.
    let (project, (breaker, far, beyond)) = build(|tx| {
        let page = tx.add_page("1")?;
        let f1 = tx.add_device(tag("-F1"), "Breaker")?;
        tx.set_property(f1, RATED_CURRENT_A, Some(Value::Float(16.0)))?;
        let breaker = tx.place_symbol(
            page,
            "iec/protection/mcb_1p",
            Placement::at(Point::new(0.0, 0.0)),
            two_pin("1", "2"),
            device_role(f1, true),
        )?;
        let x1 = tx.add_terminal_strip(tag("-X1"))?;
        let t1 = tx.add_terminal(x1, "1")?;
        let terminal = tx.place_symbol(
            page,
            "iec/terminals/terminal",
            Placement::at(Point::new(0.0, 40.0)),
            two_pin("1", "2"),
            SymbolRole::Terminal {
                terminals: vec![t1],
            },
        )?;
        let h1 = tx.add_device(tag("-H1"), "Lamp")?;
        let lamp = tx.place_symbol(
            page,
            "iec/signals/lamp",
            Placement::at(Point::new(0.0, 80.0)),
            two_pin("X1", "X2"),
            device_role(h1, true),
        )?;
        let near = tx.connect(Endpoint::pin(breaker, 1), Endpoint::pin(terminal, 0))?;
        let far = tx.connect(Endpoint::pin(terminal, 1), Endpoint::pin(lamp, 0))?;
        let n = tx.add_junction(page, Point::new(0.0, 120.0))?;
        let beyond = tx.connect(Endpoint::pin(lamp, 1), Endpoint::junction(n))?;
        tx.update::<Wire>(near, |w| w.cross_section_mm2 = Some(2.5))?;
        tx.update::<Wire>(far, |w| w.cross_section_mm2 = Some(1.0))?;
        tx.update::<Wire>(beyond, |w| w.cross_section_mm2 = Some(1.0))?;
        Ok((breaker, far, beyond))
    });
    let problems = check(&project);
    let thin = of_kind(&problems, ProblemKind::UndersizedWire);
    assert_eq!(thin.len(), 1, "{problems:#?}");
    assert_eq!(thin[0].at, vec![AnyId::from(breaker), AnyId::from(far)]);
    assert!(!thin[0].at.contains(&AnyId::from(beyond)));
}

#[test]
fn several_thin_wires_are_counted_and_an_overload_relay_is_rated_up_to() {
    // -F1, an overload relay set up to 16 A, -> 1.0 mm² -> -X1:1 -> 1.0 mm².
    let (project, _) = build(|tx| {
        let page = tx.add_page("1")?;
        let f1 = tx.add_device(tag("-F1"), "Overload relay")?;
        tx.set_property(f1, RATED_CURRENT_A, Some(Value::Float(16.0)))?;
        let relay = tx.place_symbol(
            page,
            "iec/protection/overload_relay",
            Placement::at(Point::new(0.0, 0.0)),
            two_pin("1", "2"),
            device_role(f1, true),
        )?;
        let x1 = tx.add_terminal_strip(tag("-X1"))?;
        let t1 = tx.add_terminal(x1, "1")?;
        let terminal = tx.place_symbol(
            page,
            "iec/terminals/terminal",
            Placement::at(Point::new(0.0, 40.0)),
            two_pin("1", "2"),
            SymbolRole::Terminal {
                terminals: vec![t1],
            },
        )?;
        let n = tx.add_junction(page, Point::new(0.0, 80.0))?;
        let near = tx.connect(Endpoint::pin(relay, 1), Endpoint::pin(terminal, 0))?;
        let far = tx.connect(Endpoint::pin(terminal, 1), Endpoint::junction(n))?;
        tx.update::<Wire>(near, |w| w.cross_section_mm2 = Some(1.0))?;
        tx.update::<Wire>(far, |w| w.cross_section_mm2 = Some(1.0))?;
        Ok(())
    });
    let problems = check(&project);
    let thin = of_kind(&problems, ProblemKind::UndersizedWire);
    assert_eq!(thin.len(), 1, "{problems:#?}");
    assert_eq!(
        thin[0].message,
        "-F1 is rated up to 16 A, but 2 wires on it are too thin; the thinnest, 1 mm², carries about 9.6 A in the basic table (planning value)"
    );
}

#[test]
fn wires_sharing_a_stretch_are_flagged_but_touching_crossing_and_t_are_not() {
    let (project, _) = build(|tx| {
        let page = tx.add_page("1")?;
        let line = |tx: &mut Tx<'_>, a: (f64, f64), b: (f64, f64)| -> Result<()> {
            let a = tx.add_junction(page, Point::new(a.0, a.1))?;
            let b = tx.add_junction(page, Point::new(b.0, b.1))?;
            tx.connect(Endpoint::junction(a), Endpoint::junction(b))?;
            Ok(())
        };
        // Along the same line: 10 mm shared.
        line(tx, (0.0, 0.0), (30.0, 0.0))?;
        line(tx, (20.0, 0.0), (50.0, 0.0))?;
        // End to end, a crossing, a T onto the side, parallel apart.
        line(tx, (0.0, 20.0), (10.0, 20.0))?;
        line(tx, (10.0, 20.0), (20.0, 20.0))?;
        line(tx, (30.0, 10.0), (30.0, 30.0))?;
        line(tx, (25.0, 20.0), (35.0, 20.0))?;
        line(tx, (30.0, 20.0), (30.0, 40.0))?;
        line(tx, (0.0, 50.0), (30.0, 50.0))?;
        line(tx, (0.0, 52.5), (30.0, 52.5))?;
        Ok(())
    });
    let problems = check(&project);
    let overlaps = of_kind(&problems, ProblemKind::WireOverlap);
    assert_eq!(overlaps.len(), 2, "{overlaps:#?}");
    assert_eq!(overlaps[0].severity, Severity::Warning);
    assert!(overlaps[0].message.contains("10.0 mm"));
}

#[test]
fn many_wires_on_one_line_are_one_finding_not_one_per_pair() {
    let (project, _) = build(|tx| {
        let page = tx.add_page("1")?;
        // Four wires over the same 30 mm, staggered ends so no pin is shared:
        // six pairs overlap.
        for k in 0..4 {
            let a = tx.add_junction(page, Point::new(f64::from(k), 0.0))?;
            let b = tx.add_junction(page, Point::new(30.0 + f64::from(k), 0.0))?;
            tx.connect(Endpoint::junction(a), Endpoint::junction(b))?;
        }
        Ok(())
    });
    let problems = check(&project);
    let overlaps = of_kind(&problems, ProblemKind::WireOverlap);
    assert_eq!(overlaps.len(), 1, "{overlaps:#?}");
    assert_eq!(overlaps[0].at.len(), 4);
    assert!(
        overlaps[0]
            .message
            .starts_with("4 wires run on top of each other"),
        "{}",
        overlaps[0].message
    );
}

#[test]
fn open_wire_ends_are_flagged_one_per_end() {
    let (project, _) = build(|tx| {
        let page = tx.add_page("1")?;
        let j = tx.add_junction(page, Point::new(0.0, 0.0))?;
        let k = tx.add_junction(page, Point::new(20.0, 0.0))?;
        tx.connect(Endpoint::junction(j), Endpoint::junction(k))?;
        tx.connect(
            Endpoint::junction(k),
            Endpoint::free(Point::new(20.0, 30.0)),
        )?;
        tx.connect_on(
            page,
            Endpoint::free(Point::new(50.0, 0.0)),
            Endpoint::free(Point::new(50.0, 40.0)),
        )?;
        Ok(())
    });
    let problems = check(&project);
    let open = of_kind(&problems, ProblemKind::OpenWire);
    assert_eq!(open.len(), 3, "{problems:#?}");
    assert_eq!(open[0].severity, Severity::Warning);
    assert!(open.iter().any(|p| p.message.contains("20.0, 30.0")));
}

#[test]
fn a_plc_card_needs_no_coil() {
    let (project, _) = build(|tx| {
        let card = tx.add_device_of_kind(DeviceTag::parse("-K1")?, "PLC card", DeviceKind::Plc)?;
        let page = tx.add_page("1")?;
        tx.place_symbol(
            page,
            "iec/contacts/no",
            Placement::at(Point::new(0.0, 0.0)),
            two_pin("1", "2"),
            device_role(card, false),
        )
    });
    let problems = check(&project);
    assert!(of_kind(&problems, ProblemKind::NoMainFunction).is_empty());
}

#[test]
fn a_duplicate_tag_is_fixed_by_renumbering_the_others_and_a_stray_junction_by_deleting_it() {
    let (mut project, (lamp, twin, junction)) = build(|tx| {
        let page = tx.add_page("1")?;
        let lamp = wired_lamp(tx, page, 40.0)?;
        let twin = tx.add_device(tag("-H40"), "unplaced twin")?;
        let junction = tx.add_junction(page, Point::new(10.0, 10.0))?;
        Ok((lamp, twin, junction))
    });
    let problems = check(&project);
    for kind in [ProblemKind::DuplicateTag, ProblemKind::DanglingJunction] {
        let problem = of_kind(&problems, kind)[0];
        let fix = quick_fix(&project, problem).expect("a fix");
        let label = fix.label.clone();
        project
            .transact(&label, |tx| tx.execute(fix.command).map(|_| ()))
            .unwrap();
    }
    assert!(project.junction(junction).is_none());
    assert_eq!(project.device(twin).unwrap().tag.to_string(), "-H41");
    let first = project.symbol(lamp).unwrap().device().unwrap();
    assert_eq!(project.device(first).unwrap().tag.to_string(), "-H40");
    let after = check(&project);
    assert!(of_kind(&after, ProblemKind::DuplicateTag).is_empty());
}

#[test]
fn a_strip_whose_cable_lands_on_its_device_says_so() {
    use novo_core::Value;
    let (project, x1) = build(|tx| {
        let x1 = tx.add_terminal_strip(tag("-X0"))?;
        tx.add_terminal(x1, "L1")?;
        tx.set_property(
            x1,
            novo_terminals::DIRECT_CONNECTION,
            Some(Value::Text("no block".into())),
        )?;
        Ok(x1)
    });
    let problems = check(&project);
    let missing = of_kind(&problems, ProblemKind::MissingPart);
    assert_eq!(missing.len(), 1, "{problems:#?}");
    assert_eq!(missing[0].severity, Severity::Info);
    assert_eq!(missing[0].at, vec![AnyId::from(x1)]);
    assert!(
        missing[0].message.contains("-X0")
            && missing[0].message.contains("lands directly on its device")
            && missing[0].message.contains("35 mm2"),
        "{}",
        missing[0].message
    );
    // And it is no "terminals have no part" line.
    assert!(!missing[0].message.contains("have no part"));
}

#[test]
fn a_loose_contact_under_its_coils_tag_is_not_offered_a_new_number() {
    let (project, ()) = build(|tx| {
        let page = tx.add_page("1")?;
        for (main, x) in [(true, 40.0), (false, 80.0)] {
            let k = tx.add_device(tag("-K1"), "")?;
            tx.place_symbol(
                page,
                "iec/contacts/no",
                Placement::at(Point::new(x, 40.0)),
                vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 10.0)],
                SymbolRole::Device { device: k, main },
            )?;
        }
        Ok(())
    });
    let problems = check(&project);
    let problem = of_kind(&problems, ProblemKind::DuplicateTag)[0];
    assert!(quick_fix(&project, problem).is_none());
}
