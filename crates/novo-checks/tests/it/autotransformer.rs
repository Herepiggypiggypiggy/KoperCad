//! PW-A-032: behind an autotransformer every contactor carries the motor's current.

use novo_core::{BlockDefinitionId, Document, Point, Project, Record};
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
