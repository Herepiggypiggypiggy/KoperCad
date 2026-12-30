//! The instrument list: its checks, its pages, and that the generated project builds.

use novo_core::Document;
use novo_examples::analog::{
    AnalogCard, Calibration, Instrument, InstrumentList, IoLinkPort, Level, LoopSpec, Measured,
    Reading, Rtd, Scaling, Signal, Wiring, chain, check_ports, counts, ports_report,
};
use novo_examples::spec_validate::validate;

fn instrument(tag: &str, signal: Signal, wiring: Wiring) -> Instrument {
    Instrument {
        tag: tag.into(),
        service: "Tank 1 outlet".into(),
        measured: Measured::Temperature,
        spec: LoopSpec {
            name: String::new(),
            signal,
            wiring,
            isolated: false,
            length_m: 50.0,
            mm2: 0.75,
            low: 0.0,
            high: 100.0,
            unit: "C".into(),
        },
        maker: String::new(),
        model: String::new(),
        source: String::new(),
        accuracy_pct: None,
        tx_min_v: None,
        hart: false,
        scaling: Scaling::default(),
    }
}

fn list(n: usize) -> InstrumentList {
    let mut l = InstrumentList::default();
    l.setup.card = AnalogCard::Generic;
    l.instruments = (0..n)
        .map(|k| {
            let (signal, wiring) = match k % 3 {
                0 => (Signal::Current, Wiring::Two),
                1 => (Signal::Voltage, Wiring::Three),
                _ => (Signal::Rtd(Rtd::Pt100), Wiring::Three),
            };
            instrument(&format!("TT{}", 101 + k), signal, wiring)
        })
        .collect();
    l
}

#[test]
fn each_instrument_is_checked_with_its_own_data_sheet_voltage() {
    let mut l = list(1);
    // 2 x 50 m x 0.026 ohm/m x 1.059 (35 C) + 250 card + panel; at 22 mA about 15.9 V is left.
    assert_eq!(l.check().unwrap()[0].worst(), Level::Ok);
    l.instruments[0].tx_min_v = Some(18.0);
    assert_eq!(l.check().unwrap()[0].worst(), Level::Fail);
}

#[test]
fn the_list_refuses_what_it_cannot_use() {
    let mut l = list(2);
    l.instruments[1].tag = "TT101".into();
    assert!(l.check().unwrap_err().to_string().contains("twice"));
    let mut l = list(1);
    l.instruments[0].source = "www.example.com".into();
    assert!(l.check().is_err());
    assert!(InstrumentList::default().check().is_err());
}

#[test]
fn pages_are_list_then_data_sheets_then_loop_diagrams() {
    let l = list(5);
    let p = l.project().unwrap();
    let titles: Vec<&str> = p.sheets.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Instrument list 1",
            "Loop supply 1",
            "Data sheet TT101",
            "Data sheet TT102",
            "Data sheet TT103",
            "Data sheet TT104",
            "Data sheet TT105",
            "Scaling TT101",
            "Scaling TT102",
            "Scaling TT104",
            "Scaling TT105",
            "Calibration TT101",
            "Calibration TT102",
            "Calibration TT103",
            "Calibration TT104",
            "Calibration TT105",
        ]
    );
    // 16 sheets, incoming, 24 V, card supplies: the first loop page is 20.
    let spec = p.build_spec().unwrap();
    assert!(spec.example.pages[19].title.starts_with("Analog loops 1"));
    let first = &p.sheets[2].texts;
    assert!(first.iter().any(|t| t.2 == "page 20"), "{first:?}");
}

#[test]
fn a_list_longer_than_a_page_continues_on_the_next() {
    let p = list(30).project().unwrap();
    assert_eq!(p.sheets[0].title, "Instrument list 1");
    assert_eq!(p.sheets[1].title, "Instrument list 2");
    assert_eq!(p.sheets.len(), 84);
}

#[test]
fn the_generated_project_is_valid_and_builds() {
    let spec = list(4).project().unwrap().build_spec().unwrap();
    let problems = validate(&spec);
    assert!(problems.is_empty(), "{problems:?}");
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let mut terminals = std::collections::BTreeSet::new();
    let mut channels = 0;
    for symbol in project.symbols() {
        if symbol.properties.contains_key(novo_plc::card::CHANNEL) {
            channels += 1;
            for pin in &symbol.pins {
                assert!(
                    terminals.insert((symbol.device(), pin.name.clone())),
                    "two channels of one card are on terminal {}",
                    pin.name
                );
            }
        }
    }
    assert!(channels > 1, "{channels} channels");
}

#[test]
fn csv_guards_formulas() {
    let mut l = list(1);
    l.instruments[0].service = "=cmd".into();
    let csv = l.csv().unwrap();
    assert!(csv.contains(",'=cmd,"), "{csv}");
    assert_eq!(csv.lines().count(), 2);
}

/// 0 to 100 C on 4-20 mA: 4 mA = 0 counts, 12 mA = 13824, 20 mA = 27648; the manual's limits
/// are 32511 counts (22.81 mA) and -4864 counts (1.185 mA).
#[test]
fn counts_follow_the_manual_ranges() {
    assert_eq!(counts(Signal::Current, 4.0), 0);
    assert_eq!(counts(Signal::Current, 12.0), 13824);
    assert_eq!(counts(Signal::Current, 20.0), 27648);
    assert_eq!(counts(Signal::Current, 22.81), 32504);
    assert_eq!(counts(Signal::Current, 22.9), 32767);
    assert_eq!(counts(Signal::Current, 1.185), -4864);
    assert_eq!(counts(Signal::Current, 1.0), -32768);
    assert_eq!(counts(Signal::Voltage, 5.0), 13824);
}

fn checked(s: Scaling) -> Vec<(Level, String)> {
    chain(Signal::Current, AnalogCard::Generic, (0.0, 100.0), "C", &s)
        .unwrap()
        .checks
}

#[test]
fn a_wrong_program_range_is_found_with_its_error() {
    let c = checked(Scaling {
        plc_high: Some(150.0),
        ..Scaling::default()
    });
    assert_eq!(c[0].0, Level::Fail);
    // at 100 % the program reads 150 instead of 100
    assert!(c[0].1.contains("50.0000 C"), "{}", c[0].1);
    assert_eq!(checked(Scaling::default())[0].0, Level::Ok);
}

#[test]
fn sensor_limits_operating_point_and_alarms_are_checked() {
    let c = checked(Scaling {
        sensor_low: Some(-50.0),
        sensor_high: Some(50.0),
        normal: Some(10.0),
        alarm_high: Some(100.0),
        ..Scaling::default()
    });
    let levels: Vec<Level> = c.iter().map(|x| x.0).collect();
    assert_eq!(levels, [Level::Ok, Level::Fail, Level::Warn, Level::Fail]);
    let c = checked(Scaling {
        sensor_low: Some(-1000.0),
        sensor_high: Some(1000.0),
        ..Scaling::default()
    });
    assert!(c[1].1.contains("20.0 : 1"), "{}", c[1].1);
    assert_eq!(c[1].0, Level::Warn);
}

#[test]
fn a_temperature_sensor_has_no_program_scaling() {
    let s = Scaling::default();
    assert!(
        chain(
            Signal::Rtd(Rtd::Pt100),
            AnalogCard::Generic,
            (0.0, 100.0),
            "C",
            &s
        )
        .is_none()
    );
}

fn calibration() -> Calibration {
    Calibration {
        tag: "PT101".into(),
        signal: Signal::Current,
        low: 0.0,
        high: 10.0,
        unit: "bar".into(),
        tolerance_pct: 0.5,
    }
}

fn reading(percent: f64, up: f64, down: f64) -> Reading {
    Reading {
        percent,
        up: Some(up),
        down: Some(down),
    }
}

/// 0.5 % of the 16 mA span is 0.08 mA: at 50 % the output is 12 mA, 11.92 to 12.08.
#[test]
fn the_sheet_gives_expected_current_and_limits() {
    let e = calibration().expected().unwrap();
    assert_eq!(e.len(), 5);
    assert_eq!((e[2].input, e[2].output), (5.0, 12.0));
    assert!((e[2].min - 11.92).abs() < 1e-9 && (e[2].max - 12.08).abs() < 1e-9);
}

#[test]
fn a_zero_shift_fails_and_says_to_adjust_the_zero() {
    let shifted: Vec<Reading> = [0.0, 25.0, 50.0, 75.0, 100.0]
        .iter()
        .map(|p| {
            let v = 4.0 + 0.16 * p + 0.16;
            reading(*p, v, v)
        })
        .collect();
    let a = calibration().assess(&shifted).unwrap();
    assert_eq!(a.verdict, Level::Fail);
    // 0.16 mA of 16 mA = 1 % of span
    assert!((a.zero_pct.unwrap() - 1.0).abs() < 1e-9);
    assert!(a.span_pct.unwrap().abs() < 1e-9);
    assert!(a.notes.iter().any(|n| n.contains("zero")), "{:?}", a.notes);
    assert!(!a.notes.iter().any(|n| n.contains("adjust the span")));
}

#[test]
fn good_readings_pass_and_too_few_points_are_said() {
    let a = calibration()
        .assess(&[reading(0.0, 4.01, 4.0), reading(100.0, 20.01, 20.0)])
        .unwrap();
    assert_eq!(a.verdict, Level::Warn);
    assert!(a.notes[0].contains("2 of the 5"), "{:?}", a.notes);
    assert!(calibration().assess(&[]).is_err());
    let twice = [reading(0.0, 4.0, 4.0), reading(0.0, 4.0, 4.0)];
    assert!(calibration().assess(&twice).is_err());
}

/// Two-wire at 22 mA, three-wire voltage with 30 mA of its own, an RTD nothing: 0.052 A.
#[test]
fn the_supply_summary_adds_the_draw_and_finds_the_lowest_supply() {
    let l = list(3);
    let t = l.supply_table().unwrap();
    assert_eq!(t[0].draw_ma, 22.0);
    assert_eq!(t[1].draw_ma, 30.0);
    assert_eq!(t[2].draw_ma, 0.0);
    assert!(t[2].burden_ohm.is_none());
    assert!((l.supply_current_a().unwrap() - 0.052).abs() < 1e-9);
    // At the lowest supply the margin is exactly zero.
    let mut at = l.clone();
    at.setup.supply_v = t[0].needed_supply_v.unwrap();
    let margin = at.supply_table().unwrap()[0].margin_v.unwrap();
    assert!(margin.abs() < 1e-9, "{margin}");
    assert!(l.report().unwrap().contains("Loops draw 0.052 A"));
}

/// Planning card 250 ohm + 3 m panel: already above 230 ohm. The Siemens card's 67 ohm is not,
/// and 250 ohm more at 22 mA costs 5.5 V.
#[test]
fn hart_needs_enough_loop_resistance() {
    let mut l = list(1);
    l.instruments[0].hart = true;
    let r = &l.check().unwrap()[0];
    assert_eq!(r.worst(), Level::Ok, "{:?}", r.checks);
    l.setup.card = AnalogCard::SiemensAi8UiHf;
    let r = &l.check().unwrap()[0];
    assert_eq!(r.worst(), Level::Warn);
    assert!(
        r.checks.iter().any(|c| c.1.contains("250 ohm resistor")),
        "{:?}",
        r.checks
    );
    // With a transmitter that needs 15 V the resistor leaves too little.
    l.instruments[0].tx_min_v = Some(15.0);
    assert_eq!(l.check().unwrap()[0].worst(), Level::Fail);
    l.instruments[0].spec.signal = Signal::Voltage;
    l.instruments[0].spec.wiring = Wiring::Three;
    assert!(l.check().unwrap_err().to_string().contains("HART"));
}

fn port(cable_m: f64, current_ma: f64) -> IoLinkPort {
    IoLinkPort {
        name: "Sensor".into(),
        cable_m,
        mm2: 0.34,
        current_ma,
        min_v: None,
        class_b: false,
    }
}

/// 20 m of 0.34 mm2 at 200 mA: 2 x 57 x 0.02 x 0.2 = 0.456 V; 21.6 - 0.456 = 21.144 V.
#[test]
fn iolink_ports_are_checked_for_length_current_and_voltage() {
    let r = check_ports(&[port(20.0, 200.0)], 24.0, 10.0).unwrap();
    assert!((r[0].drop_v - 0.456).abs() < 1e-9);
    assert_eq!(r[0].worst(), Level::Ok);
    let r = check_ports(&[port(21.0, 250.0)], 24.0, 10.0).unwrap();
    assert_eq!(r[0].worst(), Level::Fail);
    assert!(r[0].checks.iter().any(|c| c.0 == Level::Warn));
    assert!(ports_report(&r).contains("1 devices, 1 not OK"));
    assert!(check_ports(&[], 24.0, 10.0).is_err());
}

#[test]
fn a_kept_csv_gives_the_ranges_back_and_names_what_it_leaves_out() {
    let csv = "tag,service,measured,low,high,unit,signal\n\
        LT101,\"Tank, north\",level,0,5,m,\"4-20 mA, 2-wire\"\n\
        PT2,Header,pressure,0,10,bar,\"0-10 V, 4-wire\"\n\
        TT3,Jacket,temperature,0,150,C,\"Pt100, 3-wire\"\n";
    let (ranges, left_out) = novo_examples::analog::ranges_from_csv(csv);
    assert_eq!(ranges.len(), 2);
    assert_eq!((ranges[0].tag.as_str(), ranges[0].high), ("LT101", 5.0));
    assert_eq!(ranges[1].signal, novo_examples::analog::Signal::Voltage);
    assert_eq!(left_out, ["TT3"]);
}
