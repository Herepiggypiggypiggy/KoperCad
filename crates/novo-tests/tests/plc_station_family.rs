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

/// The family whose rows ship with the kit: the station builds with that maker's order
/// numbers, the fieldbus is named for the family and every card carries its channels.
#[test]
fn the_shipped_family_builds_a_project_with_its_own_order_numbers() {
    let all = parts();
    set_addon_parts(all.clone());
    for (id, maker, bus, cpu, coupler) in [("wago-750", "WAGO", "Ethernet", "750-881", "750-342")] {
        let st = station(id, &all);
        let plan = st.plan().unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(plan.bus, bus, "{id}");
        assert!(
            plan.notes.iter().any(|n| n.contains(cpu)),
            "{:?}",
            plan.notes
        );
        let spec = st.build_spec().unwrap();
        let mut doc = Document::new(Project::new("family"));
        novo_examples::build::build_spec(&mut doc, &spec).unwrap_or_else(|e| panic!("{id}: {e}"));
        let project = doc.project();
        let card = plan.cards[0].module.as_ref().unwrap().order.clone();
        for order in [cpu, coupler, card.as_str()] {
            let part = project
                .all::<novo_core::Part>()
                .find(|p| p.order_number == order)
                .unwrap_or_else(|| panic!("{id}: no part {order}"));
            assert_eq!(part.manufacturer, maker, "{id}");
        }
        let part = project
            .all::<novo_core::Part>()
            .find(|p| p.order_number == card)
            .unwrap();
        assert!(matches!(
            part.properties.get("plc.channels"),
            Some(Value::Text(_))
        ));
    }
    set_addon_parts(Vec::new());
}

/// The kit ships no rows for these makers: the family cannot be built until the user's own part
/// library has its modules, and the refusal names the first one missing.
#[test]
fn a_family_without_its_rows_is_refused_and_a_user_library_brings_it_back() {
    let all = parts();
    for id in [
        "siemens-s7-1200",
        "siemens-s7-1500",
        "schneider-m241",
        "schneider-m262",
        "beckhoff-ethercat",
    ] {
        let text = std::fs::read_to_string(kit(&format!("families/{id}.family.toml"))).unwrap();
        let profile = parse_family(&text).unwrap();
        let e = StationFamily::from_profile(&profile, &all).unwrap_err();
        assert!(e.contains("which no installed parts file has"), "{id}: {e}");

        // the user's own rows for every order number in the profile
        let st = profile.station.as_ref().unwrap();
        let mut mine = all.clone();
        for order in [&st.cpu, &st.coupler]
            .into_iter()
            .chain(&st.cards)
            .chain(&st.remote_cards)
        {
            mine.retain(|p| &p.order_number != order);
            let mut p = CatalogPart::new(&profile.maker, order);
            p.data
                .insert("plc.channels".into(), Value::Text("DI16".into()));
            p.data
                .insert("backplane_output_current_a".into(), Value::Float(4.0));
            mine.push(p);
        }
        StationFamily::from_profile(&profile, &mine).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

/// WAGO states no module count: the internal bus current of the controller is what stops a rack.
#[test]
fn a_rack_past_the_bus_current_is_refused_in_words() {
    // the shipped modules draw too little to get there within one station's 256 signals:
    // a user's row with a hungry input card does
    let mut all = parts();
    for p in all.iter_mut().filter(|p| p.order_number == "750-430") {
        p.data
            .insert("backplane_current_a".into(), Value::Float(0.1));
    }
    let mut st = station("wago-750", &all);
    st.groups = vec![group("Switch", SignalKind::DiNo, 200, "")];
    let e = st.plan().unwrap_err().to_string();
    assert!(e.contains("internal bus") && e.contains("1.70 A"), "{e}");
}

/// A station with remote nodes has a topology page listing every hop; without nodes it has none.
#[test]
fn remote_nodes_get_a_topology_page() {
    let all = parts();
    set_addon_parts(all.clone());
    let mut st = station("wago-750", &all);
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
        texts.iter().any(|t| t == "Ethernet line, 2 stations"),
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

/// A card with a maker's module gets its I/O addresses like a planning card does.
#[test]
fn maker_cards_get_start_addresses() {
    let all = parts();
    set_addon_parts(all.clone());
    let st = station("wago-750", &all);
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
