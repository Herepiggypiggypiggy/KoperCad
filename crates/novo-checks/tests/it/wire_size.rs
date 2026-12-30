//! Wire sizing on the distribution board fixture: the section every power
//! wire needs for the load and the protective device above it.

use std::collections::BTreeMap;

use novo_checks::calc::tables::TableSet;
use novo_checks::single_line::Origin;
use novo_checks::wire_size::{Governs, Verdict, WireSizes, size_from, smallest_for_current};
use novo_core::*;
use novo_tests::{Board, distribution_board};

fn board() -> (Document, Board) {
    let mut doc = Document::default();
    let board = distribution_board(&mut doc).unwrap();
    (doc, board)
}

fn sizes(doc: &Document) -> WireSizes {
    let p = doc.project();
    let tables = TableSet::builtin();
    let diagram = novo_checks::single_line::single_line(p, &p.netlist(), &tables, &BTreeMap::new());
    size_from(p, &diagram, &tables, &BTreeMap::new())
}

fn set(doc: &mut Document, wires: &[WireId], key: &str, value: Value) {
    doc.transact("State", |tx| {
        for w in wires {
            tx.set_property(*w, key, Some(value.clone()))?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
fn every_wire_of_a_run_is_sized_for_the_larger_of_load_and_protective_device() {
    let (doc, b) = board();
    let s = sizes(&doc);
    // Motor M1 states 12 A behind a 16 A breaker: the cable is rated for
    // the breaker, 16 A.
    for w in b.wires["m1"] {
        let r = s.get(w).expect("sized");
        assert_eq!(r.load_a, 12.0);
        assert_eq!(r.load_origin, Origin::Stated);
        assert_eq!(r.design_a, 16.0);
        assert_eq!(r.protector.as_ref().map(|p| p.1), Some(16.0));
        let expect = smallest_for_current(
            &TableSet::builtin(),
            16.0,
            r.insulation,
            r.method,
            r.loaded,
            30.0,
            1,
        );
        assert_eq!(r.required_mm2, expect);
        assert!(r.for_current_mm2.is_some());
    }
}

#[test]
fn defaults_the_drawing_does_not_state_make_the_result_an_estimate() {
    let (doc, b) = board();
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert!(r.is_estimate());
    assert!(r.assumed.contains(&"installation method C"));
    assert!(r.needs_text().ends_with("(estimate)"), "{}", r.needs_text());
}

#[test]
fn stated_conditions_drop_the_estimate_mark() {
    let (mut doc, b) = board();
    for (_, w) in b.wires.clone() {
        set(&mut doc, &w, "install_method", Value::Text("C".into()));
        set(&mut doc, &w, "ambient_c", Value::Float(30.0));
        set(&mut doc, &w, "grouped_circuits", Value::Int(1));
    }
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert!(r.assumed.is_empty(), "{:?}", r.assumed);
    assert!(!r.is_estimate());
    assert!(!r.needs_text().contains("estimate"));
}

#[test]
fn a_hot_bunched_cabinet_needs_a_thicker_wire_than_the_reference_conditions() {
    let (mut doc, b) = board();
    let cold = sizes(&doc)
        .get(b.wires["m1"][0])
        .unwrap()
        .required_mm2
        .unwrap();
    set(&mut doc, &b.wires["m1"], "ambient_c", Value::Float(50.0));
    set(&mut doc, &b.wires["m1"], "grouped_circuits", Value::Int(6));
    let hot = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert!(hot.required_mm2.unwrap() > cold, "{hot:?} vs {cold}");
    assert!(hot.derating < 0.6, "{}", hot.derating);
}

#[test]
fn a_wire_thinner_than_needed_is_undersized_and_says_why() {
    let (mut doc, b) = board();
    doc.transact("Thin", |tx| {
        for w in b.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(b.m1, "rated_current_a", Some(25.0.into()))?;
        tx.set_property(b.q2, "rated_current_a", Some(32.0.into()))
    })
    .unwrap();
    let s = sizes(&doc);
    let r = s.get(b.wires["m1"][0]).unwrap();
    assert_eq!(r.verdict, Verdict::Undersized);
    assert_eq!(r.governs, Governs::Current);
    assert_eq!(r.stated_mm2, Some(1.5));
    assert!(r.required_mm2.unwrap() > 1.5);
    assert!(r.reasons[0].contains("32 A"), "{:?}", r.reasons);
    assert!(r.verdict_text().starts_with("undersized"));
    assert!(s.undersized().count() >= 3);
    // The heater's run is not blamed.
    assert!(
        b.wires["e1"]
            .iter()
            .all(|w| s.get(*w).is_none_or(|r| r.verdict != Verdict::Undersized))
    );
}

#[test]
fn a_wire_thick_enough_is_adequate_and_drawn_at_its_own_section() {
    let (mut doc, b) = board();
    doc.transact("Thick", |tx| {
        for w in b.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(10.0))?;
        }
        Ok(())
    })
    .unwrap();
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert_eq!(r.verdict, Verdict::Adequate);
    assert_eq!(r.drawn_mm2(), Some((10.0, false)));
    assert!(r.iz_a.unwrap() > r.design_a);
}

#[test]
fn a_wire_with_no_section_is_drawn_at_the_section_it_needs() {
    let (doc, b) = board();
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    if r.stated_mm2.is_none() {
        assert_eq!(r.verdict, Verdict::NoSection);
        assert_eq!(r.drawn_mm2(), r.required_mm2.map(|s| (s, true)));
    }
}

#[test]
fn sizing_twice_gives_the_same_answer() {
    let (doc, _) = board();
    assert_eq!(sizes(&doc), sizes(&doc));
}

#[test]
fn a_stated_let_through_energy_can_set_the_section_by_the_adiabatic_rule() {
    use novo_checks::wire_size::Governs;
    let (mut doc, b) = board();
    // Q2 lets 50 000 A²s through. 1.5 mm² PVC withstands 115² · 1.5² = 29 756:
    // the load alone needs only 1.5 mm², the short circuit needs 2.5.
    doc.transact("Let-through", |tx| {
        for w in b.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(b.q2, "let_through_i2t", Some(50_000.0.into()))
    })
    .unwrap();
    let s = sizes(&doc);
    for w in b.wires["m1"] {
        let r = s.get(w).unwrap();
        assert_eq!(r.for_current_mm2, Some(1.5));
        assert_eq!(r.for_short_circuit_mm2, Some(2.5));
        assert_eq!(r.required_mm2, Some(2.5));
        assert_eq!(r.governs, Governs::ShortCircuit);
        assert_eq!(r.verdict, Verdict::Undersized);
        assert!(r.reasons[0].contains("A²s"), "{:?}", r.reasons);
    }
}

#[test]
fn without_a_stated_let_through_energy_the_short_circuit_is_not_judged() {
    let (doc, b) = board();
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert_eq!(r.for_short_circuit_mm2, None);
}

fn cable_rating_wires(doc: &Document) -> Vec<WireId> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::CableRating)
        .flat_map(|p| p.at)
        .filter_map(|a| match a {
            AnyId::Wire(w) => Some(w),
            _ => None,
        })
        .collect()
}

#[test]
fn every_undersized_phase_wire_is_a_check_problem_once_the_method_is_stated() {
    let (mut doc, b) = board();
    doc.transact("Thin", |tx| {
        for w in b.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(b.m1, "rated_current_a", Some(25.0.into()))?;
        tx.set_property(b.q2, "rated_current_a", Some(32.0.into()))
    })
    .unwrap();
    set(
        &mut doc,
        &b.wires["m1"],
        "installation_method",
        Value::Text("C".into()),
    );
    let flagged = cable_rating_wires(&doc);
    for w in b.wires["m1"] {
        assert!(flagged.contains(&w), "{w:?} not flagged: {flagged:?}");
    }
    // Each wire once.
    let mut unique = flagged.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), flagged.len(), "{flagged:?}");
}

#[test]
fn without_a_stated_method_only_what_fails_in_the_best_method_is_reported() {
    let (mut doc, b) = board();
    let set = |doc: &mut Document, amps: f64| {
        doc.transact("Thin", |tx| {
            for w in b.wires["m1"] {
                tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
            }
            tx.set_property(b.q2, "rated_current_a", Some(amps.into()))
        })
        .unwrap();
    };
    // 17 A on 1.5 mm2 passes clipped on a tray (17.5 A) and fails in conduit:
    // the Check list does not guess the method.
    set(&mut doc, 17.0);
    let flagged = cable_rating_wires(&doc);
    assert!(
        !b.wires["m1"].iter().any(|w| flagged.contains(w)),
        "{flagged:?}"
    );
    // 32 A fails in every method.
    set(&mut doc, 32.0);
    let flagged = cable_rating_wires(&doc);
    assert!(
        b.wires["m1"].iter().any(|w| flagged.contains(w)),
        "{flagged:?}"
    );
}

/// A protective setting far below the motor current must not hide that the
/// drawn section cannot carry the motor.
#[test]
fn a_load_the_section_cannot_carry_is_a_problem_behind_a_low_setting() {
    let (mut doc, b) = board();
    let wires = b.wires["m1"];
    doc.transact("Big motor behind a low setting", |tx| {
        for w in wires {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(b.m1, "rated_current_a", Some(66.0.into()))?;
        tx.set_property(b.q2, "rated_current_a", Some(10.0.into()))
    })
    .unwrap();
    let found: Vec<_> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::UndersizedWire)
        .collect();
    let covered: Vec<AnyId> = found.iter().flat_map(|p| p.at.clone()).collect();
    for w in wires {
        assert!(covered.contains(&AnyId::Wire(w)), "{w:?}: {found:?}");
    }
    assert!(
        found.iter().any(|p| p.message.contains("66 A")),
        "{found:?}"
    );
}

/// The load of a motor reaches every device in its feeder.
#[test]
fn the_motor_current_is_the_load_of_the_devices_that_feed_it() {
    let mut doc = Document::default();
    let h = novo_tests::motor_starter(&mut doc).unwrap();
    doc.transact("Big motor", |tx| {
        tx.set_property(h.m1, "rated_current_a", Some(66.0.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    for device in [h.f1, h.k1, h.f2] {
        assert_eq!(loads.get(&device), Some(&66.0), "{loads:?}");
    }
    assert!(!loads.contains_key(&h.s0), "{loads:?}");
}

/// PW-A-100: a circuit of a distribution board states no load, but its
/// breaker is known, so the cable still has to carry the breaker's rating.
#[test]
fn a_run_with_no_stated_load_is_sized_for_its_protective_device() {
    let (mut doc, b) = board();
    doc.transact("No load", |tx| {
        tx.set_property(b.m1, "rated_current_a", None)?;
        tx.set_property(b.m1, "power_kw", None)
    })
    .unwrap();
    let s = sizes(&doc);
    for w in b.wires["m1"] {
        let r = s.get(w).expect("sized");
        assert_eq!(r.design_a, 16.0);
        assert_eq!(r.load_origin, Origin::Assumed);
        assert!(r.is_estimate());
        assert!(r.assumed.iter().any(|a| a.starts_with("no load stated")));
        assert!(r.for_drop_mm2.is_none(), "no drop without a load");
        assert!(r.required_mm2.is_some());
    }
}

/// PW-A-100: the grouping factor counts circuits in a duct. A breaker, the
/// cable to it and the cable from it to its motor are one circuit, not three.
#[test]
fn the_runs_behind_one_protective_device_are_one_circuit_in_a_duct() {
    use novo_checks::wire_size::grouping_from_ducts;
    use novo_routing::model::Routed;
    use novo_routing::{Kind, Route};
    let (doc, b) = board();
    let p = doc.project();
    let diagram = novo_checks::single_line::single_line(
        p,
        &p.netlist(),
        &TableSet::builtin(),
        &BTreeMap::new(),
    );
    let ducted = |runs: &[&str]| {
        let routes = runs
            .iter()
            .flat_map(|r| b.wires[*r])
            .map(|w| {
                let route = Route {
                    job: w.raw(),
                    kind: Kind::Ducted,
                    points: Vec::new(),
                    points3: Vec::new(),
                    ducts: vec![1],
                    rails: Vec::new(),
                    blocked: false,
                    detour_mm: 0.0,
                    rise_mm: 0.0,
                    bends: 0,
                    length_mm: 1.0,
                };
                (w.raw(), route)
            })
            .collect();
        grouping_from_ducts(
            p,
            &diagram,
            &Routed {
                routes,
                ..Routed::default()
            },
        )
    };
    assert_eq!(ducted(&["q2", "m1"]).get(&b.wires["m1"][0]), None);
    assert_eq!(ducted(&["q2", "m1", "q3"]).get(&b.wires["m1"][0]), Some(&2));
}

/// PW-A-100: a motor breaker with no load stated is judged at the current it
/// is set to, and at the top of its range while no setting is stated.
#[test]
fn a_motor_breaker_is_judged_at_its_setting_else_the_top_of_its_range() {
    let (mut doc, b) = board();
    let symbols: Vec<_> = doc
        .project()
        .symbols_of_device(b.q2)
        .iter()
        .map(|s| s.id)
        .collect();
    doc.transact("Motor breaker, no load", |tx| {
        for s in &symbols {
            tx.update::<SymbolInstance>(*s, |s| {
                s.symbol = "iec/protection/motor_protection_breaker".into()
            })?;
        }
        for w in b.wires["m1"] {
            tx.update::<Wire>(w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(b.m1, "rated_current_a", None)?;
        tx.set_property(b.q2, "rated_current_a", Some(25.0.into()))
    })
    .unwrap();
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert_eq!(r.design_a, 25.0);
    assert_eq!(r.verdict, Verdict::Undersized);
    assert!(
        r.reasons[0].contains("top of the setting range of =A1+CAB-Q2, no setting stated"),
        "{:?}",
        r.reasons
    );

    doc.transact("Set", |tx| {
        tx.set_property(b.q2, "setting_min_a", Some(10.0.into()))?;
        tx.set_property(b.q2, "setting_max_a", Some(25.0.into()))?;
        tx.set_property(b.q2, "setting_a", Some(12.0.into()))
    })
    .unwrap();
    let r = sizes(&doc).get(b.wires["m1"][0]).unwrap().clone();
    assert_eq!(r.design_a, 12.0);
    assert_eq!(r.verdict, Verdict::Adequate);
}

/// Six bunched circuits (k2 = 0.57), method C, PVC, three loaded conductors,
/// 30 °C: 1.5 mm² carries 17.5 × 0.57 = 9.98 A. Behind a 16 A breaker that is
/// too little, but the overload relay set to 9 A on the way to the motor is
/// the overload protection (IEC 60364-4-43 §433.2.2), and 9 ≤ 9.98.
#[test]
fn a_relay_on_the_way_to_the_motor_is_what_the_cable_is_compared_with() {
    let mut doc = Document::default();
    let ms = novo_tests::motor_starter(&mut doc).unwrap();
    let wires: Vec<WireId> = doc.project().wires().map(|w| w.id).collect();
    set(&mut doc, &wires, "grouped_circuits", Value::Int(6));
    doc.transact("Numbers", |tx| {
        for w in &wires {
            tx.update::<Wire>(*w, |w| w.cross_section_mm2 = Some(1.5))?;
        }
        tx.set_property(ms.m1, "rated_current_a", Some(9.0.into()))?;
        tx.set_property(ms.f1, "rated_current_a", Some(16.0.into()))
    })
    .unwrap();
    let motor = ms.motor_wires[0];
    // Without a setting on the relay the breaker is what protects.
    let bare = sizes(&doc).get(motor).expect("sized").clone();
    assert_eq!(bare.design_a, 16.0);
    assert_eq!(bare.verdict, Verdict::Undersized);

    doc.transact("Relay", |tx| {
        tx.set_property(ms.f2, "rated_current_a", Some(9.0.into()))
    })
    .unwrap();
    let guarded = sizes(&doc).get(motor).expect("sized").clone();
    assert_eq!(guarded.design_a, 9.0);
    assert_eq!(guarded.verdict, Verdict::Adequate);
}
