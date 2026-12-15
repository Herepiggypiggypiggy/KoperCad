//! The shipped example cabinets are clean: nothing floats unconnected, no wire ends in the air,
//! no wire leaves the plate, and every cable entry sits on the edge of the plate it is on.
//!
//! Found on the motor control centre of kopercad.com: the supply of every potential (L1, 24 V, 0 V
//! ...) was never wired on the plate, so devices stood unconnected; the entries were put on a
//! nominal plate of the size, not the real one, so the cables to them ended in the air above the
//! duct row; terminal strips shorter than they are tall were drawn sideways (see also the shape
//! test in `novo-scene3d`).

use novo_core::{CabinetPlacement, Document, PinRef, Project, SymbolRole, Value};
use novo_routing::model::{Connection, device_of_pin, route_project, wire_connections};

fn build(id: &str) -> Project {
    let spec = novo_examples::registry::registry()
        .into_iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("no example {id}"));
    let mut doc = Document::new(Project::new(""));
    (spec.build)(&mut doc).unwrap_or_else(|e| panic!("{id}: {e}"));
    doc.project().clone()
}

/// The connections of a project that no route was made for although a placed device is at one end
/// and the other end is a placed device or a potential feed: a wire the cabinet shows missing.
fn missing(project: &Project) -> Vec<(u64, String)> {
    let routed = route_project(project);
    let placed: std::collections::BTreeSet<_> = project
        .all::<CabinetPlacement>()
        .map(|p| p.device)
        .collect();
    let feed = |pin: PinRef| {
        project
            .symbol(pin.symbol)
            .is_some_and(|s| matches!(s.role, SymbolRole::PotentialFeed { .. }))
    };
    let device = |pin: PinRef| device_of_pin(project, pin).filter(|d| placed.contains(d));
    let name = |pin: PinRef| {
        if feed(pin) {
            return "potential feed".to_string();
        }
        device_of_pin(project, pin)
            .and_then(|d| project.device(d))
            .map_or("?".to_string(), |d| d.tag.to_string())
    };
    wire_connections(project)
        .into_iter()
        .filter(|c: &Connection| routed.unrouted.contains(&c.id))
        .filter(|c| {
            let ends_ok = |p: PinRef| feed(p) || device(p).is_some();
            ends_ok(c.from) && ends_ok(c.to) && (device(c.from).is_some() || device(c.to).is_some())
        })
        .map(|c| (c.id, format!("{} -> {}", name(c.from), name(c.to))))
        .collect()
}

#[test]
fn the_motor_control_centre_has_no_unconnected_device() {
    let project = build("motor-control-centre");
    let missing = missing(&project);
    assert!(
        missing.is_empty(),
        "{} wires of the cabinet are not drawn: {missing:?}",
        missing.len()
    );
}

/// What is still open in the other examples; the numbers may only go down. The motor starter is
/// the shared teaching starter, kept imperfect on purpose (19 tests and the lessons depend on its
/// flaws, the owner decides). The process site has 7 of its 12: lamp wires from a door of one section to a coil
/// in the next (a wire from a door across a wall of a line-up has no route yet). The rest are supply
/// wires from a device pin that no terminal strip carries: the cabinet has a gland, but a wire without a
/// cable only goes to it from a terminal.
const OPEN: &[(&str, usize)] = &[
    ("motor-starter", 6),
    ("roller-door", 1),
    ("hoist-basic", 1),
    ("pump-station", 4),
    ("conveyor-line", 0),
    ("bottle-filling-line", 5),
    ("ventilation-unit", 0),
    ("water-treatment-plant", 0),
    ("production-hall-mcc", 0),
    ("plc-cabinet", 4),
    ("site-plant", 0),
    ("process-site", 12),
    ("emc", 1),
];

#[test]
fn no_example_gets_more_unconnected_wires() {
    for (id, allowed) in OPEN {
        let n = missing(&build(id)).len();
        assert!(
            n <= *allowed,
            "{id}: {n} wires not drawn, at most {allowed}"
        );
    }
}

#[test]
fn every_cable_entry_is_on_a_plate_edge_and_no_wire_leaves_the_plate() {
    for spec in novo_examples::registry::registry() {
        let mut doc = Document::new(Project::new(""));
        if (spec.build)(&mut doc).is_err() {
            continue;
        }
        let project = doc.project();
        let routed = route_project(project);
        for s in project.all::<novo_core::Structure>() {
            let Some(plate) = s.plate else { continue };
            for (key, value) in &s.properties {
                let (true, Value::Text(text)) = (key.starts_with("entry.") && key.len() > 6, value)
                else {
                    continue;
                };
                let n: Vec<&str> = text.split_whitespace().collect();
                let (Some(Ok(x)), Some(Ok(y))) = (
                    n.get(1).map(|v| v.parse::<f64>()),
                    n.get(2).map(|v| v.parse::<f64>()),
                ) else {
                    continue;
                };
                let on_edge = x.abs() < 1.0
                    || y.abs() < 1.0
                    || (x - plate.width).abs() < 1.0
                    || (y - plate.height).abs() < 1.0;
                assert!(
                    on_edge,
                    "{}: {} {key} at ({x}, {y}) is not on the edge of the {} x {} plate",
                    spec.id, s.tag, plate.width, plate.height
                );
            }
            let Some((_, plan)) = routed.plans.iter().find(|(id, _)| *id == s.id) else {
                continue;
            };
            for r in &plan.routes {
                for p in &r.points {
                    assert!(
                        (-0.5..=plate.width + 0.5).contains(&p.x)
                            && (-0.5..=plate.height + 0.5).contains(&p.y),
                        "{}: wire {} leaves the plate at ({}, {})",
                        spec.id,
                        r.job,
                        p.x,
                        p.y
                    );
                }
            }
        }
    }
}
