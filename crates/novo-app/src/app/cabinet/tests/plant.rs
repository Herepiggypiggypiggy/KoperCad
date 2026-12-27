//! Cabinets under a plant tag (`=P1+M1`): the Panel list names panels by
//! location alone, and every lookup still finds their cabinet.

use novo_core::{DeviceTag, MountingPlate};

use crate::actions::Action;
use crate::app::gate1_tests::Drive;

#[test]
fn a_plant_tagged_cabinet_is_shown_exported_and_not_made_twice() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Two plant cabinets", |tx| {
            for tag in ["=P1+A+M1", "=P1+A+M2"] {
                let cab = tx.add_structure(DeviceTag::parse(tag)?, "Cabinet", true)?;
                tx.set_plate(
                    cab,
                    Some(MountingPlate {
                        width: 600.0,
                        height: 800.0,
                        margin: 10.0,
                    }),
                )?;
            }
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    d.frame();
    let shown = d.app.cabinet.location.clone().expect("a panel is shown");
    assert_eq!(shown, DeviceTag::parse("+A+M1").unwrap());
    let (structure, layout, _) = d.app.cabinet_plate().expect("its cabinet is found");
    assert!(layout.is_some(), "with its plate");
    let project = d.app.backend.document().unwrap().project();
    assert_eq!(
        project
            .structures()
            .find(|s| s.id == structure)
            .unwrap()
            .tag,
        DeviceTag::parse("=P1+A+M1").unwrap()
    );
    assert_eq!(
        crate::app::view3d::enclosure(project, Some(&shown)),
        Some(structure)
    );
}

#[test]
fn a_field_location_does_not_come_before_the_cabinets_and_a_full_tag_is_the_panel() {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::NewProject);
    d.frame();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("A field location and a cabinet", |tx| {
            tx.add_structure(DeviceTag::parse("+A0")?, "Field", false)?;
            tx.add_structure(DeviceTag::parse("=P1+M1")?, "Cabinet", true)?;
            Ok(())
        })
        .unwrap();
    d.app.run(&ctx, Action::ShowCabinet);
    d.frame();
    d.frame();
    let m1 = DeviceTag::parse("+M1").unwrap();
    assert_eq!(d.app.cabinet.location.as_ref(), Some(&m1));
    d.app.cabinet.location = Some(DeviceTag::parse("=P1+M1").unwrap());
    d.frame();
    assert_eq!(d.app.cabinet.location.as_ref(), Some(&m1));
}
