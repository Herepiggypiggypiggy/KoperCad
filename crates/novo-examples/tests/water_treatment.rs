//! The water treatment generator: every variant builds without a slanted wire or a cabinet rule
//! broken, the sizing is what the formulas give, and the filter sequence runs in the simulation.

mod process_common;

use novo_core::Document;
use novo_examples::lineup::{Dosing, WaterTreatment, WaterTreatmentInput, water_treatment};
use process_common::{
    build, cabinet_is_clean, coil, crooked, dump, findings, op, relays_have_the_contacts, walk,
};

fn plant(dosing: usize, uv: bool) -> (WaterTreatment, Document) {
    let d = WaterTreatmentInput::default();
    let input = WaterTreatmentInput {
        dosing: d.dosing[..dosing].to_vec(),
        uv: d.uv.filter(|_| uv),
        ..d
    };
    let got = water_treatment(&input).unwrap_or_else(|e| panic!("{dosing} {uv}: {e}"));
    let doc = build(&got.texts);
    (got, doc)
}

#[test]
fn every_variant_builds_straight_and_clean() {
    for (dosing, uv) in [
        (0, false),
        (0, true),
        (1, false),
        (1, true),
        (2, false),
        (2, true),
    ] {
        let what = format!("dosing-{dosing}-uv-{uv}");
        let (got, doc) = plant(dosing, uv);
        dump(&got.texts, &what);
        assert_eq!(crooked(&doc), Vec::<String>::new(), "{what}");
        cabinet_is_clean(&doc, &what);
        relays_have_the_contacts(&got.texts, &what);
        assert_eq!(findings(&doc), Vec::<String>::new(), "{what}");
    }
}

#[test]
fn the_sizing_is_what_the_formulas_give() {
    let r = plant(2, true).0.report;
    assert!((r.filter_area_m2 - 2.0).abs() < 1e-9);
    assert!((r.backwash_m3h - 80.0).abs() < 1e-9);
    // 80 m3/h x 3 min + 20 m3/h x 2 min = 4.667 m3
    assert!((r.backwash_volume_m3 - 4.667).abs() < 0.001);
    // 999.1 x 9.80665 x 80/3600 x 10 / 0.65 = 3.35 kW, with 20 % margin 4.02: 5.5 kW.
    assert!((r.backwash_shaft_kw - 3.35).abs() < 0.01, "{r:?}");
    assert_eq!(r.backwash_motor_kw, 5.5);
    assert_eq!(r.dosing_lph, vec![4.0, 4.0]);
    assert!((r.uv_contact_s - 3.6).abs() < 1e-9);
}

#[test]
fn what_cannot_be_drawn_is_refused_in_words() {
    let d = WaterTreatmentInput::default();
    let dose = Dosing {
        dose_mg_l: 1.0,
        solution_g_l: 0.0,
    };
    for (input, word) in [
        (
            WaterTreatmentInput {
                flow_m3h: 0.0,
                ..d.clone()
            },
            "flow",
        ),
        (
            WaterTreatmentInput {
                flow_m3h: 900.0,
                ..d.clone()
            },
            "37 kW",
        ),
        (
            WaterTreatmentInput {
                dosing: vec![dose],
                ..d.clone()
            },
            "solution",
        ),
        (
            WaterTreatmentInput {
                uv: Some((20.0, 20.0)),
                ..d
            },
            "UV",
        ),
    ] {
        let e = water_treatment(&input).expect_err(word).to_string();
        assert!(e.contains(word), "{e}");
    }
}

const SERVICE: &str = "=WT+CAB-K81";
const WASH: &str = "=WT+CAB-K82";
const RINSE: &str = "=WT+CAB-K83";
const PUMP: &str = "=WT+CAB-K11";
const DOSING: &str = "=WT+CAB-K12";
const UV: &str = "=WT+CAB-K14";
const FAULT: &str = "=WT+CAB-K87";
const DIRTY: &str = "=WT+FLD-B2";
const LAMP: &str = "=WT+FLD-B3";

/// Everything on automatic, water and solution there, switched on, UV lamp ready after 10 s.
fn in_service() -> Vec<novo_sim::walkthrough::Step> {
    vec![
        op(0.0, "=WT+CAB-S112", true),
        op(0.0, "=WT+CAB-S122", true),
        op(0.0, "=WT+CAB-S132", true),
        op(0.0, "=WT+FLD-B1", true),
        op(0.0, "=WT+FLD-B4", true),
        op(0.2, "=WT+CAB-S90", true),
        coil(1.0, UV, true, "the UV lamp warms up"),
        coil(1.0, SERVICE, false, "no water before the lamp is ready"),
        op(10.0, LAMP, true),
        coil(11.0, SERVICE, true, "service"),
        coil(11.0, DOSING, true, "dosing with the flow"),
        coil(11.0, PUMP, false, "no backwash"),
    ]
}

#[test]
fn a_dirty_filter_is_backwashed_and_rinsed() {
    let (_, doc) = plant(2, true);
    let mut steps = in_service();
    steps.extend([
        op(12.0, DIRTY, true),
        coil(14.0, SERVICE, true, "a short peak does not count"),
        coil(19.0, SERVICE, false, "settling: everything closed"),
        coil(19.0, WASH, false, "settling: everything closed"),
        coil(19.0, DOSING, false, "no dosing outside service"),
        coil(24.0, WASH, true, "backwash"),
        coil(24.0, PUMP, true, "backwash pump"),
        op(100.0, DIRTY, false),
        coil(195.0, PUMP, true, "three minutes of backwash"),
        coil(205.0, PUMP, false, "backwash over"),
        coil(205.0, RINSE, true, "rinse"),
        coil(330.0, RINSE, false, "rinse over"),
        coil(330.0, SERVICE, true, "service again"),
        coil(330.0, FAULT, false, "no fault"),
    ]);
    walk(&doc, steps);
}

#[test]
fn a_filter_that_stays_dirty_is_a_fault_and_is_not_washed_again_by_itself() {
    let (_, doc) = plant(2, true);
    let mut steps = in_service();
    steps.extend([
        op(12.0, DIRTY, true),
        coil(330.0, FAULT, true, "the backwash did not clean it"),
        coil(345.0, SERVICE, true, "no endless backwash"),
        op(346.0, "=WT+CAB-S91", true),
        op(346.5, "=WT+CAB-S91", false),
        coil(347.0, FAULT, false, "reset"),
        coil(353.0, SERVICE, false, "after the reset it tries again"),
    ]);
    walk(&doc, steps);
}

#[test]
fn a_lost_uv_lamp_stops_delivery_until_the_reset() {
    let (_, doc) = plant(2, true);
    let mut steps = in_service();
    steps.extend([
        op(12.0, LAMP, false),
        coil(12.5, SERVICE, false, "no undisinfected water"),
        coil(12.5, FAULT, true, "UV fault"),
        op(14.0, LAMP, true),
        coil(15.0, SERVICE, false, "latched"),
        op(16.0, "=WT+CAB-S91", true),
        op(16.5, "=WT+CAB-S91", false),
        coil(17.0, SERVICE, true, "reset with a good lamp"),
    ]);
    walk(&doc, steps);
}

#[test]
fn an_empty_tank_stops_dosing_and_a_tripped_pump_ends_the_backwash() {
    let (_, doc) = plant(2, true);
    let mut steps = in_service();
    steps.extend([
        op(12.0, "=WT+FLD-B4", false),
        coil(12.5, DOSING, false, "nothing to dose"),
        coil(12.5, FAULT, true, "empty tank"),
        coil(12.5, SERVICE, true, "the water still flows"),
        op(13.0, "=WT+FLD-B4", true),
        coil(13.5, FAULT, false, "filled up"),
        op(14.0, "=WT+CAB-S92", true),
        op(14.5, "=WT+CAB-S92", false),
        coil(22.0, PUMP, true, "backwash by hand"),
        op(24.0, "=WT+CAB-Q11", true),
        coil(25.0, PUMP, false, "tripped"),
        coil(25.0, WASH, false, "backwash ended"),
        coil(25.0, FAULT, true, "pump fault"),
        coil(25.0, SERVICE, true, "back to service"),
    ]);
    walk(&doc, steps);
}

#[test]
fn a_pump_that_trips_while_filtering_is_reported_at_once() {
    let (_, doc) = plant(2, true);
    let mut steps = in_service();
    steps.extend([
        op(12.0, "=WT+CAB-Q11", true),
        coil(13.0, FAULT, true, "pump fault without a wash"),
        coil(13.0, SERVICE, true, "the water still flows"),
        op(14.0, DIRTY, true),
        coil(30.0, WASH, false, "no backwash with a tripped pump"),
        coil(30.0, SERVICE, true, "still in service"),
    ]);
    walk(&doc, steps);
}

#[test]
fn without_uv_and_dosing_the_filter_runs_at_once() {
    let (_, doc) = plant(0, false);
    walk(
        &doc,
        vec![
            op(0.0, "=WT+FLD-B1", true),
            op(0.2, "=WT+FLD-B20", true),
            coil(1.0, SERVICE, true, "service from the run command"),
            coil(1.0, FAULT, false, "no fault for parts it does not have"),
            op(2.0, "=WT+FLD-B1", false),
            coil(2.5, SERVICE, false, "no raw water"),
        ],
    );
}

/// PW-B-124 and PW-B-125: on Hand, no pump restarts by itself when the emergency stop is released,
/// a motor breaker is switched on again or a supply returns.
#[test]
fn a_pump_on_hand_waits_for_start_after_every_stop() {
    let (_, doc) = plant(2, false);
    for n in 11..14 {
        let motor = format!("=WT+CAB-K{n}");
        let motor = motor.as_str();
        let breaker = format!("=WT+CAB-Q{n}");
        let mut steps = vec![
            op(0.0, "=WT+FLD-B1", true),
            op(0.0, &format!("=WT+CAB-S{n}1"), true),
        ];
        let mut t = 0.0;
        let start = |steps: &mut Vec<_>, t: f64| {
            steps.push(op(t, "=WT+CAB-S61", true));
            steps.push(op(t + 0.1, "=WT+CAB-S61", false));
        };
        start(&mut steps, 0.4);
        steps.push(coil(0.8, motor, true, "Start runs it"));
        for cause in ["=WT+CAB-S01", breaker.as_str(), "=WT+CAB-Q0", "=WT+CAB-Q10"] {
            t += 2.0;
            steps.extend([
                op(t, cause, true),
                coil(t + 0.4, motor, false, "stopped"),
                op(t + 0.6, cause, false),
                coil(t + 1.0, motor, false, "it does not restart by itself"),
                op(t + 1.2, "=WT+CAB-S60", true),
                op(t + 1.3, "=WT+CAB-S60", false),
                coil(t + 1.5, motor, false, "reset alone"),
            ]);
            start(&mut steps, t + 1.6);
            steps.push(coil(t + 1.9, motor, true, "Start runs it again"));
        }
        walk(&doc, steps);
    }
}

/// PW-B-131's case: a Start or reset button held or stuck down through a stop restarts nothing.
#[test]
fn a_held_button_restarts_no_pump() {
    let (_, doc) = plant(2, false);
    for cause in ["=WT+CAB-S01", "=WT+CAB-Q11", "=WT+CAB-Q0", "=WT+CAB-Q10"] {
        for stuck in ["=WT+CAB-S61", "=WT+CAB-S60"] {
            let motor = "=WT+CAB-K11";
            let button = |t: f64, b: &str, down: bool| op(t, &format!("=WT+CAB-{b}"), down);
            let mut steps = vec![op(0.0, "=WT+FLD-B1", true), op(0.0, "=WT+CAB-S111", true)];
            steps.extend([button(3.0, "S61", true), button(3.1, "S61", false)]);
            steps.push(coil(3.0 + 0.8, motor, true, "running"));
            let t = 3.0 + 0.8;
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
            steps.push(coil(t + 2.6, motor, false, "a held button starts nothing"));
            // A Start contact stuck closed stays useless; a held reset leaves Start alone.
            if stuck.ends_with("S60") && cause != "=WT+CAB-Q11" {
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

/// PW-A-095: the lamp ready contact, the run command of the plant control and
/// the reactor stand at `+FLD`, so the device list must not call them cabinet parts.
#[test]
fn switches_and_the_reactor_in_the_field_are_said_to_be_there() {
    let (got, _) = plant(2, true);
    let blocks: Vec<&str> = got.texts.devices.split("[[device]]").collect();
    for tag in ["+FLD-B3\"", "+FLD-B20\"", "+FLD-E"] {
        let block = blocks.iter().find(|b| b.contains(tag)).expect(tag);
        assert!(
            block.contains("\"mounting_site\" = \"field\""),
            "{tag}: {block}"
        );
    }
}
