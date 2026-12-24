//! The instrument list: its checks, its pages, and that the generated project builds.

use novo_core::Document;
use novo_examples::analog::{
    AnalogCard, Instrument, InstrumentList, Level, LoopSpec, Measured, Rtd, Scaling, Signal,
    Wiring, chain, counts,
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
            "Data sheet TT101",
            "Data sheet TT102",
            "Data sheet TT103",
            "Data sheet TT104",
            "Data sheet TT105",
            "Scaling TT101",
            "Scaling TT102",
            "Scaling TT104",
            "Scaling TT105",
        ]
    );
    // 10 sheets, incoming, 24 V, card supplies: the first loop page is 14.
    let spec = p.build_spec().unwrap();
    assert!(spec.example.pages[13].title.starts_with("Analog loops 1"));
    let first = &p.sheets[1].texts;
    assert!(first.iter().any(|t| t.2 == "page 14"), "{first:?}");
}

#[test]
fn a_list_longer_than_a_page_continues_on_the_next() {
    let p = list(30).project().unwrap();
    assert_eq!(p.sheets[0].title, "Instrument list 1");
    assert_eq!(p.sheets[1].title, "Instrument list 2");
    assert_eq!(p.sheets.len(), 52);
}

#[test]
fn the_generated_project_is_valid_and_builds() {
    let spec = list(4).project().unwrap().build_spec().unwrap();
    let problems = validate(&spec);
    assert!(problems.is_empty(), "{problems:?}");
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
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
