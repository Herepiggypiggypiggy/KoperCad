//! The prospective short-circuit current per device: supply impedance plus
//! the cable between the devices, against hand calculations
//! (IEC 60909-0, low-voltage simplification).

use novo_checks::assembly::analysis::analyse;
use novo_checks::protection::devices::MakerTables;
use novo_checks::protection::feeder::Origin;
use novo_checks::protection::model::{SUPPLY_SHORT_CIRCUIT_KA, Study};
use novo_checks::protection::selectivity::Settings;
use novo_core::{Device, Document, Value, Wire};
use novo_tests::motor_starter;

const RHO20: f64 = 0.017_241;
const X_PER_M: f64 = 0.000_08;

fn starter(supply_ka: f64, icu_f1: f64) -> (Document, novo_tests::MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("ratings", |tx| {
        tx.update::<Device>(ms.f1, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(25.0));
            d.properties
                .insert("breaking_capacity_ka".into(), Value::Float(icu_f1));
        })?;
        tx.update::<Device>(ms.f2, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(6.3));
            d.properties.insert("setting_a".into(), Value::Float(5.0));
            d.properties
                .insert("trip_class".into(), Value::Text("10".into()));
            d.properties
                .insert("breaking_capacity_ka".into(), Value::Float(6.0));
        })
    })
    .unwrap();
    doc.transact("supply", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert(SUPPLY_SHORT_CIRCUIT_KA.into(), Value::Float(supply_ka));
        })
    })
    .unwrap();
    (doc, ms)
}

fn cable_everywhere(doc: &mut Document, length_m: f64, section_mm2: f64) {
    let ids: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("cable data", |tx| {
        for id in ids {
            tx.update::<Wire>(id, |w| {
                w.cross_section_mm2 = Some(section_mm2);
                w.properties
                    .insert("length_m".into(), Value::Float(length_m));
            })?;
        }
        Ok(())
    })
    .unwrap();
}

/// Hand calculation: source from `ik_ka` at 400 V (c 1.05, R/X 0.1), then
/// `metres` of `mm2` copper at 20 °C in series.
fn hand_ik_ka(ik_ka: f64, metres: f64, mm2: f64) -> f64 {
    let zs = 1.05 * 400.0 / (3f64.sqrt() * ik_ka * 1000.0);
    let xs = zs / (1.0f64 + 0.01).sqrt();
    let rs = 0.1 * xs;
    let r = rs + RHO20 * metres / mm2;
    let x = xs + X_PER_M * metres;
    1.05 * 400.0 / (3f64.sqrt() * r.hypot(x)) / 1000.0
}

#[test]
fn the_current_falls_along_a_long_thin_feeder() {
    let (mut doc, _) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    let p = doc.project();
    let study = Study::read(p, &p.netlist());
    let pts = study.points();
    // Nothing upstream of F1: the supply value.
    assert_eq!(pts[0].origin, Origin::Supply);
    assert!((pts[0].max_ka.unwrap() - 10.0).abs() < 1e-9);
    // F2 sits behind two 25 m hops (F1 to the contactor, contactor to F2).
    let want = hand_ik_ka(10.0, 50.0, 2.5);
    let got = pts[1].max_ka.unwrap();
    assert!(matches!(pts[1].origin, Origin::Calculated { .. }));
    assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    assert!(got < 1.0, "a 50 m 2.5 mm2 run leaves under 1 kA: {got}");
    // The minimum is lower: hot conductors, c 0.95, phase to phase.
    assert!(pts[1].min_ka.unwrap() < got);
}

#[test]
fn a_device_that_fails_at_the_supply_value_passes_at_its_own_place() {
    // F2 is rated 6 kA: it fails at 10 kA, and holds behind the cable.
    let (mut doc, _) = starter(10.0, 100.0);
    let report = |doc: &Document| {
        let p = doc.project();
        let s = Study::read(p, &p.netlist());
        let r = s.report(&MakerTables::default(), &Settings::default());
        r.findings
            .iter()
            .filter(|f| f.rule == novo_checks::protection::coordination::Rule::BreakingCapacity)
            .count()
    };
    let before = report(&doc);
    cable_everywhere(&mut doc, 25.0, 2.5);
    let after = report(&doc);
    assert!(after <= before, "{after} > {before}");
    let a = analyse(doc.project(), None);
    let f2 = a.devices.iter().find(|r| r.tag.ends_with("F2")).unwrap();
    assert!(!f2.ik_at_supply);
    assert_eq!(f2.ik_how, "calculated");
    assert!((f2.ik_ka.unwrap() - hand_ik_ka(10.0, 50.0, 2.5)).abs() < 1e-6);
    assert!(f2.ik_ka.unwrap() < 6.0);
    // The assembly table and the protection report read the same numbers.
    let p = doc.project();
    let s = Study::read(p, &p.netlist());
    assert_eq!(f2.ik_ka, s.points()[1].max_ka);
}

#[test]
fn a_typed_ik_wins_and_the_feeder_below_starts_from_it() {
    let (mut doc, ms) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    doc.transact("typed", |tx| {
        tx.update::<Device>(ms.f2, |d| {
            d.properties.insert("ik_ka".into(), Value::Float(3.3));
        })
    })
    .unwrap();
    let a = analyse(doc.project(), None);
    let f2 = a.devices.iter().find(|r| r.tag.ends_with("F2")).unwrap();
    assert_eq!(f2.ik_ka, Some(3.3));
    assert_eq!(f2.ik_how, "typed");
    assert!(!f2.ik_at_supply);
}

#[test]
fn without_cable_data_the_supply_value_is_kept_and_says_so() {
    let (doc, _) = starter(10.0, 100.0);
    let a = analyse(doc.project(), None);
    for r in &a.devices {
        assert_eq!(r.ik_ka, Some(10.0));
        assert!(r.ik_at_supply, "{}", r.tag);
        assert_eq!(r.ik_how, "supply");
    }
}

#[test]
fn a_stated_minimum_supply_lowers_the_minimum_current() {
    let (mut doc, _) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 5.0, 10.0);
    let p = doc.project();
    let without = Study::read(p, &p.netlist()).points()[1].min_ka.unwrap();
    doc.transact("min", |tx| {
        tx.set_info(|i| {
            i.properties
                .insert("supply.min_short_circuit_ka".into(), Value::Float(4.0));
        })
    })
    .unwrap();
    let p = doc.project();
    let with = Study::read(p, &p.netlist()).points()[1].min_ka.unwrap();
    assert!(with < without, "{with} vs {without}");
}

#[test]
fn a_supply_typed_in_the_window_moves_every_device() {
    let (mut doc, _) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    let p = doc.project();
    let mut s = Study::read(p, &p.netlist());
    s.supply_ka = Some(20.0);
    let got = s.points()[1].max_ka.unwrap();
    assert!((got - hand_ik_ka(20.0, 50.0, 2.5)).abs() < 1e-6);
}

#[test]
fn a_typed_ik_upstream_is_the_start_of_the_feeder_below() {
    let (mut doc, ms) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    doc.transact("typed", |tx| {
        tx.update::<Device>(ms.f1, |d| {
            d.properties.insert("ik_ka".into(), Value::Float(4.0));
        })
    })
    .unwrap();
    let p = doc.project();
    let pts = Study::read(p, &p.netlist()).points();
    assert_eq!(pts[0].max_ka, Some(4.0));
    assert!((pts[1].max_ka.unwrap() - hand_ik_ka(4.0, 50.0, 2.5)).abs() < 1e-6);
}

// ---- earth fault, parallel cores, busbar --------------------------------

fn set_all_wires(doc: &mut Document, key: &str, v: f64) {
    let ids: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("wire prop", |tx| {
        for id in ids {
            tx.update::<Wire>(id, |w| {
                w.properties.insert(key.into(), Value::Float(v));
            })?;
        }
        Ok(())
    })
    .unwrap();
}

/// Source impedance from a stated Ik at 400 V: c 1.05,
/// R/X 0.1.
fn zs_min(ik_ka: f64) -> (f64, f64) {
    // No minimum supply stated: the source impedance is the maximum case one.
    let z = 1.05 * 400.0 / (3f64.sqrt() * ik_ka * 1000.0);
    let x = z / 1.01f64.sqrt();
    (0.1 * x, x)
}

fn rho70() -> f64 {
    RHO20 * (1.0 + 0.003_93 * 50.0)
}

#[test]
fn the_earth_fault_current_at_the_device_matches_the_hand_loop() {
    let (mut doc, _) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    let p = doc.project();
    let pt = &Study::read(p, &p.netlist()).points()[1];
    // 3 (Zs + 2 Zc): positive, negative and zero sequence, PE as thick as
    // the phase conductor (no PE core stated).
    let (rs, xs) = zs_min(10.0);
    let (rc, xc) = (rho70() * 50.0 / 2.5, X_PER_M * 50.0);
    let sum = (rs + 2.0 * rc).hypot(xs + 2.0 * xc);
    let want = 3f64.sqrt() * 0.95 * 400.0 / (3.0 * sum) / 1000.0;
    let got = pt.earth_min_ka.unwrap();
    assert!((got - want).abs() < 1e-6, "{got} vs {want}");
    // The loop (positive plus protective) is Zs + 2 Zc.
    assert!((pt.loop_ohm.unwrap() - sum).abs() < 1e-9);
    assert!(got < pt.min_ka.unwrap());
}

#[test]
fn parallel_cores_halve_the_phase_impedance_not_the_protective_one() {
    let (mut doc, _) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    set_all_wires(&mut doc, "parallel", 2.0);
    let p = doc.project();
    let pt = &Study::read(p, &p.netlist()).points()[1];
    // Two cables side by side act like half the length.
    assert!((pt.max_ka.unwrap() - hand_ik_ka(10.0, 25.0, 2.5)).abs() < 1e-6);
    let (rs, xs) = zs_min(10.0);
    let (rc, xc) = (rho70() * 50.0 / 2.5, X_PER_M * 50.0);
    // Phase halves, PE (one conductor) stays: 3Zs + 1.5Zc + 3Zc.
    let sum = (3.0 * rs + 4.5 * rc).hypot(3.0 * xs + 4.5 * xc);
    let want = 3f64.sqrt() * 0.95 * 400.0 / sum / 1000.0;
    assert!((pt.earth_min_ka.unwrap() - want).abs() < 1e-6);
}

#[test]
fn a_busbar_impedance_in_front_of_a_device_adds_in_series() {
    let (mut doc, ms) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    doc.transact("busbar", |tx| {
        tx.update::<Device>(ms.f2, |d| {
            d.properties
                .insert("busbar_r_mohm".into(), Value::Float(30.0));
            d.properties
                .insert("busbar_x_mohm".into(), Value::Float(10.0));
        })
    })
    .unwrap();
    let p = doc.project();
    let got = Study::read(p, &p.netlist()).points()[1].max_ka.unwrap();
    let zs = 1.05 * 400.0 / (3f64.sqrt() * 10_000.0);
    let xs = zs / 1.01f64.sqrt();
    let r = 0.1 * xs + RHO20 * 50.0 / 2.5 + 0.030;
    let x = xs + X_PER_M * 50.0 + 0.010;
    let want = 1.05 * 400.0 / (3f64.sqrt() * r.hypot(x)) / 1000.0;
    assert!((got - want).abs() < 1e-6, "{got} vs {want}");
}

#[test]
fn a_fault_behind_a_device_sees_the_feeder_in_front_of_it() {
    use novo_checks::calc::Insulation;
    use novo_checks::calc::network::Branch;
    let (mut doc, _) = starter(10.0, 100.0);
    cable_everywhere(&mut doc, 25.0, 2.5);
    let p = doc.project();
    let study = Study::read(p, &p.netlist());
    let (mut net, at) = study.network_at(1).unwrap();
    let load = Branch::cable(4.0, 20.0, 1, Insulation::Pvc, Some(4.0)).unwrap();
    let end = net.add_node(at, "load", load);
    let with_feeder = net.fault(end).unwrap().ik1_min_a.unwrap();
    // The same load cable on the supply alone is stronger.
    let src =
        novo_checks::calc::network::SourceModel::from_short_circuit(10.0, None, 400.0).unwrap();
    let mut bare = novo_checks::calc::network::Network::new(400.0, src);
    let root = bare.root();
    let load = Branch::cable(4.0, 20.0, 1, Insulation::Pvc, Some(4.0)).unwrap();
    let e2 = bare.add_node(root, "load", load);
    let bare_ik = bare.fault(e2).unwrap().ik1_min_a.unwrap();
    assert!(with_feeder < bare_ik * 0.8, "{with_feeder} vs {bare_ik}");
    // Hand: 3 (Zs + 2 Zfeeder + 2 Zload) over the loop.
    let (rs, xs) = zs_min(10.0);
    let r = rs + 2.0 * (rho70() * 50.0 / 2.5) + 2.0 * (rho70() * 20.0 / 4.0);
    let x = xs + 2.0 * (X_PER_M * 50.0) + 2.0 * (X_PER_M * 20.0);
    let want = 3f64.sqrt() * 0.95 * 400.0 / (3.0 * r.hypot(x));
    assert!((with_feeder - want).abs() < 1e-3, "{with_feeder} vs {want}");
}
