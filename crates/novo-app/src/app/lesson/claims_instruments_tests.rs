//! What the instrumentation lessons quote, worked by the same engine the PLC kit uses. Every test
//! also checks that the lesson still says the value, so an edit of either side fails.

use novo_examples::analog::{
    AnalogCard, Barrier, BarrierLoop, Calibration, Entity, HART_MIN_OHM, HART_RESISTOR_OHM,
    InjectLoop, Limit, OnStop, OutputCard, Position, Reading, Setpoint, SetpointList,
    SetpointRange, Signal, Valve, counts, valve_rows,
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
    assert_eq!(HART_MIN_OHM, 250.0);
    says(HART, "250 to 1000 Ω");
    assert_eq!(HART_RESISTOR_OHM * 0.022, 5.5);
    says(HART, "5.5 V");
    let barrier = BarrierLoop {
        tag: "B6".into(),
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
        co_nf: None,
        lo_uh: None,
        tx: Entity::default(),
    };
    let r = barrier.evaluate().unwrap();
    assert!((r.device_v - 12.6).abs() < 0.05, "{}", r.device_v);
    says(HART, "12.6 V");
    says(HART, "350 Ω");
    says(HART, "Uo is 28 V (estimate)");
}

const SETPOINTS: &str = include_str!("../../../../../assets/lessons/instr-setpoints/lesson.toml");
const VALVE: &str = include_str!("../../../../../assets/lessons/instr-valve-fail/lesson.toml");

#[test]
fn setpoint_lesson_quotes_the_raw_value_reset_and_wire_break() {
    let point = |limit, value| Setpoint {
        tag: "B6".into(),
        limit,
        value,
        hysteresis: 0.1,
        delay_s: 0.0,
        trip: false,
    };
    let list = SetpointList {
        ranges: vec![SetpointRange {
            tag: "B6".into(),
            low: 0.0,
            high: 10.0,
            unit: "bar".into(),
            signal: Signal::Current,
            accuracy_pct: None,
        }],
        setpoints: vec![point(Limit::Low, 2.0), point(Limit::High, 7.5)],
    };
    let rows = list.rows().unwrap();
    assert_eq!(rows[1].counts, 20736);
    says(SETPOINTS, "20736");
    assert!((rows[1].reset - 7.4).abs() < 1e-9);
    says(SETPOINTS, "7.4 bar");
    assert!(rows[1].checks.iter().any(|c| c.1.contains("broken wire")));
    assert!(!rows[0].checks.iter().any(|c| c.1.contains("broken wire")));
    says(SETPOINTS, "low alarm fires");
}

#[test]
fn valve_lesson_quotes_the_split_range_and_the_fail_position() {
    let valve = Valve {
        tag: "A".into(),
        signal: Signal::Current,
        positioner_v: 8.0,
        positioner_ohm: 10_000.0,
        cable_m: 20.0,
        mm2: 0.75,
        fail: Position::Closed,
        wanted: Position::Open,
        on_stop: OnStop::Zero,
        range: (0.0, 50.0),
    };
    let rows = valve_rows(&[valve], &OutputCard::default()).unwrap();
    assert_eq!(rows[0].counts[1], 6912);
    says(VALVE, "6912");
    assert!(
        rows[0]
            .checks
            .iter()
            .any(|c| c.1.contains("goes closed, the process wants it open"))
    );
    says(VALVE, "It closes: the cooling stops");
}
