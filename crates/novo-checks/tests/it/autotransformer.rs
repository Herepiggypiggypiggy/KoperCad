//! PW-A-032: behind an autotransformer every contactor carries the motor's current.

use novo_core::{
    BlockDefinitionId, Document, Endpoint, Pin, Placement, Point, Project, Record, SymbolRole,
};
use novo_parts::starter_macros;

fn number(v: &novo_core::Value) -> Option<f64> {
    match v {
        novo_core::Value::Int(n) => Some(*n as f64),
        novo_core::Value::Float(f) => Some(*f),
        novo_core::Value::Text(t) => t.trim().parse().ok(),
        _ => None,
    }
}

/// The library starter placed on one page, with its motor, transformer and contactors.
fn starter() -> (Document, [novo_core::DeviceId; 6]) {
    let (_, file) = starter_macros()
        .into_iter()
        .find(|(_, f)| f.name == "Autotransformer starter")
        .unwrap();
    let mut doc = Document::new(Project::new(""));
    doc.transact("Starter", |tx| {
        let page = tx.add_page("1")?;
        let mut definition = file.definition.clone();
        definition.id = BlockDefinitionId(9_000_000);
        let def = definition.id;
        tx.insert_record(Record::BlockDefinition(definition))?;
        tx.place_block(def, page, Point::new(0.0, 0.0), vec![])?;
        Ok(())
    })
    .unwrap();
    let ids: Vec<(String, novo_core::DeviceId)> = doc
        .project()
        .devices()
        .map(|d| (d.tag.letter_code().to_owned() + &d.tag.to_string(), d.id))
        .collect();
    let find = |end: &str| ids.iter().find(|(t, _)| t.ends_with(end)).unwrap().1;
    let found = ["-M1", "-T1", "-K1", "-K2", "-K3", "-K5"].map(find);
    (doc, found)
}

#[test]
fn every_contactor_of_an_autotransformer_starter_is_sized_and_checked() {
    let (mut doc, [motor, t1, k1, k2, k3, k5]) = starter();
    doc.transact("Ratings", |tx| {
        tx.set_property(motor, "power_kw", Some(37.0.into()))?;
        for k in [k1, k2, k3, k5] {
            tx.set_property(k, "ac3_current_a", Some(9.0.into()))?;
        }
        Ok(())
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    for k in [k1, k2, k3, k5] {
        assert!(loads.get(&k).is_some_and(|a| *a > 60.0), "{loads:?}");
    }
    let said: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .map(|p| p.message)
        .filter(|m| m.contains("AC-3"))
        .collect();
    // No isolation or control transformer is offered for the autotransformer.
    let catalog = novo_parts::Catalog::starter();
    assert!(novo_parts::propose_parts(&catalog, doc.project(), Some(&[t1])).is_empty());
    for tag in ["-K1", "-K2", "-K3", "-K5"] {
        assert!(said.iter().any(|m| m.contains(tag)), "{tag}: {said:#?}");
    }
}

#[test]
fn assigning_parts_to_a_starter_leaves_no_contactor_finding() {
    let (mut doc, [motor, _, k1, k2, k3, k5]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(11.0.into()))?;
        tx.set_property(motor, "rated_current_a", Some(22.0.into()))?;
        Ok(())
    })
    .unwrap();
    let catalog = novo_parts::Catalog::starter();
    let contactors = [k1, k2, k3, k5];
    let loads = novo_checks::motor_loads(doc.project());
    let proposals =
        novo_parts::propose_parts_for(&catalog, doc.project(), Some(&contactors), &loads);
    assert_eq!(proposals.len(), 4);
    for p in proposals {
        let best = p.candidates[0].part;
        let assign = novo_parts::assign_part(
            doc.project(),
            &[p.device],
            best,
            novo_parts::AssignMode::Replace,
        )
        .unwrap();
        doc.execute(assign).unwrap();
    }
    for k in contactors {
        assert!(
            loads.get(&k).is_some_and(|a| (*a - 22.0).abs() < 0.01),
            "{loads:?}"
        );
        let rated = doc.project().device(k).unwrap().parts.iter().find_map(|p| {
            doc.project()
                .part(*p)?
                .properties
                .get("ac3_current_a")
                .and_then(number)
        });
        assert!(rated.is_some_and(|a| a >= 22.0), "{rated:?}");
    }
    let said: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .map(|p| p.message)
        .filter(|m| m.contains("AC-3"))
        .collect();
    assert!(said.is_empty(), "{said:#?}");
}

/// The starter catalogue ends at 25 A: above that nothing is offered rather
/// than a contactor that is too small.
#[test]
fn a_37_kw_starter_is_offered_no_undersized_contactor() {
    let (mut doc, [motor, _, k1, k2, k3, k5]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(37.0.into()))?;
        tx.set_property(motor, "rated_current_a", Some(70.0.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    let catalog = novo_parts::Catalog::starter();
    let proposals =
        novo_parts::propose_parts_for(&catalog, doc.project(), Some(&[k1, k2, k3, k5]), &loads);
    assert!(proposals.is_empty(), "{proposals:?}");
}

/// From the power alone, the figure a part is sized with is the figure the check uses.
#[test]
fn sizing_and_checking_use_one_estimate() {
    let (mut doc, [motor, _, k1, k2, k3, _]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(37.0.into()))
    })
    .unwrap();
    let sized = novo_checks::motor_loads(doc.project())[&k1];
    for (rating, complaints) in [(sized, 0), (sized - 0.1, 3)] {
        doc.transact("Ratings", |tx| {
            for k in [k1, k2, k3] {
                tx.set_property(k, "ac3_current_a", Some(rating.into()))?;
            }
            Ok(())
        })
        .unwrap();
        let said = contactor_findings(&doc);
        assert_eq!(said.len(), complaints, "{rating}: {said:#?}");
    }
}

/// With a stated current, a contactor in the running path is an error like the
/// first one; the transformer contactor says why it is held to that current.
#[test]
fn severity_and_wording_follow_the_contactor() {
    let (mut doc, [motor, _, k1, k2, k3, _]) = starter();
    doc.transact("Ratings", |tx| {
        tx.set_property(motor, "power_kw", Some(37.0.into()))?;
        tx.set_property(motor, "rated_current_a", Some(70.0.into()))?;
        for k in [k1, k2, k3] {
            tx.set_property(k, "ac3_current_a", Some(40.0.into()))?;
        }
        Ok(())
    })
    .unwrap();
    let problems: Vec<_> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.message.contains("AC-3"))
        .collect();
    assert_eq!(problems.len(), 3, "{problems:#?}");
    let errors = problems
        .iter()
        .filter(|p| p.severity == novo_checks::Severity::Error)
        .count();
    assert_eq!(errors, 2, "{problems:#?}");
    let starting: Vec<_> = problems
        .iter()
        .filter(|p| p.message.contains("only while starting"))
        .collect();
    assert_eq!(starting.len(), 1, "{problems:#?}");
    assert!(starting[0].message.contains("-K2"), "{starting:#?}");
}

/// A transformer that only matches a voltage carries its own current on the
/// line side: a contactor there is not judged on the motor's.
#[test]
fn a_supply_autotransformer_passes_no_motor_current_on() {
    let mut doc = Document::new(Project::new(""));
    let mut ids = None;
    doc.transact("Draw", |tx| {
        let page = tx.add_page("1")?;
        let k = tx.add_device("-K9".parse().unwrap(), "")?;
        let t = tx.add_device("-T9".parse().unwrap(), "")?;
        let m = tx.add_device("-M9".parse().unwrap(), "")?;
        let mut put = |key: &str, y: f64, names: &[&str], device| {
            let pins = names
                .iter()
                .enumerate()
                .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
                .collect();
            tx.place_symbol(
                page,
                key,
                Placement::at(Point::new(40.0, y)),
                pins,
                SymbolRole::Device { device, main: true },
            )
        };
        let km = put(
            "iec/contactors/main_3p",
            40.0,
            &["1", "2", "3", "4", "5", "6"],
            k,
        )?;
        let tr = put(
            "iec/transformers/autotransformer_3ph_star",
            80.0,
            &["1U", "1V", "1W", "2U", "2V", "2W"],
            t,
        )?;
        let mo = put("iec/motors/motor_3ph", 160.0, &["U1", "V1", "W1"], m)?;
        for p in 0..3u16 {
            tx.connect(Endpoint::pin(km, 2 * p + 1), Endpoint::pin(tr, p))?;
            tx.connect(Endpoint::pin(tr, 3 + p), Endpoint::pin(mo, p))?;
        }
        tx.set_property(m, "rated_current_a", Some(60.0.into()))?;
        tx.set_property(k, "ac3_current_a", Some(40.0.into()))?;
        ids = Some(k);
        Ok(())
    })
    .unwrap();
    let said = contactor_findings(&doc);
    assert!(said.is_empty(), "{said:#?}");
    assert!(
        !novo_checks::motor_loads(doc.project()).contains_key(&ids.unwrap()),
        "the line-side contactor is not sized on the motor"
    );
}

fn contactor_findings(doc: &Document) -> Vec<String> {
    novo_checks::check(doc.project())
        .into_iter()
        .map(|p| p.message)
        .filter(|m| m.contains("AC-3"))
        .collect()
}

/// The Devices drawer proposes from the suggestion list: for an 11 kW motor no
/// contactor there is smaller than what the check then wants.
#[test]
fn the_suggestions_for_a_loaded_contactor_carry_its_current() {
    let (mut doc, [motor, _, k1, k2, k3, _]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(11.0.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    let catalog = novo_parts::Catalog::starter();
    for k in [k1, k2, k3] {
        let hits =
            novo_parts::suggestions_for_device_loaded(&catalog, doc.project(), k, "", 8, &loads);
        assert!(!hits.is_empty());
        for hit in &hits {
            if let Some(a) = hit.part.data.get("ac3_current_a").and_then(number) {
                assert!(a >= loads[&k], "{} {a}", hit.part.order_number);
            }
        }
        let first = hits[0].part.data.get("ac3_current_a").and_then(number);
        assert_eq!(first, Some(25.0), "{}", hits[0].part.order_number);
    }
}

/// No fuse for the overload relay and no isolation transformer for the
/// autotransformer: where nothing of the right kind fits, nothing is proposed.
#[test]
fn nothing_of_another_kind_stands_in_for_a_part_that_does_not_fit() {
    let (mut doc, [motor, t1, ..]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(11.0.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    let catalog = novo_parts::Catalog::starter();
    let f2 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-F2"))
        .unwrap()
        .id;
    let relay =
        novo_parts::suggestions_for_device_loaded(&catalog, doc.project(), f2, "", 8, &loads);
    assert!(
        relay
            .iter()
            .all(|h| !h.part.description.to_lowercase().contains("fuse")),
        "{:?}",
        relay
            .iter()
            .map(|h| &h.part.order_number)
            .collect::<Vec<_>>()
    );
    let transformer =
        novo_parts::suggestions_for_device_loaded(&catalog, doc.project(), t1, "", 8, &loads);
    assert!(transformer.is_empty(), "{}", transformer.len());
}

/// Searching shows every part again, and one too small for the motor says so.
#[test]
fn a_search_still_marks_a_relay_too_small_for_the_motor() {
    let (mut doc, [motor, ..]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(11.0.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    let catalog = novo_parts::Catalog::starter();
    let f2 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-F2"))
        .unwrap()
        .id;
    let hits = novo_parts::suggestions_for_device_loaded(
        &catalog,
        doc.project(),
        f2,
        "overload",
        50,
        &loads,
    );
    let small = hits
        .iter()
        .find(|h| h.part.order_number == "3RU2116-1JB0")
        .expect("the search finds the 7 to 10 A relay");
    assert!(
        small
            .fit
            .reasons
            .iter()
            .any(|r| r == "rating: does not match the device"),
        "{:?}",
        small.fit
    );
}

/// The motor's current follows the supply voltage of the project: the same motor draws less at
/// 690 V, and the contactors are judged against that.
#[test]
fn the_contactors_are_judged_against_the_current_at_690_v() {
    let (mut doc, [motor, _, k1, ..]) = starter();
    doc.transact("690 V", |tx| {
        novo_checks::standards::set_info_property(tx, "supply.voltage_v", Some(690.0.into()))?;
        tx.set_property(motor, "power_kw", Some(11.0.into()))
    })
    .unwrap();
    let amps = novo_parts::rating::motor_current(11.0, 690.0);
    assert_eq!(novo_checks::motor_loads(doc.project())[&k1], amps);
}

/// An own import that says nothing about its kind is still offered behind a motor, though
/// parts of the right kind exist.
#[test]
fn an_import_that_does_not_say_its_kind_stays_listed() {
    let (mut doc, [motor, ..]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "power_kw", Some(5.5.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    let mut catalog = novo_parts::Catalog::starter();
    let own = novo_parts::Catalog::parse(
        r#"{"format":1,"parts":[{"manufacturer":"Own","order_number":"X-1","description":"Imported row",
            "letter_codes":["F"]}]}"#,
    )
    .unwrap();
    catalog.merge(own);
    let f2 = doc
        .project()
        .devices()
        .find(|d| d.tag.to_string().ends_with("-F2"))
        .unwrap()
        .id;
    let hits =
        novo_parts::suggestions_for_device_loaded(&catalog, doc.project(), f2, "", 500, &loads);
    assert!(hits.iter().any(|h| h.part.order_number == "X-1"));
}

fn contactor_problems(doc: &Document) -> Vec<novo_checks::Problem> {
    novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| {
            p.message
                .contains("of the autotransformer starter is rated")
        })
        .collect()
}

/// Sets the three contactors' AC-3 rating and, on the motor, one stated figure.
fn rate(
    doc: &mut Document,
    [motor, k1, k2, k3]: [novo_core::DeviceId; 4],
    key: &str,
    value: f64,
    ac3: f64,
) {
    doc.transact("Ratings", |tx| {
        tx.set_property(motor, key, Some(value.into()))?;
        for k in [k1, k2, k3] {
            tx.set_property(k, "ac3_current_a", Some(ac3.into()))?;
        }
        Ok(())
    })
    .unwrap();
}

/// The finding marks the contactor it names, so the Issues list can select it.
#[test]
fn a_too_small_contactor_is_marked_by_its_finding() {
    let (mut doc, [motor, _, k1, k2, k3, _]) = starter();
    rate(&mut doc, [motor, k1, k2, k3], "rated_current_a", 70.0, 40.0);
    let problems = contactor_problems(&doc);
    // -K3 is the contactor the motor check itself judges.
    assert_eq!(problems.len(), 2, "{problems:#?}");
    for k in [k1, k2] {
        let tag = doc.project().device(k).unwrap().tag.to_string();
        let symbols: Vec<novo_core::AnyId> = doc
            .project()
            .symbols_of_device(k)
            .iter()
            .map(|s| novo_core::AnyId::Symbol(s.id))
            .collect();
        let finding = problems
            .iter()
            .find(|p| p.message.contains(&format!("contactor {tag} ")))
            .unwrap();
        assert!(
            symbols.iter().any(|s| finding.at.contains(s)),
            "{tag}: {finding:#?}"
        );
    }
}

/// From the power alone the findings are warnings that say so; a motor under 1 kW is judged
/// too, and a power of zero states nothing.
#[test]
fn a_power_only_figure_is_named_as_an_estimate() {
    let (mut doc, [motor, _, k1, k2, k3, _]) = starter();
    rate(&mut doc, [motor, k1, k2, k3], "power_kw", 0.75, 0.5);
    let problems = contactor_problems(&doc);
    assert_eq!(problems.len(), 3, "{problems:#?}");
    for p in &problems {
        assert_eq!(p.severity, novo_checks::Severity::Warning, "{p:#?}");
        assert!(p.message.contains("(estimated from its power)"), "{p:#?}");
    }
    // The contactors are sized for that motor as well.
    let loads = novo_checks::motor_loads(doc.project());
    for k in [k1, k2, k3] {
        assert!(loads.contains_key(&k), "{loads:?}");
    }
    rate(&mut doc, [motor, k1, k2, k3], "power_kw", 0.0, 0.5);
    let loads = novo_checks::motor_loads(doc.project());
    assert!(loads.is_empty(), "{loads:?}");
}

/// A contactor rated exactly the motor's current passes, and so does one short of it by no more
/// than rounding leaves.
#[test]
fn a_contactor_at_the_motors_current_passes() {
    let (mut doc, [motor, _, k1, k2, k3, _]) = starter();
    for current in [40.0, 40.0 + 5e-10, 40.0 + 1e-9] {
        rate(
            &mut doc,
            [motor, k1, k2, k3],
            "rated_current_a",
            current,
            40.0,
        );
        let problems = contactor_problems(&doc);
        assert!(problems.is_empty(), "{current}: {problems:#?}");
    }
    rate(&mut doc, [motor, k1, k2, k3], "rated_current_a", 40.1, 40.0);
    assert_eq!(contactor_problems(&doc).len(), 2);
}

/// Without an autotransformer in the path there is no further contactor to judge.
#[test]
fn a_direct_starter_is_no_autotransformer_starter() {
    for (key, value) in [("power_kw", 37.0), ("rated_current_a", 70.0)] {
        let mut doc = Document::default();
        let ms = novo_tests::motor_starter(&mut doc).unwrap();
        doc.transact("Ratings", |tx| {
            tx.set_property(ms.m1, key, Some(value.into()))?;
            tx.set_property(ms.k1, "ac3_current_a", Some(9.0.into()))
        })
        .unwrap();
        let problems = contactor_problems(&doc);
        assert!(problems.is_empty(), "{key}: {problems:#?}");
    }
}

/// A part too small for the motor is not offered, even as a lower match.
#[test]
fn no_suggestion_is_too_small_for_the_motor() {
    let (mut doc, [motor, _, k1, _, _, _]) = starter();
    doc.transact("Motor", |tx| {
        tx.set_property(motor, "rated_current_a", Some(22.0.into()))
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    let catalog = novo_parts::Catalog::starter();
    let hits =
        novo_parts::suggestions_for_device_loaded(&catalog, doc.project(), k1, "", 200, &loads);
    assert!(!hits.is_empty());
    for hit in hits {
        let ac3 = hit.part.data.get("ac3_current_a").and_then(number);
        assert!(
            ac3.is_none_or(|a| a >= 22.0),
            "{}: {ac3:?}",
            hit.part.order_number
        );
    }
}
