//! The ventilation unit generator: every variant builds without a slanted wire or a cabinet rule
//! broken, the sizing is what the formulas give, and the interlocks work in the live simulation.

mod process_common;

use novo_core::Document;
use novo_examples::lineup::{Heater, VentilationInput, VentilationUnit, ventilation_unit};
use process_common::{
    build, cabinet_is_clean, coil, crooked, dump, findings, op, relays_have_the_contacts, walk,
};

fn unit(heater: Heater, vfd: bool, extract: bool) -> (VentilationUnit, Document) {
    let input = VentilationInput {
        heater,
        vfd,
        extract_share: if extract { 1.0 } else { 0.0 },
        recovery: if extract { 0.7 } else { 0.0 },
        ..VentilationInput::default()
    };
    let got = ventilation_unit(&input).unwrap_or_else(|e| panic!("{heater:?}: {e}"));
    let mut doc = build(&got.texts);
    // As the app opens a generated project.
    novo_examples::calc_inputs::complete(&mut doc).unwrap();
    (got, doc)
}

const SUPPLY: &str = "=AH+CAB-K11";
const EXTRACT: &str = "=AH+CAB-K12";

fn all() -> Vec<(Heater, bool, bool)> {
    let mut v = Vec::new();
    for heater in [
        Heater::None,
        Heater::WaterCoil,
        Heater::Electric { stages: 1 },
        Heater::Electric { stages: 3 },
    ] {
        for (vfd, extract) in [(true, true), (false, true), (true, false)] {
            v.push((heater, vfd, extract));
        }
    }
    v
}

#[test]
fn every_variant_builds_straight_and_clean() {
    for (heater, vfd, extract) in all() {
        let what = format!("{heater:?} drive {vfd} extract {extract}");
        let (got, doc) = unit(heater, vfd, extract);
        dump(&got.texts, &what.replace(' ', "-"));
        assert_eq!(crooked(&doc), Vec::<String>::new(), "{what}");
        cabinet_is_clean(&doc, &what);
        relays_have_the_contacts(&got.texts, &what);
        assert_eq!(findings(&doc), Vec::<String>::new(), "{what}");
    }
}

#[test]
fn the_sizing_is_what_the_formulas_give() {
    let (got, _) = unit(Heater::WaterCoil, true, true);
    let r = &got.report;
    // 200 + 250 + 200 Pa at 0.8333 m3/s and 55 %: 0.985 kW; 20 % margin: 1.18, so 1.5 kW.
    assert!((r.supply_shaft_kw - 0.985).abs() < 0.001, "{r:?}");
    assert_eq!(r.supply_motor_kw, 1.5);
    // -10 + 0.7 x 31 = 11.7 C; 0.8333 x 1.204 x 1.006 x 8.3 = 8.38 kW.
    assert!((r.heater_inlet_c - 11.7).abs() < 1e-9);
    assert!((r.heating_kw - 8.38).abs() < 0.02, "{r:?}");
}

#[test]
fn what_cannot_be_drawn_is_refused_in_words() {
    let d = VentilationInput::default();
    for (input, word) in [
        (
            VentilationInput {
                flow_m3h: 200_000.0,
                ..d.clone()
            },
            "37 kW",
        ),
        (
            VentilationInput {
                extract_share: 0.0,
                ..d.clone()
            },
            "extract",
        ),
        (
            VentilationInput {
                heater: Heater::Electric { stages: 1 },
                recovery: 0.0,
                flow_m3h: 6000.0,
                ..d.clone()
            },
            "stage",
        ),
        (
            VentilationInput {
                fan_efficiency: 0.0,
                ..d
            },
            "efficiency",
        ),
    ] {
        let e = ventilation_unit(&input).expect_err(word).to_string();
        assert!(e.contains(word), "{e}");
    }
}

/// Fire damper open, no frost, both fans on automatic, unit switched on, reset pressed.
fn ready() -> Vec<novo_sim::walkthrough::Step> {
    vec![
        op(0.0, "=AH+CAB-S111", true),
        op(0.0, "=AH+CAB-S121", true),
        op(0.0, "=AH+FLD-B1", true),
        op(0.0, "=AH+FLD-B2", true),
        op(0.0, "=AH+CAB-S90", true),
        coil(0.4, "=AH+CAB-K93", false, "no run before the reset"),
        op(0.6, "=AH+CAB-S91", true),
        op(0.8, "=AH+CAB-S91", false),
        coil(1.2, "=AH+CAB-K93", true, "released: demand"),
        coil(1.2, SUPPLY, false, "the dampers are still closed"),
        op(1.4, "=AH+FLD-B3", true),
        coil(1.8, SUPPLY, false, "one damper is not enough"),
        op(2.0, "=AH+FLD-B4", true),
        coil(2.4, SUPPLY, true, "both dampers open: supply fan"),
        coil(2.4, EXTRACT, true, "both dampers open: extract fan"),
    ]
}

#[test]
fn fans_wait_for_the_dampers_and_frost_stops_them_until_the_reset() {
    let (_, doc) = unit(Heater::WaterCoil, false, true);
    let mut steps = ready();
    steps.extend([
        coil(
            2.6,
            "=AH+CAB-K88",
            false,
            "no heat before the airflow is proven",
        ),
        op(2.8, "=AH+FLD-B5", true),
        coil(3.2, "=AH+CAB-K88", true, "air moves and it is cold: heat"),
        op(3.4, "=AH+FLD-B8", true),
        coil(3.8, "=AH+CAB-K88", false, "warm enough"),
        op(4.0, "=AH+FLD-B2", false),
        coil(4.4, SUPPLY, false, "frost stops the supply fan"),
        coil(4.4, EXTRACT, false, "frost stops the extract fan"),
        op(4.6, "=AH+FLD-B2", true),
        coil(5.0, SUPPLY, false, "it stays off until the reset"),
        op(5.2, "=AH+CAB-S91", true),
        op(5.4, "=AH+CAB-S91", false),
        coil(5.8, SUPPLY, true, "reset"),
        op(6.0, "=AH+FLD-B1", false),
        coil(6.4, SUPPLY, false, "a closed fire damper stops the fans"),
    ]);
    walk(&doc, steps);
}

#[test]
fn the_building_control_starts_the_unit_and_a_service_switch_keeps_a_fan_off() {
    let (_, doc) = unit(Heater::None, false, true);
    walk(
        &doc,
        vec![
            op(0.0, "=AH+FLD-B1", true),
            op(0.0, "=AH+FLD-B2", true),
            op(0.2, "=AH+CAB-S91", true),
            op(0.4, "=AH+CAB-S91", false),
            op(0.6, "=AH+CAB-S111", true),
            op(0.6, "=AH+FLD-B3", true),
            op(0.6, "=AH+FLD-B4", true),
            coil(1.0, SUPPLY, false, "no run command yet"),
            op(1.2, "=AH+FLD-B20", true),
            coil(1.8, SUPPLY, true, "the building control starts the unit"),
            coil(1.8, EXTRACT, false, "its service switch is off"),
            op(2.0, "=AH+FLD-B20", false),
            coil(2.4, SUPPLY, false, "the building control switches off"),
        ],
    );
}

#[test]
fn an_electric_heater_needs_airflow_and_the_fans_run_on() {
    let (_, doc) = unit(Heater::Electric { stages: 2 }, false, true);
    let (h1, h2) = ("=AH+CAB-K13", "=AH+CAB-K14");
    let mut steps = ready();
    steps.extend([
        coil(2.6, h1, false, "no airflow: no heat"),
        op(2.8, "=AH+FLD-B5", true),
        coil(3.2, h1, true, "stage 1"),
        coil(3.2, h2, true, "stage 2"),
        op(3.4, "=AH+FLD-B10", true),
        coil(3.8, h1, true, "stage 1 stays"),
        coil(3.8, h2, false, "stage 2 is warm enough"),
        op(4.0, "=AH+FLD-B8", true),
        coil(4.4, h1, false, "the overheat limiter cuts the heater"),
        op(4.6, "=AH+FLD-B8", false),
        op(5.0, "=AH+CAB-S90", false),
        coil(5.4, h1, false, "switched off: no heat"),
        coil(5.4, SUPPLY, true, "the fan carries the heat away"),
        coil(100.0, SUPPLY, true, "still running on"),
        coil(130.0, SUPPLY, false, "run-on over"),
    ]);
    walk(&doc, steps);
}

#[test]
fn a_fan_without_airflow_raises_the_alarm_after_the_delay() {
    let (_, doc) = unit(Heater::WaterCoil, false, true);
    let mut steps = ready();
    steps.extend([
        coil(10.0, "=AH+CAB-K97", true, "the timer runs without airflow"),
        op(20.0, "=AH+FLD-B5", true),
        coil(20.4, "=AH+CAB-K97", false, "airflow proven"),
    ]);
    walk(&doc, steps);
}

/// PW-B-124 and PW-B-125: with the unit on, neither fan restarts by itself when the emergency stop
/// is released, its motor breaker is switched on again or a supply returns.
#[test]
fn the_fans_wait_for_start_after_every_stop() {
    let (_, doc) = unit(Heater::WaterCoil, false, true);
    for (fan, breaker) in [(SUPPLY, "=AH+CAB-Q11"), (EXTRACT, "=AH+CAB-Q12")] {
        let mut steps = ready();
        let mut t = 3.0;
        steps.push(coil(t, fan, true, "running"));
        for cause in ["=AH+CAB-S01", breaker, "=AH+CAB-Q0", "=AH+CAB-Q10"] {
            t += 4.0;
            steps.extend([
                op(t, cause, true),
                coil(t + 0.4, fan, false, "stopped"),
                op(t + 0.6, cause, false),
                coil(t + 1.0, fan, false, "it does not restart by itself"),
                op(t + 1.2, "=AH+CAB-S60", true),
                op(t + 1.3, "=AH+CAB-S60", false),
                // The fire and frost release has a reset of its own.
                op(t + 1.4, "=AH+CAB-S91", true),
                op(t + 1.5, "=AH+CAB-S91", false),
                coil(t + 1.8, fan, false, "resets alone"),
                op(t + 2.0, "=AH+CAB-S61", true),
                op(t + 2.1, "=AH+CAB-S61", false),
                coil(t + 2.6, fan, true, "reset, then Start"),
            ]);
        }
        walk(&doc, steps);
    }
}

/// PW-B-131's case: a Start or reset button held or stuck down through a stop restarts nothing.
#[test]
fn a_held_button_restarts_no_fan() {
    let (_, doc) = unit(Heater::WaterCoil, false, true);
    for cause in ["=AH+CAB-S01", "=AH+CAB-Q11", "=AH+CAB-Q0", "=AH+CAB-Q10"] {
        for stuck in ["=AH+CAB-S61", "=AH+CAB-S60"] {
            let motor = "=AH+CAB-K11";
            let button = |t: f64, b: &str, down: bool| op(t, &format!("=AH+CAB-{b}"), down);
            let mut steps = ready();
            steps.extend([button(3.0, "S61", true), button(3.1, "S61", false)]);
            steps.push(coil(3.0 + 1.0, motor, true, "running"));
            let t = 3.0 + 1.0;
            // The button goes down and stays down through the stop and the reset.
            steps.extend([
                op(t + 0.2, stuck, true),
                op(t + 0.6, cause, true),
                coil(t + 1.0, motor, false, "stopped"),
                op(t + 1.2, cause, false),
                coil(t + 1.6, motor, false, "it does not restart by itself"),
            ]);
            if !stuck.ends_with("S60") {
                steps.extend([button(t + 1.8, "S60", true), button(t + 1.9, "S60", false)]);
            }
            // The fire and frost release has a reset of its own.
            steps.extend([button(t + 2.0, "S91", true), button(t + 2.1, "S91", false)]);
            steps.push(coil(t + 2.6, motor, false, "a held button starts nothing"));
            // A Start contact stuck closed stays useless; a held reset leaves Start alone.
            if stuck.ends_with("S60") && cause != "=AH+CAB-Q11" {
                steps.extend([button(t + 2.8, "S61", true), button(t + 2.9, "S61", false)]);
                steps.push(coil(
                    t + 3.4,
                    motor,
                    false,
                    "no reset while its button is held",
                ));
            }
            walk(&doc, steps);
        }
    }
}
