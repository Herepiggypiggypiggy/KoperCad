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
