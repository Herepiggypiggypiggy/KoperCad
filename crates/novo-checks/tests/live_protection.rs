//! The live protection bench on a drawn circuit: currents through the guards, the residual
//! current of an earth leak, and who trips first.
//!
//! Circuit A (400 V, TN-S): supply -> C16 breaker -Q1 -> contactor -K1 -> overload relay -F2
//! (8 A, class 10) -> 4 kW motor -M1.
//! Circuit B (230 V): L1 and N -> 30 mA RCD -Q2 -> lamp -H1 (60 W).

use std::collections::BTreeMap;

use novo_checks::protection::live::{Bench, Cause, Flow, Spread, flows};
use novo_core::{
    DeviceId, DeviceTag, Document, Endpoint, Netlist, Pin, Placement, Point, PotentialKind,
    PotentialSet, SymbolId, SymbolRole, Tx, Value,
};
use novo_sim::inject::{Defect, DefectSet};
use novo_sim::network::analyse;
use novo_sim::{Faults, PoleState};

struct Plant {
    doc: Document,
    q1: DeviceId,
    f2: DeviceId,
    q2: DeviceId,
    motor: SymbolId,
    lamp: SymbolId,
    k1: SymbolId,
}

fn put(
    tx: &mut Tx<'_>,
    page: novo_core::PageId,
    key: &str,
    x: f64,
    y: f64,
    pins: &[&str],
    groups: &[[u16; 2]],
    device: Option<DeviceId>,
) -> SymbolId {
    let pins = pins
        .iter()
        .enumerate()
        .map(|(i, n)| Pin::new(*n, i as f64 * 8.0, 0.0))
        .collect();
    let role = match device {
        Some(device) => SymbolRole::Device { device, main: true },
        None => SymbolRole::Unassigned,
    };
    let id = tx
        .place_symbol(page, key, Placement::at(Point::new(x, y)), pins, role)
        .unwrap();
    if !groups.is_empty() {
        tx.update::<novo_core::SymbolInstance>(id, |s| {
            s.pass_through = groups.iter().map(|g| g.to_vec()).collect();
        })
        .unwrap();
    }
    id
}

fn plant() -> Plant {
    let mut doc = Document::default();
    let p = doc
        .transact("Draw", |tx| {
            let page = tx.add_page("1")?;
            let (_, pots) = tx.add_potential_system(
                "400 V",
                PotentialSet::ThreePhase {
                    voltage: 400.0,
                    neutral: true,
                    pe: true,
                    pen: false,
                },
                Some(50.0),
                "",
            )?;
            let dev = |tx: &mut Tx<'_>, tag: &str| tx.add_device(DeviceTag::product(tag), "");
            let q1 = dev(tx, "Q1")?;
            tx.set_property(q1, "rated_current_a", Some(Value::Float(16.0)))?;
            tx.set_property(q1, "trip_curve", Some(Value::Text("C".into())))?;
            let k1d = dev(tx, "K1")?;
            let f2 = dev(tx, "F2")?;
            tx.set_property(f2, "rated_current_a", Some(Value::Float(10.0)))?;
            tx.set_property(f2, "setting_a", Some(Value::Float(8.0)))?;
            tx.set_property(f2, "trip_class", Some(Value::Text("10".into())))?;
            let m1 = dev(tx, "M1")?;
            tx.set_property(m1, "power_kw", Some(Value::Float(4.0)))?;
            let q2 = dev(tx, "Q2")?;
            tx.set_property(q2, "rated_current_a", Some(Value::Float(25.0)))?;
            tx.set_property(q2, "rcd_ma", Some(Value::Float(30.0)))?;
            let h1 = dev(tx, "H1")?;
            tx.set_property(h1, "power_w", Some(Value::Float(60.0)))?;
            let three = [[0, 1], [2, 3], [4, 5]];
            let six = ["1", "2", "3", "4", "5", "6"];
            let q1s = put(tx, page, "iec/protection/mcb_3p", 0.0, 0.0, &six, &three, Some(q1));
            let k1 = put(tx, page, "iec/contacts/contactor_3p", 0.0, 20.0, &six, &three, Some(k1d));
            let f2s = put(tx, page, "iec/protection/overload_relay", 0.0, 40.0, &six, &three, Some(f2));
            let motor = put(
                tx,
                page,
                "iec/motors/motor_3ph",
                0.0,
                60.0,
                &["U1", "V1", "W1", "PE"],
                &[],
                Some(m1),
            );
            for i in 0..3u16 {
                let feed = put(tx, page, "t/feed", -20.0 - f64::from(i) * 8.0, -20.0, &["1"], &[], None);
                tx.update::<novo_core::SymbolInstance>(feed, |s| {
                    s.role = SymbolRole::PotentialFeed {
                        potential: pots[i as usize],
                    };
                })?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(q1s, 2 * i))?;
                tx.connect(Endpoint::pin(q1s, 2 * i + 1), Endpoint::pin(k1, 2 * i))?;
                tx.connect(Endpoint::pin(k1, 2 * i + 1), Endpoint::pin(f2s, 2 * i))?;
                tx.connect(Endpoint::pin(f2s, 2 * i + 1), Endpoint::pin(motor, i))?;
            }
            // Circuit B: L1 and N through the RCD to a lamp.
            let rcd = put(
                tx,
                page,
                "iec/protection/rcd_2p",
                100.0,
                0.0,
                &["1", "2", "3", "4"],
                &[[0, 1], [2, 3]],
                Some(q2),
            );
            let lamp = put(tx, page, "iec/signalling/lamp", 100.0, 40.0, &["1", "2"], &[], Some(h1));
            let n = pots
                .iter()
                .copied()
                .find(|id| {
                    tx.project().potential(*id).is_some_and(|p| p.kind == PotentialKind::Neutral)
                })
                .unwrap();
            for (slot, potential) in [(0u16, pots[0]), (2, n)] {
                let feed = put(tx, page, "t/feed", 80.0 + f64::from(slot) * 4.0, -20.0, &["1"], &[], None);
                tx.update::<novo_core::SymbolInstance>(feed, |s| {
                    s.role = SymbolRole::PotentialFeed { potential };
                })?;
                tx.connect(Endpoint::pin(feed, 0), Endpoint::pin(rcd, slot))?;
                tx.connect(Endpoint::pin(rcd, slot + 1), Endpoint::pin(lamp, slot / 2))?;
            }
            Ok((q1, f2, q2, motor, lamp, k1))
        })
        .unwrap()
        .0;
    Plant {
        doc,
        q1: p.0,
        f2: p.1,
        q2: p.2,
        motor: p.3,
        lamp: p.4,
        k1: p.5,
    }
}

fn closed(p: &Plant) -> PoleState {
    let project = p.doc.project();
    let mut poles = novo_sim::rest_state(project);
    poles.set_all(project, p.k1, true);
    poles
}

fn read_flows(p: &Plant, faults: &Faults) -> (Bench, BTreeMap<DeviceId, Flow>) {
    let project = p.doc.project();
    let netlist = Netlist::build(project);
    let poles = closed(p);
    let analysis = analyse(project, &netlist, &poles);
    let solution = novo_sim::solve(project, &netlist, &poles);
    let bench = Bench::read(project, &netlist);
    let f = flows(
        project,
        &netlist,
        &solution,
        &poles,
        &analysis,
        &faults.earth_paths,
        &faults.load_factor,
        &bench,
    );
    (bench, f)
}

#[test]
fn the_bench_finds_every_protective_device_and_its_poles() {
    let p = plant();
    let (bench, _) = read_flows(&p, &Faults::default());
    let tags: Vec<_> = bench.guards.iter().map(|g| g.tag.as_str()).collect();
    assert_eq!(tags, ["-F2", "-Q1", "-Q2"], "{tags:?}");
    for g in &bench.guards {
        assert!(!g.poles.is_empty(), "{} has no poles", g.tag);
    }
    // Line pin first, load pin second on each pole.
    assert!(bench.guard_by_tag("-Q1").unwrap().poles.iter().all(|(_, _, l, o)| l < o));
}

#[test]
fn the_motor_current_reaches_the_breaker_and_the_relay_not_the_rcd() {
    let p = plant();
    let (_, f) = read_flows(&p, &Faults::default());
    let motor_a = {
        let project = p.doc.project();
        let netlist = Netlist::build(project);
        analyse(project, &netlist, &closed(&p)).load(p.motor).unwrap().current
    };
    assert!((7.0..9.5).contains(&motor_a), "4 kW motor: {motor_a}");
    let q1 = f[&p.q1];
    let f2 = f[&p.f2];
    assert!((q1.line_a - motor_a).abs() < 1e-6, "{q1:?}");
    assert!((f2.line_a - motor_a).abs() < 1e-6, "{f2:?}");
    // The lamp on circuit B draws 60 W / 230 V on the RCD, and nothing leaks.
    let q2 = f[&p.q2];
    assert!((q2.line_a - 60.0 / 230.0).abs() < 0.03, "{q2:?}");
    assert!(q2.residual_ac_a < 1e-9 && q2.line_live);
}

#[test]
fn an_overloaded_motor_trips_the_relay_and_not_the_breaker() {
    let p = plant();
    let mut faults = Faults::default();
    faults.load_factor.insert(p.motor, 1.4);
    let (mut bench, f) = read_flows(&p, &faults);
    // 8.1 A x 1.4 is about 11.5 A: 1.4 times the relay setting, below the C16's 1.13 In.
    let mut t = 0.0;
    while t < 3600.0 && bench.tripped_tags().is_empty() {
        t += bench.step(&f, 1.0, Spread::TYPICAL).used_s;
    }
    let tripped = bench.tripped_tags();
    assert_eq!(tripped.len(), 1, "{tripped:?} after {t} s");
    assert!(tripped.contains("-F2"), "{tripped:?}");
    assert!((60.0..900.0).contains(&t), "{t}");
    let trip = bench.guard_by_tag("-F2").unwrap().tripped.clone().unwrap();
    assert_eq!(trip.cause, Cause::Overload);
}

#[test]
fn an_earth_leak_behind_the_rcd_gives_a_residual_current_from_voltage_over_resistance() {
    let p = plant();
    // 1 kohm leak at the lamp's live pin in a TN-S installation (0.5 ohm default loop).
    let mut set = DefectSet::new();
    let _ = &mut set;
    let mut faults = Faults::default();
    faults.earth_paths.push((Endpoint::pin(p.lamp, 0), 1000.0));
    let (bench, f) = read_flows(&p, &faults);
    let q2 = f[&p.q2];
    let expect = 230.94 / 1000.5;
    assert!((q2.residual_ac_a - expect).abs() < 0.002, "{q2:?} vs {expect}");
    // 231 mA is above 30 mA: it trips, at about 7.7 times IΔn the 40 ms class of time.
    let mut b = bench;
    let mut t = 0.0;
    while b.tripped_tags().is_empty() && t < 2.0 {
        t += b.step(&f, 0.001, Spread::SLOW).used_s;
    }
    assert!(b.tripped_tags().contains("-Q2"), "{t}");
    assert!(t <= 0.0401, "{t}");
    assert_eq!(b.guard_by_tag("-Q2").unwrap().tripped.as_ref().unwrap().cause, Cause::Residual);
    // The motor circuit's guards see no residual current: the leak is not behind them.
    assert!(f[&p.q1].residual_ac_a < 1e-12);
}

#[test]
fn a_small_leak_below_the_pickup_never_trips_and_a_large_one_does_in_time() {
    let p = plant();
    let mut faults = Faults::default();
    // 230 V over 50 kohm is 4.6 mA: far below 15 mA.
    faults.earth_paths.push((Endpoint::pin(p.lamp, 0), 50_000.0));
    let (mut bench, f) = read_flows(&p, &faults);
    for _ in 0..600 {
        bench.step(&f, 1.0, Spread::FAST);
    }
    assert!(bench.tripped_tags().is_empty());
    // 230 V over 10 kohm is 23 mA: between half and full IΔn, trips at the fast edge only.
    let mut faults = Faults::default();
    faults.earth_paths.push((Endpoint::pin(p.lamp, 0), 10_000.0));
    let (mut slow, f) = read_flows(&p, &faults);
    for _ in 0..600 {
        slow.step(&f, 1.0, Spread::SLOW);
    }
    assert!(slow.tripped_tags().is_empty(), "23 mA does not trip at the slow edge");
    let (mut fast, f) = read_flows(&p, &faults);
    for _ in 0..30 {
        fast.step(&f, 0.1, Spread::FAST);
    }
    assert!(fast.tripped_tags().contains("-Q2"));
}

#[test]
fn the_earth_loop_decides_who_sees_a_hard_earth_fault() {
    // A bolted earth fault at the motor in TN-S (0.5 ohm): 231 V / 0.5 ohm = 462 A through the
    // C16, 29 times its rating, magnetic trip.
    let p = plant();
    let mut faults = Faults::default();
    faults.earth_paths.push((Endpoint::pin(p.motor, 0), 0.0));
    let (mut b, f) = read_flows(&p, &faults);
    assert!(f[&p.q1].line_a > 400.0, "{:?}", f[&p.q1]);
    let mut t = 0.0;
    while b.tripped_tags().is_empty() && t < 1.0 {
        t += b.step(&f, 0.0005, Spread::SLOW).used_s;
    }
    let q1 = b.guard_by_tag("-Q1").unwrap();
    assert_eq!(q1.tripped.as_ref().unwrap().cause, Cause::Magnetic);
    assert!(t <= 0.02, "{t}");

    // In a TT installation (40 ohm) the same fault is 5.8 A: the C16 holds, the relay holds.
    let mut project_tt = plant();
    project_tt
        .doc
        .transact("TT", |tx| {
            tx.set_info(|i| {
                i.properties
                    .insert("plant.earthing".into(), Value::Text("TT".into()));
            })
        })
        .unwrap();
    let (mut b, f) = read_flows(&project_tt, &faults);
    // The motor still draws its 8 A; the leak adds 5.8 A to it.
    let leak = 230.94 / 40.0;
    assert!((f[&project_tt.q1].line_a - (8.0 + leak)).abs() < 0.6, "{:?}", f[&project_tt.q1]);
    for _ in 0..3600 {
        b.step(&f, 1.0, Spread::TYPICAL);
    }
    // The breaker never sees a fault; the overload relay behind the fault point opens once the
    // extra current has heated it.
    assert!(b.guard_by_tag("-Q1").unwrap().tripped.is_none());
    assert!(b.guard_by_tag("-F2").unwrap().tripped.is_some());
}

#[test]
fn defects_build_the_same_paths() {
    let p = plant();
    let mut set = DefectSet::new();
    set.inject(Defect::EarthLeak {
        at: "-H1:1".into(),
        ohms: 1000,
    });
    set.inject(Defect::Overload {
        device: "-M1".into(),
        percent: 140,
    });
    let prepared = set.prepare(p.doc.project());
    assert!(prepared.problems.is_empty(), "{:?}", prepared.problems);
    let faults = prepared.faults();
    assert_eq!(faults.earth_paths.len(), 1);
    assert!((faults.earth_paths[0].1 - 1000.0).abs() < 1e-9);
    assert!((faults.load_factor[&p.motor] - 1.4).abs() < 1e-12);
    // An EarthLeak does not short the net: the lamp still has its potential.
    assert!(faults.defects.leaks.is_empty());
}

#[test]
fn an_rcd_trip_opens_the_circuit_and_the_reset_trips_again_while_the_leak_stays() {
    let p = plant();
    let mut faults = Faults::default();
    faults.earth_paths.push((Endpoint::pin(p.lamp, 0), 1000.0));
    let (mut b, f) = read_flows(&p, &faults);
    for _ in 0..200 {
        b.step(&f, 0.001, Spread::TYPICAL);
    }
    let id = b.guard_by_tag("-Q2").unwrap().id;
    assert!(b.guard(id).unwrap().tripped.is_some());
    // Tripped devices see no flow once the circuit is solved with them open; here we give it
    // none by hand.
    let dead = BTreeMap::from([(id, Flow::default())]);
    b.step(&dead, 1.0, Spread::TYPICAL);
    b.reset(id).unwrap();
    // The leak is still there: trips again within its break time.
    let mut t = 0.0;
    while b.tripped_tags().is_empty() && t < 1.0 {
        t += b.step(&f, 0.001, Spread::TYPICAL).used_s;
    }
    assert!(b.tripped_tags().contains("-Q2"), "{t}");
}
