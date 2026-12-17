//! The Site cabinet example as a 3D lineup: seven sections side by side, every section with its own
//! door, the busbars of the feeder sections joined into one bus.

use novo_core::Document;
use novo_examples::spec;
use novo_scene3d::build::lineup::door_group;
use novo_scene3d::build::model;
use novo_scene3d::scene::{ItemId, ItemKind};

fn site() -> Document {
    let spec = spec::embedded::site_plant();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).expect("the site example builds");
    doc
}

#[test]
fn the_site_example_is_one_lineup_of_seven_sections() {
    let doc = site();
    let p = doc.project();
    let started = std::time::Instant::now();
    let lineup = model::lineup(p, false).expect("seven sections make a lineup");
    let ms = started.elapsed().as_millis();
    assert_eq!(lineup.sections.len(), 7);
    let tags: Vec<&str> = lineup.sections.iter().map(|s| &*s.tag).collect();
    assert_eq!(
        tags,
        [
            "+CAB1", "+CAB2", "+CAB3", "+CAB4", "+CAB5", "+CAB6", "+CAB7"
        ]
    );
    // Side by side with no overlap, on one floor, fronts in one plane.
    for pair in lineup.sections.windows(2) {
        assert!(
            pair[1].x0 > pair[0].x1,
            "{} follows {}",
            pair[1].tag,
            pair[0].tag
        );
    }
    let front = lineup.sections[0].front_z;
    assert!(
        lineup
            .sections
            .iter()
            .all(|s| (s.front_z - front).abs() < 1e-3)
    );
    for s in &lineup.sections {
        assert!(
            lineup
                .scene
                .get(ItemId::new(ItemKind::Door, s.index as u64))
                .is_some()
        );
        assert!(lineup.scene.group(door_group(s.index)).is_some());
    }
    let bus_links = lineup
        .scene
        .items
        .iter()
        .filter(|i| i.label.as_deref() == Some("Busbar link"))
        .count();
    assert!(
        bus_links >= 5,
        "feeder sections 2..7 are joined: {bus_links}"
    );
    // Sections are told apart by their own devices: every device appears once.
    let mut ids = std::collections::HashSet::new();
    assert!(lineup.scene.items.iter().all(|i| ids.insert(i.id)));
    eprintln!(
        "site lineup: {} items in {ms} ms, {:.0} mm wide",
        lineup.scene.items.len(),
        lineup.width()
    );
}

#[test]
fn every_section_of_the_site_example_knows_its_door_limit() {
    let doc = site();
    let lineup = model::lineup(doc.project(), false).expect("lineup");
    for s in &lineup.sections {
        assert!(
            s.door_max_deg.is_some_and(|d| d > 0.0),
            "{} has a door limit",
            s.tag
        );
    }
}

#[test]
fn the_wires_between_sections_cross_the_side_walls_the_engine_routed() {
    let doc = site();
    let lineup = model::lineup(doc.project(), true).expect("lineup");
    let transit: Vec<_> = lineup
        .scene
        .wires
        .iter()
        .filter(|w| w.id.raw >= 1 << 50)
        .collect();
    assert!(
        !transit.is_empty(),
        "the site cabinet has wires between sections"
    );
    let first = lineup.sections.first().unwrap();
    let last = lineup.sections.last().unwrap();
    for w in &transit {
        assert!(w.points.len() >= 2);
        // Inside the row, on the side walls: a point is never outside the lineup.
        for p in &w.points {
            assert!(p.x >= first.x0 - 1.0 && p.x <= last.x1 + 1.0, "{p:?}");
        }
        // Wires only go one way along the row.
        assert!(
            w.points.windows(2).all(|p| p[0].x <= p[1].x + 1e-3)
                || w.points.windows(2).all(|p| p[0].x >= p[1].x - 1e-3)
        );
    }
    let mut ids = std::collections::HashSet::new();
    assert!(lineup.scene.wires.iter().all(|w| ids.insert(w.id)));
}
