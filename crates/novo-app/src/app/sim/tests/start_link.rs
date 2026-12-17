use super::*;
use crate::app::sim::start_link::{Estimate, apart, disagree, estimate_of, seed_of};
use novo_core::{Document, Value};
use novo_tests::motor_starter;

fn fixture(extra: &[(&str, Value)]) -> (Document, SymbolId) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("Motor and supply", |tx| {
        tx.set_info(|info| {
            info.properties
                .insert("supply.short_circuit_ka".into(), 3.0.into());
        })?;
        tx.set_property(ms.m1, "power_kw", Some(30.0.into()))?;
        tx.set_property(ms.m1, "rated_current_a", Some(55.0.into()))?;
        for (k, v) in extra {
            tx.set_property(ms.m1, *k, Some(v.clone()))?;
        }
        Ok(())
    })
    .unwrap();
    let symbol = doc
        .project()
        .symbols()
        .find(|s| novo_sim::is_motor(s) && s.device() == Some(ms.m1))
        .map(|s| s.id)
        .expect("motor symbol");
    (doc, symbol)
}

#[test]
fn the_window_starts_from_what_the_drawing_states() {
    let (doc, motor) = fixture(&[
        ("start_method", Value::Text("star-delta".into())),
        ("load_torque_ratio", 0.6.into()),
        ("load_inertia_kgm2", 0.5.into()),
    ]);
    let seed = seed_of(doc.project(), motor);
    assert_eq!(seed.starter, Some(StarterChoice::StarDelta));
    assert!((seed.load_percent.unwrap() - 60.0).abs() < 1e-9);
    assert!((seed.ik_ka.unwrap() - 3.0).abs() < 1e-9);
    // 30 kW typical inertia is about 0.04 * 4^1.46 = 0.30 kg m2; 0.5 kg m2 is 1.6 times that.
    let m = seed.load_inertia.unwrap();
    assert!((1.4..1.9).contains(&m), "{m}");
    assert!(!seed.drive);
}

#[test]
fn a_drawing_that_states_nothing_leaves_the_window_alone() {
    let (doc, motor) = fixture(&[]);
    let seed = seed_of(doc.project(), motor);
    assert_eq!(seed.starter, None);
    assert_eq!(seed.load_percent, None);
    assert_eq!(seed.load_inertia, None);
}

#[test]
fn a_drive_has_no_simulation_counterpart_and_is_said_so() {
    let (doc, motor) = fixture(&[("start_method", Value::Text("drive".into()))]);
    let seed = seed_of(doc.project(), motor);
    assert!(seed.drive);
    assert_eq!(seed.starter, None);
}

#[test]
fn the_estimate_and_the_simulation_agree_to_within_a_factor_on_a_typical_motor() {
    let (doc, motor) = fixture(&[("load_torque_ratio", 0.5.into())]);
    let project = doc.project();
    let est = estimate_of(project, motor, StarterChoice::Direct).expect("estimate");
    let (m, _) = motor_of(project, &project.netlist(), motor).expect("motor");
    let supply = Supply::stiff(m.rated_ll);
    let sim = start(
        &m,
        supply,
        StarterChoice::Direct.starter(),
        load_for(LoadChoice::Constant, &m, 50.0),
        motor_inertia(&m) * 2.0,
        40.0,
        0.002,
    );
    let t_est = est.start_time_s.expect("estimate reaches speed");
    let t_sim = sim.start_time.expect("simulation reaches speed");
    eprintln!(
        "est {t_est} s {} A, sim {t_sim} s {} A",
        est.peak_a, sim.peak_line_current
    );
    assert!(t_est > 0.0 && t_sim > 0.0);
    assert!(apart(t_est, t_sim) < 0.8, "{t_est} against {t_sim}");
    assert!(apart(est.peak_a, sim.peak_line_current) < 0.5);
}

#[test]
fn estimate_and_simulation_that_part_by_a_third_are_flagged() {
    let e = Estimate {
        start_time_s: Some(2.0),
        stalls: false,
        peak_a: 300.0,
    };
    assert!(!disagree(&e, Some(2.2), false, 310.0));
    assert!(disagree(&e, Some(4.0), false, 310.0));
    assert!(disagree(&e, Some(2.2), false, 150.0));
    assert!(disagree(&e, None, true, 310.0));
    assert!(!disagree(
        &Estimate {
            start_time_s: None,
            stalls: true,
            peak_a: 300.0
        },
        None,
        true,
        290.0
    ));
}
