//! The I/O wizard with a maker family: the kit's real family profiles and parts rows, built into
//! a project.

use std::path::Path;

use novo_core::{Document, Project, Value};
use novo_examples::lineup::{PlcStation, SignalGroup, SignalKind, StationFamily};
use novo_parts::{CatalogPart, parse_parts_file, set_addon_parts};
use novo_plc::family::parse_family;

fn kit(sub: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../addons/plc-kit/pack/data")
        .join(sub)
}

fn parts() -> Vec<CatalogPart> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(kit("parts")).unwrap() {
        let text = std::fs::read_to_string(e.unwrap().path()).unwrap();
        out.extend(parse_parts_file(&text).unwrap());
    }
    out
}

fn family(id: &str, parts: &[CatalogPart]) -> StationFamily {
    let text = std::fs::read_to_string(kit(&format!("families/{id}.family.toml"))).unwrap();
    StationFamily::from_profile(&parse_family(&text).unwrap(), parts).unwrap()
}

fn group(name: &str, kind: SignalKind, count: usize, node: &str) -> SignalGroup {
    SignalGroup {
        name: name.into(),
        kind,
        count,
        node: node.into(),
    }
}

fn station(id: &str, parts: &[CatalogPart]) -> PlcStation {
    PlcStation {
        family: Some(family(id, parts)),
        di_per_card: 8,
        groups: vec![
            group("Limit switch", SignalKind::DiNo, 12, ""),
            group("Valve", SignalKind::DqValve, 6, ""),
            group("Pressure", SignalKind::AiTransmitter, 3, ""),
            group("Door", SignalKind::DiNo, 4, "Hopper"),
            group("Lamp", SignalKind::DqLamp, 2, "Hopper"),
        ],
        ..PlcStation::default()
    }
}

#[test]
fn each_family_builds_a_project_with_its_own_order_numbers() {
    let all = parts();
    set_addon_parts(all.clone());
    for (id, cpu, central_di) in [
        (
            "siemens-s7-1200",
            "6ES7214-1AG40-0XB0",
            "6ES7221-1BF32-0XB0",
        ),
        // the S7-1500 has no 8 channel input module: the 16 channel one is used
        (
            "siemens-s7-1500",
            "6ES7511-1AL03-0AB0",
            "6ES7521-1BH10-0AA0",
        ),
    ] {
        let st = station(id, &all);
        let plan = st.plan().unwrap();
        assert_eq!(
            plan.cards[0].module.as_ref().unwrap().order,
            central_di,
            "{id}"
        );
        assert!(
            plan.notes.iter().any(|n| n.contains(cpu)),
            "{:?}",
            plan.notes
        );
        let spec = st.build_spec().unwrap();
        let mut doc = Document::new(Project::new("family"));
        novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let project = doc.project();
        for order in [cpu, central_di, "6ES7155-6AU01-0BN0", "6ES7131-6BF01-0BA0"] {
            assert!(
                project
                    .all::<novo_core::Part>()
                    .any(|p| p.order_number == order),
                "{id}: no part {order}"
            );
        }
        let card = project
            .all::<novo_core::Part>()
            .find(|p| p.order_number == central_di)
            .unwrap();
        assert!(matches!(
            card.properties.get("plc.channels"),
            Some(Value::Text(_))
        ));
        assert_eq!(card.manufacturer, "Siemens");
    }
    set_addon_parts(Vec::new());
}

#[test]
fn a_full_rack_is_refused_in_words() {
    let all = parts();
    let mut st = station("siemens-s7-1200", &all);
    st.groups = vec![group("Switch", SignalKind::DiNo, 80, "")];
    let e = st.plan().unwrap_err().to_string();
    assert!(e.contains("takes 8 signal modules"), "{e}");
}

/// Every other maker the wizard offers: the station builds with that maker's order numbers, the
/// fieldbus is named for its family and the internal bus current is reported.
#[test]
fn the_other_makers_build_with_their_own_bus() {
    let all = parts();
    set_addon_parts(all.clone());
    for (id, maker, bus, cpu, coupler) in [
        (
            "schneider-m241",
            "Schneider Electric",
            "EtherNet/IP",
            "TM241CE24T",
            "TM3BCEIP",
        ),
        (
            "schneider-m262",
            "Schneider Electric",
            "EtherNet/IP",
            "TM262L10MESE8T",
            "TM3BCEIP",
        ),
        (
            "beckhoff-ethercat",
            "Beckhoff",
            "EtherCAT",
            "CX5120",
            "EK1100",
        ),
        ("wago-750", "WAGO", "Ethernet", "750-881", "750-342"),
        ("omron-nx", "Omron", "EtherCAT", "NX102-1000", "NX-ECC203"),
    ] {
        let st = station(id, &all);
        let plan = st.plan().unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(plan.bus, bus, "{id}");
        let spec = st.build_spec().unwrap();
        let mut doc = Document::new(Project::new("family"));
        novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let project = doc.project();
        for order in [cpu, coupler] {
            let part = project
                .all::<novo_core::Part>()
                .find(|p| p.order_number == order)
                .unwrap_or_else(|| panic!("{id}: no part {order}"));
            assert_eq!(part.manufacturer, maker, "{id}");
        }
    }
    set_addon_parts(Vec::new());
}

/// Beckhoff states no module count: the 2 A internal bus is what stops a rack.
#[test]
fn a_rack_past_the_bus_current_is_refused_in_words() {
    let all = parts();
    let mut st = station("beckhoff-ethercat", &all);
    st.groups = vec![group("Lamp", SignalKind::DqLamp, 160, "")];
    st.dq_per_card = 8;
    let e = st.plan().unwrap_err().to_string();
    assert!(e.contains("internal bus") && e.contains("2.00 A"), "{e}");
}

/// A station with remote nodes has a topology page listing every hop; without nodes it has none.
#[test]
fn remote_nodes_get_a_topology_page() {
    let all = parts();
    set_addon_parts(all.clone());
    let mut st = station("beckhoff-ethercat", &all);
    st.remote_cable_m = 35.0;
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("topology"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let texts: Vec<String> = doc
        .project()
        .all::<novo_core::Text>()
        .filter_map(|t| match &t.content {
            novo_core::TextContent::Literal { text } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "EtherCAT line, 2 stations"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("35 m (limit 100 m)")),
        "{texts:?}"
    );

    st.groups.retain(|g| g.node.is_empty());
    let spec = st.build_spec().unwrap();
    assert!(
        spec.drawing
            .elements
            .iter()
            .all(|e| { !matches!(e, novo_examples::spec::Element::Text { .. }) })
    );
    set_addon_parts(Vec::new());
}

/// Rockwell and Mitsubishi draw a cabinet with their own modules; with no interface module in
/// the library a remote node is refused in words.
#[test]
fn a_family_without_an_interface_module_has_a_cabinet_but_no_remote_nodes() {
    let all = parts();
    set_addon_parts(all.clone());
    for (id, cpu) in [
        ("rockwell-compact-5000", "5069-L306ERM"),
        ("mitsubishi-iq-r", "R04CPU"),
    ] {
        let mut st = station(id, &all);
        let e = st.plan().unwrap_err().to_string();
        assert!(e.contains("no interface module"), "{id}: {e}");
        for g in &mut st.groups {
            g.node = String::new();
        }
        let spec = st.build_spec().unwrap_or_else(|e| panic!("{id}: {e}"));
        let mut doc = Document::new(Project::new("family"));
        novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            doc.project()
                .all::<novo_core::Part>()
                .any(|p| p.order_number == cpu),
            "{id}: no {cpu}"
        );
    }
    set_addon_parts(Vec::new());
}

/// One 24 V branch per output card: the pages carry a breaker and a potential per card, and
/// each card is fed from its own.
#[test]
fn every_output_card_gets_its_own_protected_branch() {
    let mut st = PlcStation {
        groups: vec![group("Lamp", SignalKind::DqLamp, 20, "")],
        dq_per_card: 8,
        output_groups: true,
        ..PlcStation::default()
    };
    let plan = st.plan().unwrap();
    let pots: Vec<&str> = plan.branches.iter().map(|b| b.0.as_str()).collect();
    assert_eq!(
        pots,
        ["+24V.PLC", "+24V.IN", "+24V.OUT1", "+24V.OUT2", "+24V.OUT3"]
    );
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("supply"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let breakers = doc
        .project()
        .devices()
        .filter(|d| d.description.starts_with("24 V branch: outputs of card"))
        .count();
    assert_eq!(breakers, 3);
    st.output_groups = false;
    assert_eq!(st.plan().unwrap().branches.len(), 3);
}

/// Card by card: a page per card, named by it, with its spare channels drawn as well.
#[test]
fn signal_pages_by_card_show_every_channel_of_the_card() {
    let st = PlcStation {
        groups: vec![
            group("Switch", SignalKind::DiNo, 5, ""),
            group("Lamp", SignalKind::DqLamp, 10, ""),
        ],
        di_per_card: 8,
        dq_per_card: 8,
        pages_by_card: true,
        ..PlcStation::default()
    };
    let plan = st.plan().unwrap();
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("cards"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let channels = doc
        .project()
        .all::<novo_core::SymbolInstance>()
        .filter(|s| {
            matches!(
                s.symbol.0.as_str(),
                "iec/plc/digital_input" | "iec/plc/digital_output"
            )
        })
        .count();
    let all: usize = plan.cards.iter().map(|c| c.signals + c.spares).sum();
    assert_eq!(channels, all, "{:?}", plan.cards);
    let titles: Vec<String> = doc
        .project()
        .all::<novo_core::Page>()
        .map(|p| p.title.clone())
        .collect();
    assert!(
        titles.iter().filter(|t| t.contains(" on ")).count() >= plan.cards.len(),
        "{titles:?}"
    );
}

/// The spare channels a card page shows are left open on purpose: the checks stay quiet.
#[test]
fn a_drawn_spare_channel_is_not_an_open_end() {
    let st = PlcStation {
        groups: vec![group("Lamp", SignalKind::DqLamp, 3, "")],
        dq_per_card: 8,
        pages_by_card: true,
        ..PlcStation::default()
    };
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("spares"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let spares = project
        .all::<novo_core::SymbolInstance>()
        .filter(|s| s.properties.contains_key("plc.spare"))
        .count();
    assert_eq!(spares, 5);
    let open: Vec<_> = novo_checks::check(project)
        .into_iter()
        .filter(|p| p.kind == novo_checks::ProblemKind::UnconnectedPin)
        .collect();
    assert!(open.is_empty(), "{open:?}");
}

/// A card with a maker's module gets its I/O addresses like a planning card does.
#[test]
fn maker_cards_get_start_addresses() {
    let all = parts();
    set_addon_parts(all.clone());
    let st = station("siemens-s7-1500", &all);
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("addresses"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let cards = novo_plc::cards(doc.project());
    assert!(!cards.is_empty());
    for c in &cards {
        for space in novo_plc::Space::ALL {
            if c.bytes(space) > 0 {
                assert!(
                    c.range(space).is_some(),
                    "{:?} has no {space:?} start",
                    c.layout
                );
            }
        }
    }
    set_addon_parts(Vec::new());
}
