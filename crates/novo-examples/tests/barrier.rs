//! The zener barrier loop, worked by hand.

use novo_examples::analog::{Barrier, BarrierLoop, Entity, Level};

fn a_loop() -> BarrierLoop {
    BarrierLoop {
        tag: "PT101".into(),
        barrier: Barrier::HigherOhm,
        supply_v: 24.0,
        tolerance_pct: 5.0,
        loop_max_ma: 22.0,
        tx_min_v: 12.0,
        length_m: 100.0,
        mm2: 0.75,
        card_ohm: 67.0,
        cable_pf_per_m: 200.0,
        cable_uh_per_m: 1.0,
        co_nf: Some(83.0),
        lo_uh: Some(4000.0),
        tx: Entity {
            ui_v: Some(30.0),
            ii_ma: Some(101.0),
            pi_mw: Some(750.0),
            ci_nf: Some(11.0),
            li_uh: Some(10.0),
        },
    }
}

/// 350 + 2 x 100 x 0.026 + 67 = 422.2 ohm; 22.8 - 0.9 - 0.022 x 422.2 = 12.6116 V.
#[test]
fn the_voltage_left_and_the_entity_figures() {
    let r = a_loop().evaluate().unwrap();
    assert!((r.device_v - 12.6116).abs() < 1e-4, "{}", r.device_v);
    assert_eq!(r.worst(), Level::Warn, "{:?}", r.checks);
    let mut l = a_loop();
    l.tx_min_v = 11.0;
    assert_eq!(l.evaluate().unwrap().worst(), Level::Ok);
    l.length_m = 400.0;
    // 11 nF + 80 nF exceeds 83 nF
    let r = l.evaluate().unwrap();
    assert_eq!(r.worst(), Level::Fail);
    assert!(
        r.checks.iter().any(|c| c.1.contains("91 nF exceeds 83 nF")),
        "{:?}",
        r.checks
    );
}

#[test]
fn a_figure_that_is_not_entered_is_not_called_ok() {
    let mut l = a_loop();
    l.tx_min_v = 10.0;
    l.tx.ui_v = None;
    let r = l.evaluate().unwrap();
    assert_eq!(r.worst(), Level::Warn);
    assert!(l.report().unwrap().contains("not checked"));
}

#[test]
fn a_supply_that_is_too_high_for_the_barrier_fails() {
    let mut l = a_loop();
    l.tolerance_pct = 15.0;
    assert!(l.report().unwrap().contains("the barrier takes 26 V"));
    assert_eq!(l.evaluate().unwrap().worst(), Level::Fail);
}

#[test]
fn large_ci_and_li_together_are_not_called_agreeing() {
    let mut l = a_loop();
    l.tx_min_v = 11.0;
    l.tx.ci_nf = Some(40.0);
    let r = l.evaluate().unwrap();
    assert_eq!(r.worst(), Level::Warn, "{:?}", r.checks);
    assert!(l.report().unwrap().contains("allows only half"));
}
