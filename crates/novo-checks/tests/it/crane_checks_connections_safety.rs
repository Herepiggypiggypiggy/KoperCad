//! Groups C (connections) and E (safety functions): a clean fixture and mutations.

use novo_checks::crane::*;

fn run_all(m: &Model) -> Vec<Finding> {
    run(m, &Settings::default())
}

fn ids(f: &[Finding]) -> Vec<&'static str> {
    f.iter().map(|x| x.check).collect()
}

fn cu(number: &str, kind: ContactKind) -> ContactUse {
    ContactUse {
        number: number.into(),
        kind,
    }
}

fn good() -> Model {
    Model {
        pins: vec![
            Pin {
                owner: "-K1".into(),
                pin: "A1".into(),
                kind: PinKind::Device,
                page: 1,
                wired: true,
            },
            Pin {
                owner: "-X1".into(),
                pin: "1".into(),
                kind: PinKind::Terminal,
                page: 1,
                wired: true,
            },
        ],
        wire_ends: vec![WireEnd {
            wire: "w1".into(),
            page: 1,
            ends_on_facing_point: true,
        }],
        relays: vec![Relay {
            tag: "-K1".into(),
            coil_drawn: true,
            contacts: vec![
                cu("13-14", ContactKind::No),
                cu("21-22", ContactKind::Nc),
                cu("11-12-14", ContactKind::Changeover),
            ],
            type_contacts: Some(vec![
                "13-14".into(),
                "21-22".into(),
                "11-12-14".into(),
                "33-34".into(),
            ]),
            type_size: Some(4),
            family_sizes: vec![2, 4],
        }],
        nets: vec![
            NetUse {
                name: "L1".into(),
                page: 1,
                sources: vec!["-Q1".into()],
                voltages: vec!["400 V".into()],
                function_code: "=SUP".into(),
                class: VoltageClass::Supply,
            },
            NetUse {
                name: "C1".into(),
                page: 2,
                sources: vec!["-T1".into()],
                voltages: vec!["48 V".into()],
                function_code: "=CTL".into(),
                class: VoltageClass::Control,
            },
        ],
        codes: Some(FunctionCodes {
            supply: "=SUP".into(),
            control: "=CTL".into(),
        }),
        conductors: vec![Conductor {
            kind: ConductorKind::Pe,
            name: "PE".into(),
            breaks: vec![],
        }],
        cable_cores: vec![CableCores {
            tag: "-W1".into(),
            declared_cores: 4,
            cross_section_mm2: Some(1.5),
            cores: vec![
                CoreUse {
                    name: "1".into(),
                    size_mm2: Some(1.5),
                    used: true,
                    use_text: "coil".into(),
                },
                CoreUse {
                    name: "2".into(),
                    size_mm2: Some(1.5),
                    used: false,
                    use_text: String::new(),
                },
            ],
        }],
        terminals: vec![TerminalRef {
            id: 5,
            strip: "-X1".into(),
            number: "1".into(),
            page: 1,
        }],
        windings: vec![MotorWinding {
            motor: "-M1".into(),
            winding: "main".into(),
            phases: [Some(Phase::L1), Some(Phase::L2), Some(Phase::L3)],
        }],
        coil_supplies: vec![CoilSupply {
            tag: "-K1".into(),
            sides: [CoilSide::Control, CoilSide::Zero],
        }],
        neutral_uses: vec![NeutralUse {
            device: "-X9".into(),
            kind: NeutralDevice::External,
        }],
        plug_pins: vec![
            PlugPin {
                plug: "-X5".into(),
                pin: "1".into(),
                half: PlugHalf::Plug,
                wired: true,
            },
            PlugPin {
                plug: "-X5".into(),
                pin: "1".into(),
                half: PlugHalf::Socket,
                wired: true,
            },
        ],
        ..Model::default()
    }
}

#[test]
fn clean_connections_report_only_the_plug_overview() {
    let f = run_all(&good());
    assert_eq!(ids(&f), ["C18"]);
    assert_eq!(f[0].severity, Severity::Info);
    assert!(
        f[0].message.starts_with("1 of 1 pins wired"),
        "{}",
        f[0].message
    );
}

fn only(m: &Model, id: &str) -> Vec<Finding> {
    run_all(m).into_iter().filter(|f| f.check == id).collect()
}

#[test]
fn each_connection_check_fires() {
    type Mutation = Box<dyn Fn(&mut Model)>;
    let cases: Vec<(&str, usize, Mutation)> = vec![
        ("C01", 1, Box::new(|m| m.pins[0].wired = false)),
        ("C02", 1, Box::new(|m| m.pins[1].wired = false)),
        (
            "C03",
            1,
            Box::new(|m| m.wire_ends[0].ends_on_facing_point = false),
        ),
        ("C04", 1, Box::new(|m| m.relays[0].coil_drawn = false)),
        (
            "C05",
            1,
            Box::new(|m| m.relays[0].contacts[0] = cu("13-14", ContactKind::Nc)),
        ),
        (
            "C06",
            1,
            Box::new(|m| m.relays[0].contacts.push(cu("43-44", ContactKind::No))),
        ),
        (
            "C07",
            1,
            Box::new(|m| m.relays[0].contacts.push(cu("13-14", ContactKind::No))),
        ),
        ("C08", 1, Box::new(|m| m.relays[0].contacts.truncate(1))),
        (
            "C09",
            2,
            Box::new(|m| {
                m.nets[0].sources.push("-Q2".into());
                m.nets[0].voltages.push("230 V".into());
            }),
        ),
        (
            "C10",
            1,
            Box::new(|m| m.nets[1].function_code = "=SUP".into()),
        ),
        (
            "C11",
            1,
            Box::new(|m| m.conductors[0].breaks.push("page 3, contact -K2".into())),
        ),
        (
            "C12",
            1,
            Box::new(|m| m.cable_cores[0].cores[0].use_text.clear()),
        ),
        ("C13", 1, Box::new(|m| m.terminals[0].strip.clear())),
        (
            "C14",
            1,
            Box::new(|m| m.windings[0].phases[2] = Some(Phase::L1)),
        ),
        (
            "C15",
            1,
            Box::new(|m| m.coil_supplies[0].sides = [CoilSide::Control, CoilSide::Other]),
        ),
        (
            "C16",
            1,
            Box::new(|m| m.neutral_uses[0].kind = NeutralDevice::Other),
        ),
        ("C17", 1, Box::new(|m| m.plug_pins[1].wired = false)),
    ];
    for (id, n, mutate) in cases {
        let mut m = good();
        mutate(&mut m);
        let got = only(&m, id);
        assert_eq!(got.len(), n, "{id}: {got:#?}");
        // The mutation must not disturb any other check except the overview.
        let others: Vec<_> = run_all(&m)
            .into_iter()
            .filter(|f| f.check != id && f.check != "C18")
            .collect();
        assert!(others.is_empty(), "{id} also caused {others:#?}");
    }
}

#[test]
fn contact_number_rules() {
    let mut m = good();
    let r = &mut m.relays[0];
    r.type_contacts = None;
    r.type_size = None;
    // 2/6 = NC, 4/8 = NO; 1/3/5/7 are first pins and say nothing.
    r.contacts = vec![
        cu("13-14", ContactKind::No),
        cu("53-54", ContactKind::No),
        cu("67-68", ContactKind::No),
        cu("21-22", ContactKind::Nc),
        cu("61-62", ContactKind::Nc),
        cu("75-76", ContactKind::Nc),
        cu("1-2", ContactKind::Main),
        cu("3-4", ContactKind::Main),
    ];
    assert_eq!(ids(&run_all(&m)), ["C18"]);
    m.relays[0].contacts = vec![
        cu("13-15", ContactKind::No),
        cu("1x-14", ContactKind::No),
        cu("13", ContactKind::No),
        cu("11-12-13", ContactKind::Changeover),
    ];
    assert_eq!(ids(&only(&m, "C05")).len(), 4);
}

#[test]
fn plug_overview_lists_free_pins() {
    let mut m = good();
    m.plug_pins.push(PlugPin {
        plug: "-X5".into(),
        pin: "2".into(),
        half: PlugHalf::Plug,
        wired: false,
    });
    m.plug_pins.push(PlugPin {
        plug: "-X5".into(),
        pin: "2".into(),
        half: PlugHalf::Socket,
        wired: false,
    });
    let f = only(&m, "C18");
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].message, "1 of 2 pins wired; free: 2");
    // A pin present on one half only is not a one-sided wiring finding.
    m.plug_pins.push(PlugPin {
        plug: "-X6".into(),
        pin: "1".into(),
        half: PlugHalf::Plug,
        wired: true,
    });
    assert!(only(&m, "C17").is_empty());
}

#[test]
fn relay_size_needs_a_smaller_fitting_size() {
    let mut m = good();
    m.relays[0].family_sizes = vec![4];
    m.relays[0].contacts.truncate(1);
    assert!(only(&m, "C08").is_empty());
    m.relays[0].family_sizes = vec![2, 4];
    assert_eq!(only(&m, "C08").len(), 1);
    // A relay with no contacts drawn at all is C04, not C08.
    m.relays[0].contacts.clear();
    assert!(only(&m, "C08").is_empty());
}

#[test]
fn net_class_needs_codes() {
    let mut m = good();
    m.codes = None;
    m.nets[1].function_code = "=SUP".into();
    assert!(only(&m, "C10").is_empty());
}

// ------------------------------------------------------------------ E

fn motor(tag: &str) -> Motor {
    Motor {
        tag: tag.into(),
        unit: "u".into(),
        role: Role::Hoist,
        fast_a: Some(5.0),
        slow_a: None,
        rpm: Some(1400.0),
        ed_percent: Some(40.0),
        symbol_type: "T".into(),
        nameplate_type: "T".into(),
    }
}

fn safe() -> Model {
    Model {
        motors: vec![motor("-M1")],
        safety_relays: vec!["-K90".into()],
        motor_supplies: vec![MotorSupply {
            motor: "-M1".into(),
            contactors: vec![
                SupplyContactor {
                    tag: "-K10".into(),
                    enable_paths: vec![vec!["-S1".into()], vec!["-K11".into()]],
                },
                SupplyContactor {
                    tag: "-K1".into(),
                    enable_paths: vec![vec!["-K90".into(), "-S2".into()]],
                },
            ],
        }],
        hoist_faults: vec![HoistFault {
            hoist: "-M1".into(),
            fault: "overload".into(),
            blocks_hoisting: true,
            blocks_lowering: false,
        }],
        monitored_motors: Some(vec!["-M1".into()]),
        lamps: vec![LampCoverage {
            lamp: "-H1".into(),
            required: vec!["rest".into(), "estop".into()],
            defined: vec!["rest".into(), "estop".into()],
        }],
        limits: vec![LimitUse {
            tag: "-S5".into(),
            cuts: vec!["hoist up".into()],
        }],
        ptc_relays: vec![PtcRelay {
            tag: "-K20".into(),
            supplied: SupplySide::Before,
        }],
        safety_channels: vec![
            SafetyChannel {
                function: "estop".into(),
                channel: Channel::A,
                cable: "-W1".into(),
                moving: true,
                deviation_recorded: false,
            },
            SafetyChannel {
                function: "estop".into(),
                channel: Channel::B,
                cable: "-W2".into(),
                moving: true,
                deviation_recorded: false,
            },
        ],
        ..Model::default()
    }
}

#[test]
fn clean_safety_has_only_the_limit_information() {
    let f = run_all(&safe());
    assert_eq!(ids(&f), ["E05"]);
    assert_eq!(f[0].severity, Severity::Info);
    assert_eq!(f[0].message, "cuts: hoist up");
}

#[test]
fn each_safety_check_fires() {
    type Mutation = Box<dyn Fn(&mut Model)>;
    let cases: Vec<(&str, Severity, Mutation)> = vec![
        // The only contactor with a safety relay in series also has a bypass path.
        (
            "E01",
            Severity::Error,
            Box::new(|m| {
                m.motor_supplies[0].contactors[1]
                    .enable_paths
                    .push(vec!["-S9".into()])
            }),
        ),
        (
            "E02",
            Severity::Warning,
            Box::new(|m| m.hoist_faults[0].blocks_lowering = true),
        ),
        (
            "E03",
            Severity::Warning,
            Box::new(|m| m.monitored_motors = Some(vec![])),
        ),
        (
            "E04",
            Severity::Warning,
            Box::new(|m| m.lamps[0].defined.pop().map(drop).unwrap_or(())),
        ),
        (
            "E06",
            Severity::Warning,
            Box::new(|m| m.ptc_relays[0].supplied = SupplySide::After),
        ),
        (
            "E07",
            Severity::Error,
            Box::new(|m| m.safety_channels[1].cable = "-W1".into()),
        ),
    ];
    for (id, sev, mutate) in cases {
        let mut m = safe();
        mutate(&mut m);
        let f: Vec<Finding> = run_all(&m)
            .into_iter()
            .filter(|f| f.check != "E05")
            .collect();
        assert_eq!(ids(&f), [id], "{id}: {f:#?}");
        assert_eq!(f[0].severity, sev, "{id}");
    }
}

#[test]
fn estop_edge_cases() {
    let mut m = safe();
    // No contactor at all.
    m.motor_supplies[0].contactors.clear();
    assert!(
        run_all(&m)[0]
            .message
            .contains("no contactor in its supply")
    );
    // A contactor with no enable path cannot be energised and does not count.
    let mut m = safe();
    m.motor_supplies[0].contactors[1].enable_paths.clear();
    assert_eq!(ids(&run_all(&m)).first(), Some(&"E01"));
    // Two contactors: either may carry the safety relay.
    let mut m = safe();
    m.motor_supplies[0].contactors.swap(0, 1);
    assert_eq!(ids(&run_all(&m)), ["E05"]);
}

#[test]
fn hoist_fault_must_block_hoisting() {
    let mut m = safe();
    m.hoist_faults[0].blocks_hoisting = false;
    let f = run_all(&m)
        .into_iter()
        .filter(|f| f.check == "E02")
        .collect::<Vec<_>>();
    assert_eq!(f.len(), 1);
    assert!(f[0].message.contains("does not block hoisting"));
}

#[test]
fn unknown_thermal_data_is_not_a_finding_and_limit_without_cut_is_reported() {
    let mut m = safe();
    m.monitored_motors = None;
    m.limits[0].cuts.clear();
    let f = run_all(&m);
    assert_eq!(ids(&f), ["E05"]);
    assert_eq!(f[0].message, "limit cuts nothing");
}

#[test]
fn shared_moving_cable_with_recorded_deviation_is_a_warning_and_fixed_cable_is_fine() {
    let mut m = safe();
    m.safety_channels[1].cable = "-W1".into();
    m.safety_channels[0].deviation_recorded = true;
    let f: Vec<Finding> = run_all(&m)
        .into_iter()
        .filter(|f| f.check == "E07")
        .collect();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].severity, Severity::Warning);
    assert!(f[0].message.contains("deviation recorded"));
    for c in &mut m.safety_channels {
        c.moving = false;
    }
    assert!(run_all(&m).iter().all(|f| f.check != "E07"));
}
