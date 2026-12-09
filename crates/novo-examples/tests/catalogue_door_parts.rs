//! The roller door with catalogue parts for its supply and lamp: the planner places the strips
//! at their clearance (no "too close" from float noise) and puts the door lamp on the door
//! (issue found by the example gates thread: 24 V supply 2904601, lamp GEN-LAMP-22-G).

use novo_core::Document;
use novo_examples::build::build_spec;
use novo_examples::spec::embedded::roller_door;

#[test]
fn catalogue_supply_and_door_lamp_leave_no_physical_problem() {
    let mut spec = roller_door();
    for d in &mut spec.devices.devices {
        if d.tag.ends_with("-G1") {
            d.article = None;
            d.catalog = Some(["Phoenix Contact".into(), "2904601".into()]);
        }
        if d.tag.ends_with("-H1") {
            d.article = None;
            d.catalog = Some(["Generic".into(), "GEN-LAMP-22-G".into()]);
        }
    }
    let mut doc = Document::new(novo_core::Project::new("t"));
    build_spec(&mut doc, &spec).expect("the door builds with catalogue parts");
    let project = doc.project();
    let cab = project.structures().find(|s| s.enclosure).unwrap().id;
    let layout = novo_layout::model::load(project, cab).unwrap();
    assert!(
        layout.report().too_close.is_empty(),
        "strips closer than their clearance: {:?}",
        layout.report().too_close
    );
    let lamp = project
        .devices()
        .find(|d| d.tag.to_string().ends_with("-H1"))
        .unwrap();
    assert!(
        layout
            .off_plate
            .get(&lamp.id.raw())
            .is_some_and(|s| s == "door"),
        "the lamp is placed on the door"
    );
    let report = novo_layout::fit::report(project, cab).expect("a cabinet with a plate");
    assert_eq!(report.unplaced, 0, "devices without a place");
}
