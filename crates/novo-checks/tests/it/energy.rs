//! The energy sheet read from a drawing (crate::energy): stated and typical figures, the load
//! profile, standby over the stopped hours, and a refused profile.

use novo_checks::energy::{HOURS_PER_YEAR, energy_sheet, input_kw};
use novo_core::*;
use novo_tests::{MotorStarter, motor_starter};

fn starter() -> (Document, MotorStarter) {
    let mut doc = Document::default();
    let ms = motor_starter(&mut doc).unwrap();
    doc.transact("Motor", |tx| {
        tx.set_property(ms.m1, "power_kw", Some(2.2.into()))
    })
    .unwrap();
    (doc, ms)
}

#[test]
fn a_motor_without_hours_has_no_energy_and_says_typical() {
    let (doc, _) = starter();
    let sheet = energy_sheet(doc.project());
    assert_eq!(sheet.motors.len(), 1);
    let m = &sheet.motors[0];
    assert!(!m.efficiency_stated && !m.power_factor_stated);
    assert!(m.profile.is_empty());
    assert_eq!(sheet.total_kwh(), 0.0);
}

#[test]
fn stated_efficiency_and_profile_give_the_hand_sum() {
    let (mut doc, ms) = starter();
    doc.transact("Data", |tx| {
        tx.set_property(ms.m1, "efficiency_pct", Some(86.5.into()))?;
        tx.set_property(ms.m1, "load_profile", Some("4000@100".into()))
    })
    .unwrap();
    let sheet = energy_sheet(doc.project());
    let m = &sheet.motors[0];
    assert!(m.efficiency_stated);
    let hand = 4000.0 * 2.2 / 0.865;
    assert!((m.run_kwh - hand).abs() < 1e-6, "{} vs {hand}", m.run_kwh);
    assert_eq!(sheet.idle_hours, HOURS_PER_YEAR - 4000.0);
    // At half load the motor takes less than at the plate load, but more than the shaft share.
    let half = input_kw(2.2, 0.865, 0.5);
    assert!(half < m.input_kw && half > 1.1, "{half}");
}

#[test]
fn standby_counts_the_stopped_hours() {
    let (mut doc, ms) = starter();
    doc.transact("Data", |tx| {
        tx.set_property(ms.m1, "load_profile", Some("2000@100".into()))?;
        tx.set_property(ms.m1, "standby_w", Some(10.0.into()))?;
        tx.set_info(|i| {
            i.properties
                .insert("energy.idle_hours".into(), 6000.0.into());
        })
    })
    .unwrap();
    let sheet = energy_sheet(doc.project());
    assert_eq!(sheet.standby.len(), 1);
    assert!((sheet.standby[0].kwh - 60.0).abs() < 1e-9);
    assert!(sheet.idle_stated);
}

#[test]
fn a_bad_profile_is_kept_as_an_error_not_as_hours() {
    let (mut doc, ms) = starter();
    doc.transact("Data", |tx| {
        tx.set_property(ms.m1, "load_profile", Some("9000@100".into()))
    })
    .unwrap();
    let sheet = energy_sheet(doc.project());
    assert!(sheet.motors[0].profile_error.is_some());
    assert_eq!(sheet.run_kwh(), 0.0);
}
