//! WS-14 done-criterion: every deliberate error in a test project is
//! flagged, here a broken copy of the Gate 1 motor starter, while the clean
//! starter yields nothing at all.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use novo_checks::{Problem, ProblemKind, Severity, Summary};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter, stress_page};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let handles = motor_starter(&mut doc).unwrap();
    (doc, handles)
}

/// The findings without the "not checked" lines: the fixture states no supply,
/// cable lengths or installation method, so the calculated checks say so.
fn check(project: &Project) -> Vec<Problem> {
    novo_checks::check(project)
        .into_iter()
        .filter(|p| p.kind != ProblemKind::NotChecked)
        .collect()
}

#[test]
fn clean_motor_starter_has_no_problems() {
    let (doc, _) = starter();
    let problems = check(doc.project());
    // Every device and the cable carry a part in the fixture, so not even
    // another info is expected.
    assert!(problems.is_empty(), "{problems:#?}");
    assert_eq!(Summary::of(&problems).pill_text(), "No issues");
    // What it cannot judge is named, only as an info, and the project is not
    // said to be free of issues.
    let all = novo_checks::check(doc.project());
    assert_eq!(
        Summary::of(&all).pill_text(),
        "No issues found, not all checked"
    );
    let open: Vec<(&str, &str)> = all
        .iter()
        .inspect(|p| assert_eq!(p.severity, Severity::Info, "{p:#?}"))
        .map(|p| {
            let devices = p.detail.as_deref().and_then(|d| d.lines().next());
            (p.message.as_str(), devices.unwrap_or_default())
        })
        .collect();
    assert_eq!(
        open,
        [(
            "3 devices not checked for earth fault, cable rating and selectivity: rated current missing",
            "=A1+CAB-F1, =A1+CAB-F2, =A1+CAB-F3"
        )]
    );
}

/// The objects each deliberate error should mark.
struct Broken {
    lamp: SymbolId,
    s0_sym: SymbolId,
    k1_aux: SymbolId,
    k1_main: SymbolId,
    k1_coil: SymbolId,
    f2_aux: SymbolId,
    lone: SymbolId,
    shorted_wire: WireId,
    zero_wire: WireId,
    overlapping: Vec<WireId>,
    open_wire: WireId,
    extra_terminal: TerminalId,
    f3_sym: SymbolId,
    thin_wire: WireId,
    plc_card: DeviceId,
}

fn break_it(doc: &mut Document, ms: &MotorStarter) -> Broken {
    let tag = |t: &str| DeviceTag::parse(t).unwrap();
    let (broken, _) = doc
        .transact("Break the starter", |tx| {
            let page = ms.control_page;
            // 1 + 10. A lamp without a part, its X2 left unconnected.
            let h1 = tx.add_device(tag("=A1+CAB-H1"), "Running")?;
            let lamp = tx.place_symbol(
                page,
                "iec/signals/lamp",
                Placement::at(Point::new(88.0, 136.0)),
                vec![Pin::new("X1", 0.0, 0.0), Pin::new("X2", 0.0, 16.0)],
                SymbolRole::Device {
                    device: h1,
                    main: true,
                },
            )?;
            tx.connect(Endpoint::junction(ms.hold_join), Endpoint::pin(lamp, 0))?;
            // 2. Stop button renamed to the start button's tag.
            tx.set_tag(ms.s0, tag("=A1+CAB-S1"))?;
            // 3. The self-hold contact given to a device without a coil.
            let k2 = tx.add_device(tag("=A1+CAB-K2"), "Auxiliary relay")?;
            let part = tx.add_part("Siemens", "3RH2122-1AP00")?;
            tx.assign_part(k2, part)?;
            tx.set_role(
                ms.k1_aux,
                SymbolRole::Device {
                    device: k2,
                    main: false,
                },
            )?;
            // 4. The main contacts of -K1 marked as a second main function.
            tx.set_role(
                ms.k1_main,
                SymbolRole::Device {
                    device: ms.k1,
                    main: true,
                },
            )?;
            // 5. The overload relay has no NC contact, yet one is drawn.
            tx.set_property(ms.f2, "contacts.nc", Some(0i64.into()))?;
            // 6. An interruption point whose partner page was never drawn.
            let lone = tx.place_symbol(
                page,
                "iec/connectivity/interruption",
                Placement::at(Point::new(72.0, 184.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Interruption { name: "N.3".into() },
            )?;
            tx.connect(Endpoint::pin(lone, 0), Endpoint::pin(ms.k1_coil, 1))?;
            // 7. The control supply wire is also given N: L meets N.
            let shorted_wire = tx
                .project()
                .wires_at(Endpoint::pin(ms.f3_sym, 0))
                .next()
                .expect("feed wire");
            tx.set_wire_potential(shorted_wire, Some(ms.n))?;
            // 8. A junction dropped onto -S1:13 and wired to it.
            let j = tx.add_junction(page, Point::new(40.0, 104.0))?;
            let zero_wire = tx.connect(Endpoint::junction(j), Endpoint::pin(ms.s1_sym, 0))?;
            // 8b. Two wires laid over each other in an empty corner.
            let mut overlapping = Vec::new();
            for (x0, x1) in [(300.0, 340.0), (320.0, 360.0)] {
                let a = tx.add_junction(page, Point::new(x0, 400.0))?;
                let b = tx.add_junction(page, Point::new(x1, 400.0))?;
                overlapping.push(tx.connect(Endpoint::junction(a), Endpoint::junction(b))?);
            }
            // 8c. A wire left open at one end.
            let anchor = tx.add_junction(page, Point::new(300.0, 440.0))?;
            let open_wire = tx.connect(
                Endpoint::junction(anchor),
                Endpoint::free(Point::new(300.0, 470.0)),
            )?;
            // 9. A second -X1:3 with the same-name rule switched off (new
            //    projects join same-name terminals).
            tx.set_info(|i| i.rules.terminals.same_name = SameName::Off)?;
            let extra_terminal = tx.add_terminal(ms.x1, "3")?;
            // 11. The control circuit breaker rated 16 A feeding a 1 mm²
            //     wire (about 9.6 A in a duct).
            tx.set_property(ms.f3, RATED_CURRENT_A, Some(16i64.into()))?;
            let thin_wire = tx
                .project()
                .wires_at(Endpoint::pin(ms.f3_sym, 1))
                .next()
                .expect("wire to -S0");
            tx.update::<Wire>(thin_wire, |w| w.cross_section_mm2 = Some(1.0))?;
            // 12. -X1:PE ordered as a grey UT 2,5 feed-through block.
            let grey = tx.add_part("Phoenix Contact", "3044076-PE")?;
            tx.update::<Part>(grey, |p| p.type_number = "UT 2,5".into())?;
            tx.set_property(
                ms.x1,
                "terminal_part.protective_earth",
                Some(Value::Int(i64::try_from(grey.0).expect("small id"))),
            )?;
            // 13. The motor cable's grey core marked spare while it
            //     carries W1.
            novo_cables::set_spare(tx, ms.w1, 2, true)?;
            // 14. -X1:2 renamed N, a name that defines a neutral terminal.
            let x1_2 = tx
                .project()
                .terminals_of_strip(ms.x1)
                .into_iter()
                .find(|t| t.name == "2")
                .expect("-X1:2")
                .id;
            tx.update::<Terminal>(x1_2, |t| t.name = "N".into())?;
            // 15. A PLC card whose part says nothing about its channels and
            // that has no layout of its own.
            let plc_card = tx.add_device_of_kind(tag("=A1+CAB-A2"), "PLC card", DeviceKind::Plc)?;
            let card_part = tx.add_part("Siemens", "6ES7-DUMMY")?;
            tx.assign_part(plc_card, card_part)?;
            tx.place_symbol(
                page,
                "iec/plc/card",
                Placement::at(Point::new(200.0, 40.0)),
                vec![],
                SymbolRole::Device {
                    device: plc_card,
                    main: true,
                },
            )?;
            Ok(Broken {
                lamp,
                s0_sym: ms.s0_sym,
                k1_aux: ms.k1_aux,
                k1_main: ms.k1_main,
                k1_coil: ms.k1_coil,
                f2_aux: ms.f2_aux,
                lone,
                shorted_wire,
                zero_wire,
                overlapping,
                open_wire,
                extra_terminal,
                f3_sym: ms.f3_sym,
                thin_wire,
                plc_card,
            })
        })
        .unwrap();
    broken
}

#[test]
fn every_deliberate_error_is_flagged_exactly_once() {
    let (mut doc, ms) = starter();
    let b = break_it(&mut doc, &ms);
    // The deliberate L/N short also puts the motor on neutral: a consequence
    // of the same fault, covered in tests/house_rules, not a second fault.
    let problems: Vec<_> = check(doc.project())
        .into_iter()
        .filter(|p| p.kind != ProblemKind::MotorPhases)
        .collect();

    let mut by_kind: BTreeMap<ProblemKind, Vec<&novo_checks::Problem>> = BTreeMap::new();
    for p in &problems {
        by_kind.entry(p.kind).or_default().push(p);
    }
    // The starter has no lengths, supply rating or cabinet layout, so the
    // checks that read those are tested in design_checks.rs and calc_checks.rs.
    let needs_more = [
        ProblemKind::VoltageDrop,
        ProblemKind::ShortCircuit,
        ProblemKind::UnplacedDevice,
        ProblemKind::WireWithoutDuct,
        ProblemKind::OverfullDuct,
        // Needs a row of cabinet sections; see novo-reports tests/section_wiring.
        ProblemKind::SectionBusbar,
        ProblemKind::UnsizedDuct,
        ProblemKind::GuessedWire,
        // Only reported once a standard is selected; see tests/standards.
        ProblemKind::Standard,
        ProblemKind::DisconnectionTime,
        ProblemKind::ThermalWithstand,
        ProblemKind::MotorStarter,
        ProblemKind::ProtectiveConductor,
        // Own fixtures; see tests/earth_fault.
        ProblemKind::ResidualCurrent,
        // Only reported once plant data is stated; see tests/plant.
        ProblemKind::PlantData,
        ProblemKind::CableRating,
        ProblemKind::DeviceCollision,
        ProblemKind::DeviceOutsidePlate,
        ProblemKind::DevicesTooClose,
        ProblemKind::RailOverflow,
        ProblemKind::DeviceOffRail,
        ProblemKind::FieldDeviceInCabinet,
        ProblemKind::OperatorDeviceInCabinet,
        ProblemKind::DuctOverlap,
        // Need an enclosure; see tests/door_checks.
        ProblemKind::DeviceTooDeep,
        ProblemKind::DoorGapTight,
        ProblemKind::DepthUnknown,
        ProblemKind::PlateTooBig,
        ProblemKind::DoorSwing,
        ProblemKind::EnclosureDataMissing,
        // Own fixture; see tests/machining_data.
        ProblemKind::MachiningData,
        // Own fixtures; see tests/eplan_style.
        ProblemKind::AmbiguousInterruption,
        ProblemKind::WireNumber,
        ProblemKind::UntaggedDevice,
        ProblemKind::UnnamedTerminal,
        // Own fixture; see tests/designation.
        ProblemKind::DuplicatePin,
        // Own fixture; see tests/designation.
        ProblemKind::EntryPointName,
        ProblemKind::SameShortTag,
        ProblemKind::DuplicatePage,
        ProblemKind::DanglingJunction,
        // Own fixtures; see tests/house_rules.
        ProblemKind::UnwiredTerminal,
        ProblemKind::StrayWireEnd,
        ProblemKind::ContactType,
        ProblemKind::ContactPosition,
        ProblemKind::ContactDrawnTwice,
        ProblemKind::VoltageClassMix,
        ProblemKind::ConductorContinuity,
        ProblemKind::MotorPhases,
        ProblemKind::CoilSupply,
        ProblemKind::PlugPinOneSided,
        ProblemKind::RelaySize,
        ProblemKind::CoilOnPowerFeed,
        // Own fixture; see tests/part_rating.
        ProblemKind::PartRating,
        ProblemKind::CableText,
        ProblemKind::NeutralUse,
        ProblemKind::PlugPins,
        ProblemKind::TagRule,
        ProblemKind::DisplayedTag,
        ProblemKind::StructureCode,
        ProblemKind::WireRange,
        ProblemKind::PointOccupied,
        ProblemKind::FerruleUse,
        // Own fixture; see tests/pin_names.
        ProblemKind::PinNames,
        // Own fixture; see tests/converter_voltage.
        ProblemKind::PowerConverterVoltage,
        // Own fixture; see tests/blue_pe.
        ProblemKind::PeBlock,
        // Own fixture; see novo-tests transformer_taps.
        ProblemKind::TransformerTap,
        // Own fixture; see novo-tests transformer_regulation.
        ProblemKind::TransformerRegulation,
        // Needs a supply stated; see tests/motor_start.
        ProblemKind::MotorStart,
        // Needs a maker statement on the starter; see tests/selectivity_map.
        ProblemKind::StarterCoordination,
        // Needs two contactors on one load; see novo-tests source_interlock.
        ProblemKind::SourceInterlock,
        // Needs a safety relay; see tests/safety_dead_output.
        ProblemKind::DeadSafetyOutput,
        // Needs an incoming rating stated in the project; see tests/incoming_supply.
        ProblemKind::IncomingSupply,
        ProblemKind::SafetyLevelNotMet,
        ProblemKind::SafetyBinding,
        // Only reported once the project turns the EMC check on; see tests/emc_checks.
        ProblemKind::Emc,
        // Wires the editor refuses; see tests/redundant_wires.
        ProblemKind::RedundantWire,
        // Found by the application, which reads the rules; see novo-reports tests/autopilot_rules.
        ProblemKind::WireRule,
        // Needs devices placed so close that no way round is free; see novo-routing tests/bodies_slots_rails.
        ProblemKind::WireThroughDevice,
        // Needs named entries on the enclosure; see tests/cable_entries.
        ProblemKind::CableEntry,
        // Needs a stated current and a part with a range; see tests/part_rating.
        ProblemKind::SettingOutsideRange,
        // Needs a project made from a sizing; see novo-tests tests/crane_sizing_in_drawing.
        ProblemKind::SizingMismatch,
        // Left out by `check` here; asserted above and in tests/earth_fault.
        ProblemKind::NotChecked,
    ];
    let kinds: Vec<ProblemKind> = ProblemKind::ALL
        .into_iter()
        .filter(|k| !needs_more.contains(k))
        .collect();
    for &kind in &kinds {
        let found = by_kind.get(&kind).map_or(0, Vec::len);
        assert_eq!(found, 1, "{kind:?} flagged {found} times: {problems:#?}");
    }
    assert_eq!(problems.len(), kinds.len());

    let one = |kind| by_kind[&kind][0];
    let ids = |list: &[AnyId]| list.to_vec();
    assert_eq!(
        ids(&one(ProblemKind::UnconnectedPin).at),
        vec![AnyId::from(b.lamp)]
    );
    assert_eq!(
        one(ProblemKind::UnconnectedPin).message,
        "=A1+CAB-H1: X2 not connected"
    );
    let dup = one(ProblemKind::DuplicateTag);
    assert!(dup.at.contains(&b.s0_sym.into()));
    assert_eq!(dup.message, "=A1+CAB-S1 is used by 2 devices");
    assert_eq!(
        one(ProblemKind::NoMainFunction).at,
        vec![AnyId::from(b.k1_aux)]
    );
    assert_eq!(
        one(ProblemKind::SeveralMainFunctions).at,
        vec![AnyId::from(b.k1_main), AnyId::from(b.k1_coil)],
        "main circuit page first"
    );
    assert_eq!(
        one(ProblemKind::TooManyContacts).at,
        vec![AnyId::from(b.f2_aux)]
    );
    assert_eq!(
        one(ProblemKind::LoneInterruption).at,
        vec![AnyId::from(b.lone)]
    );
    let short = one(ProblemKind::PotentialConflict);
    assert!(short.at.contains(&b.shorted_wire.into()));
    assert_eq!(short.message, "L and N are defined on one net: a short");
    let overlap = one(ProblemKind::WireOverlap);
    assert_eq!(
        overlap.at,
        b.overlapping
            .iter()
            .map(|&w| AnyId::from(w))
            .collect::<Vec<_>>()
    );
    assert!(overlap.message.contains("share 20.0 mm of line"));
    assert_eq!(
        one(ProblemKind::OpenWire).at,
        vec![AnyId::from(b.open_wire)]
    );
    assert_eq!(
        one(ProblemKind::ZeroLengthWire).at,
        vec![AnyId::from(b.zero_wire)]
    );
    assert_eq!(
        one(ProblemKind::DuplicateTerminal).at.len(),
        2,
        "the drawn -X1:3 and the new one"
    );
    assert!(
        one(ProblemKind::DuplicateTerminal)
            .at
            .contains(&b.extra_terminal.into())
    );
    assert_eq!(
        one(ProblemKind::MissingPart).message,
        "=A1+CAB-H1 has no part"
    );

    let thin = one(ProblemKind::UndersizedWire);
    assert_eq!(
        thin.at,
        vec![AnyId::from(b.f3_sym), AnyId::from(b.thin_wire)]
    );
    assert_eq!(
        thin.message,
        "=A1+CAB-F3 is rated 16 A, but a 1 mm² wire on it carries about 9.6 A in the basic table (planning value)"
    );

    assert_eq!(
        one(ProblemKind::WrongTerminalBlock).message,
        "=A1+CAB-X1:PE is a PE terminal, but its block is not marked PE in the catalog"
    );

    let spare = one(ProblemKind::CableCore);
    assert_eq!(
        spare.message,
        "=A1-W1: core GY is marked spare but carries a wire"
    );
    assert_eq!(
        spare.at,
        vec![AnyId::from(ms.motor_wires[2]), AnyId::from(ms.w1)]
    );
    let named = one(ProblemKind::TerminalUse);
    assert_eq!(
        named.message,
        "=A1+CAB-X1:N is named like an N terminal but is a feed-through terminal"
    );
    assert_eq!(named.at, vec![AnyId::from(ms.x1_syms[1])]);

    let card = one(ProblemKind::Plc);
    assert_eq!(card.at, vec![AnyId::from(b.plc_card)]);
    assert_eq!(card.severity, Severity::Warning);
    assert!(card.message.starts_with("=A1+CAB-A2"), "{}", card.message);

    let summary = Summary::of(&problems);
    assert_eq!(
        (summary.errors, summary.warnings, summary.infos),
        (3, 13, 2)
    );
    // -F1's part is a fuse holder, which has no rating to hold the stated 16 A against.
    assert_eq!(one(ProblemKind::PartRange).severity, Severity::Info);
    assert_eq!(summary.pill_text(), "3 errors · 13 warnings");

    // Reading order: main circuit page, then control page.
    let pages: Vec<Option<PageId>> = problems.iter().map(|p| p.page).collect();
    let first_control = pages
        .iter()
        .position(|p| *p == Some(ms.control_page))
        .unwrap();
    assert!(
        pages[..first_control]
            .iter()
            .all(|p| *p == Some(ms.main_page))
    );
    assert!(problems.iter().all(|p| p.page.is_some()));
}

#[test]
fn undoing_the_damage_clears_every_problem() {
    let (mut doc, ms) = starter();
    break_it(&mut doc, &ms);
    assert!(!check(doc.project()).is_empty());
    doc.undo().unwrap();
    assert!(check(doc.project()).is_empty());
}

#[test]
fn stress_page_checks_in_reasonable_time() {
    // Debug build on CI: a generous bound. Release timing is in
    // `examples/checks_scale.rs` and the handoff notes.
    let mut doc = Document::default();
    stress_page(&mut doc, 10_000).unwrap();
    let start = Instant::now();
    let problems = check(doc.project());
    let took = start.elapsed();
    eprintln!(
        "check, {} symbols: {took:?}",
        doc.project().symbols().count()
    );
    assert!(took < Duration::from_secs(10), "{took:?}");
    let summary = Summary::of(&problems);
    // The ends of the chain are free; the devices have no parts.
    assert_eq!(summary.warnings, 2);
    assert_eq!(summary.errors, 0);
    assert_eq!(summary.infos, doc.project().devices().count());
    assert!(
        problems
            .iter()
            .filter(|p| p.severity == Severity::Warning)
            .all(|p| p.kind == ProblemKind::UnconnectedPin)
    );
}

/// A strip styled for feed-through terminals only still flags its PE
/// terminal, as the parts list does.
#[test]
fn a_strip_without_a_pe_block_is_flagged() {
    let (mut doc, s) = starter();
    doc.execute(Command::SetProperty {
        target: s.x1.into(),
        key: "terminal_part.protective_earth".into(),
        value: None,
    })
    .unwrap();
    let problems = check(doc.project());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert_eq!(problems[0].kind, ProblemKind::MissingPart);
    assert!(
        problems[0].message.contains("PE"),
        "{}",
        problems[0].message
    );
}

/// Gives the starter's -X1 catalog articles with type numbers: `pe` is the
/// type number of the block its PE terminal uses.
fn catalog_blocks(doc: &mut Document, s: &MotorStarter, pe: &str) {
    doc.transact("Blocks", |tx| {
        for (kind, order, type_number) in [
            ("feedthrough", "3044076", "UT 2,5"),
            ("protective_earth", "3044092", pe),
        ] {
            let part = tx.add_part("Phoenix Contact", format!("{order}-{type_number}"))?;
            tx.update::<Part>(part, |p| p.type_number = type_number.into())?;
            tx.set_property(
                s.x1,
                format!("terminal_part.{kind}"),
                Some(Value::Int(i64::try_from(part.0).expect("small id"))),
            )?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_pe_terminal_on_a_grey_block_is_flagged() {
    let (mut doc, s) = starter();
    catalog_blocks(&mut doc, &s, "UT 2,5-PE");
    assert!(check(doc.project()).is_empty());

    // The tester's case: -X1:PE ordered as a grey UT 2,5.
    catalog_blocks(&mut doc, &s, "UT 2,5");
    let problems = check(doc.project());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    let p = &problems[0];
    assert_eq!(p.kind, ProblemKind::WrongTerminalBlock);
    assert_eq!(p.severity, Severity::Warning);
    assert_eq!(
        p.message,
        "=A1+CAB-X1:PE is a PE terminal, but its block is not marked PE in the catalog"
    );
    assert!(
        matches!(p.at[..], [AnyId::Symbol(_)]),
        "marks the drawn PE terminal"
    );
}

#[test]
fn plain_terminals_on_a_pe_block_are_flagged() {
    let (mut doc, s) = starter();
    catalog_blocks(&mut doc, &s, "UT 2,5-PE");
    // Every feed-through terminal of -X1 gets the PE block.
    doc.transact("Swap", |tx| {
        let pe_part = tx
            .project()
            .parts()
            .find(|p| p.type_number == "UT 2,5-PE")
            .expect("pe block")
            .id;
        tx.set_property(
            s.x1,
            "terminal_part.feedthrough",
            Some(Value::Int(i64::try_from(pe_part.0).expect("small id"))),
        )
    })
    .unwrap();
    let problems = check(doc.project());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert_eq!(
        problems[0].message,
        "=A1+CAB-X1:1, 2, 3 are not PE terminals, but their block is marked PE in the catalog"
    );
    assert_eq!(problems[0].at.len(), 3);
}

#[test]
fn green_yellow_core_misuse_is_an_error() {
    let (mut doc, ms) = starter();
    // L1 on the green-yellow core, PE on the black one.
    doc.transact("Swap", |tx| novo_cables::swap_cores(tx, ms.w1, 0, 3))
        .unwrap();
    let problems = check(doc.project());
    assert_eq!(problems.len(), 2, "{problems:#?}");
    assert!(problems.iter().all(|p| p.kind == ProblemKind::CableCore));
    assert!(problems.iter().all(|p| p.severity == Severity::Error));
}

#[test]
fn a_shield_on_a_deleted_terminal_floats_again() {
    let (mut doc, ms) = starter();
    let (terminal, _) = doc
        .transact("Shield", |tx| {
            let core = novo_cables::add_shield(tx, ms.w1)?;
            let terminal = tx.add_terminal(ms.x1, "SH")?;
            novo_cables::connect_shield(
                tx,
                ms.w1,
                core,
                Some(novo_cables::ShieldConnection::Terminal(terminal)),
            )?;
            Ok(terminal)
        })
        .unwrap();
    assert!(check(doc.project()).is_empty());

    doc.transact("Delete", |tx| tx.remove(terminal)).unwrap();
    let problems = check(doc.project());
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert_eq!(problems[0].kind, ProblemKind::CableCore);
    assert_eq!(problems[0].severity, Severity::Warning);
    assert_eq!(problems[0].at, vec![AnyId::from(ms.w1)]);
}
