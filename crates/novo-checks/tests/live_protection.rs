//! The live protection bench on a drawn circuit: currents through the guards, the residual
//! current of an earth leak, and who trips first.
//!
//! Circuit A (400 V, TN-S): supply -> C16 breaker -Q1 -> contactor -K1 -> overload relay -F2
//! (8 A, class 10) -> 4 kW motor -M1.
//! Circuit B (230 V): L1 and N -> 30 mA RCD -Q2 -> lamp -H1 (60 W).

use std::collections::BTreeMap;

use novo_checks::protection::live::{Bench, Cause, Flow, Spread, flows};
use novo_core::{DeviceId, Endpoint, Netlist, Value};
use novo_sim::inject::{Defect, DefectSet};
use novo_sim::network::analyse;
use novo_sim::{Faults, PoleState};
use novo_tests::protection_plant::{ProtectionPlant, protection_plant};

fn closed(p: &ProtectionPlant) -> PoleState {
    let project = p.doc.project();
    let mut poles = novo_sim::rest_state(project);
    poles.set_all(project, p.k1, true);
    poles
}

fn read_flows(p: &ProtectionPlant, faults: &Faults) -> (Bench, BTreeMap<DeviceId, Flow>) {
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
    let p = protection_plant();
    let (bench, _) = read_flows(&p, &Faults::default());
    let tags: Vec<_> = bench.guards.iter().map(|g| g.tag.as_str()).collect();
    assert_eq!(tags, ["-F2", "-Q1", "-Q2"], "{tags:?}");
    for g in &bench.guards {
        assert!(!g.poles.is_empty(), "{} has no poles", g.tag);
    }
    // Line pin first, load pin second on each pole.
    assert!(
        bench
            .guard_by_tag("-Q1")
            .unwrap()
            .poles
            .iter()
            .all(|(_, _, l, o)| l < o)
    );
}

#[test]
fn the_motor_current_reaches_the_breaker_and_the_relay_not_the_rcd() {
    let p = protection_plant();
    let (_, f) = read_flows(&p, &Faults::default());
    let motor_a = {
        let project = p.doc.project();
        let netlist = Netlist::build(project);
        analyse(project, &netlist, &closed(&p))
            .load(p.motor)
            .unwrap()
            .current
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
    let p = protection_plant();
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
    let p = protection_plant();
    // 1 kohm leak at the lamp's live pin in a TN-S installation (0.5 ohm default loop).
    let mut set = DefectSet::new();
    let _ = &mut set;
    let mut faults = Faults::default();
    faults.earth_paths.push((Endpoint::pin(p.lamp, 0), 1000.0));
    let (bench, f) = read_flows(&p, &faults);
    let q2 = f[&p.q2];
    let expect = 230.94 / 1000.5;
    assert!(
        (q2.residual_ac_a - expect).abs() < 0.002,
        "{q2:?} vs {expect}"
    );
    // 231 mA is above 30 mA: it trips, at about 7.7 times IΔn the 40 ms class of time.
    let mut b = bench;
    let mut t = 0.0;
    while b.tripped_tags().is_empty() && t < 2.0 {
        t += b.step(&f, 0.001, Spread::SLOW).used_s;
    }
    assert!(b.tripped_tags().contains("-Q2"), "{t}");
    assert!(t <= 0.0401, "{t}");
    assert_eq!(
        b.guard_by_tag("-Q2")
            .unwrap()
            .tripped
            .as_ref()
            .unwrap()
            .cause,
        Cause::Residual
    );
    // The motor circuit's guards see no residual current: the leak is not behind them.
    assert!(f[&p.q1].residual_ac_a < 1e-12);
}

#[test]
fn a_small_leak_below_the_pickup_never_trips_and_a_large_one_does_in_time() {
    let p = protection_plant();
    let mut faults = Faults::default();
    // 230 V over 50 kohm is 4.6 mA: far below 15 mA.
    faults
        .earth_paths
        .push((Endpoint::pin(p.lamp, 0), 50_000.0));
    let (mut bench, f) = read_flows(&p, &faults);
    for _ in 0..600 {
        bench.step(&f, 1.0, Spread::FAST);
    }
    assert!(bench.tripped_tags().is_empty());
    // 230 V over 10 kohm is 23 mA: between half and full IΔn, trips at the fast edge only.
    let mut faults = Faults::default();
    faults
        .earth_paths
        .push((Endpoint::pin(p.lamp, 0), 10_000.0));
    let (mut slow, f) = read_flows(&p, &faults);
    for _ in 0..600 {
        slow.step(&f, 1.0, Spread::SLOW);
    }
    assert!(
        slow.tripped_tags().is_empty(),
        "23 mA does not trip at the slow edge"
    );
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
    let p = protection_plant();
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
    let mut project_tt = protection_plant();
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
    assert!(
        (f[&project_tt.q1].line_a - (8.0 + leak)).abs() < 0.6,
        "{:?}",
        f[&project_tt.q1]
    );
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
    let p = protection_plant();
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
    let p = protection_plant();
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
