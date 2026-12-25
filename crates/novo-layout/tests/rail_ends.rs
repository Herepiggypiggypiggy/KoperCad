//! A row's rail reaches `RAIL_END_MM` past its first and last device and stays on the plate: a
//! row filled up to the plate edge used to get a rail capped at the edge, shorter than its
//! devices plus the end allowance (crane kit examples, scenario 26103's cut list).

use novo_layout::plan::Plan;
use novo_layout::rules::{Gaps, RuleSet, Spec, place_all_around, place_all_explained};
use novo_layout::stock::RAIL_END_MM;
use novo_layout::{Plate, Size};

fn spec(id: u64, kind: &str, w: f64, h: f64) -> Spec {
    Spec {
        id,
        size: Size::from_part(Some(w), Some(h)),
        sort_key: format!("{kind}{id:06}"),
        kind: kind.into(),
        gaps: Gaps::default(),
        loss_w: None,
        limit_c: None,
        surface: None,
        rack: false,
    }
}

/// Every rail holds its devices with the end allowance on both sides, inside the plate.
fn check(plan: &Plan, specs: &[Spec], plate: &Plate, what: &str) {
    let usable = plate.usable();
    assert!(!plan.rails.is_empty(), "{what}: no rails");
    for rail in &plan.rails {
        assert!(
            rail.x >= usable.x - 5.0 - 1e-6 && rail.x + rail.length <= usable.right() + 5.0 + 1e-6,
            "{what}: rail {rail:?} leaves the plate"
        );
        let devices: Vec<_> = plan
            .placements
            .iter()
            .filter(|p| p.rail == rail.id)
            .collect();
        for p in devices {
            let w = specs.iter().find(|s| s.id == p.id).unwrap().size.width;
            assert!(
                p.x >= rail.x + RAIL_END_MM - 1e-6,
                "{what}: device {} at {} starts closer than {RAIL_END_MM} mm to its rail {rail:?}",
                p.id,
                p.x
            );
            assert!(
                p.x + w <= rail.x + rail.length - RAIL_END_MM + 1e-6,
                "{what}: device {} ends at {} closer than {RAIL_END_MM} mm to the end of its rail {rail:?}",
                p.id,
                p.x + w
            );
        }
    }
}

#[test]
fn a_row_filled_to_the_plate_edge_keeps_its_rail_ends() {
    // Widths chosen so rows come out full, tight and loose, on plates of several widths.
    for plate_w in [275.0, 330.0, 430.0, 530.0, 640.0] {
        for (w, n) in [(45.0, 9), (54.0, 7), (90.0, 5), (120.0, 4), (35.0, 12)] {
            let plate = Plate {
                width: plate_w,
                height: 900.0,
                margin: 10.0,
            };
            let specs: Vec<Spec> = (1..=n).map(|i| spec(i, "K", w, 70.0)).collect();
            let (plan, _) = place_all_explained(&plate, &specs, &RuleSet::standard(), 1, 0.0);
            check(&plan, &specs, &plate, &format!("{n} x {w} mm on {plate_w}"));
        }
    }
}

#[test]
fn rails_beside_a_duct_keep_their_ends_too() {
    let plate = Plate {
        width: 600.0,
        height: 300.0,
        margin: 10.0,
    };
    let duct = novo_layout::Rect {
        x: 280.0,
        y: 10.0,
        w: 10.0,
        h: 280.0,
    };
    let specs: Vec<Spec> = (1..=5).map(|i| spec(i, "K", 120.0, 250.0)).collect();
    let (plan, _) = place_all_around(&plate, &specs, &RuleSet::standard(), 1, 0.0, &[duct]);
    check(&plan, &specs, &plate, "beside a duct");
}
