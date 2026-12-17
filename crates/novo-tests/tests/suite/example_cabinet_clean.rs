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
/// flaws, the owner decides). The process site has 13: 7 are lamp wires from a door of one section to a coil
/// in the next (a wire from a door across a wall of a line-up has no route yet), 2 more are the door lamps
/// of the PLC section and of the safety relay section to the lamp of the section before, and the rest are supply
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
    ("process-site", 13),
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

/// In the 3D view a wire leaves the plate only as the leg of a cable entry to the wall, from the
/// entry itself: never from a terminal that happens to lie on the plate's edge (that left stubs
/// poking out of the top and bottom of the cabinet), and never anywhere else along the wire.
#[test]
fn a_wire_leaves_the_plate_in_3d_only_at_its_cable_entry() {
    use novo_scene3d::build::model;
    for with_body in [false, true] {
        for spec in novo_examples::registry::registry() {
            let mut doc = Document::new(Project::new(""));
            if (spec.build)(&mut doc).is_err() {
                continue;
            }
            let ids: Vec<_> = doc
                .project()
                .all::<novo_core::Structure>()
                .filter(|s| s.plate.is_some())
                .map(|s| s.id)
                .collect();
            for id in ids {
                let Some(e) = novo_layout::model::enclosure_of(doc.project(), id) else {
                    continue;
                };
                // Give the cabinet a body larger than its plate, as a chosen enclosure has.
                if !with_body {
                    continue;
                }
                let _ = doc.transact("body", |tx| {
                    for (k, v) in [
                        ("width_mm", e.width + 3.0),
                        ("height_mm", e.height + 3.0),
                        ("depth_mm", e.depth + e.plate_setback + 3.0),
                        ("wall_mm", 1.5),
                        ("plate_setback_mm", e.plate_setback),
                    ] {
                        tx.set_property(id, format!("encl.{k}"), Some(Value::Float(v)))?;
                    }
                    Ok(())
                });
            }
            let project = doc.project();
            let routed = route_project(project);
            for s in project.all::<novo_core::Structure>() {
                let Some(plate) = s.plate else { continue };
                let has_body = model::shell(project, s.id).body.is_some();
                let inside = |p: &(f64, f64)| {
                    (-0.5..=plate.width + 0.5).contains(&p.0)
                        && (-0.5..=plate.height + 0.5).contains(&p.1)
                };
                for w in model::wires_with(project, s.id, &routed) {
                    let outside = w.points.iter().filter(|p| !inside(p)).count();
                    if outside == 0 {
                        continue;
                    }
                    assert!(
                        has_body,
                        "{}: {} wire {} leaves the plate in 3D, out of a box of the plate's size",
                        spec.id, s.tag, w.id
                    );
                    assert!(
                        routed.entry_legs.contains_key(&w.id),
                        "{}: {} wire {} leaves the plate in 3D but has no cable entry",
                        spec.id,
                        s.tag,
                        w.id
                    );
                    assert!(
                        outside == 1,
                        "{}: wire {} has {outside} points outside: {:?} heights {:?} plate {}x{}",
                        spec.id,
                        w.id,
                        w.points,
                        w.heights,
                        plate.width,
                        plate.height
                    );
                    let n = w.points.len();
                    let (out, near) = if !inside(&w.points[0]) {
                        (w.points[0], w.points[1])
                    } else if !inside(&w.points[n - 1]) {
                        (w.points[n - 1], w.points[n - 2])
                    } else {
                        panic!("{}: wire {} leaves the plate in the middle", spec.id, w.id)
                    };
                    // One straight leg, square to the wall.
                    assert!(
                        (out.0 - near.0).abs() < 0.5 || (out.1 - near.1).abs() < 0.5,
                        "{}: wire {} runs diagonally to the wall",
                        spec.id,
                        w.id
                    );
                    let entries = novo_routing::entry::entries(project, s.id).0;
                    let named: Vec<(f64, f64)> = entries.iter().map(|e| (e.x, e.y)).collect();
                    let single =
                        novo_routing::entry::entry_point(project, s.id).map(|p| (p.x, p.y));
                    assert!(
                        named
                            .iter()
                            .chain(single.iter())
                            .any(|e| (e.0 - near.0).hypot(e.1 - near.1) < 8.0),
                        "{}: {} wire {} runs to the wall from ({:.0}, {:.0}), which is no cable entry",
                        spec.id,
                        s.tag,
                        w.id,
                        near.0,
                        near.1
                    );
                }
            }
        }
    }
}
