//! G-cabinet over every shipped example, and on injected faults.

use novo_core::{DeviceTag, Document, StructureId};
use novo_examples::gates::cabinet::{Rules, run};
use novo_examples::gates::{Level, Report, Status};

fn door() -> (Document, StructureId) {
    let mut doc = Document::default();
    novo_examples::gallery::door::build_door_example(&mut doc).unwrap();
    let tag = DeviceTag::parse("+CAB").unwrap();
    let id = doc
        .project()
        .structures()
        .find(|s| s.tag == tag)
        .unwrap()
        .id;
    (doc, id)
}

fn text(r: &Report) -> String {
    let mut out: Vec<String> = r
        .metrics
        .iter()
        .map(|(k, v)| format!("  {k}: {v}"))
        .collect();
    out.extend(
        r.findings
            .iter()
            .map(|f| format!("  {:?} {}: {}", f.level, f.code, f.message)),
    );
    out.join("\n")
}

fn codes(r: &Report) -> Vec<&'static str> {
    r.findings.iter().map(|f| f.code).collect()
}

#[test]
fn the_gate_runs_on_every_registered_example_and_passes_with_only_warnings() {
    for spec in
        novo_examples::all_examples(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
    {
        let Some(cab) = spec.cabinet else { continue };
        let mut doc = Document::default();
        (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{}: {e}", spec.id));
        let tag = DeviceTag::parse(cab).unwrap();
        let id = doc
            .project()
            .structures()
            .find(|s| s.tag == tag)
            .unwrap()
            .id;
        let r = run(doc.project(), id, &Rules::default());
        println!("== {}\n{}", spec.id, text(&r));
        let failed: Vec<_> = r
            .findings
            .iter()
            .filter(|f| f.level == Level::Fail)
            .collect();
        assert!(failed.is_empty(), "{}: {failed:#?}", spec.id);
        let fit = novo_layout::fit::report(doc.project(), id).unwrap();
        assert_eq!(fit.defects(), 0, "{}: {fit:?}", spec.id);
    }
}

#[test]
fn an_overlap_and_an_off_plate_device_are_named() {
    let (mut doc, cab) = door();
    let layout = novo_layout::model::load(doc.project(), cab).unwrap();
    let (a, b) = (layout.placements[0].clone(), layout.placements[1].clone());
    doc.transact("overlap", |tx| {
        novo_layout::model::place_device(tx, cab, b.id, a.x, a.y, false)
    })
    .unwrap();
    let r = run(doc.project(), cab, &Rules::default());
    assert!(codes(&r).contains(&"device-overlap"), "{:?}", codes(&r));
    assert_eq!(
        novo_examples::gates::cabinet::cell(doc.project(), cab).status,
        Status::Missing
    );
    doc.transact("off", |tx| {
        novo_layout::model::place_device(tx, cab, a.id, 90_000.0, 90_000.0, false)
    })
    .unwrap();
    let r = run(doc.project(), cab, &Rules::default());
    assert!(codes(&r).contains(&"outside-plate"), "{:?}", codes(&r));
}

#[test]
fn no_entries_is_a_warning_not_a_failure() {
    let (mut doc, cab) = door();
    let keys: Vec<String> = doc
        .project()
        .get::<novo_core::Structure>(cab)
        .map(|s| {
            s.properties
                .keys()
                .filter(|k| k.starts_with("entry."))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    doc.transact("no entries", |tx| {
        for k in &keys {
            tx.set_property(cab, k, None)?;
        }
        Ok(())
    })
    .unwrap();
    let r = run(doc.project(), cab, &Rules::default());
    let f = r.findings.iter().find(|f| f.code == "no-entries").unwrap();
    assert_eq!(f.level, Level::Warn);
}

/// The shipped example `id` and its cabinet.
fn example(id: &str) -> (Document, StructureId) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::all_examples(&root)
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap();
    let tag = DeviceTag::parse(spec.cabinet.unwrap()).unwrap();
    let cab = doc
        .project()
        .structures()
        .find(|s| s.tag == tag)
        .unwrap()
        .id;
    (doc, cab)
}

#[test]
fn a_box_with_a_smaller_one_that_works_is_still_too_empty() {
    let (mut doc, cab) = example("motor-starter");
    let rules = Rules::default();
    assert!(
        (rules.fill_min - 0.20).abs() < 1e-9,
        "the 20 % figure stays"
    );
    let template = novo_layout::model::enclosure_of(doc.project(), cab).unwrap();
    let candidates = novo_layout::fit::candidates(
        doc.project(),
        cab,
        &rules.catalog,
        &rules.request,
        &novo_layout::rules::RuleSet::default(),
        &template,
    );
    // A box far larger than the parts need.
    let big = candidates
        .iter()
        .find(|c| c.size.plate_area() > 4.0 * candidates[0].size.plate_area())
        .unwrap();
    doc.transact("bigger", |tx| {
        novo_examples::build::clear_plan(tx, cab)?;
        novo_layout::fit::apply(tx, cab, big, &template)
    })
    .unwrap();
    let r = run(doc.project(), cab, &rules);
    let low = r.findings.iter().find(|f| f.code == "fill-low");
    let low = low.unwrap_or_else(|| panic!("{}", text(&r)));
    assert_eq!(low.level, Level::Warn);
    assert!(low.message.contains("takes them too"), "{}", low.message);
}

/// The starter on a box two sizes up from the smallest, with `watts` of loss on each device
/// that has a loss.
fn starter_in_a_roomy_box(watts: f64) -> String {
    let (mut doc, cab) = example("motor-starter");
    let rules = Rules::default();
    let template = novo_layout::model::enclosure_of(doc.project(), cab).unwrap();
    let candidates = novo_layout::fit::candidates(
        doc.project(),
        cab,
        &rules.catalog,
        &rules.request,
        &novo_layout::rules::RuleSet::default(),
        &template,
    );
    let smallest = candidates[0].size.plate_area();
    let roomy = candidates
        .iter()
        .find(|c| c.size.plate_area() > 1.3 * smallest)
        .unwrap();
    // Set here, so the cases do not move with the loss figures of the catalogue.
    let hot: Vec<_> = doc
        .project()
        .devices()
        .flat_map(|d| d.parts.clone())
        .filter(|p| {
            doc.project()
                .part(*p)
                .is_some_and(|p| p.properties.contains_key("power_loss_w"))
        })
        .collect();
    assert!(!hot.is_empty());
    doc.transact("hotter parts", |tx| {
        for p in &hot {
            tx.set_property(*p, "power_loss_w", Some(watts.into()))?;
        }
        Ok(())
    })
    .unwrap();
    doc.transact("roomy", |tx| {
        novo_examples::build::clear_plan(tx, cab)?;
        novo_layout::fit::apply(tx, cab, roomy, &template)
    })
    .unwrap();
    text(&run(doc.project(), cab, &rules))
}

#[test]
fn a_box_taken_to_stay_cool_is_not_oversized() {
    let report = starter_in_a_roomy_box(9.0);
    assert!(!report.contains("oversized"), "{report}");
    assert!(report.contains("runs hotter"), "{report}");
}

#[test]
fn a_box_too_big_without_a_heat_reason_is_still_oversized() {
    let report = starter_in_a_roomy_box(0.1);
    assert!(report.contains("oversized"), "{report}");
}

#[test]
fn a_cabinet_in_the_smallest_stock_box_is_told_so() {
    let (doc, cab) = example("estop-machine");
    let r = run(doc.project(), cab, &Rules::default());
    assert!(!codes(&r).contains(&"fill-low"), "{}", text(&r));
    let note = r.findings.iter().find(|f| f.code == "fill-low-smallest");
    let note = note.unwrap_or_else(|| panic!("{}", text(&r)));
    assert_eq!(note.level, Level::Info);
    assert!(
        note.message.contains("no smaller stock box"),
        "{}",
        note.message
    );
}

#[test]
fn a_caller_that_cannot_wait_keeps_the_plain_finding() {
    let (doc, cab) = example("estop-machine");
    let rules = Rules {
        search_limit: 0,
        ..Rules::default()
    };
    let r = run(doc.project(), cab, &rules);
    assert!(codes(&r).contains(&"fill-low"), "{}", text(&r));
}

#[test]
fn the_hoist_with_its_buttons_on_the_door_is_not_too_empty() {
    let (doc, cab) = example("hoist-basic");
    let r = run(doc.project(), cab, &Rules::default());
    // With the release relay on the plate the box is above the 20 % fill rule, so there is
    // nothing to say about a smaller one.
    assert!(!codes(&r).contains(&"fill-low"), "{}", text(&r));
    assert!(!codes(&r).contains(&"fill-low-smallest"), "{}", text(&r));
}
