//! Claims of the ALU-303 lessons (docs/learning/CURRICULUM.md): every number and result line
//! the lessons quote from the Safe distance and stop tab and from the winch scenarios.

use super::super::stopping_sim::{HoistRun, measure};
use super::*;
use novo_machine::winch_scenarios::{Params, ScenarioId, run};

fn sto() -> StopInputs {
    StopInputs {
        function: Function::Sto,
        ..StopInputs::default()
    }
}

fn ss1() -> StopInputs {
    StopInputs::default()
}

fn has(s: &StopInputs, text: &str) {
    let lines = s.lines();
    assert!(
        lines.iter().any(|(_, l)| l.contains(text)),
        "`{text}` is not in {lines:?}"
    );
}

#[test]
fn alu303_two_stops_quotes_the_small_axis_and_both_run_downs() {
    let s = ss1();
    assert_eq!(s.axis.inertia_kg_m2, 0.05);
    assert_eq!(s.axis.speed_rad_s, 150.0);
    assert_eq!(s.axis.brake_nm, 10.0);
    assert_eq!(s.axis.brake_delay_s, 0.08);
    assert_eq!(s.axis.drive_brake_nm, 15.0);
    assert_eq!(s.ramp_s, 1.0);
    has(&sto(), "Run-down: 0.79 s, travel 130 mm");
    has(&ss1(), "Run-down: 1.00 s, travel 150 mm");
}

#[test]
fn alu303_heavy_axis_quotes_the_coast_and_the_ramp_that_runs_out() {
    let mut s = ss1();
    s.axis.inertia_kg_m2 = 0.5;
    s.function = Function::Sto;
    has(&s, "Run-down: 7.22 s, travel 1094 mm");
    s.function = Function::Ss1;
    has(&s, "Run-down: 5.72 s, travel 776 mm");
    has(
        &s,
        "the SS1 time ran out before standstill: the torque went off while the axis still moved",
    );
    s.ramp_s = 3.0;
    has(&s, "Run-down: 4.84 s, travel 726 mm");
    assert!(
        !s.lines().iter().any(|(_, l)| l.contains("ran out")),
        "{:?}",
        s.lines()
    );
    // 0.5 x 150 / (15 + 0.5) is the shortest ramp the drive can keep.
    assert!((0.5 * 150.0 / 15.5 - 4.84_f64).abs() < 0.01);
}

#[test]
fn alu303_brake_delay_quotes_the_travel_with_a_slow_brake() {
    let mut s = sto();
    s.axis.brake_delay_s = 0.5;
    has(&s, "Run-down: 1.19 s, travel 247 mm");
    s.function = Function::Ss1;
    has(&s, "Run-down: 1.00 s, travel 150 mm");
}

#[test]
fn alu303_hanging_load_quotes_a_thin_margin_and_a_weak_brake() {
    let mut s = sto();
    s.axis.assist_nm = 8.0;
    has(&s, "Run-down: 3.32 s, travel 550 mm");
    s.function = Function::Ss1;
    has(&s, "Run-down: 1.00 s, travel 150 mm");
    s.axis.assist_nm = 12.0;
    has(&s, "Run-down: 2.14 s, travel 321 mm");
    s.function = Function::Sto;
    has(&s, "the load runs away");
    has(
        &s,
        "the load moves the axis once the torque is off: a holding brake is needed that applies when the torque goes off",
    );
}

#[test]
fn alu303_drive_stop_wiring_quotes_the_three_drive_lines() {
    let mut s = sto();
    assert!(s.two_channels && s.feedback && !s.gravity && s.brake_on_safety && s.high);
    s.two_channels = false;
    has(
        &s,
        "Drive: this integrity needs both STO channels wired separately",
    );
    s.two_channels = true;
    s.feedback = false;
    has(
        &s,
        "Drive: wire the STO feedback to the safety logic so a stuck channel is seen",
    );
    s.feedback = true;
    s.gravity = true;
    s.brake_on_safety = false;
    has(
        &s,
        "Drive: a load that moves when the torque is off needs the holding brake on the safety function too",
    );
}

#[test]
fn alu303_hoist_stop_sim_quotes_the_tab_and_the_winch_scenario() {
    let h = StopInputs::default().hoist;
    assert_eq!(
        (h.mass_kg, h.speed_rpm, h.brake_nm, h.brake_delay_s),
        (2500.0, 600.0, 400.0, 0.2)
    );
    let run_it = |sto: bool| {
        measure(&HoistRun {
            mass_kg: h.mass_kg,
            speed_rpm: h.speed_rpm,
            lowering: false,
            brake_nm: h.brake_nm,
            brake_delay_s: h.brake_delay_s,
            sto,
        })
    };
    let mut s = sto();
    s.measured = run_it(true);
    s.use_sim = true;
    has(
        &s,
        "Drive simulation: stop 0.21 s, hook travel 43 mm (model, used below)",
    );
    s.function = Function::Ss1;
    s.measured = run_it(false);
    has(&s, "Drive simulation: stop 0.20 s, hook travel 44 mm");
    let t = run(ScenarioId::SafeTorqueOff, &Params::default()).unwrap();
    assert!(
        t.summary.iter().any(|(k, v)| k == "Extra rise after STO"
            && v == "56 mm (model: brake delay entered as 0.2 s)"),
        "{:?}",
        t.summary
    );
    assert_eq!(
        ScenarioId::SafeTorqueOff.title(),
        "One winch: safe torque off while lifting"
    );
}
