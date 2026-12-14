//! Every shipped project that has a cabinet: each wire the router finds a way
//! for runs inside the ducts between its two terminals; the ones it cannot
//! are reported as free air (listed in Issues), never passed off as routed.

use std::path::{Path, PathBuf};

use novo_core::{Project, Rail, RailKind};
use novo_routing::Kind;
use novo_routing::model::route_project;

fn project_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            project_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
}

fn in_a_duct(rects: &[(f64, f64, f64, f64)], x: f64, y: f64) -> bool {
    rects
        .iter()
        .any(|r| x >= r.0 - 0.5 && x <= r.2 + 0.5 && y >= r.1 - 0.5 && y <= r.3 + 0.5)
}

/// The footprints of the placed devices, `(x0, y0, x1, y1)`.
/// The device bodies on the plate of `only` (every plate when `None`): a cabinet of several
/// sections has one plate each, and their coordinates overlap.
fn device_bodies(
    project: &Project,
    only: Option<novo_core::StructureId>,
) -> Vec<(f64, f64, f64, f64)> {
    project
        .all::<novo_core::CabinetPlacement>()
        .filter(|p| only.is_none_or(|s| p.structure == s))
        // A device on the door (or another surface) has that surface's coordinates, not the plate's.
        .filter(|p| {
            !p.properties
                .contains_key(novo_layout::surfaces::SURFACE_PROPERTY)
        })
        .filter_map(|p| {
            let size = novo_layout::model::device_size(project, project.device(p.device)?);
            let (w, h) = if p.rotated {
                (size.height, size.width)
            } else {
                (size.width, size.height)
            };
            Some((p.x, p.y, p.x + w, p.y + h))
        })
        .collect()
}

#[test]
fn ducted_wires_of_every_shipped_cabinet_lie_in_the_ducts() {
    let mut files = Vec::new();
    project_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        &mut files,
    );
    let (mut cabinets, mut wires) = (0, 0);
    for file in files {
        let Ok(project) = Project::from_json(&std::fs::read_to_string(&file).unwrap()) else {
            continue;
        };
        let rects: Vec<(f64, f64, f64, f64)> = project
            .all::<Rail>()
            .filter(|r| r.kind == RailKind::Duct)
            .map(|r| {
                let h = r.width / 2.0;
                if r.vertical {
                    (r.x - h, r.y, r.x + h, r.y + r.length)
                } else {
                    (r.x, r.y - h, r.x + r.length, r.y + h)
                }
            })
            .collect();
        if rects.is_empty() {
            continue;
        }
        cabinets += 1;
        let bodies = device_bodies(&project, None);
        for (id, r) in route_project(&project).routes {
            if r.kind != Kind::Ducted {
                continue;
            }
            wires += 1;
            let n = r.points.len();
            let at = |i: usize| (r.points[i].x, r.points[i].y);
            // Between the stubs from the two terminals the wire lies in a
            // duct, or along the channel of a DIN rail.
            let first = (0..n).find(|&i| in_a_duct(&rects, at(i).0, at(i).1));
            let last = (0..n).rev().find(|&i| in_a_duct(&rects, at(i).0, at(i).1));
            if r.rails.is_empty() {
                let (first, last) = (
                    first
                        .unwrap_or_else(|| panic!("{}: wire {id} touches no duct", file.display())),
                    last.unwrap(),
                );
                for (i, p) in r.points.iter().enumerate().take(last + 1).skip(first) {
                    assert!(
                        in_a_duct(&rects, at(i).0, at(i).1),
                        "{}: wire {id} point {i} ({}, {}) lies outside the ducts",
                        file.display(),
                        p.x,
                        p.y
                    );
                }
            }
            // No stretch of an unblocked wire passes through a device,
            // other than the first and last, which leave their own.
            if r.blocked {
                continue;
            }
            for i in 0..n - 1 {
                if i == 0 || i + 2 == n {
                    continue;
                }
                let (a, b) = (at(i), at(i + 1));
                for (x0, y0, x1, y1) in &bodies {
                    let cuts = a.0.max(b.0) > x0 + 1.0
                        && a.0.min(b.0) < x1 - 1.0
                        && a.1.max(b.1) > y0 + 1.0
                        && a.1.min(b.1) < y1 - 1.0;
                    assert!(
                        !cuts,
                        "{}: wire {id} segment {i} {a:?} to {b:?} passes through a device",
                        file.display()
                    );
                }
            }
        }
    }
    assert!(
        cabinets >= 3 && wires >= 10,
        "{cabinets} cabinets, {wires} wires"
    );
}

/// The lanes drawn for wires that share a duct stay inside it, so no wire is drawn beside the
/// duct, outside the plate or across open plate however many wires the duct carries. Every
/// shipped example with a cabinet (the crane among them) is routed and drawn.
#[test]
fn drawn_lanes_of_every_example_cabinet_stay_inside_the_ducts() {
    let (mut checked, mut crowded) = (0, 0);
    for spec in
        novo_examples::all_examples(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
    {
        if spec.cabinet.is_none() {
            continue;
        }
        let mut doc = novo_core::Document::default();
        (spec.build)(&mut doc).unwrap();
        let project = doc.project();
        let routed = route_project(project);
        for (structure, plan) in &routed.plans {
            let bands = novo_routing::model::duct_bands(project, *structure);
            if bands.is_empty() {
                continue;
            }
            let rects: Vec<(f64, f64, f64, f64)> =
                bands.iter().map(|b| (b.x0, b.y0, b.x1, b.y1)).collect();
            let ducted: Vec<(u64, Vec<(f64, f64)>)> = plan
                .routes
                .iter()
                .filter(|r| r.kind == Kind::Ducted && r.rails.is_empty())
                .map(|r| (r.job, r.points.iter().map(|p| (p.x, p.y)).collect()))
                .collect();
            let width = |_: u64| 3.0;
            let shifts = novo_routing::look::lane_shifts_in(&ducted, &width, &bands);
            for (job, pts) in &ducted {
                let drawn = novo_routing::look::shifted(pts, *job, &shifts);
                let inside: Vec<bool> = drawn.iter().map(|p| in_a_duct(&rects, p.0, p.1)).collect();
                let (Some(first), Some(last)) = (
                    inside.iter().position(|b| *b),
                    inside.iter().rposition(|b| *b),
                ) else {
                    continue;
                };
                checked += 1;
                if (first..=last).any(|i| !inside[i]) {
                    crowded += 1;
                    eprintln!("{}: wire {job} drawn outside the ducts", spec.id);
                }
            }
        }
    }
    assert!(checked >= 10, "{checked} wires checked");
    assert_eq!(
        crowded, 0,
        "{crowded} of {checked} drawn wires leave the ducts"
    );
}

/// The routes themselves, before any lane is drawn, of every example cabinet: inside the ducts
/// between the two stubs, never through a device, never in free air, no duct over its limit.
#[test]
fn example_cabinet_routes_stay_in_the_ducts_and_clear_of_devices() {
    let mut wires = 0;
    for spec in
        novo_examples::all_examples(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
    {
        if spec.cabinet.is_none() {
            continue;
        }
        let mut doc = novo_core::Document::default();
        (spec.build)(&mut doc).unwrap();
        let project = doc.project();
        for (structure, plan) in &route_project(project).plans {
            let bodies = device_bodies(project, Some(*structure));
            let rects: Vec<_> = novo_routing::model::duct_bands(project, *structure)
                .iter()
                .map(|b| (b.x0, b.y0, b.x1, b.y1))
                .collect();
            for f in &plan.fill {
                assert!(
                    f.ratio <= 1.0,
                    "{}: duct {} is over its limit",
                    spec.id,
                    f.duct
                );
            }
            for r in &plan.routes {
                wires += 1;
                assert_eq!(
                    r.kind,
                    Kind::Ducted,
                    "{}: wire {} in free air",
                    spec.id,
                    r.job
                );
                let pts = &r.points;
                if r.rails.is_empty() {
                    let ins: Vec<bool> = pts.iter().map(|p| in_a_duct(&rects, p.x, p.y)).collect();
                    let (Some(f), Some(l)) =
                        (ins.iter().position(|b| *b), ins.iter().rposition(|b| *b))
                    else {
                        // A link inside one row (its ends level, under 150 mm apart) may only cross
                        // a duct, with no corner in it.
                        let (lo, hi) = r.points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                            (lo.min(p.y), hi.max(p.y))
                        });
                        assert!(
                            !r.ducts.is_empty() && hi - lo < 150.0,
                            "{}: wire {} touches no duct",
                            spec.id,
                            r.job
                        );
                        continue;
                    };
                    assert!(
                        (f..=l).all(|i| ins[i]),
                        "{}: wire {} leaves the ducts",
                        spec.id,
                        r.job
                    );
                }
                if r.blocked {
                    continue;
                }
                for i in 1..pts.len().saturating_sub(2) {
                    let (a, b) = (&pts[i], &pts[i + 1]);
                    assert!(
                        !bodies.iter().any(|(x0, y0, x1, y1)| a.x.max(b.x) > x0 + 1.0
                            && a.x.min(b.x) < x1 - 1.0
                            && a.y.max(b.y) > y0 + 1.0
                            && a.y.min(b.y) < y1 - 1.0),
                        "{}: wire {} passes through a device",
                        spec.id,
                        r.job
                    );
                }
            }
        }
    }
    assert!(wires >= 100, "{wires} wires");
}
