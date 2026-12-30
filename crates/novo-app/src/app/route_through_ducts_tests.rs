//! Route all on the shipped example: every wire leaves a terminal on the edge
//! of its device, runs inside the ducts and arrives at a terminal; what no
//! duct reaches is listed, not drawn.

use super::gate1_tests::Drive;
use crate::actions::Action;
use novo_core::{CabinetPlacement, Project, Rail, RailKind};
use novo_routing::Kind;
use novo_routing::model::route_project;

fn placed_example() -> (tempfile::TempDir, Drive) {
    let dir = tempfile::tempdir().unwrap();
    let mut d = Drive::new(&dir.path().join("untitled"));
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::OpenStarterExample);
    d.frame();
    d.app.run_command(&ctx, "cabinet.place-all", None);
    d.frame();
    (dir, d)
}

/// The ducts of the plate as rectangles `(x0, y0, x1, y1)`.
fn duct_rects(p: &Project) -> Vec<(f64, f64, f64, f64)> {
    p.all::<Rail>()
        .filter(|r| r.kind == RailKind::Duct)
        .map(|r| {
            let h = r.width / 2.0;
            if r.vertical {
                (r.x - h, r.y, r.x + h, r.y + r.length)
            } else {
                (r.x, r.y - h, r.x + r.length, r.y + h)
            }
        })
        .collect()
}

fn inside(rects: &[(f64, f64, f64, f64)], p: novo_routing::Point) -> bool {
    let e = 0.5;
    rects
        .iter()
        .any(|r| p.x >= r.0 - e && p.x <= r.2 + e && p.y >= r.1 - e && p.y <= r.3 + e)
}

#[test]
fn every_routed_wire_stays_in_the_ducts_between_its_two_terminals() {
    let (_dir, d) = placed_example();
    let p = d.doc().project();
    let routed = route_project(p);
    let ducts = duct_rects(p);
    assert!(routed.routes.len() >= 8, "{} routes", routed.routes.len());
    let footprints: Vec<(f64, f64, f64, f64)> = p
        .all::<CabinetPlacement>()
        .map(|pl| {
            let dev = p.device(pl.device).unwrap();
            let s = novo_layout::model::device_size(p, dev);
            (pl.x, pl.y, pl.x + s.width, pl.y + s.height)
        })
        .collect();
    for (id, r) in &routed.routes {
        // A wire to the door ends at the door's wiring opening, not on a device of the plate.
        if routed.surface_legs.contains_key(id) {
            continue;
        }
        assert_eq!(r.kind, Kind::Ducted, "wire {id} has no duct path");
        let pts = &r.points;
        assert!(pts.len() >= 2, "wire {id}");
        // Both ends are terminals of a placed device, on its footprint (a
        // terminal of a strip sits along the strip, a pin of a device on the
        // edge it leaves through).
        for end in [pts[0], pts[pts.len() - 1]] {
            let on_device = footprints.iter().any(|f| {
                end.x >= f.0 - 0.5 && end.x <= f.2 + 0.5 && end.y >= f.1 - 0.5 && end.y <= f.3 + 0.5
            });
            assert!(
                on_device,
                "wire {id} ends at ({}, {}), on no device",
                end.x, end.y
            );
        }
        // Between the two stubs the wire lies in the ducts (or, between
        // devices on one DIN rail, along the rail's channel): every point
        // from where it first reaches a duct to where it last leaves one.
        let n = pts.len();
        let first = pts.iter().position(|p| inside(&ducts, *p));
        let last = pts.iter().rposition(|p| inside(&ducts, *p));
        if let (Some(first), Some(last)) = (first, last) {
            for (i, pt) in pts.iter().enumerate().take(last + 1).skip(first) {
                assert!(
                    inside(&ducts, *pt),
                    "wire {id} point {i} of {n} ({}, {}) is outside the ducts",
                    pt.x,
                    pt.y
                );
            }
        } else {
            assert!(!r.rails.is_empty(), "wire {id} touches no duct and no rail");
        }
        // The cut length is at least the path.
        assert!(
            r.length_mm >= novo_routing::polyline_length(pts),
            "wire {id}"
        );
    }
    // The terminals of one device are not one point: wires 1 3 5 of the
    // breaker start at different places.
    let starts: std::collections::BTreeSet<(i64, i64)> = routed
        .routes
        .values()
        .map(|r| (r.points[0].x.round() as i64, r.points[0].y.round() as i64))
        .collect();
    assert!(starts.len() >= 6, "{} distinct wire ends", starts.len());
}

#[test]
fn the_cabinet_says_what_it_estimated_and_what_leaves_the_cabinet() {
    let (_dir, d) = placed_example();
    let p = d.doc().project();
    let cab = p.structures().find(|s| s.enclosure).unwrap().id;
    let o = super::cabinet::routes::overlay(p, cab);
    assert!(o.routes.iter().all(|r| !r.free_air));
    assert!(
        o.chips
            .iter()
            .any(|c| c.sentence.contains("estimated terminal position")),
        "{:?}",
        o.chips
    );
    assert!(
        o.chips
            .iter()
            .any(|c| c.sentence.contains("no entry point")),
        "{:?}",
        o.chips
    );
}

#[test]
fn the_routes_chips_are_counts_with_a_fix_where_there_is_one() {
    use super::cabinet::routes::FixKind;
    let (_dir, d) = placed_example();
    let p = d.doc().project();
    let cab = p.structures().find(|s| s.enclosure).unwrap().id;
    let o = super::cabinet::routes::overlay(p, cab);
    let fix = |label: &str| {
        o.chips
            .iter()
            .find(|c| c.label == label)
            .and_then(|c| c.fix)
    };
    assert!(o.chips.iter().all(|c| c.count > 0));
    assert_eq!(fix("no entry").map(|f| f.1), Some(FixKind::Entry));
    assert_eq!(
        fix("estimated terminals").map(|f| f.1),
        Some(FixKind::DetectPins)
    );
}

#[test]
fn set_entry_from_the_chip_is_the_bottom_middle_and_one_undo_step() {
    use super::cabinet::Ask;
    let (_dir, mut d) = placed_example();
    let cab = d
        .doc()
        .project()
        .structures()
        .find(|s| s.enclosure)
        .unwrap()
        .id;
    let before = super::cabinet::routes::overlay(d.doc().project(), cab);
    let (w, h) = before.plate.unwrap();
    assert!(before.entry.is_none());
    d.app.cabinet_ask(
        Ask::SetEntryPoint(cab, Some((w / 2.0, h))),
        Some(cab),
        None,
        &[],
    );
    let after = super::cabinet::routes::overlay(d.doc().project(), cab);
    assert_eq!(
        after.entry,
        Some((w / 2.0, h)),
        "bottom middle, y grows down"
    );
    let ctx = d.ctx.clone();
    d.app.run(&ctx, Action::Undo);
    let undone = super::cabinet::routes::overlay(d.doc().project(), cab);
    assert!(undone.entry.is_none(), "one undo step");
}

/// Rewrites the QA fixture: the example cabinet after Place all with the
/// vertical trunk duct cut short, so it joins only the first two row ducts and
/// the wires below them have no duct path:
/// `cargo test -p novo-app write_no_duct_path_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/route-no-duct-path.novo"]
fn write_no_duct_path_fixture() {
    let (_dir, mut d) = placed_example();
    let trunk: Vec<_> = d
        .doc()
        .project()
        .all::<Rail>()
        .filter(|r| r.kind == RailKind::Duct && r.vertical)
        .map(|r| r.id)
        .collect();
    assert_eq!(trunk.len(), 1);
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Shorten trunk", |tx| {
            tx.update::<Rail>(trunk[0], |r| r.length = 200.0)
                .map(|_| ())
        })
        .unwrap();
    let routed = route_project(d.doc().project());
    assert!(routed.routes.values().any(|r| r.kind == Kind::FreeAir));
    assert!(routed.routes.values().any(|r| r.kind == Kind::Ducted));
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/route-no-duct-path.novo");
    let _ = std::fs::remove_file(&path);
    d.app.backend.save(&path).unwrap();
}

/// Slotted ducts: every wire still finds its way, and a duct's slot text is
/// read back from what the Rails and ducts list stores.
#[test]
fn slotted_ducts_still_carry_every_wire_and_the_text_reads_back() {
    use super::cabinet::rails::parse_slots;
    assert_eq!(parse_slots(""), Some((false, None)));
    assert_eq!(parse_slots("closed"), Some((true, None)));
    assert_eq!(parse_slots("25"), Some((false, Some(25.0))));
    assert_eq!(parse_slots("12,5 mm"), Some((false, Some(12.5))));
    assert_eq!(parse_slots("-3"), None);
    assert_eq!(parse_slots("wide"), None);

    let (_dir, mut d) = placed_example();
    let before = route_project(d.doc().project());
    let ducts: Vec<_> = d
        .doc()
        .project()
        .all::<Rail>()
        .filter(|r| r.kind == RailKind::Duct)
        .map(|r| r.id)
        .collect();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Slots", |tx| {
            for id in &ducts {
                tx.set_property(
                    *id,
                    novo_routing::model::SLOT_PITCH,
                    Some(novo_core::Value::Float(25.0)),
                )?;
            }
            Ok(())
        })
        .unwrap();
    let after = route_project(d.doc().project());
    let ducted = |r: &novo_routing::model::Routed| {
        r.routes.values().filter(|r| r.kind == Kind::Ducted).count()
    };
    assert_eq!(ducted(&before), ducted(&after));
    assert!(after.routes.values().all(|r| !r.blocked));
}

/// Rewrites the QA fixture: the example cabinet after Place all with a slot
/// pitch of 25 mm on every duct:
/// `cargo test -p novo-app write_slotted_ducts_fixture -- --ignored`.
#[test]
#[ignore = "writes qa/fixtures/route-slotted-ducts.novo"]
fn write_slotted_ducts_fixture() {
    let (_dir, mut d) = placed_example();
    let ducts: Vec<_> = d
        .doc()
        .project()
        .all::<Rail>()
        .filter(|r| r.kind == RailKind::Duct)
        .map(|r| r.id)
        .collect();
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Slots", |tx| {
            for id in &ducts {
                tx.set_property(
                    *id,
                    novo_routing::model::SLOT_PITCH,
                    Some(novo_core::Value::Float(25.0)),
                )?;
            }
            Ok(())
        })
        .unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../qa/fixtures/route-slotted-ducts.novo");
    let _ = std::fs::remove_file(&path);
    d.app.backend.save(&path).unwrap();
}

/// Duct categories are optional: typed words read back, a duct that states
/// none routes as before, and one that states a kind steers wires without
/// ever leaving one unrouted.
#[test]
fn duct_categories_are_off_by_default_and_never_refuse_a_wire() {
    use super::cabinet::rails::parse_carries;
    use novo_routing::model::RouteClass;
    assert_eq!(parse_carries(""), Some(vec![]));
    assert_eq!(parse_carries("any"), Some(vec![]));
    assert_eq!(
        parse_carries("signal, power"),
        Some(vec![RouteClass::Power, RouteClass::Signal])
    );
    assert_eq!(parse_carries("heavy"), None);

    let (_dir, mut d) = placed_example();
    let before = route_project(d.doc().project());
    let ducts: Vec<_> = d
        .doc()
        .project()
        .all::<Rail>()
        .filter(|r| r.kind == RailKind::Duct)
        .map(|r| r.id)
        .collect();
    // Every duct states "earth only": every other wire prefers to stay out of
    // all of them, which cannot be done, so they still go through.
    d.app
        .backend
        .document_mut()
        .unwrap()
        .transact("Categories", |tx| {
            for id in &ducts {
                tx.set_property(
                    *id,
                    novo_routing::model::DUCT_CARRIES,
                    Some(novo_core::Value::Text("earth".into())),
                )?;
            }
            Ok(())
        })
        .unwrap();
    let after = route_project(d.doc().project());
    assert_eq!(before.routes.len(), after.routes.len());
    assert_eq!(before.unrouted, after.unrouted);
    assert!(after.routes.values().all(|r| !r.blocked));
}
