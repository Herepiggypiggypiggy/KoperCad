//! Per-device short circuit, second follow-up: motor contribution (IEC 60909-0
//! 3.8), aluminium conductors and disconnection time from the trip band
//! (IEC 60364-4-41), against hand calculations.

use novo_checks::protection::model::{SUPPLY_SHORT_CIRCUIT_KA, Study};
use novo_core::{Device, Document, Value, Wire};
use novo_tests::motor_starter;

const RHO20_CU: f64 = 0.017_241;
const RHO20_AL: f64 = 0.028_264;
const X_PER_M: f64 = 0.000_08;

fn starter(supply_ka: f64) -> (Document, novo_tests::MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("ratings", |tx| {
        tx.update::<Device>(ms.f1, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(25.0));
            d.properties
                .insert("breaking_capacity_ka".into(), Value::Float(100.0));
        })?;
        tx.update::<Device>(ms.f2, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(6.3));
            d.properties.insert("setting_a".into(), Value::Float(5.0));
            d.properties
                .insert("breaking_capacity_ka".into(), Value::Float(6.0));
        })?;
        tx.set_info(|i| {
            i.properties
                .insert(SUPPLY_SHORT_CIRCUIT_KA.into(), Value::Float(supply_ka));
        })
    })
    .unwrap();
    (doc, ms)
}

fn cable_everywhere(doc: &mut Document, length_m: f64, section_mm2: f64, material: Option<&str>) {
    let ids: Vec<_> = doc.project().wires().map(|w| w.id).collect();
    doc.transact("cable data", |tx| {
        for id in ids {
            tx.update::<Wire>(id, |w| {
                w.cross_section_mm2 = Some(section_mm2);
                w.properties
                    .insert("length_m".into(), Value::Float(length_m));
                if let Some(m) = material {
                    w.properties
                        .insert("conductor_material".into(), Value::Text(m.into()));
                }
            })?;
        }
        Ok(())
    })
    .unwrap();
}

fn hand_ik_ka(rho20: f64, ik_ka: f64, metres: f64, mm2: f64) -> f64 {
    let zs = 1.05 * 400.0 / (3f64.sqrt() * ik_ka * 1000.0);
    let xs = zs / (1.0f64 + 0.01).sqrt();
    let rs = 0.1 * xs;
    let r = rs + rho20 * metres / mm2;
    let x = xs + X_PER_M * metres;
    1.05 * 400.0 / (3f64.sqrt() * r.hypot(x)) / 1000.0
}

#[test]
fn aluminium_conductors_have_the_higher_resistivity() {
    let (mut doc, _) = starter(10.0);
    cable_everywhere(&mut doc, 25.0, 16.0, Some("Al"));
    let p = doc.project();
    let al = Study::read(p, &p.netlist()).points()[1].max_ka.unwrap();
    assert!(
        (al - hand_ik_ka(RHO20_AL, 10.0, 50.0, 16.0)).abs() < 1e-6,
        "{al}"
    );
    cable_everywhere(&mut doc, 25.0, 16.0, Some("Cu"));
    let p = doc.project();
    let cu = Study::read(p, &p.netlist()).points()[1].max_ka.unwrap();
    assert!((cu - hand_ik_ka(RHO20_CU, 10.0, 50.0, 16.0)).abs() < 1e-6);
    assert!(al < cu);
    // The earth-fault loop (protective conductor of the same metal) weakens
    // more than the three-phase current.
    cable_everywhere(&mut doc, 25.0, 16.0, Some("alu"));
    let p = doc.project();
    let pt = &Study::read(p, &p.netlist()).points()[1];
    assert!(pt.earth_min_ka.unwrap() < pt.min_ka.unwrap());
}

#[test]
fn a_motor_behind_the_device_adds_1_05_times_its_locked_rotor_current() {
    // At F2 about 0.2 kA remains; M1 draws 6.3 A with ratio 7: ZM = Un /
    // (sqrt3 ILR), so the contribution is c * ILR = 1.05 * 7 * 6.3 = 46.3 A
    // (IEC 60909-0 3.8, no cable between the motor and the device).
    let (mut doc, ms) = starter(10.0);
    cable_everywhere(&mut doc, 50.0, 2.5, None);
    // No power either: the motor has no current until one is typed.
    doc.transact("no power", |tx| tx.set_property(ms.m1, "power_kw", None))
        .unwrap();
    let p = doc.project();
    let without = Study::read(p, &p.netlist()).points();
    doc.transact("motor", |tx| {
        tx.update::<Device>(ms.m1, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(6.3));
            d.properties
                .insert("locked_rotor_ratio".into(), Value::Float(7.0));
        })
    })
    .unwrap();
    let p = doc.project();
    let with = Study::read(p, &p.netlist()).points();
    let extra = with[1].max_ka.unwrap() - without[1].max_ka.unwrap();
    let want = 1.05 * 7.0 * 6.3 / 1000.0;
    assert!((extra - want).abs() < 1e-6, "{extra} vs {want}");
    assert!((with[1].motor_ka.unwrap() - want).abs() < 1e-6);
    // The minimum current has no motors in it.
    assert_eq!(with[1].min_ka, without[1].min_ka);
    // 6.3 A is under 1 % of the 10 kA at the supply: not counted there.
    assert_eq!(with[0].max_ka, without[0].max_ka);
}

#[test]
fn a_motor_without_current_is_left_out_and_listed() {
    let (mut doc, ms) = starter(10.0);
    cable_everywhere(&mut doc, 25.0, 2.5, None);
    // A motor whose power is stated has a current, so this one has neither.
    doc.transact("no power", |tx| tx.set_property(ms.m1, "power_kw", None))
        .unwrap();
    let p = doc.project();
    let s = Study::read(p, &p.netlist());
    let listed = s.motors_without_current();
    assert!(listed.iter().any(|t| t.contains("M1")), "{listed:?}");
    assert!(s.points()[1].motor_ka.is_none());
}

#[test]
fn a_negligible_motor_is_not_counted() {
    // 0.1 A against several kA at the device: below 1 % (IEC 60909-0 3.8.1).
    let (mut doc, ms) = starter(10.0);
    doc.transact("motor", |tx| {
        tx.update::<Device>(ms.m1, |d| {
            d.properties
                .insert("rated_current_a".into(), Value::Float(0.1));
        })
    })
    .unwrap();
    let p = doc.project();
    let pts = Study::read(p, &p.netlist()).points();
    assert!(pts[1].motor_ka.is_none());
}

#[test]
fn disconnection_time_comes_from_the_trip_band() {
    // F1 is a 25 A gG fuse: at 40 A (1.6 x In) it melts in minutes, far over
    // the 0.4 s of a 230 V circuit up to 32 A; at 500 A (20 x In) it clears
    // in milliseconds. F2, an overload relay, clears nothing.
    let (doc, _) = starter(10.0);
    let p = doc.project();
    let s = Study::read(p, &p.netlist());
    assert!(s.disconnection(1, 500.0).is_none());
    let slow = s.disconnection(0, 40.0).unwrap();
    assert!(!slow.ok);
    assert!((slow.limit_s - 0.4).abs() < 1e-9);
    assert!(slow.slowest_s > 1.0);
    assert!(slow.message().contains("40 A"));
    let fast = s.disconnection(0, 500.0).unwrap();
    assert!(fast.ok, "{fast:?}");
    assert!(fast.slowest_s <= 0.1, "{fast:?}");
    // Above 32 A of rating the limit is 5 s (411.3.2.3).
    assert!(
        (novo_checks::protection::feeder::disconnection_limit_s(63.0, 400.0) - 5.0).abs() < 1e-9
    );
    assert!(
        (novo_checks::protection::feeder::disconnection_limit_s(16.0, 400.0) - 0.4).abs() < 1e-9
    );
    assert!(
        (novo_checks::protection::feeder::disconnection_limit_s(16.0, 1000.0) - 0.1).abs() < 1e-9
    );
}

#[test]
fn catalogue_busbar_data_times_length_equals_typed_totals() {
    let run = |props: &[(&str, f64)]| {
        let (mut doc, ms) = starter(10.0);
        cable_everywhere(&mut doc, 25.0, 2.5, None);
        doc.transact("busbar", |tx| {
            tx.update::<Device>(ms.f2, |d| {
                for (k, v) in props {
                    d.properties.insert((*k).into(), Value::Float(*v));
                }
            })
        })
        .unwrap();
        let p = doc.project();
        Study::read(p, &p.netlist()).points()[1].max_ka.unwrap()
    };
    // 0.25 mohm/m and 0.12 mohm/m over 4 m = 1 and 0.48 mohm.
    let typed = run(&[("busbar_r_mohm", 1.0), ("busbar_x_mohm", 0.48)]);
    let per_m = run(&[
        ("busbar_r_mohm_per_m", 0.25),
        ("busbar_x_mohm_per_m", 0.12),
        ("busbar_length_m", 4.0),
    ]);
    assert!((typed - per_m).abs() < 1e-12);
    assert!(per_m < run(&[]));
    // No length: the per-metre values alone say nothing.
    assert_eq!(run(&[("busbar_r_mohm_per_m", 0.25)]), run(&[]));
}
