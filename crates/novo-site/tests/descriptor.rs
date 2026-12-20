//! Loading, validating and round-tripping descriptors, and matching real-looking descriptors against each other.

mod common;
use common::*;
use novo_site::interface::*;
use novo_site::matcher::*;
use std::path::Path;

const PUMP: &str = include_str!("data/pump-station.module.toml");
const PLC: &str = include_str!("data/plc-cabinet.module.toml");
const FILLER: &str = include_str!("data/filler.module.toml");

fn load(s: &str) -> ModuleDescriptor {
    ModuleDescriptor::from_toml(s).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn fixtures_load_with_every_port_kind_they_use() {
    let pump = load(PUMP);
    assert_eq!(pump.id().as_str(), "pump-station.duplex");
    assert_eq!(pump.ports.len(), 7);
    let kinds: Vec<PortKind> = pump.ports.iter().map(|p| p.kind()).collect();
    for k in [
        PortKind::Power,
        PortKind::Fluid,
        PortKind::Signal,
        PortKind::Safety,
        PortKind::Bus,
    ] {
        assert!(kinds.contains(&k), "{k:?}");
    }
    assert_eq!(pump.port("outlet").unwrap().basis, Basis::Estimate);
    assert_eq!(
        pump.port("run_cmd").unwrap().failure_modes,
        vec![FailureMode::Stuck, FailureMode::Lost]
    );
    assert_eq!(
        pump.module
            .wizard_defaults
            .get("pumps")
            .and_then(|v| v.as_integer()),
        Some(2)
    );
    assert_eq!(
        pump.physical.as_ref().unwrap().rotation_steps_deg,
        vec![0, 90, 180, 270]
    );
    assert_eq!(pump.sim.step_ms, 10);
    assert_eq!(pump.sim.startup_order, 20);
    assert_eq!(
        load(FILLER)
            .port("bottles_in")
            .and_then(|p| if let PortSpec::Product(s) = &p.spec {
                Some(s.merge)
            } else {
                None
            }),
        Some(true)
    );
}

#[test]
fn toml_round_trip_is_lossless() {
    for src in [PUMP, PLC, FILLER] {
        let d = load(src);
        let text = d.to_toml().unwrap();
        assert_eq!(load(&text), d);
    }
}

#[test]
fn fixtures_pass_validation_without_errors_and_the_self_test() {
    for src in [PUMP, PLC, FILLER] {
        let d = load(src);
        assert!(
            d.validate().iter().all(|i| i.severity != Severity::Error),
            "{:?}",
            d.validate()
        );
        assert_eq!(self_test(&d), vec![], "{}", d.id());
    }
}

#[test]
fn schema_is_checked_before_anything_else() {
    let future = PUMP.replacen("schema = 1", "schema = 2", 1);
    assert!(matches!(
        ModuleDescriptor::from_toml(&future),
        Err(LoadError::Schema { .. })
    ));
    let none = PUMP
        .lines()
        .filter(|l| *l != "schema = 1")
        .collect::<Vec<_>>()
        .join("\n");
    assert!(matches!(
        ModuleDescriptor::from_toml(&none),
        Err(LoadError::Schema { .. })
    ));
    assert!(matches!(
        ModuleDescriptor::from_toml("not toml ["),
        Err(LoadError::Parse(_))
    ));
    let unknown_kind = PUMP.replacen("kind = \"fluid\"", "kind = \"steam\"", 1);
    assert!(matches!(
        ModuleDescriptor::from_toml(&unknown_kind),
        Err(LoadError::Parse(_))
    ));
}

fn issues(mutate: impl FnOnce(&mut ModuleDescriptor)) -> Vec<ValidationIssue> {
    let mut d = load(PUMP);
    mutate(&mut d);
    d.validate()
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect()
}
fn has(v: &[ValidationIssue], path: &str) -> bool {
    v.iter()
        .any(|i| i.path.contains(path) || i.message.contains(path))
}

#[test]
fn validation_catches_identity_problems() {
    assert!(has(
        &issues(|d| d.module.id = "Pump Station".into()),
        "module.id"
    ));
    assert!(has(&issues(|d| d.module.name = " ".into()), "module.name"));
    assert!(has(&issues(|d| d.module.kit = String::new()), "module.kit"));
    assert!(has(
        &issues(|d| d.module.kit_version = "latest".into()),
        "kit_version"
    ));
    assert!(has(&issues(|d| d.ports.clear()), "port"));
    assert!(has(&issues(|d| d.schema = 7), "schema"));
    assert!(issues(|_| {}).is_empty());
}

#[test]
fn validation_catches_port_problems() {
    assert!(has(
        &issues(|d| d.ports[1].id = d.ports[0].id.clone()),
        "duplicate"
    ));
    assert!(has(
        &issues(|d| d.ports[0].id = "Bad Id".into()),
        "valid port id"
    ));
    assert!(has(
        &issues(|d| d.ports[0].direction = Direction::Both),
        "direction"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Power(s) = &mut d.ports[0].spec {
            s.voltage_v = 0.0
        }),
        "voltage_v"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Power(s) = &mut d.ports[0].spec {
            s.phases = 2
        }),
        "phases"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Power(s) = &mut d.ports[0].spec {
            s.simultaneity = 1.5
        }),
        "simultaneity"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Power(s) = &mut d.ports[0].spec {
            s.rated_current_a = -1.0
        }),
        "rated_current_a"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Fluid(s) = &mut d.ports[1].spec {
            s.dn_mm = 0.0
        }),
        "dn_mm"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Fluid(s) = &mut d.ports[1].spec {
            s.medium.clear()
        }),
        "medium"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Signal(s) = &mut d.ports[2].spec {
            s.level_v = None
        }),
        "level_v"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Signal(s) = &mut d.ports[2].spec {
            s.range = Some(AnalogRange::Voltage0To10V)
        }),
        "range"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Safety(s) = &mut d.ports[5].spec {
            s.category = 5
        }),
        "category"
    ));
    assert!(has(
        &issues(|d| if let PortSpec::Safety(s) = &mut d.ports[5].spec {
            s.channels = 3
        }),
        "channels"
    ));
    assert!(has(
        &issues(|d| d.ports[6].direction = Direction::In),
        "direction"
    ));
}

#[test]
fn validation_catches_physical_and_sim_problems() {
    assert!(has(
        &issues(|d| d.physical.as_mut().unwrap().footprint_mm = [0.0, 1.0]),
        "footprint"
    ));
    assert!(has(
        &issues(|d| d.physical.as_mut().unwrap().height_mm = 0.0),
        "height"
    ));
    assert!(has(
        &issues(|d| d.physical.as_mut().unwrap().rotation_steps_deg = vec![45]),
        "rotation"
    ));
    assert!(has(
        &issues(|d| d.physical.as_mut().unwrap().attach[0].port = Some("nope".into())),
        "unknown port"
    ));
    assert!(has(
        &issues(|d| d.physical.as_mut().unwrap().attach[0].x_mm = 99999.0),
        "outside the footprint"
    ));
    assert!(has(&issues(|d| d.sim.step_ms = 0), "step_ms"));
}

#[test]
fn product_and_lift_zone_rules() {
    let mut f = load(FILLER);
    if let PortSpec::Product(s) = &mut f.ports[1].spec {
        s.split = true; // split on an input
    }
    assert!(f.validate().iter().any(|i| i.path.contains("split")));
    let mut f = load(FILLER);
    if let PortSpec::Product(s) = &mut f.ports[2].spec {
        s.merge = true; // merge on an output
    }
    assert!(f.validate().iter().any(|i| i.path.contains("merge")));
    let lift = port(
        "z",
        Direction::Out,
        PortSpec::LiftZone(LiftZoneSpec {
            capacity_kg: None,
            load_kg: None,
            zone: String::new(),
        }),
    );
    let mut d = load(PLC);
    d.ports.push(lift);
    assert!(d.validate().iter().any(|i| i.path.contains("capacity_kg")));
}

#[test]
fn warnings_do_not_block_loading() {
    let d = load(PLC);
    assert!(
        d.validate().iter().any(|i| i.severity == Severity::Warning),
        "PLC fixture has no sim section"
    );
}

#[test]
fn load_dir_reports_good_and_bad_files_together() {
    let dir = std::env::temp_dir().join(format!("novo-site-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.module.toml"), PUMP).unwrap();
    std::fs::write(dir.join("b.module.toml"), "schema = 3").unwrap();
    std::fs::write(dir.join("notes.txt"), "ignored").unwrap();
    let r = ModuleDescriptor::load_dir(&dir).unwrap();
    assert_eq!(r.len(), 2);
    assert!(r[0].1.is_ok());
    assert!(matches!(r[1].1, Err(LoadError::Schema { .. })));
    assert!(matches!(
        ModuleDescriptor::load_dir(Path::new("/definitely/not/here")),
        Err(LoadError::Io { .. })
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---------- matching real-looking descriptors ----------

#[test]
fn pump_outlet_meets_filler_inlet_through_a_reducer() {
    let (pump, filler) = (load(PUMP), load(FILLER));
    let p = connect_ports(&pump, "outlet", &filler, "inlet").unwrap();
    assert_eq!(p.verdict, Verdict::Converter, "{p:?}");
    assert_eq!(
        p.converters,
        vec![Converter::Reducer {
            from_dn_mm: 50.0,
            to_dn_mm: 40.0
        }]
    );
}

#[test]
fn plc_serves_the_pump_station() {
    let (pump, plc) = (load(PUMP), load(PLC));
    assert_eq!(
        connect_ports(&plc, "do_run", &pump, "run_cmd")
            .unwrap()
            .verdict,
        Verdict::Direct
    );
    assert_eq!(
        connect_ports(&pump, "fault", &plc, "di_fault")
            .unwrap()
            .verdict,
        Verdict::Direct
    );
    assert_eq!(
        connect_ports(&plc, "net", &pump, "net").unwrap().verdict,
        Verdict::Direct
    );
    let chain = connect_ports(&plc, "estop_out", &pump, "estop").unwrap();
    assert_eq!(
        chain.verdict,
        Verdict::Direct,
        "category 4 chain serves a category 3 need"
    );
    // The PLC's 24 V PNP level input does not match the pump's level_hi *input* (two inputs).
    assert!(
        connect_ports(&plc, "di_fault", &pump, "level_hi")
            .unwrap()
            .has(Code::DirectionConflict)
    );
}

#[test]
fn unknown_port_ids_are_reported() {
    let (pump, plc) = (load(PUMP), load(PLC));
    assert_eq!(
        connect_ports(&pump, "nope", &plc, "net"),
        Err(ConnectError::UnknownPort {
            module: "pump-station.duplex".into(),
            port: "nope".into()
        })
    );
}

#[test]
fn mains_feeder_for_the_pump_station() {
    // 400 V 3-phase feeder of 32 A offered by a lineup; the pump station declares 24 A at simultaneity 0.8.
    let feeder = power_out(pw(400.0, 3, 32.0));
    let pump = load(PUMP);
    let supply = pump.port("supply").unwrap();
    let p = connect(&feeder, supply);
    assert_eq!(p.verdict, Verdict::Direct);
    assert_eq!(p.warnings().count(), 0, "24 A on 32 A is 75 %");
    // A 16 A feeder is too small.
    assert!(connect(&power_out(pw(400.0, 3, 16.0)), supply).has(Code::Capacity));
}

#[test]
fn bus_group_of_the_site() {
    let (pump, plc) = (load(PUMP), load(PLC));
    let master = plc.port("net").unwrap();
    let slave = pump.port("net").unwrap();
    let g = connect_group(&[master], &[slave]);
    assert_eq!(g.verdict, Verdict::Direct);
}

// ---------- mirrors ----------

#[test]
fn every_port_kind_connects_to_its_mirror() {
    let ports = vec![
        power_out(pw(400.0, 3, 16.0)),
        power_in(pw(24.0, 1, 3.0)),
        sig_out(dig(SignalRole::Fault, 24.0, DigitalLogic::Contact)),
        sig_in(dig(SignalRole::Fault, 24.0, DigitalLogic::Pnp)),
        sig_out(ana(SignalRole::FlowPv, AnalogRange::Current4To20Ma)),
        port(
            "i",
            Direction::Out,
            PortSpec::Interlock(InterlockSpec {
                role: InterlockRole::PermitRun,
                condition: "x".into(),
            }),
        ),
        port(
            "s",
            Direction::In,
            PortSpec::Safety(safety(SafetyFunction::GuardDoor, 3)),
        ),
        bus_port("b", bus(BusProtocol::Ethercat, BusRole::Master)),
        bus_port("b", bus(BusProtocol::Ethercat, BusRole::Node)),
        port(
            "f",
            Direction::Out,
            PortSpec::Fluid(FluidSpec {
                pressure_bar: Some(3.0),
                temp_c: Some(20.0),
                flow_m3h: Some(5.0),
                ..fl("water", 32.0)
            }),
        ),
        port(
            "f",
            Direction::In,
            PortSpec::Fluid(FluidSpec {
                pressure_bar: Some(2.0),
                max_pressure_bar: Some(6.0),
                max_temp_c: Some(40.0),
                flow_m3h: Some(5.0),
                ..fl("water", 32.0)
            }),
        ),
        port(
            "a",
            Direction::Out,
            PortSpec::Air(FluidSpec {
                pressure_bar: Some(6.0),
                ..fl("air", 10.0)
            }),
        ),
        port("p", Direction::Out, PortSpec::Product(prod("pallet"))),
        port("p", Direction::In, PortSpec::Product(prod("pallet"))),
        port(
            "z",
            Direction::Out,
            PortSpec::LiftZone(LiftZoneSpec {
                capacity_kg: Some(3000.0),
                load_kg: None,
                zone: "bay".into(),
            }),
        ),
        port(
            "z",
            Direction::In,
            PortSpec::LiftZone(LiftZoneSpec {
                capacity_kg: None,
                load_kg: Some(1000.0),
                zone: "bay".into(),
            }),
        ),
        port(
            "h",
            Direction::Out,
            PortSpec::Heat(HeatSpec { power_w: 500.0 }),
        ),
    ];
    for p in &ports {
        let m = mirror(p);
        assert_ne!(m.id, p.id);
        let r = connect(p, &m);
        assert_eq!(r.verdict, Verdict::Direct, "{:?} {:?}", p.spec.kind(), r);
        assert_eq!(r.warnings().count(), 0, "{:?} {:?}", p.spec.kind(), r);
    }
}

#[test]
fn self_test_flags_a_descriptor_the_matcher_cannot_read() {
    let mut d = load(PUMP);
    if let PortSpec::Signal(s) = &mut d.ports[2].spec {
        s.level_v = None; // incomplete digital signal
    }
    assert!(!self_test(&d).is_empty());
}
