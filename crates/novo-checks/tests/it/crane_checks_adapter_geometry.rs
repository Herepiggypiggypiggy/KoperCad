//! Facts read from the drawn geometry: facing points and blockers (B02), stacked terminals (B03),
//! crossings (B10).

use novo_checks::crane::adapter::from_project;
use novo_checks::crane::{Dir, Finding, Settings, run};
use novo_core::*;

fn tag(t: &str) -> DeviceTag {
    DeviceTag::parse(t).unwrap()
}

fn at(x: f64, y: f64) -> Placement {
    Placement::at(Point::new(x, y))
}

fn only<'a>(f: &'a [Finding], id: &str) -> Vec<&'a Finding> {
    f.iter().filter(|x| x.check == id).collect()
}

fn build(f: impl FnOnce(&mut Tx<'_>, PageId)) -> Project {
    let mut p = Project::default();
    p.transact("build", |tx| {
        let page = tx.add_page("1")?;
        f(tx, page);
        Ok(())
    })
    .unwrap();
    p
}

fn plug(tx: &mut Tx<'_>, page: PageId, t: &str, x: f64, y: f64, d: Direction) -> SymbolId {
    let dev = tx
        .add_device_of_kind(tag(t), "", DeviceKind::Connector)
        .unwrap();
    tx.place_symbol(
        page,
        "iec/connectors/plug",
        at(x, y),
        vec![Pin::new("1", 0.0, 0.0).with_direction(d)],
        SymbolRole::Device {
            device: dev,
            main: true,
        },
    )
    .unwrap()
}

fn run_b(p: &Project) -> Vec<Finding> {
    run(&from_project(p), &Settings::default())
}

#[test]
fn facing_points_with_nothing_between_are_reported_unless_wired() {
    let p = build(|tx, page| {
        plug(tx, page, "-X1", 10.0, 10.0, Direction::Right);
        plug(tx, page, "-X2", 80.0, 10.0, Direction::Left);
    });
    let m = from_project(&p);
    assert_eq!(m.facing_points.len(), 2);
    assert_eq!(m.facing_points[0].dir, Dir::Right);
    assert_eq!(m.facing_points[0].at, (1000, 1000));
    assert_eq!(only(&run_b(&p), "B02").len(), 1);

    let wired = build(|tx, page| {
        let a = plug(tx, page, "-X1", 10.0, 10.0, Direction::Right);
        let b = plug(tx, page, "-X2", 80.0, 10.0, Direction::Left);
        tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))
            .unwrap();
    });
    assert!(from_project(&wired).facing_points.iter().all(|f| f.wired));
    assert!(only(&run_b(&wired), "B02").is_empty());
}

#[test]
fn a_symbol_body_between_blocks_the_connection() {
    let p = build(|tx, page| {
        plug(tx, page, "-X1", 10.0, 10.0, Direction::Right);
        plug(tx, page, "-X2", 80.0, 10.0, Direction::Left);
        let d = tx
            .add_device_of_kind(tag("-K1"), "", DeviceKind::Connector)
            .unwrap();
        tx.place_symbol(
            page,
            "iec/contacts/no",
            at(40.0, 4.0),
            vec![Pin::new("13", 0.0, 0.0), Pin::new("14", 0.0, 12.0)],
            SymbolRole::Device {
                device: d,
                main: false,
            },
        )
        .unwrap();
    });
    let m = from_project(&p);
    assert_eq!(m.blockers.len(), 1);
    assert!(only(&run_b(&p), "B02").is_empty());
}

#[test]
fn points_on_different_axes_or_pages_do_not_face() {
    let p = build(|tx, page| {
        plug(tx, page, "-X1", 10.0, 10.0, Direction::Right);
        plug(tx, page, "-X2", 80.0, 30.0, Direction::Left);
    });
    assert!(only(&run_b(&p), "B02").is_empty());
}

fn strip(tx: &mut Tx<'_>, level2: bool) -> (TerminalId, TerminalId) {
    let x = tx
        .add_device_of_kind(tag("-X1"), "", DeviceKind::TerminalStrip)
        .unwrap();
    let a = tx.add_terminal(x, "1").unwrap();
    let b = tx.add_terminal(x, "2").unwrap();
    if level2 {
        tx.update::<Terminal>(b, |t| t.level = 2).unwrap();
    }
    (a, b)
}

fn term(tx: &mut Tx<'_>, page: PageId, t: TerminalId, y: f64, d: Direction) -> SymbolId {
    // Pin 0 is the field side facing the other level, pin 1 the outer side.
    let outer = if d == Direction::Down { -4.0 } else { 4.0 };
    let opp = if d == Direction::Down {
        Direction::Up
    } else {
        Direction::Down
    };
    tx.place_symbol(
        page,
        "iec/terminals/terminal",
        at(20.0, y),
        vec![
            Pin::new("1", 0.0, 0.0).with_direction(d),
            Pin::new("2", 0.0, outer).with_direction(opp),
        ],
        SymbolRole::Terminal { terminals: vec![t] },
    )
    .unwrap()
}

#[test]
fn stacked_terminals_facing_each_other_connect_their_field_sides() {
    // Same strip, same position, levels 1 and 2, field sides facing with nothing between;
    // a cable core on one of them is also drawn.
    let p = build(|tx, page| {
        let (a, b) = strip(tx, true);
        let s1 = term(tx, page, a, 10.0, Direction::Down);
        let s2 = term(tx, page, b, 40.0, Direction::Up);
        let far = plug(tx, page, "-X9", 60.0, 10.0, Direction::Left);
        let w = tx
            .connect(Endpoint::pin(far, 0), Endpoint::pin(s1, 1))
            .unwrap();
        let c = tx.add_cable(tag("-W1"), vec![CableCore::new("1")]).unwrap();
        tx.assign_core(c, 0, Some(w)).unwrap();
        let _ = s2;
    });
    let m = from_project(&p);
    assert_eq!(m.stacked_terminals.len(), 1);
    let s = &m.stacked_terminals[0];
    assert!(s.nothing_between && s.field_device_cores_drawn);
    assert_eq!((s.upper.as_str(), s.lower.as_str()), ("1", "2"));
    assert_eq!(only(&run_b(&p), "B03").len(), 1);
}

#[test]
fn stacked_terminals_with_a_wire_or_body_between_do_not_connect() {
    let p = build(|tx, page| {
        let (a, b) = strip(tx, true);
        let s1 = term(tx, page, a, 10.0, Direction::Down);
        let s2 = term(tx, page, b, 40.0, Direction::Up);
        tx.connect(Endpoint::pin(s1, 0), Endpoint::pin(s2, 0))
            .unwrap();
    });
    let m = from_project(&p);
    assert_eq!(m.stacked_terminals.len(), 1);
    assert!(!m.stacked_terminals[0].nothing_between);
    // Two terminals on the same level are not stacked.
    let q = build(|tx, page| {
        let (a, b) = strip(tx, false);
        term(tx, page, a, 10.0, Direction::Down);
        term(tx, page, b, 40.0, Direction::Up);
    });
    assert!(from_project(&q).stacked_terminals.is_empty());
}

#[test]
fn crossings_are_found_strictly_inside_both_wires() {
    let p = build(|tx, page| {
        let a = plug(tx, page, "-X1", 10.0, 20.0, Direction::Right);
        let b = plug(tx, page, "-X2", 60.0, 20.0, Direction::Left);
        let c = plug(tx, page, "-X3", 35.0, 5.0, Direction::Down);
        let d = plug(tx, page, "-X4", 35.0, 40.0, Direction::Up);
        tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))
            .unwrap();
        tx.connect(Endpoint::pin(c, 0), Endpoint::pin(d, 0))
            .unwrap();
    });
    let m = from_project(&p);
    assert_eq!(m.crossings.len(), 1);
    assert!(!m.crossings[0].junction);
    assert_eq!(only(&run_b(&p), "B10").len(), 1);
}

#[test]
fn wires_that_only_touch_at_an_end_or_run_parallel_do_not_cross() {
    let p = build(|tx, page| {
        let a = plug(tx, page, "-X1", 10.0, 20.0, Direction::Right);
        let b = plug(tx, page, "-X2", 60.0, 20.0, Direction::Left);
        let c = plug(tx, page, "-X3", 10.0, 30.0, Direction::Right);
        let d = plug(tx, page, "-X4", 60.0, 30.0, Direction::Left);
        let e = plug(tx, page, "-X5", 60.0, 10.0, Direction::Left);
        tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))
            .unwrap();
        tx.connect(Endpoint::pin(c, 0), Endpoint::pin(d, 0))
            .unwrap();
        // Vertical wire ending on the horizontal one's end point: a shared end, not a crossing.
        tx.connect(Endpoint::pin(e, 0), Endpoint::pin(b, 0))
            .unwrap();
    });
    assert!(from_project(&p).crossings.is_empty());
}

#[test]
fn a_crossing_on_a_junction_is_marked() {
    let p = build(|tx, page| {
        let a = plug(tx, page, "-X1", 10.0, 20.0, Direction::Right);
        let b = plug(tx, page, "-X2", 60.0, 20.0, Direction::Left);
        let c = plug(tx, page, "-X3", 35.0, 5.0, Direction::Down);
        let d = plug(tx, page, "-X4", 35.0, 40.0, Direction::Up);
        tx.connect(Endpoint::pin(a, 0), Endpoint::pin(b, 0))
            .unwrap();
        tx.connect(Endpoint::pin(c, 0), Endpoint::pin(d, 0))
            .unwrap();
        tx.add_junction(page, Point::new(35.0, 20.0)).unwrap();
    });
    let m = from_project(&p);
    assert_eq!(m.crossings.len(), 1);
    assert!(m.crossings[0].junction);
    assert!(only(&run_b(&p), "B10").is_empty());
}
