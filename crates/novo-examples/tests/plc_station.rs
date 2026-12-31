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
        node: String::new(),
        link: None,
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
    let st = PlcStation {
        groups: vec![
            group("In", SignalKind::DiNo, 1),
            group("  ", SignalKind::DiNo, 1),
        ],
        ..PlcStation::default()
    };
    assert_eq!(st.generate().unwrap_err().0, "row 2 has no name");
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

fn at(node: &str, mut g: SignalGroup) -> SignalGroup {
    g.node = node.into();
    g
}

fn with_nodes() -> PlcStation {
    PlcStation {
        groups: vec![
            group("Start", SignalKind::DiNo, 6),
            at("Infeed", group("Limit", SignalKind::DiNo, 10)),
            at("Infeed", group("Stopper", SignalKind::DqValve, 4)),
            at("Outfeed", group("Level", SignalKind::AiTransmitter, 3)),
        ],
        ..PlcStation::default()
    }
}

#[test]
fn remote_nodes_get_their_own_cabinet_cards_and_supply() {
    let plan = with_nodes().plan().unwrap();
    assert_eq!(plan.cards.len(), 1);
    assert_eq!(plan.remotes.len(), 2);
    let infeed = &plan.remotes[0];
    assert_eq!(
        (infeed.name.as_str(), infeed.location.as_str()),
        ("Infeed", "+RIO1")
    );
    assert_eq!(infeed.cards.len(), 2);
    // hand calculation: interface 0.4 + 2 cards 0.1 + 10 inputs 0.1 + 4 valves 0.52 = 1.12 A,
    // a quarter margin 1.4 A; 2 * 20 m * 1.4 A / (56 * 1.5 mm2) = 0.667 V
    assert!((infeed.load_a - 1.4).abs() < 1e-9, "{}", infeed.load_a);
    assert!((infeed.drop_v - 0.667).abs() < 0.001, "{}", infeed.drop_v);
    assert_eq!((infeed.breaker_a, infeed.cable_mm2), (2, 1.5));
}

#[test]
fn a_station_with_remote_nodes_validates_and_builds() {
    let spec = with_nodes().build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let loud: Vec<String> = novo_checks::check(doc.project())
        .into_iter()
        .filter(|p| p.severity != novo_checks::Severity::Info)
        .map(|p| p.message)
        .collect();
    assert_eq!(loud, Vec::<String>::new());
}

#[test]
fn a_long_run_takes_a_thicker_cable_and_too_long_is_refused() {
    let mut st = with_nodes();
    // 1.4 A over 50 m: 1.67 V at 1.5 mm2, 1.0 V at 2.5 mm2
    st.remote_cable_m = 50.0;
    assert_eq!(st.plan().unwrap().remotes[0].cable_mm2, 2.5);
    // 20 more valves at 100 m would need more than 6 mm2
    st.groups
        .push(at("Infeed", group("Gate", SignalKind::DqValve, 20)));
    st.remote_cable_m = 100.0;
    assert!(
        st.plan()
            .unwrap_err()
            .to_string()
            .contains("drops more than")
    );
    st.remote_cable_m = 101.0;
    assert!(st.plan().is_err());
}

#[test]
fn an_opening_contact_is_a_float_switch_only_when_the_signal_says_so() {
    let st = PlcStation {
        groups: vec![
            group("Guard contact", SignalKind::DiNc, 2),
            group("High level float", SignalKind::DiNc, 1),
        ],
        ..PlcStation::default()
    };
    let spec = st.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let orders: Vec<String> = doc
        .project()
        .devices()
        .flat_map(|d| d.parts.iter())
        .filter_map(|&id| doc.project().part(id))
        .map(|p| p.order_number.clone())
        .collect();
    let count = |o: &str| orders.iter().filter(|n| *n == o).count();
    assert_eq!((count("SWITCH-NC-1"), count("FLOAT-NC-10M")), (2, 1));
}

#[test]
fn every_wired_channel_shows_its_name_and_address_and_analog_outputs_keep_their_name() {
    let st = PlcStation {
        groups: vec![
            group("Start", SignalKind::DiNo, 1),
            group("Pump", SignalKind::DqValve, 1),
            group("Speed", SignalKind::AoTerminals, 2),
        ],
        ..PlcStation::default()
    };
    let spec = st.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(project, library).io_rows(project);
    let names: Vec<&str> = rows
        .iter()
        .filter(|r| !r.spare)
        .map(|r| r.signal.as_str())
        .collect();
    assert_eq!(names, ["Start", "Pump", "Speed 1", "Speed 2"]);
    let shown = project
        .symbols()
        .filter(|s| {
            matches!(
                s.properties.get(novo_plc::card::ADDRESS_TEXT),
                Some(novo_core::Value::Text(t)) if t.starts_with('%')
            )
        })
        .count();
    assert_eq!(shown, 4);
    let open = project
        .texts()
        .filter(|t| {
            matches!(&t.content, novo_core::TextContent::Literal { text } if text.starts_with("Field side left open"))
        })
        .count();
    assert_eq!(
        open, 1,
        "the analog output page says its field side is open"
    );
}

#[test]
fn the_budget_check_agrees_with_the_supply_the_generator_chose() {
    let mut st = with_nodes();
    st.groups
        .push(at("Infeed", group("Gate", SignalKind::DqRelay, 40)));
    st.groups.push(group("Valve", SignalKind::DqValve, 24));
    let plan = st.plan().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &st.build_spec().unwrap()).unwrap();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(doc.project(), library).io_rows(doc.project());
    let budget = novo_plc::budget::budget(&rows, 25.0);
    assert!(
        (budget.total_a - plan.load_a).abs() < 0.05,
        "check {} A, generator {} A",
        budget.total_a,
        plan.load_a
    );
    assert!(budget.branches.iter().all(|b| b.breaker_a.is_some()));
}

#[test]
fn every_channel_of_a_station_with_remote_nodes_has_its_own_address() {
    let spec = with_nodes().build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let library = novo_symbols::Library::shared(novo_symbols::Pack::Iec);
    let rows = novo_plc::PlcIndex::build(project, library).io_rows(project);
    let mut seen = std::collections::BTreeSet::new();
    for row in &rows {
        let address = row.address.clone().expect("every channel has an address");
        assert!(seen.insert(address.clone()), "{address} twice");
    }
    assert!(rows.iter().any(|r| !r.station.is_empty()));
}

#[test]
fn every_bus_hop_names_both_ends_and_the_signal_lamps_are_on_the_door() {
    let mut st = with_nodes();
    st.groups.push(group("Run lamp", SignalKind::DqLamp, 2));
    let spec = st.build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let hops: Vec<_> = novo_cables::screen::overview(project)
        .into_iter()
        .filter(|c| c.tag.contains("-W2"))
        .map(|c| (c.from, c.to))
        .collect();
    assert_eq!(hops.len(), 2);
    assert!(
        hops.iter()
            .all(|(from, to)| !from.is_empty() && !to.is_empty()),
        "{hops:?}"
    );
    let lamps: Vec<_> = project
        .devices()
        .filter(|d| d.tag.to_string().contains("-H"))
        .collect();
    assert_eq!(lamps.len(), 2);
    for lamp in lamps {
        assert!(
            matches!(
                lamp.properties.get("mounting_site"),
                Some(novo_core::Value::Text(t)) if t == "door"
            ),
            "{}",
            lamp.tag
        );
    }
}

#[test]
fn sensors_and_valves_are_in_the_field_on_their_own_cables() {
    let st = PlcStation {
        groups: vec![
            group("Gate", SignalKind::DiNo, 2),
            group("Valve", SignalKind::DqValve, 1),
            group("Level", SignalKind::AiTransmitter, 1),
            group("Run lamp", SignalKind::DqLamp, 1),
        ],
        ..PlcStation::default()
    };
    let spec = st.build_spec().unwrap();
    assert_eq!(validate(&spec), vec![]);
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let field: Vec<String> = project
        .devices()
        .map(|d| d.tag.to_string())
        .filter(|t| t.contains("+FLD"))
        .collect();
    assert_eq!(field.len(), 4, "{field:?}");
    let cables: Vec<_> = novo_cables::screen::overview(project)
        .into_iter()
        .filter(|c| c.tag.contains("-W3"))
        .collect();
    assert_eq!(cables.len(), 4);
    for c in &cables {
        assert_eq!(c.used, 2, "{}", c.tag);
        assert_eq!(
            (c.from.as_str(), c.to.as_str()),
            ("+CAB", "+FLD"),
            "{}",
            c.tag
        );
    }
}

#[test]
fn the_supply_terminals_take_the_supply_cable() {
    let spec = with_nodes().build_spec().unwrap();
    let mut doc = Document::default();
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let key = novo_terminals::strip_part_key(novo_core::TerminalKind::Feedthrough);
    let x0 = project
        .devices()
        .find(|d| d.tag.to_string().ends_with("+CAB-X0"))
        .expect("the supply strip");
    let order = match x0.properties.get(&key) {
        Some(novo_core::Value::Int(part)) => project
            .parts()
            .find(|p| i64::try_from(p.id.0).ok() == Some(*part))
            .map(|p| p.order_number.clone()),
        _ => None,
    };
    assert_eq!(order.as_deref(), Some("3044160"), "UT 10 for 10 mm2");
}
