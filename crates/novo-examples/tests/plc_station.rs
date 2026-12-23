//! The PLC station generator: signal groups in, a cabinet project out. Every station validates and
//! builds; card counts follow the signals and the spare share; bad input is refused in plain words.

use novo_core::Document;
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind};
use novo_examples::spec_validate::validate;

fn group(name: &str, kind: SignalKind, count: usize) -> SignalGroup {
    SignalGroup {
        name: name.into(),
        kind,
        count,
    }
}

fn all_kinds() -> PlcStation {
    PlcStation {
        groups: vec![
            group("Limit", SignalKind::DiNo, 10),
            group("Tank switch", SignalKind::DiNc, 4),
            group("Valve", SignalKind::DqValve, 6),
            group("Relay", SignalKind::DqRelay, 2),
            group("Lamp", SignalKind::DqLamp, 3),
            group("Level", SignalKind::AiTransmitter, 5),
            group("Speed", SignalKind::AoTerminals, 3),
        ],
        ..PlcStation::default()
    }
}

#[test]
fn a_station_with_every_signal_kind_validates_and_builds() {
    let spec = all_kinds().build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
}

#[test]
fn cards_follow_the_signals_and_the_spare_share() {
    let mut st = PlcStation {
        groups: vec![group("Switch", SignalKind::DiNo, 14)],
        spare_percent: 0.0,
        ..PlcStation::default()
    };
    // 14 on 16-channel cards: one card, two spare
    let plan = st.plan().unwrap();
    assert_eq!(plan.cards.len(), 1);
    assert_eq!((plan.cards[0].signals, plan.cards[0].spares), (14, 2));
    // a fifth spare needs 17 channels: a second card
    st.spare_percent = 20.0;
    assert_eq!(st.plan().unwrap().cards.len(), 2);
    // 8-channel cards
    st.di_per_card = 8;
    st.spare_percent = 0.0;
    assert_eq!(st.plan().unwrap().cards.len(), 2);
}

#[test]
fn many_signals_build_over_several_cards_and_pages() {
    for n in [1, 7, 33, 100] {
        let st = PlcStation {
            groups: vec![
                group("In", SignalKind::DiNo, n),
                group("Out", SignalKind::DqValve, n.min(40)),
            ],
            ..PlcStation::default()
        };
        let spec = st.build_spec().unwrap();
        assert_eq!(validate(&spec), vec![], "{n}");
        let mut doc = Document::default();
        novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    }
}

#[test]
fn the_power_supply_follows_the_load() {
    let small = PlcStation {
        groups: vec![group("In", SignalKind::DiNo, 4)],
        ..PlcStation::default()
    };
    assert_eq!(small.plan().unwrap().psu_a, 5);
    let big = PlcStation {
        groups: vec![group("Valve", SignalKind::DqValve, 60)],
        ..PlcStation::default()
    };
    assert!(big.plan().unwrap().psu_a >= 10);
}

#[test]
fn bad_input_is_refused_in_plain_words() {
    let none = PlcStation::default();
    assert!(
        none.generate()
            .unwrap_err()
            .0
            .contains("at least one signal")
    );
    let mut st = all_kinds();
    st.di_per_card = 12;
    assert!(st.generate().unwrap_err().0.contains("channels"));
    let mut st = all_kinds();
    st.spare_percent = 150.0;
    assert!(st.generate().unwrap_err().0.contains("per cent"));
    let st = PlcStation {
        groups: vec![group("In", SignalKind::DiNo, 300)],
        ..PlcStation::default()
    };
    assert!(st.generate().unwrap_err().0.contains("split"));
}

#[test]
fn each_branch_gets_a_breaker_that_carries_its_estimated_load() {
    let st = PlcStation {
        groups: vec![
            group("Valve", SignalKind::DqValve, 24),
            group("Limit", SignalKind::DiNo, 8),
        ],
        ..PlcStation::default()
    };
    let plan = st.plan().unwrap();
    for (pot, amps, breaker) in &plan.branches {
        assert!(
            f64::from(*breaker) >= *amps,
            "{pot}: {amps} A on {breaker} A"
        );
    }
    // 24 valves at 0.13 A with a quarter margin are about 3.9 A: a 4 A breaker, not the 2 A
    // the three-branch examples use
    let out = plan.branches.iter().find(|b| b.0 == "+24V.OUT").unwrap();
    assert_eq!(out.2, 4);
    let spec = st.build_spec().unwrap();
    assert!(spec.devices.articles.iter().any(|a| a.id == "MCB-1P-C4-DC"));
    let huge = PlcStation {
        groups: vec![group("Valve", SignalKind::DqValve, 100)],
        ..PlcStation::default()
    };
    assert!(huge.plan().unwrap_err().0.contains("branch"));
}
