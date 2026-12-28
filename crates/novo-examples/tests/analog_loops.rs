//! Analog loop wizard: the budgets against hand calculations, and the drawn project builds.
//!
//! Copper is IEC 60228 class 5 (0.75 mm2 = 26.0 ohm/km at 20 C); the loops below are worked by hand
//! next to each assertion.

use novo_core::Document;
use novo_examples::analog::{
    AnalogCard, AnalogProject, Isolator, Level, LoopSpec, Rtd, SIEMENS_AI_MANUAL, Setup, Signal,
    Tc, Wiring, evaluate,
};
use novo_examples::spec_validate::validate;

fn setup() -> Setup {
    Setup {
        ambient_c: 20.0,
        panel_m: 0.0,
        card: AnalogCard::Generic,
        isolator: Isolator::Generic,
        ..Setup::default()
    }
}

fn two_wire(length_m: f64) -> LoopSpec {
    LoopSpec {
        name: "Level".into(),
        signal: Signal::Current,
        wiring: Wiring::Two,
        isolated: false,
        length_m,
        mm2: 0.75,
        low: 0.0,
        high: 5.0,
        unit: "m".into(),
    }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} is not {b}");
}

#[test]
fn a_two_wire_loop_leaves_the_transmitter_its_voltage() {
    let r = evaluate(&two_wire(200.0), &setup()).unwrap();
    // wire 2 x 200 m x 0.026 = 10.4 ohm; loop 10.4 + 250 (card, estimate) = 260.4 ohm
    close(r.wire_ohm, 10.4);
    close(r.burden_ohm, 260.4);
    // supply 24 V - 10 % = 21.6 V; at 22 mA: 21.6 - 0.022 x 260.4 = 15.871 V
    close(r.device_v.unwrap(), 15.8712);
    // (21.6 - 12) / 0.022 = 436.36 ohm; (436.36 - 250) / 0.052 = 3583.9 m
    assert!(
        (r.max_length_m.unwrap() - 3583.9).abs() < 0.1,
        "{:?}",
        r.max_length_m
    );
    assert_eq!(r.worst(), Level::Ok);
}

#[test]
fn a_maker_card_has_a_smaller_burden() {
    let s = Setup {
        card: AnalogCard::SiemensAi8UiHf,
        ..setup()
    };
    // 25 + 42 = 67 ohm (data sheet 6ES7531-7NF00-0AB0): 10.4 + 67 = 77.4 ohm, 21.6 - 1.7028
    let r = evaluate(&two_wire(200.0), &s).unwrap();
    close(r.burden_ohm, 77.4);
    close(r.device_v.unwrap(), 19.8972);
}

#[test]
fn an_isolator_feeds_the_field_and_drives_the_card() {
    let s = Setup {
        card: AnalogCard::SiemensAi8UiHf,
        isolator: Isolator::PhoenixRpss,
        panel_m: 3.0,
        ..setup()
    };
    let l = LoopSpec {
        isolated: true,
        ..two_wire(200.0)
    };
    let r = evaluate(&l, &s).unwrap();
    // field: 19.5 V from the repeater supply - 0.022 x 10.4 = 19.2712 V
    close(r.device_v.unwrap(), 19.2712);
    // output side: 2 x 3 m x 0.026 = 0.156 ohm + 67 ohm, limit 600 ohm
    close(r.output_ohm.unwrap(), 67.156);
    assert_eq!(r.worst(), Level::Ok);
}

#[test]
fn a_run_that_is_too_long_fails_and_says_how_far_it_reaches() {
    let r = evaluate(&two_wire(4000.0), &setup()).unwrap();
    assert_eq!(r.worst(), Level::Fail);
    let text = r.report();
    assert!(text.contains("3583 m"), "{text}");
}

#[test]
fn temperature_raises_the_copper_resistance() {
    let s = Setup {
        ambient_c: 40.0,
        ..setup()
    };
    // 10.4 x (1 + 0.00393 x 20) = 11.21744 ohm
    close(evaluate(&two_wire(200.0), &s).unwrap().wire_ohm, 11.21744);
}

fn voltage(wiring: Wiring) -> LoopSpec {
    LoopSpec {
        signal: Signal::Voltage,
        wiring,
        ..two_wire(100.0)
    }
}

#[test]
fn a_three_wire_voltage_signal_is_shifted_by_the_shared_return() {
    // one core 0.1 km x 26 = 2.6 ohm; 30 mA supply current, 0.1 mA signal into 100 kohm:
    // (0.030 - 0.0001) x 2.6 = 0.07774 V = 0.7774 % of 10 V
    let r = evaluate(&voltage(Wiring::Three), &setup()).unwrap();
    close(r.cable_error_v.unwrap(), 0.07774);
    assert_eq!(r.worst(), Level::Warn);
}

#[test]
fn a_four_wire_voltage_signal_only_drops_its_own_current() {
    // -0.0001 A x 5.2 ohm = -0.00052 V
    let r = evaluate(&voltage(Wiring::Four), &setup()).unwrap();
    close(r.cable_error_v.unwrap(), -0.00052);
}

#[test]
fn a_two_wire_transmitter_cannot_give_a_voltage() {
    let e = evaluate(&voltage(Wiring::Two), &setup()).unwrap_err();
    assert!(e.0.contains("2-wire"), "{e}");
}

#[test]
fn a_four_wire_current_output_is_limited_by_its_load() {
    let l = LoopSpec {
        wiring: Wiring::Four,
        ..two_wire(200.0)
    };
    let s = Setup {
        tx_max_load_ohm: 200.0,
        ..setup()
    };
    // 260.4 ohm on an output rated 200 ohm
    let r = evaluate(&l, &s).unwrap();
    assert_eq!(r.device_v, None);
    assert_eq!(r.worst(), Level::Fail);
}

#[test]
fn accuracy_adds_up_as_root_sum_square_and_as_worst_case() {
    // transmitter 0.25 %, generic card 0.3 %: rss 0.3905 %, sum 0.55 %; span 5 m
    let r = evaluate(&two_wire(200.0), &setup()).unwrap();
    close(r.accuracy_rss_pct, 0.390512);
    close(r.accuracy_worst_pct, 0.55);
}

fn every_kind() -> AnalogProject {
    let mut loops = Vec::new();
    for signal in [Signal::Current, Signal::Voltage] {
        for wiring in [Wiring::Two, Wiring::Three, Wiring::Four] {
            for isolated in [false, true] {
                if signal == Signal::Voltage && wiring == Wiring::Two {
                    continue;
                }
                loops.push(LoopSpec {
                    name: format!("Loop {}", loops.len() + 1),
                    signal,
                    wiring,
                    isolated,
                    ..two_wire(50.0)
                });
            }
        }
    }
    AnalogProject {
        loops,
        setup: setup(),
        ..AnalogProject::default()
    }
}

#[test]
fn every_wiring_draws_a_project_that_validates_and_builds() {
    for both_ends in [false, true] {
        let mut p = every_kind();
        p.setup.shield_both_ends = both_ends;
        let spec = p.build_spec().unwrap();
        assert_eq!(validate(&spec), vec![]);
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    }
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let none = AnalogProject::default();
    assert!(none.generate().unwrap_err().0.contains("at least one loop"));
    let mut p = every_kind();
    p.loops[0].mm2 = 0.6;
    assert!(p.generate().unwrap_err().0.contains("cross section"));
    let mut p = every_kind();
    p.loops[0].high = p.loops[0].low;
    assert!(p.generate().unwrap_err().0.contains("range"));
}

#[test]
fn the_wire_break_limit_comes_from_the_card_or_the_user() {
    let project = |card, wire_break_ma| AnalogProject {
        setup: Setup {
            card,
            wire_break_ma,
            ..setup()
        },
        loops: vec![two_wire(50.0)],
        ..AnalogProject::default()
    };
    let generic = project(AnalogCard::Generic, 0.0).report().unwrap();
    assert!(generic.contains("broken wire below 3.6 mA (estimate"));
    let siemens = project(AnalogCard::SiemensAi8UiHf, 0.0).report().unwrap();
    assert!(siemens.contains("broken wire below 1.185 mA (card manual default"));
    assert!(siemens.contains(SIEMENS_AI_MANUAL));
    let own = project(AnalogCard::SiemensAi8UiHf, 3.6).report().unwrap();
    assert!(own.contains("broken wire below 3.6 mA (your figure)"));
    assert!(!own.contains(SIEMENS_AI_MANUAL));
    assert!(project(AnalogCard::Generic, 5.0).report().is_err());
}

fn temperature(signal: Signal, wiring: Wiring, length_m: f64) -> LoopSpec {
    LoopSpec {
        signal,
        wiring,
        low: 0.0,
        high: 200.0,
        unit: "C".into(),
        ..two_wire(length_m)
    }
}

fn rtd_card() -> Setup {
    Setup {
        card: AnalogCard::SiemensAi8RtdTc,
        ..setup()
    }
}

#[test]
fn rtd_lead_resistance_follows_the_connection() {
    let pt100 = Signal::Rtd(Rtd::Pt100);
    // 100 m x 0.026 ohm = 2.6 ohm a core. 2-wire: 5.2 / 0.385 = 13.51 K
    let r = evaluate(&temperature(pt100, Wiring::Two, 100.0), &setup()).unwrap();
    assert!(r.report().contains("lead error 13.51 K"));
    assert_eq!(r.worst(), Level::Fail);
    // 3-wire, cores 2 % apart: 2.6 x 0.02 / 0.385 = 0.14 K
    let r = evaluate(&temperature(pt100, Wiring::Three, 100.0), &setup()).unwrap();
    assert!(r.report().contains("lead error 0.14 K"));
    assert_eq!(r.worst(), Level::Ok);
    // 4-wire: nothing; sensor 1.5 K and card 1.0 K give 1.80 K and 2.50 K
    let r = evaluate(&temperature(pt100, Wiring::Four, 100.0), &setup()).unwrap();
    assert!(r.report().contains("about 1.80 K, worst case 2.50 K"));
    // a Pt1000 is ten times less sensitive to its leads: 5.2 / 3.85 = 1.35 K
    let pt1000 = Signal::Rtd(Rtd::Pt1000);
    let r = evaluate(&temperature(pt1000, Wiring::Two, 100.0), &setup()).unwrap();
    assert!(r.report().contains("lead error 1.35 K"));
}

#[test]
fn the_siemens_temperature_card_has_its_own_limits() {
    let pt100 = Signal::Rtd(Rtd::Pt100);
    let two = evaluate(&temperature(pt100, Wiring::Two, 1.0), &rtd_card()).unwrap();
    assert!(two.report().contains("only for PTC"));
    let far = evaluate(&temperature(pt100, Wiring::Four, 250.0), &rtd_card()).unwrap();
    assert_eq!(far.worst(), Level::Fail);
    let k = Signal::Thermocouple(Tc::K);
    // card 2.4 K, internal cold junction 6 K, sensor 1.5 K: sum 9.90 K
    let r = evaluate(&temperature(k, Wiring::Two, 20.0), &rtd_card()).unwrap();
    assert!(r.report().contains("worst case 9.90 K"));
    let long = evaluate(&temperature(k, Wiring::Two, 60.0), &rtd_card()).unwrap();
    assert_eq!(long.worst(), Level::Fail);
    let hf = Setup {
        card: AnalogCard::SiemensAi8UiHf,
        ..setup()
    };
    let r = evaluate(&temperature(k, Wiring::Two, 20.0), &hf).unwrap();
    assert!(r.report().contains("has no resistance thermometer"));
}

#[test]
fn a_temperature_sensor_has_no_isolator_and_a_thermocouple_two_wires() {
    let mut l = temperature(Signal::Rtd(Rtd::Pt100), Wiring::Three, 10.0);
    l.isolated = true;
    assert!(evaluate(&l, &setup()).is_err());
    let l = temperature(Signal::Thermocouple(Tc::J), Wiring::Three, 10.0);
    assert!(evaluate(&l, &setup()).is_err());
}

#[test]
fn every_temperature_sensor_draws_a_project_that_builds() {
    let mut loops = Vec::new();
    for (i, (signal, wiring)) in [
        (Signal::Rtd(Rtd::Pt100), Wiring::Three),
        (Signal::Current, Wiring::Two),
        (Signal::Rtd(Rtd::Pt100), Wiring::Four),
        (Signal::Rtd(Rtd::Pt1000), Wiring::Two),
        (Signal::Thermocouple(Tc::K), Wiring::Two),
        (Signal::Rtd(Rtd::Pt100), Wiring::Three),
        (Signal::Rtd(Rtd::Pt100), Wiring::Three),
    ]
    .into_iter()
    .enumerate()
    {
        let mut l = temperature(signal, wiring, 30.0);
        l.name = format!("T{i}");
        loops.push(l);
    }
    for card in [AnalogCard::Generic, AnalogCard::SiemensAi8RtdTc] {
        let project = AnalogProject {
            setup: Setup { card, ..setup() },
            loops: loops.clone(),
            ..AnalogProject::default()
        };
        let spec = project.build_spec().unwrap();
        assert_eq!(validate(&spec), vec![]);
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
        // Two channels of one card never share a terminal, with two terminals each too.
        let index = novo_plc::PlcIndex::build(doc.project(), &novo_plc::FromKey);
        let shared: Vec<String> = index
            .issues()
            .iter()
            .filter(|i| matches!(i, novo_plc::Issue::SharedTerminal { .. }))
            .map(|i| i.message(doc.project()))
            .collect();
        assert_eq!(shared, Vec::<String>::new());
    }
}

#[test]
fn every_wired_channel_carries_its_loop_name_and_no_pin_is_left_open() {
    let loop_of = |name: &str, signal: &str, wiring: &str| {
        let (signal, wiring) = LoopSpec::words(signal, wiring).unwrap();
        LoopSpec {
            name: name.into(),
            signal,
            wiring,
            isolated: false,
            length_m: 20.0,
            mm2: 0.75,
            low: 0.0,
            high: 100.0,
            unit: "%".into(),
        }
    };
    let project = AnalogProject {
        loops: vec![
            loop_of("TT101", "pt100", "3"),
            loop_of("TT102", "pt1000", "4"),
            loop_of("TE103", "tc_k", "2"),
            loop_of("PT104", "ma", "2"),
        ],
        ..AnalogProject::default()
    };
    let spec = project.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let index = novo_plc::PlcIndex::build(doc.project(), &novo_plc::FromKey);
    let wired: Vec<String> = index
        .io_rows(doc.project())
        .into_iter()
        .filter(|r| !r.spare)
        .map(|r| r.signal)
        .collect();
    for name in ["TT101", "TT102", "TE103", "PT104"] {
        assert!(wired.iter().any(|s| s == name), "{name}: {wired:?}");
    }
    assert_eq!(wired.len(), 6, "{wired:?}");
}

#[test]
fn two_loops_of_one_name_are_refused() {
    let (signal, wiring) = LoopSpec::words("ma", "2").unwrap();
    let one = LoopSpec {
        name: "PT101".into(),
        signal,
        wiring,
        isolated: false,
        length_m: 20.0,
        mm2: 0.75,
        low: 0.0,
        high: 100.0,
        unit: "bar".into(),
    };
    let project = AnalogProject {
        loops: vec![one.clone(), one],
        ..AnalogProject::default()
    };
    let why = project.check().unwrap_err().to_string();
    assert!(why.contains("PT101"), "{why}");
}
