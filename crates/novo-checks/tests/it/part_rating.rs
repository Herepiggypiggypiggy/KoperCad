//! A part too small for its device's load is flagged after the fact.

use novo_checks::{ProblemKind, check};
use novo_core::{DeviceTag, Document, Pin, Placement, Point, SymbolRole, Value};
use novo_parts::{AssignMode, CatalogPart, assign_part};
use novo_tests::motor_starter;

fn overload(order: &str, min: f64, max: f64) -> CatalogPart {
    let mut p = CatalogPart::new("Acme", order);
    p.keywords = vec!["overload".into()];
    p.letter_codes = vec!["F".into()];
    p.data.insert("setting_min_a".into(), Value::Float(min));
    p.data.insert("setting_max_a".into(), Value::Float(max));
    p
}

#[test]
fn a_seven_to_ten_amp_relay_on_a_thirty_kw_motor_is_flagged() {
    let mut doc = Document::default();
    let gate = motor_starter(&mut doc).unwrap();
    let (f9, _) = doc
        .transact("Add", |tx| {
            let id = tx.add_device(DeviceTag::parse("-F9").unwrap(), "")?;
            tx.place_symbol(
                gate.main_page,
                "iec/protection/overload_relay",
                Placement::at(Point::new(300.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: id,
                    main: true,
                },
            )?;
            Ok(id)
        })
        .unwrap();
    doc.execute(novo_core::Command::SetProperty {
        target: f9.into(),
        key: "power_kw".into(),
        value: Some(Value::Float(30.0)),
    })
    .unwrap();
    let count = |doc: &Document| {
        check(doc.project())
            .iter()
            .filter(|p| p.kind == ProblemKind::PartRating)
            .count()
    };
    assert_eq!(count(&doc), 0, "no part, nothing to judge");
    let small = overload("LRD-small", 7.0, 10.0);
    doc.execute(assign_part(doc.project(), &[f9], &small, AssignMode::Replace).unwrap())
        .unwrap();
    assert_eq!(count(&doc), 1);
    let big = overload("LRD-big", 48.0, 65.0);
    doc.execute(assign_part(doc.project(), &[f9], &big, AssignMode::Replace).unwrap())
        .unwrap();
    assert_eq!(count(&doc), 0);
}

/// Build 8 walk: 16 A typed on a breaker of 7 to 10 A went unflagged.
#[test]
fn a_rated_current_outside_the_parts_range_is_flagged() {
    let mut doc = Document::default();
    let gate = motor_starter(&mut doc).unwrap();
    let (f9, _) = doc
        .transact("Add", |tx| {
            let id = tx.add_device(DeviceTag::parse("-Q9").unwrap(), "")?;
            tx.place_symbol(
                gate.main_page,
                "iec/protection/motor_protection_breaker",
                Placement::at(Point::new(300.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: id,
                    main: true,
                },
            )?;
            Ok(id)
        })
        .unwrap();
    let found = |doc: &Document| {
        check(doc.project())
            .iter()
            .filter(|p| p.kind == ProblemKind::SettingOutsideRange)
            .map(|p| p.message.clone())
            .collect::<Vec<_>>()
    };
    let state = |doc: &mut Document, amps: f64| {
        doc.execute(novo_core::Command::SetProperty {
            target: f9.into(),
            key: "rated_current_a".into(),
            value: Some(Value::Float(amps)),
        })
        .unwrap();
    };
    state(&mut doc, 16.0);
    assert!(found(&doc).is_empty(), "no part, no known range");
    let part = overload("MPCB-7-10", 7.0, 10.0);
    doc.execute(assign_part(doc.project(), &[f9], &part, AssignMode::Replace).unwrap())
        .unwrap();
    assert_eq!(
        found(&doc),
        [
            "-Q9: rated current 16 A is outside its setting range of 7 to 10 A; correct the value or pick a part whose range holds it"
        ]
    );
    state(&mut doc, 10.0);
    assert!(found(&doc).is_empty());
    // A planning estimate is KoperCAD's own number, not a statement to judge.
    state(&mut doc, 16.0);
    doc.execute(novo_core::Command::SetProperty {
        target: f9.into(),
        key: "rated_current_a_basis".into(),
        value: Some(Value::Text("estimated".into())),
    })
    .unwrap();
    assert!(found(&doc).is_empty());
}

/// Kit walk PW-B-159: a 1-pole breaker put on a 3-pole one went unflagged.
#[test]
fn a_breaker_part_with_fewer_poles_than_drawn_is_flagged() {
    let mut doc = Document::default();
    let gate = motor_starter(&mut doc).unwrap();
    let (q9, _) = doc
        .transact("Add", |tx| {
            let id = tx.add_device(DeviceTag::parse("-Q9").unwrap(), "")?;
            tx.place_symbol(
                gate.main_page,
                "iec/protection/motor_protection_breaker",
                Placement::at(Point::new(300.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: id,
                    main: true,
                },
            )?;
            Ok(id)
        })
        .unwrap();
    let found = |doc: &Document| {
        check(doc.project())
            .iter()
            .filter(|p| p.kind == ProblemKind::PartRating)
            .map(|p| p.message.clone())
            .collect::<Vec<_>>()
    };
    let give = |doc: &mut Document, order: &str, poles: i64| {
        let mut part = CatalogPart::new("Acme", order);
        part.letter_codes = vec!["Q".into()];
        part.data.insert("poles".into(), Value::Int(poles));
        doc.execute(assign_part(doc.project(), &[q9], &part, AssignMode::Replace).unwrap())
            .unwrap();
    };
    give(&mut doc, "ONE", 1);
    assert_eq!(
        found(&doc),
        ["-Q9 has Acme ONE, does not fit: the part has 1 pole, the breaker is drawn with 3"]
    );
    give(&mut doc, "THREE", 3);
    assert!(found(&doc).is_empty());
    // A spare pole is no fault.
    give(&mut doc, "FOUR", 4);
    assert!(found(&doc).is_empty());
}

/// PW-B-200: a two pole DC isolator was a full match for a three pole main switch.
#[test]
fn a_dc_isolator_on_a_three_pole_main_switch_is_flagged() {
    let mut doc = Document::default();
    let gate = motor_starter(&mut doc).unwrap();
    let (q9, _) = doc
        .transact("Add", |tx| {
            let id = tx.add_device(DeviceTag::parse("-Q9").unwrap(), "")?;
            tx.place_symbol(
                gate.main_page,
                "iec/switches/switch_disconnector_3p",
                Placement::at(Point::new(300.0, 40.0)),
                vec![Pin::new("1", 0.0, 0.0)],
                SymbolRole::Device {
                    device: id,
                    main: true,
                },
            )?;
            Ok(id)
        })
        .unwrap();
    let mut part = CatalogPart::new("Acme", "DC2");
    part.letter_codes = vec!["Q".into()];
    part.function = "main switch".into();
    part.data.insert("poles".into(), Value::Int(2));
    part.data
        .insert("rated_voltage".into(), Value::Text("1000 V DC".into()));
    let need = novo_parts::DeviceNeed::of(doc.project(), doc.project().device(q9).unwrap());
    let fit = novo_parts::fit(&part, &need, doc.project().device(q9).unwrap());
    assert!(fit.percent <= 30, "{fit:?}");
    doc.execute(assign_part(doc.project(), &[q9], &part, AssignMode::Replace).unwrap())
        .unwrap();
    let found: Vec<String> = check(doc.project())
        .iter()
        .filter(|p| p.kind == ProblemKind::PartRating)
        .map(|p| p.message.clone())
        .collect();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("the switch is drawn with 3"), "{found:?}");
    assert!(found[1].contains("DC only"), "{found:?}");
}
