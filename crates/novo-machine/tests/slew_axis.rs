//! A slewing axis (jib crane) is run by the travel engine through its exact equivalent at the
//! pitch circle of the slew ring. Expected values are worked out on paper in the comments.

use std::collections::BTreeMap;

use novo_machine::cosim::StepConfig;
use novo_machine::port::FakeCircuit;
use novo_machine::travel_loop::TravelLoop;
use novo_machine::travel_spec::{
    is_axis, slew_overlay, slew_ring_radius_m, travel_from_properties,
};

const DT: f64 = 0.005;

/// A 3 kW slew drive: inertia 51 400 kg m^2 about the axis (jib 600 kg with its centre at 3 m
/// = 5 400, hoist and trolley 400 kg at 5 m = 10 000, load 1 000 kg at 6 m = 36 000), slew ring
/// pitch radius R = 0.9 m, pinion pitch radius 0.09 m, gear 120, bearing friction 150 N m.
fn props() -> BTreeMap<String, String> {
    [
        ("slew_inertia_kgm2", "51400"),
        ("slew_ring_radius_m", "0.9"),
        ("slew_friction_nm", "150"),
        ("trav_gear_ratio", "120"),
        ("trav_wheel_radius_m", "0.09"),
        ("trav_motor_kw", "3"),
        ("trav_motor_a", "6.5"),
        ("trav_motor_rpm", "1440"),
        ("trav_step1_hz", "10"),
        ("trav_step2_hz", "50"),
        ("trav_accel_s", "6"),
        ("trav_decel_s", "6"),
        ("trav_driven_share", "1"),
        ("trav_in_fwd", "=K-FWD"),
        ("trav_in_rev", "=K-REV"),
        ("trav_in_high", "=K-HI"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

#[test]
fn the_slewing_rows_turn_into_the_equivalent_travel_rows() {
    let mut p = props();
    p.insert("slew_limit_cw_deg".into(), "258".into());
    p.insert("trav_limit_fwd".into(), "=S21".into());
    let get = |k: &str| p.get(k).cloned();
    assert!(is_axis(&|k| p.contains_key(k)));
    assert_eq!(slew_ring_radius_m(&get), Some(0.9));
    let o = slew_overlay(&get).unwrap().unwrap();
    let num = |k: &str| o[k].parse::<f64>().unwrap();
    // m = J / R^2 = 51400 / 0.81
    assert!((num("trav_mass_kg") - 51400.0 / 0.81).abs() < 1e-6);
    // The rolling force m g c is the friction torque over R: 150 / 0.9 N.
    let force = num("trav_mass_kg") * 9.80665 * num("trav_rolling");
    assert!((force - 150.0 / 0.9).abs() < 1e-6, "{force}");
    // 258 degrees at R = 0.9 m: 258 pi / 180 * 0.9 = 4.0527 m.
    assert!((num("trav_limit_fwd_m") - 258.0_f64.to_radians() * 0.9).abs() < 1e-9);
    assert!(!o.contains_key("trav_limit_rev_m"));
    // The limit switch of the drawing is written at that arc: 4052.7 mm.
    let (m, _) = travel_from_properties("=M21", &get).unwrap().unwrap();
    let at = m.binding.limits[0].binding.actuate_at_mm;
    assert!((at - 258.0_f64.to_radians() * 900.0).abs() < 1e-6, "{at}");
}

#[test]
fn the_load_on_the_motor_shaft_is_the_inertia_seen_through_the_gear_and_the_ring() {
    let p = props();
    let (m, _) = travel_from_properties("=M21", &|k| p.get(k).cloned())
        .unwrap()
        .unwrap();
    // The motor turns 120 times for one turn of the pinion, the pinion (r = 0.09 m) drives the ring
    // (R = 0.9 m): ring angle / motor angle = 0.09 / (120 * 0.9) = 1 / 1200. Inertia on the motor
    // shaft = rotor (0.005 default) + 51400 / 1200^2.
    let expect = 0.005 + 51400.0 / 1200.0_f64.powi(2);
    assert!(
        (m.load.inertia_kg_m2() - expect).abs() < 1e-9,
        "{} vs {expect}",
        m.load.inertia_kg_m2()
    );
    // Friction torque on the motor shaft: 150 N m / 1200 / efficiency 0.9.
    let t = 150.0 / 1200.0 / 0.9;
    assert!(
        (m.load.rolling_torque_nm() - t).abs() < 1e-9,
        "{}",
        m.load.rolling_torque_nm()
    );
}

#[test]
fn the_ring_turns_at_the_synchronous_speed_over_the_ratio_and_stops_on_release() {
    let p = props();
    let (module, _) = travel_from_properties("=M21", &|k| p.get(k).cloned())
        .unwrap()
        .unwrap();
    let mut lp = TravelLoop::new(StepConfig { dt_s: DT }).unwrap();
    lp.modules.push(module);
    let mut c = FakeCircuit::new();
    c.energised.insert("=K-FWD".to_owned());
    c.energised.insert("=K-HI".to_owned());
    let run = |lp: &mut TravelLoop, c: &mut FakeCircuit, s: f64| {
        for _ in 0..(s / DT).round() as usize {
            lp.step(c);
        }
    };
    // 50 Hz, 4 poles: 1500 rpm = 157.08 rad/s synchronous; at this light load the slip is well under
    // one percent. Ring speed = motor speed / 1200 = 0.1309 rad/s = 7.5 degrees per second.
    run(&mut lp, &mut c, 30.0);
    let a0 = lp.modules[0].position_m() / 0.9;
    run(&mut lp, &mut c, 2.0);
    let a1 = lp.modules[0].position_m() / 0.9;
    let omega = (a1 - a0) / 2.0;
    let sync = 2.0 * std::f64::consts::PI * 25.0 / 1200.0;
    assert!(
        omega < sync * 1.001 && omega > sync * 0.98,
        "{omega} vs {sync}"
    );
    // Let go: the drive ramps down in 6 s, the ring stops and the angle stays.
    c.energised.remove("=K-FWD");
    c.energised.remove("=K-HI");
    run(&mut lp, &mut c, 20.0);
    let stopped = lp.modules[0].position_m();
    run(&mut lp, &mut c, 5.0);
    assert!((lp.modules[0].position_m() - stopped).abs() < 1e-3);
}
