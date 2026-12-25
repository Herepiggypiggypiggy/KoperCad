//! A panel is named by its location; its node may carry a plant tag too.

use novo_core::{DeviceTag, Project};
use novo_layout::model::{panel_enclosure, panel_of, panel_structure};

fn tag(text: &str) -> DeviceTag {
    DeviceTag::parse(text).unwrap()
}

#[test]
fn a_panel_finds_the_cabinet_under_its_plant_tag() {
    let mut project = Project::new("Plant");
    let (ids, _) = project
        .transact("Nodes", |tx| {
            let field = tx.add_structure(tag("+F1"), "", false)?;
            let plant = tx.add_structure(tag("=P1+A+M1"), "", true)?;
            let plain = tx.add_structure(tag("+A+M2"), "", false)?;
            let cab = tx.add_structure(tag("=P1+A+M2"), "", true)?;
            Ok((field, plant, plain, cab))
        })
        .unwrap();
    let (field, plant, _plain, cab) = ids;
    let id = |t: &str| panel_structure(&project, &tag(t)).map(|s| s.id);
    assert_eq!(id("+A+M1"), Some(plant));
    // A plain location node beside the cabinet does not hide it.
    assert_eq!(id("+A+M2"), Some(cab));
    assert_eq!(id("=P1+A+M2"), Some(cab));
    assert_eq!(id("+F1"), Some(field));
    assert!(panel_enclosure(&project, &tag("+F1")).is_none());
    // A parent or a child location is another panel.
    assert_eq!(id("+A"), None);
    assert_eq!(panel_of(&tag("=P1+A+M1")), tag("+A+M1"));
}
