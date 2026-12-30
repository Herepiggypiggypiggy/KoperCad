//! PW-A-032: behind an autotransformer every contactor carries the motor's current.

use novo_core::{BlockDefinitionId, Document, Point, Project, Record};
use novo_parts::starter_macros;

#[test]
fn every_contactor_of_an_autotransformer_starter_is_sized_and_checked() {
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
    let (motor, k1, k2, k3) = (find("-M1"), find("-K1"), find("-K2"), find("-K3"));
    doc.transact("Ratings", |tx| {
        tx.set_property(motor, "power_kw", Some(37.0.into()))?;
        for k in [k1, k2, k3] {
            tx.set_property(k, "ac3_current_a", Some(9.0.into()))?;
        }
        Ok(())
    })
    .unwrap();
    let loads = novo_checks::motor_loads(doc.project());
    for k in [k1, k2, k3] {
        assert!(loads.get(&k).is_some_and(|a| *a > 60.0), "{loads:?}");
    }
    let said: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .map(|p| p.message)
        .filter(|m| m.contains("AC-3"))
        .collect();
    // No isolation or control transformer is offered for the autotransformer.
    let t1 = find("-T1");
    let catalog = novo_parts::Catalog::starter();
    assert!(novo_parts::propose_parts(&catalog, doc.project(), Some(&[t1])).is_empty());
    for tag in ["-K1", "-K2", "-K3"] {
        assert!(said.iter().any(|m| m.contains(tag)), "{tag}: {said:#?}");
    }
}
