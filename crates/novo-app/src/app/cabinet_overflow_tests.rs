//! Place all with a full plate: the rest moves to a next cabinet.

use novo_core::{CabinetPlacement, DeviceTag, Project, Value};

use super::cabinet::Ask;
use super::gate1_tests::Drive;
use crate::actions::Action;

fn project(d: &Drive) -> &Project {
    d.app.backend.document().unwrap().project()
}

#[test]
fn a_full_plate_at_its_biggest_moves_the_rest_to_a_next_cabinet() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Big devices", |tx| {
            tx.add_structure(DeviceTag::parse("+CAB").unwrap(), "", true)?;
            let big = tx.add_part("ACME", "Big")?;
            tx.set_property(big, "width_mm", Some(Value::Float(400.0)))?;
            tx.set_property(big, "height_mm", Some(Value::Float(400.0)))?;
            for n in 1..=60 {
                let device = tx.add_device(DeviceTag::parse(&format!("+CAB-K{n}")).unwrap(), "")?;
                tx.assign_part(device, big)?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    let cab = project(&d).structures().find(|s| s.enclosure).unwrap().id;
    d.app
        .cabinet_ask(Ask::PlaceEveryPanel, Some(cab), None, &[]);
    d.frame();
    let cabinets = project(&d).structures().filter(|s| s.enclosure).count();
    let texts: Vec<_> = d.app.messages().iter().map(|m| m.text.clone()).collect();
    assert!(cabinets >= 2, "{cabinets} cabinets {texts:?}");
    assert_eq!(
        project(&d).all::<CabinetPlacement>().count(),
        60,
        "{cabinets} {texts:?}"
    );
    let tags: Vec<_> = project(&d)
        .structures()
        .map(|s| s.tag.to_string())
        .collect();
    assert!(tags.contains(&"+CAB2".to_owned()), "{tags:?}");
}
