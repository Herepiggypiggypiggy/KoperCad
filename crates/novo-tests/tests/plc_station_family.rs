//! The I/O wizard with a maker family: the kit's real family profiles and parts rows, built into
//! a project.

use std::path::Path;

use novo_core::{Document, Project, Value};
use novo_examples::lineup::{BusKind, PlcStation, SignalGroup, SignalKind, StationFamily};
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
        link: None,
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
        // kept as the bus the drawing names, never as EtherCAT
        let topology = st.plan().unwrap().topology();
        assert!(
            topology.is_none_or(|t| t.lines[0].kind == BusKind::Ethernet),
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

/// The S7-1500 list names only modules the catalogue already holds, so it builds with the kit
/// alone for the signals it has modules for.
#[test]
fn the_s7_1500_list_builds_from_rows_the_kit_already_ships() {
    let all = parts();
    set_addon_parts(all.clone());
    let st = PlcStation {
        family: Some(family("siemens-s7-1500", &all)),
        di_per_card: 16,
        groups: vec![
            group("Limit switch", SignalKind::DiNo, 12, ""),
            group("Valve", SignalKind::DqValve, 6, ""),
            group("Pressure", SignalKind::AiTransmitter, 3, ""),
            group("Lamp", SignalKind::DqLamp, 2, "Hopper"),
        ],
        ..PlcStation::default()
    };
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("family"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    set_addon_parts(Vec::new());
}

/// Every S7-1500 current is a KoperCAD planning value: going over it warns, it never refuses.
#[test]
fn an_estimated_bus_current_warns_instead_of_refusing() {
    let all = parts();
    set_addon_parts(all.clone());
    let mut st = station("siemens-s7-1500", &all);
    st.di_per_card = 16;
    st.groups = vec![group("Switch", SignalKind::DiNo, 176, "")];
    let plan = st.plan().unwrap();
    assert!(plan.cards.len() > 10, "{}", plan.cards.len());
    let note = plan
        .notes
        .iter()
        .find(|n| n.starts_with("Internal bus"))
        .unwrap();
    assert!(
        note.contains("estimate") && note.contains("more than it gives"),
        "{note}"
    );
    assert!(
        plan.notes.iter().all(|n| !n.contains("maker's data where")),
        "{:?}",
        plan.notes
    );
    set_addon_parts(Vec::new());
}

/// A card that states no bus current leaves the bus unchecked, and the plan says so.
#[test]
fn a_card_without_a_bus_current_is_named() {
    let mut all = parts();
    for p in all.iter_mut().filter(|p| p.order_number == "750-430") {
        p.data.remove("backplane_current_a");
    }
    set_addon_parts(all.clone());
    let plan = station("wago-750", &all).plan().unwrap();
    assert!(
        plan.notes
            .iter()
            .any(|n| n.contains("not checked") && n.contains("750-430")),
        "{:?}",
        plan.notes
    );
    set_addon_parts(Vec::new());
}

/// These profiles name no modules: the wizard does not offer them as a maker family.
#[test]
fn a_family_without_a_module_list_is_refused_in_words() {
    let all = parts();
    for id in [
        "siemens-s7-1200",
        "schneider-m241",
        "schneider-m262",
        "beckhoff-ethercat",
    ] {
        let text = std::fs::read_to_string(kit(&format!("families/{id}.family.toml"))).unwrap();
        let e = StationFamily::from_profile(&parse_family(&text).unwrap(), &all).unwrap_err();
        assert!(e.contains("has no module list"), "{id}: {e}");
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
    let spec = format!("{:?}", st.build_spec().unwrap());
    assert!(!spec.contains(" line, "), "a topology page without a node");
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

/// A WAGO rack ends in a 750-600, its modules are fed through 750-602 supply modules, one per
/// 24 V branch, and no module gets supply terminals of its own.
#[test]
fn a_wago_rack_has_its_end_and_supply_modules() {
    let all = parts();
    set_addon_parts(all.clone());
    let st = station("wago-750", &all);
    let spec = st.build_spec().unwrap();
    let mut doc = Document::new(Project::new("family"));
    novo_examples::build::build_spec(&mut doc, &spec).unwrap();
    let project = doc.project();
    let devices = |order: &str| {
        let part = project
            .all::<novo_core::Part>()
            .find(|p| p.order_number == order)
            .unwrap_or_else(|| panic!("no part {order}"));
        project
            .all::<novo_core::Device>()
            .filter(|d| d.parts.contains(&part.id))
            .count()
    };
    // the CPU rack and one node
    assert_eq!(devices("750-600"), 2);
    // rack order is inputs, outputs, analog: the branch changes twice, so
    // the analog card gets its own supply module and not the outputs' 24 V
    assert_eq!(devices("750-602"), 5);
    let texts = format!("{spec:?}");
    assert!(
        texts.contains("supplies =PLC+CAB-A5; mount it in front"),
        "{texts}"
    );
    set_addon_parts(Vec::new());
}

/// A module whose row states no heat loss is named, not counted as 0 W in silence.
#[test]
fn an_unknown_heat_loss_is_named() {
    let all = parts();
    set_addon_parts(all.clone());
    let mut st = station("wago-750", &all);
    let order = st.family.as_ref().unwrap().cards[0].order.clone();
    let mut without = all.clone();
    for p in &mut without {
        if p.order_number == order {
            p.data.remove("power_loss_w");
        }
    }
    st.family = Some(family("wago-750", &without));
    let notes = st.plan().unwrap().notes;
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("No heat loss stated") && n.contains(&order)),
        "{notes:?}"
    );
    set_addon_parts(Vec::new());
}

/// EtherCAT nodes are numbered by their place in the line, as the topology window does.
#[test]
fn the_topology_page_numbers_ethercat_by_position() {
    let all = parts();
    set_addon_parts(all.clone());
    let mut st = station("wago-750", &all);
    st.family.as_mut().unwrap().bus = "EtherCAT";
    let spec = format!("{:?}", st.build_spec().unwrap());
    assert!(spec.contains("1001") && !spec.contains("192.168.0.11"));
    set_addon_parts(Vec::new());
}

/// Every family the import wizard offers has a module list to build from.
#[test]
fn the_import_wizard_offers_only_families_it_can_build() {
    // one I/O check sheet, the handover one: this wizard's second sheet is gone
    assert!(!kit("wizards/plc-io-check-sheet.wizard.toml").exists());
    let text = std::fs::read_to_string(kit("wizards/plc-io-import.wizard.toml")).unwrap();
    let ids = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("{ value = \"")?.split('"').next())
        .filter(|id| !["generic", "by_type", "by_card", "one", "per_card"].contains(id));
    let all = parts();
    for id in ids {
        let text = std::fs::read_to_string(kit(&format!("families/{id}.family.toml"))).unwrap();
        assert!(
            StationFamily::from_profile(&parse_family(&text).unwrap(), &all).is_ok(),
            "{id}"
        );
    }
}
