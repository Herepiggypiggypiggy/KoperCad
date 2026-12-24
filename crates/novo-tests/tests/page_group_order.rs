//! The order of page groups is part of the project file.

use novo_core::{Command, DeviceTag, Document, PAGE_GROUP_ORDER, Value};
use novo_storage::Session;

#[test]
fn the_page_group_order_survives_save_and_open() {
    let mut doc = Document::default();
    for (name, structure) in [("c", "=CTL"), ("s", "=SUP")] {
        doc.execute(Command::AddPage {
            name: name.into(),
            title: String::new(),
            kind: Default::default(),
            format: Default::default(),
            structure: DeviceTag::parse(structure).unwrap(),
        })
        .unwrap();
    }
    let mut info = doc.project().info().clone();
    info.properties
        .insert(PAGE_GROUP_ORDER.into(), Value::Text("SUP".into()));
    doc.execute(Command::SetProjectInfo { info }).unwrap();

    let dir = std::env::temp_dir().join(format!("novo-group-order-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.kcp");
    drop(Session::create(&path, doc.project()).unwrap());
    let opened = Session::open(&path).unwrap();
    let names: Vec<_> = opened
        .project
        .pages_in_order()
        .iter()
        .map(|p| p.name.clone())
        .collect();
    assert_eq!(names, ["s", "c"]);
    drop(opened);
    std::fs::remove_dir_all(&dir).unwrap();
}
