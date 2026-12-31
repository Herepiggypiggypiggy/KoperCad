//! The calculation sheet (crate::calc_view) on the Gate 1 motor starter:
//! it names what is missing, then gives numbers and clauses once the
//! inputs are entered.

use novo_checks::calc::circuit::Status;
use novo_checks::calc::tables::TableSet;
use novo_checks::calc_view::{CalcSheet, StarterChoice, calc_sheet, clause};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    (doc, ms)
}

fn sheet(doc: &Document) -> CalcSheet {
    calc_sheet(
        doc.project(),
        &doc.project().netlist(),
        StarterChoice::default(),
        &TableSet::builtin(),
    )
}

fn feed(doc: &mut Document, ms: &MotorStarter, section: f64, length: f64) -> WireId {
    let wire = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 1))
        .next()
        .expect("wire on the fuse's load side");
    doc.transact("Numbers", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 10.0.into());
        })?;
        tx.update::<Wire>(wire, |w| w.cross_section_mm2 = Some(section))?;
        tx.set_property(wire, "length_m", Some(length.into()))?;
        tx.set_property(wire, "load_current_a", Some(12.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(16.0.into()))?;
        tx.set_property(ms.f1, "breaking_capacity_ka", Some(50.0.into()))
    })
    .unwrap();
    wire
}

#[test]
fn without_a_supply_the_sheet_names_it_and_judges_nothing() {
    let (doc, _) = starter();
    let s = sheet(&doc);
    assert!(s.supply.is_none());
    assert!(
        s.missing
            .iter()
            .any(|m| m.contains("short-circuit current"))
    );
    assert!(s.circuits.iter().all(|c| c.report.is_none()));
    assert!(s.planning_values);
}

#[test]
fn a_circuit_with_inputs_gets_rows_with_numbers_and_clauses() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    let s = sheet(&doc);
    assert!(s.supply.as_deref().is_some_and(|t| t.contains("10.0 kA")));
    let c = s
        .circuits
        .iter()
        .find(|c| c.device == ms.f1)
        .expect("the fuse is a circuit");
    let report = c.report.as_ref().expect("judged");
    let overload = report.rows.iter().find(|r| r.title == "Overload").unwrap();
    assert_eq!(overload.status, Status::Pass, "{}", overload.text);
    assert!(overload.limit.is_some());
    assert!(clause("Overload").contains("433"));
    assert!(clause("Disconnection").contains("411"));
    assert!(s.tables.contains("not checked against the standard"));
}

#[test]
fn a_failing_circuit_gets_a_smallest_passing_section() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 1.5, 150.0);
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    assert!(c.report.as_ref().unwrap().has_failure());
    match c.smallest_section_mm2 {
        Some(Some(section)) => assert!(section > 1.5, "{section}"),
        other => panic!("expected a section, got {other:?}"),
    }
    assert!(s.failing() >= 1);
}

#[test]
fn without_a_stated_load_the_motor_current_is_used_and_said() {
    let (mut doc, ms) = starter();
    let wire = feed(&mut doc, &ms, 2.5, 20.0);
    doc.transact("No load", |tx| {
        tx.set_property(wire, "load_current_a", None)
    })
    .unwrap();
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    let report = c.report.as_ref().unwrap();
    assert!(
        report.assumptions.iter().any(|n| n.contains("motors fed")),
        "{:?}",
        report.assumptions
    );
}

#[test]
fn the_panel_rating_counts_components_and_knows_the_available_current() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    doc.transact("SCCR", |tx| {
        tx.set_property(ms.f1, "sccr_ka", Some(50.0.into()))
    })
    .unwrap();
    let s = sheet(&doc);
    assert!(s.panel.components >= 1);
    assert_eq!(s.panel.available_ka.map(|a| a.round()), Some(10.0));
    assert!(s.panel.result.panel_ka.is_some() || !s.panel.result.unknown.is_empty());
}

#[test]
fn a_motor_starter_is_sized_from_the_nameplate_current() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    let wire = ms.motor_wires[0];
    doc.transact("Motor", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(9.0.into()))?;
        tx.set_property(wire, "length_m", Some(15.0.into()))
    })
    .unwrap();
    let s = sheet(&doc);
    let m = s.starters.iter().find(|m| m.motor == ms.m1).expect("motor");
    assert!(m.missing.is_empty(), "{:?}", m.missing);
    let proposal = m
        .result
        .as_ref()
        .expect("sized")
        .as_ref()
        .expect("proposal");
    assert!((proposal.motor_current_a - 9.0).abs() < 1e-9);
    assert!(proposal.cable_mm2 >= 1.5);
}

#[test]
fn the_wire_panel_installation_key_is_read_as_the_installation_method() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 1.5, 10.0);
    let wires: Vec<WireId> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("Method", |tx| {
        for w in wires {
            tx.set_property(w, "installation_method", Some("C".into()))?;
        }
        Ok(())
    })
    .unwrap();
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    assert!(
        !c.missing
            .iter()
            .any(|m| m.starts_with("installation_method"))
    );
}

fn drop_percent(s: &CalcSheet, device: DeviceId) -> f64 {
    let c = s.circuits.iter().find(|c| c.device == device).unwrap();
    c.report
        .as_ref()
        .unwrap()
        .rows
        .iter()
        .find(|r| r.title == "Voltage drop")
        .and_then(|r| r.value)
        .unwrap()
}

#[test]
fn a_stated_power_factor_changes_the_voltage_drop() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 95.0, 100.0);
    let base = drop_percent(&sheet(&doc), ms.f1);
    let wires: Vec<WireId> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("pf", |tx| {
        for w in wires {
            tx.set_property(w, "power_factor", Some(0.8.into()))?;
        }
        Ok(())
    })
    .unwrap();
    let s = sheet(&doc);
    assert!((drop_percent(&s, ms.f1) - base).abs() > 1e-6);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    let notes = &c.report.as_ref().unwrap().assumptions;
    assert!(!notes.iter().any(|n| n.contains("power factor 1 assumed")));
}

#[test]
fn the_starter_route_reads_ambient_and_grouping_like_the_circuit_rows() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    doc.transact("motor", |tx| {
        tx.set_property(ms.m1, "rated_current_a", Some(9.0.into()))?;
        tx.set_property(ms.motor_wires[0], "length_m", Some(15.0.into()))
    })
    .unwrap();
    let plain = sheet(&doc);
    let m = plain.starters.iter().find(|m| m.motor == ms.m1).unwrap();
    assert!(m.notes.iter().any(|n| n.contains("ambient")));
    doc.transact("hot", |tx| {
        tx.set_property(ms.motor_wires[0], "ambient_c", Some(55.0.into()))?;
        tx.set_property(ms.motor_wires[0], "grouped_circuits", Some(9.0.into()))
    })
    .unwrap();
    let hot = sheet(&doc);
    let m = hot.starters.iter().find(|m| m.motor == ms.m1).unwrap();
    assert!(!m.notes.iter().any(|n| n.contains("ambient")));
    let a = plain.starters.iter().find(|m| m.motor == ms.m1).unwrap();
    let cable = |e: &novo_checks::calc_view::StarterEntry| {
        e.result.as_ref().unwrap().as_ref().unwrap().cable_mm2
    };
    assert!(cable(m) >= cable(a));
}

#[test]
fn a_thin_neutral_wire_is_not_judged_and_the_line_wire_is_reported() {
    let (mut doc, ms) = starter();
    let load_side = feed(&mut doc, &ms, 0.5, 200.0);
    let line_side = doc
        .project()
        .wires_at(Endpoint::pin(ms.f1_sym, 0))
        .next()
        .expect("wire on the fuse's line side");
    doc.transact("potentials", |tx| {
        let n = tx.add_potential("N", PotentialKind::Neutral)?;
        let l = tx.add_potential("L1x", PotentialKind::Line)?;
        tx.update::<Potential>(n, |p| p.voltage = Some(0.1))?;
        tx.update::<Potential>(l, |p| p.voltage = Some(400.0))?;
        tx.set_wire_potential(load_side, Some(n))?;
        tx.set_wire_potential(line_side, Some(l))?;
        tx.update::<Wire>(line_side, |w| w.cross_section_mm2 = Some(4.0))?;
        tx.set_property(line_side, "length_m", Some(10.0.into()))
    })
    .unwrap();
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    // The line wire and the motor wires behind it are judged, the neutral not.
    assert_ne!(c.wire, Some(load_side), "{c:?}");
    assert!(c.judged_wires >= 2, "{c:?}");
}

/// One project, one panel rating: the Calculations sheet and the Protection
/// study read the same components in the same order (marked rating, else a
/// protective device's interrupting rating, else the default of its kind).
#[test]
fn calculations_and_the_protection_window_give_one_panel_rating() {
    use novo_checks::protection::model::Study;
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    doc.transact("ratings", |tx| {
        tx.set_property(ms.f1, "breaking_capacity_ka", Some(50.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(16.0.into()))?;
        tx.set_property(ms.k1, "sccr_ka", Some(10.0.into()))?;
        tx.set_property(ms.f2, "rated_current_a", Some(6.3.into()))?;
        tx.set_property(ms.f2, "sccr_ka", Some(8.0.into()))
    })
    .unwrap();
    let calc = sheet(&doc).panel.result.panel_ka;
    let project = doc.project();
    let study = Study::read(project, &project.netlist());
    let protection = study.sccr("Gate 1").panel_sccr_ka;
    assert_eq!(calc, Some(8.0), "calculations");
    assert_eq!(protection, 8.0, "protection window");
    // The fuse's interrupting rating, not a default, counts in both.
    doc.transact("relay up", |tx| {
        tx.set_property(ms.f2, "sccr_ka", Some(60.0.into()))
    })
    .unwrap();
    let calc = sheet(&doc).panel.result.panel_ka;
    let project = doc.project();
    let study = Study::read(project, &project.netlist());
    assert_eq!(calc, Some(10.0));
    assert_eq!(study.sccr("Gate 1").panel_sccr_ka, 10.0);
}

/// B7-418: the sheet names what is missing in words, not by the property name.
#[test]
fn a_wire_without_a_length_is_listed_in_words() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 6.0, 5.0);
    let bare = after(&doc, ms.k1_main);
    doc.transact("Bare", |tx| {
        tx.update::<Wire>(bare, |w| w.cross_section_mm2 = Some(2.5))?;
        tx.set_property(bare, "length_m", None)
    })
    .unwrap();
    let s = sheet(&doc);
    let listed: Vec<&String> = s.circuits.iter().flat_map(|c| &c.unchecked).collect();
    assert!(
        listed.iter().any(|u| u.ends_with(": no length")),
        "{listed:?}"
    );
    assert!(!listed.iter().any(|u| u.contains("length_m")), "{listed:?}");
}

/// The wire on a device's load side.
fn after(doc: &Document, symbol: SymbolId) -> WireId {
    doc.project()
        .wires_at(Endpoint::pin(symbol, 1))
        .next()
        .expect("wire on the load side")
}

#[test]
fn a_thin_wire_behind_the_contactor_is_judged() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 6.0, 5.0);
    let thin = after(&doc, ms.k1_main);
    doc.transact("Thin", |tx| {
        tx.update::<Wire>(thin, |w| w.cross_section_mm2 = Some(0.75))?;
        tx.set_property(thin, "length_m", Some(5.0.into()))?;
        tx.set_property(thin, "load_current_a", Some(12.0.into()))
    })
    .unwrap();
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    assert!(c.unchecked.iter().any(|u| u.contains("0.75")), "{c:?}");
}

#[test]
fn a_thin_wire_in_a_parallel_branch_is_judged() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 6.0, 5.0);
    // A second wire beside the one behind the contactor.
    let beside = after(&doc, ms.k1_main);
    let (from, to) = {
        let w = doc.project().wire(beside).unwrap();
        (w.from, w.to)
    };
    let thin = doc
        .transact("Branch", |tx| {
            tx.update::<Wire>(beside, |w| w.cross_section_mm2 = Some(6.0))?;
            tx.set_property(beside, "length_m", Some(5.0.into()))?;
            let thin = tx.connect(from, to)?;
            tx.update::<Wire>(thin, |w| w.cross_section_mm2 = Some(0.75))?;
            tx.set_property(thin, "length_m", Some(5.0.into()))?;
            Ok(thin)
        })
        .unwrap()
        .0;
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    assert!(
        c.unchecked.iter().any(|u| u.contains("0.75")),
        "{thin:?} {c:?}"
    );
}

/// PC2-66: a short panel wire with a length must not pass the circuit while
/// the cable out to the motor has none.
#[test]
fn a_motor_cable_without_a_length_is_not_passed_on_the_panel_wire() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 2.0);
    doc.transact("No cable length", |tx| {
        tx.update::<Cable>(ms.w1, |c| c.length_m = None)
    })
    .unwrap();
    let status = |s: &CalcSheet, title: &str| {
        let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
        let mut rows = c.report.as_ref().unwrap().rows.iter();
        let row = rows.find(|r| r.title == title).unwrap();
        (row.status, row.text.clone())
    };
    let before = sheet(&doc);
    for title in ["Voltage drop", "Short-circuit (minimum)"] {
        let (got, text) = status(&before, title);
        assert_eq!(got, Status::Unknown, "{title}: {text}");
        assert!(text.starts_with("not checked, length missing"), "{text}");
    }
    let c = before.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    assert!(
        c.missing.iter().any(|m| m.ends_with("to the load")),
        "{:?}",
        c.missing
    );

    doc.transact("Cable length", |tx| {
        tx.update::<Cable>(ms.w1, |c| c.length_m = Some(25.0))
    })
    .unwrap();
    let (got, text) = status(&sheet(&doc), "Voltage drop");
    assert_eq!(got, Status::Pass, "{text}");
}

#[test]
fn a_current_the_part_cannot_be_set_to_does_not_pass_overload() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    doc.transact("Range", |tx| {
        tx.set_property(ms.f1, "setting_min_a", Some(3.5.into()))?;
        tx.set_property(ms.f1, "setting_max_a", Some(5.0.into()))
    })
    .unwrap();
    let s = sheet(&doc);
    let c = s.circuits.iter().find(|c| c.device == ms.f1).unwrap();
    let report = c.report.as_ref().unwrap();
    let overload = report.rows.iter().find(|r| r.title == "Overload").unwrap();
    assert_eq!(overload.status, Status::Fail, "{}", overload.text);
    assert!(overload.text.contains("3.5 to 5 A"), "{}", overload.text);
    assert_eq!(c.smallest_section_mm2, None);
}

#[test]
fn wires_of_one_number_are_listed_once() {
    let (mut doc, ms) = starter();
    let fed = feed(&mut doc, &ms, 6.0, 5.0);
    let others: Vec<WireId> = doc
        .project()
        .wires()
        .map(|w| w.id)
        .filter(|w| *w != fed)
        .collect();
    doc.transact("One number", |tx| {
        for wire in &others {
            tx.update::<Wire>(*wire, |w| {
                w.number = Some("17".into());
                w.cross_section_mm2 = Some(2.5);
            })?;
        }
        Ok(())
    })
    .unwrap();
    for c in sheet(&doc).circuits {
        let mut lines = c.unchecked.clone();
        lines.sort();
        lines.dedup();
        assert_eq!(lines.len(), c.unchecked.len(), "{:?}", c.unchecked);
    }
}

#[test]
fn the_report_states_every_input_formula_and_verdict() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    let s = sheet(&doc);
    let text = novo_checks::calc_report::calculation_report(&s);
    for wanted in [
        // The thinnest wire of the circuit is the one shown: the motor
        // lead behind the overload relay.
        "| Load current Ib | 4.58 A |",
        "| Overload relay setting | 4.58 A |",
        "| Length L | 12 m |",
        "| Device rating In | 16 A |",
        "### Overload: pass",
        "Ib <= In <= Iz",
        "At the cable end: Ik3 max",
        "Planning values",
    ] {
        assert!(text.contains(wanted), "{wanted} is missing:\n{text}");
    }
    // Every judged row has its rule written out.
    for c in s.circuits.iter().filter_map(|c| c.report.as_ref()) {
        for row in &c.rows {
            assert!(
                !novo_checks::calc_report::formula(row.title).is_empty(),
                "no formula for {}",
                row.title
            );
        }
    }
}

#[test]
fn the_drives_of_a_project_give_the_harmonic_source_current() {
    use novo_checks::calc::power_quality::project_drives;
    let mut doc = Document::default();
    doc.transact("Drives", |tx| {
        let page = tx.add_page("1")?;
        for (i, (tag, key, value)) in [
            ("T1", "input_current_a", Some(20.0)),
            ("T2", "power_kw", Some(5.5)),
            ("T3", "power_kw", None),
            ("T4", "rated_power_kw", Some(2.2)),
        ]
        .into_iter()
        .enumerate()
        {
            let device = tx.add_device(DeviceTag::product(tag), "")?;
            if let Some(v) = value {
                tx.set_property(device, key, Some(v.into()))?;
            }
            tx.place_symbol(
                page,
                "iec/drives/frequency_converter",
                Placement::at(Point::new(40.0 * i as f64, 0.0)),
                vec![Pin::new("L1", 0.0, 0.0)],
                SymbolRole::Device { device, main: true },
            )?;
        }
        Ok(())
    })
    .unwrap();
    let found = project_drives(doc.project(), 400.0);
    // 5.5 kW and a 2.2 kW rating are shaft power: over their typical efficiencies
    // (0.896 and 0.867) and (√3 · 400 · 0.95), 9.33 and 3.86 A on top of the stated 20 A.
    assert!((found.input_a - 33.18).abs() < 0.01, "{found:?}");
    assert_eq!(found.drives.len(), 3);
    assert_eq!(found.unknown.len(), 1);
}

#[test]
fn the_report_names_what_was_not_checked() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 2.5, 20.0);
    let mut s = sheet(&doc);
    s.circuits[0].unchecked = vec!["wire 14: cross-section not stated".to_owned()];
    let text = novo_checks::calc_report::calculation_report(&s);
    assert!(
        text.contains("- Not checked: wire 14: cross-section not stated"),
        "{text}"
    );
    assert!(text.contains("is not passing"), "{text}");
}

#[test]
fn the_report_of_a_failing_circuit_says_which_section_passes_and_why() {
    let (mut doc, ms) = starter();
    feed(&mut doc, &ms, 1.5, 200.0);
    let s = sheet(&doc);
    let failing = s
        .circuits
        .iter()
        .find(|c| c.decided_by.is_some())
        .expect("200 m of 1.5 mm² fails");
    let size = failing.smallest_section_mm2.flatten().unwrap();
    let text = novo_checks::calc_report::calculation_report(&s);
    assert!(
        text.contains(&format!("Smallest passing section: {size} mm²")),
        "{text}"
    );
    assert!(text.contains("Decided by "), "{text}");
}
