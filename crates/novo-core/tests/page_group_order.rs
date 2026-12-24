//! An explicit order of page groups changes the reading order; without one nothing changes.

use novo_core::*;

fn page(doc: &mut Document, name: &str, structure: &str) {
    doc.execute(Command::AddPage {
        name: name.into(),
        title: String::new(),
        kind: Default::default(),
        format: Default::default(),
        structure: DeviceTag::parse(structure).unwrap(),
    })
    .unwrap();
}

fn names(doc: &Document) -> Vec<String> {
    doc.project()
        .pages_in_order()
        .iter()
        .map(|p| p.name.clone())
        .collect()
}

fn groups(doc: &Document) -> Vec<String> {
    doc.project()
        .page_groups()
        .iter()
        .map(|g| g.function.join("."))
        .collect()
}

fn set_order(doc: &mut Document, order: &str) {
    let mut info = doc.project().info().clone();
    info.properties
        .insert(PAGE_GROUP_ORDER.into(), Value::Text(order.into()));
    doc.execute(Command::SetProjectInfo { info }).unwrap();
}

fn three_groups() -> Document {
    let mut doc = Document::default();
    for (name, structure) in [("h", "=HST"), ("s", "=SUP"), ("c", "=CTL"), ("0", "")] {
        page(&mut doc, name, structure);
    }
    doc
}

#[test]
fn listed_groups_come_first_and_the_rest_stay_in_natural_order() {
    let mut doc = three_groups();
    assert_eq!(names(&doc), ["0", "c", "h", "s"]);
    assert_eq!(groups(&doc), ["CTL", "HST", "SUP"]);
    set_order(&mut doc, "SUP, GONE");
    assert_eq!(names(&doc), ["0", "s", "c", "h"]);
    assert_eq!(groups(&doc), ["SUP", "CTL", "HST"]);
    doc.undo().unwrap();
    assert_eq!(names(&doc), ["0", "c", "h", "s"]);
}
