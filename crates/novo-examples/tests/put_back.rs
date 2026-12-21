//! The put-back check of the example sizing (`fit::every_device_goes_back`): a device on another
//! surface than the plate is left out of it.

use novo_core::{CabinetPlacement, Document, Value};
use novo_layout::rules::RuleSet;

fn motor_starter() -> Document {
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = novo_examples::all_examples(&repo)
        .into_iter()
        .find(|s| s.id == "motor-starter")
        .expect("the motor-starter example");
    let mut doc = Document::default();
    (spec.build)(&mut doc).unwrap();
    doc
}

#[test]
fn every_device_of_the_starter_goes_back() {
    let doc = motor_starter();
    let cab = doc.project().structures().find(|s| s.enclosure).unwrap().id;
    assert!(novo_layout::fit::every_device_goes_back(
        doc.project(),
        cab,
        &RuleSet::standard()
    ));
}

#[test]
fn a_device_on_the_door_is_not_a_plate_device_of_the_put_back() {
    let mut doc = motor_starter();
    let cab = doc.project().structures().find(|s| s.enclosure).unwrap().id;
    let before = novo_layout::model::load(doc.project(), cab).unwrap();
    let on_plate = before.on_plate().len();
    let victim = before.placements[0].id;
    let placement = doc
        .project()
        .all::<CabinetPlacement>()
        .find(|p| p.structure == cab && p.device.raw() == victim)
        .map(|p| p.id)
        .expect("the stored placement");
    doc.transact("Door", |tx| {
        tx.update::<CabinetPlacement>(placement, |p| {
            p.properties.insert(
                novo_layout::surfaces::SURFACE_PROPERTY.into(),
                Value::Text("door".into()),
            );
        })
    })
    .unwrap();
    let after = novo_layout::model::load(doc.project(), cab).unwrap();
    assert_eq!(
        after.on_plate().len(),
        on_plate - 1,
        "the device is off the plate: {:?}",
        after.off_plate
    );
    assert!(novo_layout::fit::every_device_goes_back(
        doc.project(),
        cab,
        &RuleSet::standard()
    ));
}
