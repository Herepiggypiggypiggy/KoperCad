//! Short rows that do not fill the plate's width share a rail band when the plain rows (one
//! band per device group) would leave devices off the plate.

use novo_layout::rules::{Gaps, RuleSet, Spec, place_all_explained};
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

fn pump_like() -> Vec<Spec> {
    let mut v = Vec::new();
    let mut id = 0;
    for (kind, n, w, h) in [
        ("Q", 5, 45.0, 130.0),
        ("K", 6, 45.0, 58.0),
        ("X", 3, 40.0, 60.0),
        ("A", 2, 100.0, 143.0),
        ("H", 3, 40.0, 48.0),
    ] {
        for _ in 0..n {
            id += 1;
            v.push(spec(id, kind, w, h));
        }
    }
    v
}

fn plan_on(height: f64) -> (novo_layout::plan::Plan, Vec<Spec>) {
    let specs = pump_like();
    let plate = Plate {
        width: 550.0,
        height,
        margin: 10.0,
    };
    let (plan, _) = place_all_explained(&plate, &specs, &RuleSet::standard(), 1, 0.0);
    (plan, specs)
}

#[test]
fn a_plate_that_one_band_per_group_cannot_hold_takes_every_device_with_shared_bands() {
    // One band per group needs 5 rails and about 700 mm; sharing takes the devices on 550 mm.
    let (plan, specs) = plan_on(550.0);
    assert!(plan.unplaced.is_empty(), "left off: {:?}", plan.unplaced);
    assert_eq!(plan.placements.len(), specs.len());
    assert!(plan.rails.len() < 5, "{} rails", plan.rails.len());
    // The trunk joins the ducts between the bands, or no wire could leave its own band.
    assert!(
        plan.ducts.iter().any(|d| d.vertical),
        "no trunk duct: {:?}",
        plan.ducts
    );
}

#[test]
fn bands_stay_separate_when_one_band_per_group_fits() {
    let (plan, _) = plan_on(900.0);
    assert!(plan.unplaced.is_empty());
    assert_eq!(plan.rails.len(), 5, "every group keeps its own rail");
}

#[test]
fn power_and_signal_devices_on_one_rail_keep_the_separation() {
    let (plan, specs) = plan_on(550.0);
    let class = |id: u64| {
        specs
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.kind.clone())
            .unwrap()
    };
    for rail in &plan.rails {
        let mut on: Vec<_> = plan
            .placements
            .iter()
            .filter(|p| p.rail == rail.id)
            .collect();
        on.sort_by(|a, b| a.x.total_cmp(&b.x));
        for pair in on.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (ka, kb) = (class(a.id), class(b.id));
            let mixed = (ka == "Q") != (kb == "Q") && (ka == "K" || kb == "K");
            if mixed {
                let w = specs.iter().find(|s| s.id == a.id).unwrap().size.width;
                assert!(
                    b.x - (a.x + w) >= novo_layout::rules::SEPARATION_MM - 1e-6,
                    "power and signal only {} mm apart on rail {rail:?}",
                    b.x - (a.x + w)
                );
            }
        }
    }
}

/// A device taken off a rail goes back into its slot when the plate has no room for a new row.
#[test]
fn a_device_taken_off_a_rail_goes_back_into_its_slot() {
    use novo_layout::plan::Plan;
    use novo_layout::{Placement, Rail, Rect};
    let specs: Vec<Spec> = (1..=3).map(|i| spec(i, "K", 45.0, 58.0)).collect();
    let rail = Rail {
        id: 1,
        x: 0.0,
        y: 100.0,
        length: 200.0,
        vertical: false,
    };
    let at = |id: u64, x: f64| Placement {
        id,
        x,
        y: 100.0 - 29.0,
        rotated: false,
        size: Size::from_part(Some(45.0), Some(58.0)),
        clearance: None,
        margins: Default::default(),
        rail: Some(1),
    };
    // Devices 1 and 3 stay; device 2 was taken off between them.
    let stored = vec![at(1, 10.0), at(3, 120.0)];
    let mut plan = Plan {
        unplaced: vec![2],
        ..Plan::default()
    };
    let usable = Rect {
        x: 0.0,
        y: 0.0,
        w: 220.0,
        h: 200.0,
    };
    let gap = RuleSet::standard().gap;
    novo_layout::reuse::fill_rail_gaps(&mut plan, &[rail], &stored, &[], usable, &specs, gap);
    assert!(plan.unplaced.is_empty(), "{:?}", plan.unplaced);
    let back = plan.placements.iter().find(|p| p.id == 2).expect("placed");
    assert_eq!(back.rail, 1);
    assert!(back.x >= 10.0 + 45.0 + gap - 1e-6 && back.x + 45.0 + gap <= 120.0 + 1e-6);
    assert!(
        (back.y - 71.0).abs() < 1e-6,
        "centred on the rail: {}",
        back.y
    );
    // A slot too narrow for it leaves it unplaced.
    let tight = vec![at(1, 10.0), at(3, 100.0)];
    let mut plan = Plan {
        unplaced: vec![2],
        ..Plan::default()
    };
    novo_layout::reuse::fill_rail_gaps(
        &mut plan,
        &[Rail {
            id: 1,
            x: 0.0,
            y: 100.0,
            length: 140.0,
            vertical: false,
        }],
        &tight,
        &[],
        usable,
        &specs,
        gap,
    );
    assert_eq!(plan.unplaced, vec![2]);
}
