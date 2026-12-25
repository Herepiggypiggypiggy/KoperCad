//! What the instrumentation lessons quote, worked by the same engine the PLC kit uses. Every test
//! also checks that the lesson still says the value, so an edit of either side fails.

use novo_examples::analog::{
    AnalogCard, Barrier, BarrierLoop, Calibration, Entity, HART_MIN_OHM, HART_RESISTOR_OHM,
    InjectLoop, Reading, Signal, counts,
};

const SCALING: &str = include_str!("../../../../../assets/lessons/instr-scaling/lesson.toml");
const CALIBRATION: &str =
    include_str!("../../../../../assets/lessons/instr-calibration/lesson.toml");
const HART: &str = include_str!("../../../../../assets/lessons/instr-hart-barrier/lesson.toml");

fn says(text: &str, what: &str) {
    assert!(text.contains(what), "the lesson no longer says `{what}`");
}

#[test]
fn scaling_lesson_quotes_the_raw_values() {
    assert_eq!(counts(Signal::Current, 8.0), 6912);
    says(SCALING, "6912");
    assert_eq!(20736.0 / 27648.0 * 10.0, 7.5);
    says(SCALING, "7.5 bar");
}

#[test]
fn scaling_lesson_quotes_the_wrong_range_and_wire_break() {
    let half = counts(Signal::Current, 12.0);
    assert_eq!(
        16.0 * f64::from(u32::try_from(half).unwrap()) / 27648.0,
        8.0
    );
    says(SCALING, "half of 16 bar: 8 bar");
    let l = InjectLoop {
        signal: Signal::Current,
        card: AnalogCard::SiemensAi8UiHf,
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        alarm_low: None,
        alarm_high: None,
    };
    assert_eq!(l.inject(0.0).counts, -32768);
    says(SCALING, "-32768");
    says(SCALING, "1.185 mA");
}

#[test]
fn calibration_lesson_quotes_the_limits_the_zero_shift_and_the_hysteresis() {
    let c = Calibration {
        tag: "B6".into(),
        signal: Signal::Current,
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        tolerance_pct: 0.5,
    };
    let e = c.expected().unwrap();
    assert!((e[2].min - 11.92).abs() < 1e-9 && (e[2].max - 12.08).abs() < 1e-9);
    says(CALIBRATION, "11.92 to 12.08 mA");
    let shifted: Vec<Reading> = e
        .iter()
        .map(|p| Reading {
            percent: p.percent,
            up: Some(p.output + 0.16),
            down: Some(p.output + 0.16),
        })
        .collect();
    let a = c.assess(&shifted).unwrap();
    assert!((a.zero_pct.unwrap() - 1.0).abs() < 1e-9);
    says(CALIBRATION, "1 % of span");
    let split = [Reading {
        percent: 50.0,
        up: Some(12.10),
        down: Some(11.90),
    }];
    let h = c.assess(&split).unwrap().rows[0].hysteresis_pct.unwrap();
    assert!((h - 1.25).abs() < 1e-9);
    says(CALIBRATION, "1.25 %");
}

#[test]
fn hart_and_barrier_lesson_quotes_the_loop_figures() {
    assert_eq!(HART_MIN_OHM, 230.0);
    says(HART, "230 to 1100 Ω");
    assert_eq!(HART_RESISTOR_OHM * 0.022, 5.5);
    says(HART, "5.5 V");
    let barrier = BarrierLoop {
        tag: "B6".into(),
        barrier: Barrier::Z787F,
        supply_v: 24.0,
        tolerance_pct: 5.0,
        loop_max_ma: 22.0,
        tx_min_v: 12.0,
        length_m: 100.0,
        mm2: 0.75,
        card_ohm: 67.0,
        cable_pf_per_m: 200.0,
        cable_uh_per_m: 1.0,
        co_nf: None,
        lo_uh: None,
        tx: Entity::default(),
    };
    let r = barrier.evaluate().unwrap();
    assert!((r.device_v - 12.8).abs() < 0.05, "{}", r.device_v);
    says(HART, "12.8 V");
    says(HART, "341 Ω");
    says(HART, "Uo is 28 V");
}
