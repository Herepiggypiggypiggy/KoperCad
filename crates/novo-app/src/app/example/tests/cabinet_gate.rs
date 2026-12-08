//! G-cabinet over the gallery, in report mode: the gate runs on every shipped example and prints its
//! findings; only findings the examples are known to satisfy fail the build. The rest is the
//! scorecard of the pipeline (`docs/examples/PIPELINE.md`, step 0).

use novo_core::{DeviceTag, Document};

use crate::app::example::gallery::GALLERY;
use crate::app::example::gate::cabinet::{Rules, run};
use crate::app::example::gate::{Level, Report};

fn report(
    name: &str,
    build: fn(&mut Document) -> novo_core::Result<novo_core::ChangeSet>,
    cab: &str,
) -> Report {
    let mut doc = Document::default();
    build(&mut doc).unwrap_or_else(|e| panic!("{name}: {e}"));
    let tag = DeviceTag::parse(cab).unwrap();
    let id = doc
        .project()
        .structures()
        .find(|s| s.tag == tag)
        .unwrap()
        .id;
    run(doc.project(), id, &Rules::default())
}

#[test]
fn the_gate_reports_on_every_gallery_example() {
    let mut all = Vec::new();
    for entry in GALLERY {
        let r = report(entry.name, entry.build, entry.cabinet);
        all.push(format!("== {}", entry.name));
        all.extend(r.lines());
        // Never-acceptable findings hold today; the rest is reported until the examples are rebuilt.
        let hard: Vec<_> = r
            .failures()
            .filter(|f| {
                matches!(
                    f.code,
                    "device-overlap"
                        | "duct-overlap"
                        | "unplaced"
                        | "outside-plate"
                        | "heat-over"
                        | "rail-short"
                )
            })
            .collect();
        assert!(hard.is_empty(), "{}: {hard:#?}", entry.name);
    }
    println!("{}", all.join("\n"));
    let _ = Level::Info;
}

fn door() -> (Document, novo_core::StructureId) {
    let mut doc = Document::default();
    crate::app::example::door::build_door_example(&mut doc).unwrap();
    let tag = DeviceTag::parse("+CAB").unwrap();
    let id = doc
        .project()
        .structures()
        .find(|s| s.tag == tag)
        .unwrap()
        .id;
    (doc, id)
}

fn codes(r: &Report) -> Vec<&'static str> {
    r.findings.iter().map(|f| f.code).collect()
}

#[test]
fn an_oversized_cabinet_is_named_oversized_with_its_fill() {
    let (doc, cab) = door();
    let r = run(doc.project(), cab, &Rules::default());
    assert!(codes(&r).contains(&"fill-low") && codes(&r).contains(&"oversized"));
    assert!(!r.passed());
    assert!(
        r.metrics
            .iter()
            .any(|(k, _)| k.starts_with("smallest standard"))
    );
}

#[test]
fn a_device_moved_onto_another_fails_with_overlap_and_a_device_off_the_plate_with_outside() {
    let (mut doc, cab) = door();
    let ids: Vec<u64> = novo_layout::model::load(doc.project(), cab)
        .unwrap()
        .placements
        .iter()
        .map(|p| p.id)
        .collect();
    let (a, b) = (ids[0], ids[1]);
    let at = novo_layout::model::load(doc.project(), cab)
        .unwrap()
        .placements
        .iter()
        .find(|p| p.id == a)
        .map(|p| (p.x, p.y))
        .unwrap();
    doc.transact("overlap", |tx| {
        novo_layout::model::place_device(tx, cab, b, at.0, at.1, false)
    })
    .unwrap();
    let r = run(doc.project(), cab, &Rules::default());
    assert!(codes(&r).contains(&"device-overlap"), "{:?}", codes(&r));
    doc.transact("off", |tx| {
        novo_layout::model::place_device(tx, cab, a, 90_000.0, 90_000.0, false)
    })
    .unwrap();
    let r = run(doc.project(), cab, &Rules::default());
    assert!(codes(&r).contains(&"outside-plate"), "{:?}", codes(&r));
}

#[test]
fn a_cabinet_with_no_entries_is_a_warning_not_a_failure() {
    let (doc, cab) = door();
    let r = run(doc.project(), cab, &Rules::default());
    let f = r.findings.iter().find(|f| f.code == "no-entries").unwrap();
    assert_eq!(f.level, Level::Warn);
}
