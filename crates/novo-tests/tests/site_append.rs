//! A real generator's project appended to a site project twice (two machines).

use std::collections::BTreeSet;

use novo_core::{DeviceTag, Document, SymbolRole};
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind};
use novo_workflow::append::append_project;

fn station() -> Document {
    let station = PlcStation {
        groups: vec![SignalGroup {
            name: "Sensor".into(),
            kind: SignalKind::DiNo,
            count: 6,
            node: String::new(),
        }],
        ..PlcStation::default()
    };
    let spec = station.build_spec().unwrap();
    let mut doc = Document::default();
    doc.transact("Page", |tx| tx.add_page("1")).unwrap();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    doc
}

#[test]
fn a_generated_cabinet_appends_twice() {
    let source = station();
    let from = source.project();
    assert!(from.wires().count() > 0 && from.terminals().count() > 0);

    let mut site = Document::default();
    for structure in ["=C1+A1", "=C2+A2"] {
        let tag = DeviceTag::parse(structure).unwrap();
        site.transact("Append", |tx| append_project(tx, from, &tag))
            .unwrap();
    }
    let p = site.project();
    assert_eq!(p.devices().count(), 2 * from.devices().count());
    assert_eq!(p.symbols().count(), 2 * from.symbols().count());
    assert_eq!(p.wires().count(), 2 * from.wires().count());
    assert_eq!(p.terminals().count(), 2 * from.terminals().count());
    assert_eq!(p.cables().count(), 2 * from.cables().count());

    let tags: BTreeSet<String> = p.devices().map(|d| d.tag.to_string()).collect();
    assert_eq!(tags.len(), p.devices().count(), "a tag is used twice");

    // A device symbol sits on a page of its own machine.
    for s in p.symbols() {
        if let SymbolRole::Device { device, .. } = s.role {
            let page = p.page(s.page).unwrap();
            assert!(
                p.device(device)
                    .unwrap()
                    .tag
                    .same_structure(&page.structure)
            );
        }
    }
}
