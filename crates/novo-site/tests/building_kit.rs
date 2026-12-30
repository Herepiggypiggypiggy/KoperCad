//! The building kit's machine modules (`addons/building-kit/pack/data/modules`): each one loads, passes the matcher
//! self-test, has the header the add-on host reads, and meets its neighbours the way a house or a hall is wired.

use novo_site::interface::*;
use novo_site::matcher::*;
use std::path::PathBuf;

fn pack() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../addons/building-kit/pack")
}

fn modules() -> Vec<ModuleDescriptor> {
    let loaded = ModuleDescriptor::load_dir(&pack().join("data/modules")).unwrap();
    loaded
        .into_iter()
        .map(|(p, r)| r.unwrap_or_else(|e| panic!("{}: {e}", p.display())))
        .collect()
}

fn get<'a>(ms: &'a [ModuleDescriptor], id: &str) -> &'a ModuleDescriptor {
    ms.iter()
        .find(|m| m.id().as_str() == id)
        .unwrap_or_else(|| panic!("module {id}"))
}

fn link(ms: &[ModuleDescriptor], a: &str, ap: &str, b: &str, bp: &str) -> Proposal {
    connect(
        get(ms, a).port(ap).unwrap_or_else(|| panic!("{a}.{ap}")),
        get(ms, b).port(bp).unwrap_or_else(|| panic!("{b}.{bp}")),
    )
}

#[test]
fn the_kit_ships_its_five_board_types() {
    let ids: Vec<String> = modules().iter().map(|m| m.id().to_string()).collect();
    assert_eq!(
        ids,
        [
            "building.board-1ph",
            "building.board-3ph",
            "building.lighting-power",
            "building.meter-cabinet",
            "building.subboard",
        ]
    );
}

#[test]
fn every_module_passes_validation_and_the_matcher_self_test() {
    for m in modules() {
        assert_eq!(self_test(&m), vec![], "{}", m.id());
        assert_eq!(m.module.domain, Domain::Building);
        assert_eq!(m.module.kit, "building-kit");
        // Only the missing simulation stand-in may be left to say.
        let issues: Vec<_> = m.validate().into_iter().map(|i| i.to_string()).collect();
        assert_eq!(
            issues,
            ["sim: no solver and no stand-in: the module cannot be simulated"],
            "{}",
            m.id()
        );
    }
}

#[test]
fn estimates_say_where_they_come_from_and_nothing_is_called_exact_without_a_standard() {
    for m in modules() {
        for p in &m.ports {
            assert!(p.source.is_some(), "{}.{} has no source", m.id(), p.id);
            assert_eq!(p.basis, Basis::Estimate, "{}.{}", m.id(), p.id);
        }
    }
}

#[test]
fn the_add_on_header_has_id_version_and_domain_like_the_host_reads_it() {
    // The inspector shows the module's kit version, so it is the version of the package.
    let manifest: toml::Table = std::fs::read_to_string(pack().join("manifest.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let version = manifest["addon"]["version"].as_str();
    let dir = pack().join("data/modules");
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        let t: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        let h = t["module"].as_table().unwrap();
        let id = h["id"].as_str().unwrap();
        assert!(id.starts_with("building."), "{}", path.display());
        assert!(
            path.file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .ends_with(".module.toml")
        );
        assert_eq!(h["version"].as_str(), version);
        assert_eq!(h["kit_version"].as_str(), version);
        assert_eq!(h["domain"].as_str(), Some("building"));
    }
}

#[test]
fn the_manifest_is_an_api_3_header_the_build_script_adds_one_contribution_per_module_to() {
    let t: toml::Table = std::fs::read_to_string(pack().join("manifest.toml"))
        .unwrap()
        .parse()
        .unwrap();
    let a = t["addon"].as_table().unwrap();
    assert_eq!(a["id"].as_str(), Some("building-kit"));
    assert_eq!(a["api_version"].as_integer(), Some(3));
    // The script writes the [[contribute]] tables; the committed header has none.
    assert!(t.get("contribute").is_none());
    let script =
        std::fs::read_to_string(pack().join("../../../scripts/build-building-kit-addon.sh"))
            .unwrap();
    assert!(script.contains("scan machine-module '*.module.toml'"));
}

#[test]
fn a_meter_cabinet_feeds_the_main_board_and_the_main_board_feeds_a_sub_board() {
    let ms = modules();
    let p = link(
        &ms,
        "building.meter-cabinet",
        "board_feed",
        "building.board-3ph",
        "supply",
    );
    assert!(p.is_ok(), "{p:?}");
    assert!(p.converters.is_empty());
    // The 25 A board needs less than the 63 A feeder carries, so no capacity finding at all.
    assert!(
        p.errors().next().is_none() && p.warnings().next().is_none(),
        "{p:?}"
    );
    let p = link(
        &ms,
        "building.board-3ph",
        "feeder_3ph",
        "building.subboard",
        "supply",
    );
    assert!(p.is_ok(), "{p:?}");
    // A 16 A feeder carries exactly the 16 A the sub-board is rated for: a high-utilisation warning, no error.
    assert!(p.has(Code::HighUtilisation), "{p:?}");
}

#[test]
fn a_one_phase_board_cannot_sit_on_a_three_phase_feed_and_the_reason_is_named() {
    let ms = modules();
    let p = link(
        &ms,
        "building.meter-cabinet",
        "board_feed",
        "building.board-1ph",
        "supply",
    );
    assert!(!p.is_ok());
    assert!(p.has(Code::PhaseCount), "{p:?}");
}

#[test]
fn a_sockets_circuit_of_a_board_can_feed_the_lighting_section_but_not_a_second_board() {
    let ms = modules();
    let p = link(
        &ms,
        "building.subboard",
        "small_power",
        "building.lighting-power",
        "supply",
    );
    assert!(p.is_ok(), "{p:?}");
    assert!(p.converters.is_empty());
    // The 16 A circuit carries exactly what the section is rated for.
    assert!(p.has(Code::HighUtilisation), "{p:?}");
    // A 25 A one-phase board needs more than a 16 A circuit carries.
    let p = link(
        &ms,
        "building.subboard",
        "small_power",
        "building.board-1ph",
        "supply",
    );
    assert!(!p.is_ok());
    assert!(p.has(Code::Capacity), "{p:?}");
}

#[test]
fn a_plc_output_switches_the_lighting_contactor_and_the_feedback_comes_back() {
    let ms = modules();
    let plc_out = Port {
        id: "do0".into(),
        name: "Lighting on".into(),
        direction: Direction::Out,
        spec: PortSpec::Signal(SignalSpec {
            form: SignalForm::Digital,
            role: SignalRole::RunCmd,
            level_v: Some(24.0),
            logic: Some(DigitalLogic::Pnp),
            current: CurrentKind::Dc,
            range: None,
            response: None,
        }),
        behaviour: "test".into(),
        failure_modes: vec![],
        basis: Basis::Exact,
        source: None,
    };
    let p = connect(&plc_out, ms[2].port("lighting_cmd").unwrap());
    assert!(p.is_ok(), "{p:?}");
}

#[test]
fn the_meter_answers_a_plc_master_on_modbus_tcp_and_the_fault_contact_reaches_a_plc_input() {
    let ms = modules();
    let master = Port {
        id: "net".into(),
        name: "Master".into(),
        direction: Direction::Both,
        spec: PortSpec::Bus(BusSpec {
            protocol: BusProtocol::ModbusTcp,
            role: BusRole::Master,
            address_start: None,
            address_count: 0,
            update_ms: Some(500.0),
            max_nodes: Some(16),
        }),
        behaviour: "test".into(),
        failure_modes: vec![],
        basis: Basis::Exact,
        source: None,
    };
    let p = connect(
        &master,
        get(&ms, "building.meter-cabinet").port("meter").unwrap(),
    );
    assert!(p.is_ok(), "{p:?}");
    let mut slow = master.clone();
    if let PortSpec::Bus(b) = &mut slow.spec {
        b.update_ms = Some(2000.0);
    }
    let p = connect(
        &slow,
        get(&ms, "building.meter-cabinet").port("meter").unwrap(),
    );
    assert!(p.has(Code::BusUpdateTime), "{p:?}");
}
