//! Ducts with slots, devices that wires go round, and DIN rails as routes.

use novo_routing::{
    Anchor, Body, Duct, Facing, Job, Kind, Network, Openings, Point, Problem, RailRow, Rules, plan,
};

fn duct(id: u64, a: (f64, f64), b: (f64, f64)) -> Duct {
    Duct {
        id,
        a: Point::new(a.0, a.1),
        b: Point::new(b.0, b.1),
        width: 60.0,
        height: 60.0,
    }
}

fn anchor(x: f64, y: f64, facing: Facing) -> Anchor {
    Anchor {
        pos: Point::new(x, y),
        facing,
        z_mm: Some(0.0),
    }
}

fn job(from: Anchor, to: Anchor) -> Job {
    Job {
        id: 1,
        from,
        to,
        diameter_mm: Some(3.0),
    }
}

fn body(id: u64, x0: f64, y0: f64, x1: f64, y1: f64) -> Body {
    Body { id, x0, y0, x1, y1 }
}

/// True when a segment of the route passes through the inside of the body.
fn crosses(points: &[Point], b: &Body) -> bool {
    points.windows(2).any(|w| {
        w[0].x.max(w[1].x) > b.x0 + 0.5
            && w[0].x.min(w[1].x) < b.x1 - 0.5
            && w[0].y.max(w[1].y) > b.y0 + 0.5
            && w[0].y.min(w[1].y) < b.y1 - 0.5
    })
}

#[test]
fn a_wire_enters_a_slotted_duct_at_a_slot() {
    let net = Network::new(&[duct(7, (0.0, 100.0), (400.0, 100.0))]).with_openings(&[(
        7,
        Openings::Pitch {
            pitch: 20.0,
            first: 10.0,
        },
    )]);
    let j = job(
        anchor(95.0, 40.0, Facing::Down),
        anchor(297.0, 40.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    // The points on the duct's line are at slots (10, 30, ... 390).
    let on_duct: Vec<f64> = r
        .points
        .iter()
        .filter(|p| (p.y - 100.0).abs() < 1e-6)
        .map(|p| p.x)
        .collect();
    assert_eq!(on_duct.len(), 2, "{:?}", r.points);
    for &x in &on_duct {
        assert!(
            ((x - 10.0) / 20.0 - ((x - 10.0) / 20.0).round()).abs() < 1e-6,
            "{x}"
        );
    }
    assert_eq!(on_duct[0], 90.0, "95 is nearest to the slot at 90");
}

#[test]
fn a_closed_duct_is_entered_at_its_ends() {
    let net = Network::new(&[duct(7, (0.0, 100.0), (400.0, 100.0))])
        .with_openings(&[(7, Openings::Ends)]);
    let j = job(
        anchor(95.0, 40.0, Facing::Down),
        anchor(297.0, 40.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    // The wire comes in along the duct from outside its end.
    assert!(
        r.points.iter().any(|p| p.x < 0.0 || p.x > 400.0),
        "{:?}",
        r.points
    );
    assert!(r.length_mm > 400.0, "{}", r.length_mm);
}

#[test]
fn a_wire_goes_round_its_own_device_instead_of_through_it() {
    // The terminal is on the top edge of a device; the only duct is below.
    let own = body(1, 50.0, 20.0, 150.0, 80.0);
    let net = Network::new(&[duct(7, (0.0, 140.0), (400.0, 140.0))]).with_bodies(vec![own]);
    let j = job(
        anchor(100.0, 20.0, Facing::Up),
        anchor(300.0, 120.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    assert!(!r.blocked);
    assert!(!crosses(&r.points, &own), "{:?}", r.points);
    // Out of the top, round the side, down: longer than straight through.
    let straight = 120.0 + 200.0;
    assert!(novo_routing::polyline_length(&r.points) > straight - 1.0);
}

#[test]
fn a_wire_goes_round_the_device_next_door() {
    let a = body(1, 0.0, 0.0, 100.0, 80.0);
    let wall = body(2, 100.0, 0.0, 300.0, 200.0);
    let net = Network::new(&[duct(7, (0.0, 260.0), (600.0, 260.0))]).with_bodies(vec![a, wall]);
    let j = job(
        anchor(100.0, 40.0, Facing::Right),
        anchor(500.0, 200.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert!(!r.blocked, "{:?}", r.points);
    assert!(!crosses(&r.points, &wall), "{:?}", r.points);
}

#[test]
fn a_terminal_boxed_in_by_devices_is_reported() {
    let b = [
        body(1, 80.0, 80.0, 120.0, 120.0),
        body(2, 0.0, 0.0, 200.0, 75.0),
        body(3, 0.0, 125.0, 200.0, 200.0),
        body(4, 0.0, 75.0, 75.0, 125.0),
        body(5, 125.0, 75.0, 200.0, 125.0),
    ];
    let net = Network::new(&[duct(7, (0.0, 300.0), (600.0, 300.0))]).with_bodies(b.to_vec());
    let j = job(
        anchor(100.0, 100.0, Facing::Any),
        anchor(500.0, 280.0, Facing::Down),
    );
    let p = plan(&net, &[j], &Rules::default());
    assert!(
        p.problems
            .iter()
            .any(|x| matches!(x, Problem::StubThroughDevice { job: 1, .. })),
        "{:?}",
        p.problems
    );
}

fn row() -> (Vec<Body>, RailRow) {
    // Two devices on a horizontal rail at y = 60, their row 40..90.
    (
        vec![
            body(1, 20.0, 40.0, 80.0, 90.0),
            body(2, 200.0, 40.0, 260.0, 90.0),
        ],
        RailRow {
            id: 9,
            vertical: false,
            start: Point::new(0.0, 60.0),
            length: 300.0,
            across: (40.0, 90.0),
        },
    )
}

#[test]
fn wires_between_devices_on_a_rail_run_along_the_rail() {
    let (bodies, rail) = row();
    let net = Network::new(&[])
        .with_bodies(bodies.clone())
        .with_rails(&[rail]);
    // Top terminals of the two devices.
    let j = job(
        anchor(50.0, 40.0, Facing::Up),
        anchor(230.0, 40.0, Facing::Up),
    );
    let p = plan(&net, &[j], &Rules::default());
    let r = &p.routes[0];
    assert_eq!(r.kind, Kind::Ducted, "{:?}", r.points);
    assert_eq!(r.rails, vec![9]);
    assert!(r.ducts.is_empty());
    for b in &bodies {
        assert!(!crosses(&r.points, b), "{:?}", r.points);
    }
    // The rail has no cross-section: nothing to fill, nothing unsized.
    assert!(p.fill.is_empty());
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    // Up 10, along 180, down 10 and the two service loops.
    assert_eq!(r.length_mm, 10.0 + 180.0 + 10.0 + 100.0);
}

#[test]
fn a_terminal_on_the_bottom_edge_uses_the_channel_below() {
    let (bodies, rail) = row();
    let net = Network::new(&[]).with_bodies(bodies).with_rails(&[rail]);
    let j = job(
        anchor(50.0, 90.0, Facing::Down),
        anchor(230.0, 90.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.rails, vec![9]);
    assert!(r.points.iter().any(|p| (p.y - 100.0).abs() < 1e-6));
}

#[test]
fn a_rail_channel_is_used_when_it_is_shorter_than_the_duct() {
    let (bodies, rail) = row();
    // The duct runs well above the row, so the channel just over the devices
    // is the shorter way between two devices on the rail.
    let net = Network::new(&[duct(7, (0.0, 0.0), (300.0, 0.0))])
        .with_bodies(bodies)
        .with_rails(&[rail]);
    let j = job(
        anchor(50.0, 40.0, Facing::Up),
        anchor(230.0, 40.0, Facing::Up),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    assert_eq!(r.rails, vec![9], "{r:?}");
    assert!(r.ducts.is_empty(), "{r:?}");
}

#[test]
fn at_equal_length_the_duct_wins_over_the_rail_channel() {
    let (bodies, rail) = row();
    // A duct on the very line of the channel (y 30): the same length either
    // way, so the 10% a rail channel costs extra decides for the duct.
    let net = Network::new(&[duct(7, (0.0, 30.0), (300.0, 30.0))])
        .with_bodies(bodies)
        .with_rails(&[rail]);
    let j = job(
        anchor(50.0, 40.0, Facing::Up),
        anchor(230.0, 40.0, Facing::Up),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    assert_eq!(r.ducts, vec![7], "{r:?}");
    assert!(r.rails.is_empty(), "{r:?}");
}

#[test]
fn past_the_last_slot_a_wire_enters_at_the_last_slot() {
    // Slots at 15, 45 and 75; the duct is 100 long, so 95 is nearest to the
    // end of the duct but the end is not a slot.
    let net = Network::new(&[duct(7, (0.0, 100.0), (100.0, 100.0))]).with_openings(&[(
        7,
        Openings::Pitch {
            pitch: 30.0,
            first: 15.0,
        },
    )]);
    let j = job(
        anchor(95.0, 40.0, Facing::Down),
        anchor(45.0, 40.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    let on_duct: Vec<f64> = r
        .points
        .iter()
        .filter(|p| (p.y - 100.0).abs() < 1e-6)
        .map(|p| p.x)
        .collect();
    assert!(on_duct.contains(&75.0), "{:?}", r.points);
    assert!(
        on_duct.iter().all(|x| [15.0, 45.0, 75.0].contains(x)),
        "{on_duct:?}"
    );
}

/// Two rails with a row each, the lower row `gap` mm under the upper one.
fn two_rows(gap: f64) -> (Network, Vec<Body>) {
    let bodies = vec![
        body(1, 20.0, 40.0, 80.0, 90.0),
        body(2, 200.0, 40.0, 260.0, 90.0),
        body(3, 20.0, 90.0 + gap, 80.0, 140.0 + gap),
    ];
    let rail = |id, y, across| RailRow {
        id,
        vertical: false,
        start: Point::new(0.0, y),
        length: 300.0,
        across,
    };
    let net = Network::new(&[]).with_bodies(bodies.clone()).with_rails(&[
        rail(9, 60.0, (40.0, 90.0)),
        rail(10, 115.0 + gap, (90.0 + gap, 140.0 + gap)),
    ]);
    (net, bodies)
}

#[test]
fn no_channel_lies_against_a_device_of_a_neighbouring_row() {
    // Rows 10 mm apart: the channel under the upper row would touch the
    // lower row's devices, so the upper row has none on that side.
    let (net, _) = two_rows(10.0);
    let j = job(
        anchor(50.0, 90.0, Facing::Down),
        anchor(230.0, 90.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert!(!r.rails.contains(&9), "{r:?}");
    // 40 mm apart there is room: it runs along the channel between them.
    let (net, _) = two_rows(40.0);
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted, "{r:?}");
    assert_eq!(r.rails, vec![9]);
}

#[test]
fn a_rail_is_not_a_duct_to_the_counts() {
    let (bodies, rail) = row();
    let net = Network::new(&[duct(7, (0.0, 10.0), (300.0, 10.0))])
        .with_bodies(bodies)
        .with_rails(&[rail]);
    assert_eq!(net.duct_count(), 1);
}

#[test]
fn a_wire_leaves_its_terminal_across_the_edge_not_along_it() {
    // The terminal is on the bottom edge and the duct runs level with that edge, off to the side:
    // the wire first goes straight out of the bottom, then along.
    let own = body(1, 50.0, 20.0, 150.0, 80.0);
    let net = Network::new(&[duct(7, (0.0, 100.0), (400.0, 100.0))]).with_bodies(vec![own]);
    let j = job(
        anchor(180.0, 100.0, Facing::Down),
        anchor(300.0, 100.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert!(!r.blocked, "{:?}", r.points);
    let (a, b) = (r.points[0], r.points[1]);
    assert!(
        (a.x - b.x).abs() < 1e-6 && b.y > a.y + 1.0,
        "first leg must go down, out of the edge: {:?}",
        r.points
    );
}

/// A wide device under a row of three, a duct above that: every usual stub from the wide device
/// crosses the row, but there is a way up between two of them.
#[test]
fn a_wire_the_usual_stubs_cannot_draw_goes_round_the_bodies() {
    let b = vec![
        body(1, 140.0, 490.0, 270.0, 540.0),
        body(2, 60.0, 490.0, 130.0, 540.0),
        body(3, 60.0, 270.0, 130.0, 360.0),
        body(4, 140.0, 270.0, 210.0, 360.0),
        body(5, 220.0, 270.0, 290.0, 360.0),
    ];
    let j = job(
        anchor(190.0, 515.0, Facing::Up),
        anchor(400.0, 280.0, Facing::Up),
    );
    let net = Network::new(&[duct(7, (0.0, 250.0), (600.0, 250.0))]).with_bodies(b.clone());
    let usual = net
        .clone()
        .with_way_round(false)
        .route(&j, &Rules::default());
    assert!(usual.blocked, "{:?}", usual.points);
    let round = net.route(&j, &Rules::default());
    assert!(!round.blocked, "{:?}", round.points);
    assert!(
        b[1..].iter().all(|d| !crosses(&round.points, d)),
        "{:?}",
        round.points
    );
}

/// A neighbour flush against the terminal shuts it in: it is named, the wire's own device is not.
#[test]
fn the_device_pressed_against_a_terminal_is_named() {
    let b = [
        body(1, 80.0, 80.0, 120.0, 120.0),
        body(2, 0.0, 0.0, 200.0, 80.0),
        body(3, 0.0, 120.0, 200.0, 200.0),
        body(4, 0.0, 80.0, 80.0, 120.0),
        body(5, 120.0, 80.0, 200.0, 120.0),
    ];
    let net = Network::new(&[duct(7, (0.0, 300.0), (600.0, 300.0))]).with_bodies(b.to_vec());
    let j = job(
        anchor(100.0, 80.0, Facing::Up),
        anchor(500.0, 280.0, Facing::Down),
    );
    let p = plan(&net, &[j], &Rules::default());
    let devices = p.problems.iter().find_map(|x| match x {
        Problem::StubThroughDevice { devices, .. } => Some(devices.clone()),
        _ => None,
    });
    let devices = devices.expect("the wire is shut in");
    assert!(devices.contains(&2) && !devices.contains(&1), "{devices:?}");
}

#[test]
fn a_wire_from_beyond_a_duct_end_goes_in_through_the_end() {
    let net = Network::new(&[duct(7, (0.0, 100.0), (200.0, 100.0))])
        .with_bodies(vec![body(1, 236.0, 20.0, 280.0, 60.0)]);
    let j = job(
        anchor(236.0, 40.0, Facing::Left),
        anchor(50.0, 40.0, Facing::Down),
    );
    let r = net.route(&j, &Rules::default());
    assert_eq!(r.kind, Kind::Ducted);
    // It turns down before the end and runs in along the centre line, not at the duct's corner.
    let turn = &r.points[1];
    assert!(turn.x > 200.0 && turn.x < 236.0, "{:?}", r.points);
    assert!((r.points[2].x - turn.x).abs() < 1e-9 && (r.points[2].y - 100.0).abs() < 1e-9);
}
