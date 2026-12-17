//! The wires of every shipped example cabinet are drawn the way a person wires: straight runs along
//! the axes (no tilted, "tensioned" segments), every bend has a reason (a wire never runs past the
//! terminals and ducts it connects and comes back), nothing hangs in free air, and every cable
//! entry has a gland marker where its wires end.
//!
//! Found by the owner on the 3D cabinet of kopercad.com: wires changed height while moving sideways
//! (tilted runs from the terminals up to the ducts), and bundles ran along the floor to cable
//! entries that were not drawn, so they ended in nothing.

use novo_core::{Document, Project, Value};
use novo_routing::model::route_project;
use novo_scene3d::build::{Options, model};
use novo_scene3d::scene::{ItemKind, Mark, Scene};

/// How far a lane of a bundle may sit off its duct or terminal line, mm. A wire in a duct may
/// also step off by the stub a device needs; a wire in no duct may not.
const SLACK: f32 = 12.0;
const DUCT_STUB: f32 = 36.0;

fn scenes(with_body: bool) -> Vec<(String, Scene, Vec<novo_scene3d::build::WireInput>)> {
    let mut out = Vec::new();
    for spec in novo_examples::registry::registry() {
        let mut doc = Document::new(Project::new(""));
        if (spec.build)(&mut doc).is_err() {
            continue;
        }
        if with_body {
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
        }
        let project = doc.project();
        let routed = route_project(project);
        for s in project.all::<novo_core::Structure>() {
            if s.plate.is_none() {
                continue;
            }
            let wires = model::wires_with(project, s.id, &routed);
            let options = Options {
                shell: model::shell(project, s.id),
                wires: wires.clone(),
            };
            if let Some(scene) = model::scene(project, s.id, &options) {
                out.push((format!("{} {}", spec.id, s.tag), scene, wires));
            }
        }
    }
    out
}

#[test]
fn every_wire_segment_is_straight_along_an_axis() {
    for with_body in [false, true] {
        let mut bad = Vec::new();
        for (name, scene, _) in scenes(with_body) {
            for w in &scene.wires {
                for (a, b) in w.points.iter().zip(w.points.iter().skip(1)) {
                    let d = |p: f32, q: f32| (p - q).abs() > 0.5;
                    if d(a.x, b.x) as u8 + d(a.y, b.y) as u8 + d(a.z, b.z) as u8 > 1 {
                        bad.push(format!("{name} wire {}", w.id.raw));
                        break;
                    }
                }
            }
        }
        assert!(
            bad.is_empty(),
            "{} wires have a tilted segment (body {with_body}), first: {:?}",
            bad.len(),
            &bad[..bad.len().min(5)]
        );
    }
}

#[test]
fn no_wire_runs_past_its_terminals_and_ducts_and_none_hangs_in_free_air() {
    let mut over = Vec::new();
    for (name, scene, wires) in scenes(false) {
        for w in &scene.wires {
            assert!(
                w.mark != Mark::Outside,
                "{name}: wire {} is in free air",
                w.id.raw
            );
            let Some(input) = wires.iter().find(|i| i.id == w.id.raw) else {
                continue;
            };
            // Rectangles in the plate's world (x, world y): the wire's endpoints and its ducts.
            let mut rects: Vec<(f32, f32, f32, f32)> = Vec::new();
            let (Some(a), Some(b)) = (w.points.first(), w.points.last()) else {
                continue;
            };
            rects.push((a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y)));
            for item in scene.items.iter().filter(|i| i.id.kind == ItemKind::Duct) {
                if input.ducts.contains(&item.id.raw) {
                    let bb = scene.world_bounds(item);
                    rects.push((bb.min.x, bb.min.y, bb.max.x, bb.max.y));
                }
            }
            for p in &w.points {
                let slack = if input.ducts.is_empty() {
                    SLACK
                } else {
                    DUCT_STUB
                };
                let inside = rects.iter().any(|r| {
                    p.x >= r.0 - slack
                        && p.x <= r.2 + slack
                        && p.y >= r.1 - slack
                        && p.y <= r.3 + slack
                });
                if !inside {
                    over.push(format!("{name} wire {}", w.id.raw));
                    break;
                }
            }
        }
    }
    assert!(
        over.is_empty(),
        "{} wires leave the box of their ends and ducts, first: {:?}",
        over.len(),
        &over[..over.len().min(5)]
    );
}

#[test]
fn every_cable_entry_has_a_marker_where_its_wires_end() {
    for with_body in [false, true] {
        for (name, scene, wires) in scenes(with_body) {
            let markers: Vec<_> = scene
                .items
                .iter()
                .filter(|i| {
                    i.id.kind == ItemKind::Other
                        && i.label
                            .as_deref()
                            .is_some_and(|l| l.starts_with("Cable entry"))
                })
                .map(|i| scene.world_bounds(i))
                .collect();
            for (w, input) in scene.wires.iter().zip(&wires) {
                let Some(end) = input.gland_end else { continue };
                // The point of the wire that sits at the gland, in the scene.
                let p = if end == 0 {
                    w.points.first()
                } else {
                    w.points.last()
                };
                let Some(p) = p else { continue };
                let near = markers.iter().any(|m| {
                    p.x >= m.min.x - SLACK
                        && p.x <= m.max.x + SLACK
                        && p.y >= m.min.y - SLACK
                        && p.y <= m.max.y + SLACK
                        && p.z >= m.min.z - SLACK
                        && p.z <= m.max.z + SLACK
                });
                assert!(
                    near,
                    "{name} (body {with_body}): wire {} ends at no cable entry marker",
                    w.id.raw
                );
            }
        }
    }
}

/// A wire does not start and end on the same spot: that is a loop out to a duct and back.
#[test]
fn no_wire_starts_and_ends_on_one_spot() {
    for (name, scene, _) in scenes(false) {
        for w in &scene.wires {
            let (Some(a), Some(b)) = (w.points.first(), w.points.last()) else {
                continue;
            };
            assert!(
                !((a.x - b.x).abs() < 1.0 && (a.y - b.y).abs() < 1.0 && w.points.len() > 2),
                "{name}: wire {} loops back to where it started",
                w.id.raw
            );
        }
    }
}
