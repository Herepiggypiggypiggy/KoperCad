//! The instrument list: its checks, its pages, and that the generated project builds.

use novo_core::Document;
use novo_examples::analog::{
    AnalogCard, Instrument, InstrumentList, Level, LoopSpec, Measured, Rtd, Signal, Wiring,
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
        ]
    );
    // 6 sheets, incoming, 24 V, card supplies: the first loop page is 10.
    let spec = p.build_spec().unwrap();
    assert!(spec.example.pages[9].title.starts_with("Analog loops 1"));
    let first = &p.sheets[1].texts;
    assert!(first.iter().any(|t| t.2 == "page 10"), "{first:?}");
}

#[test]
fn a_list_longer_than_a_page_continues_on_the_next() {
    let p = list(30).project().unwrap();
    assert_eq!(p.sheets[0].title, "Instrument list 1");
    assert_eq!(p.sheets[1].title, "Instrument list 2");
    assert_eq!(p.sheets.len(), 32);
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
