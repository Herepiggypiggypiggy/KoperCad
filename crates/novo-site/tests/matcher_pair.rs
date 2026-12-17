//! Known cases for `connect`: every rule has a case that passes and one that fails, with the number behind it.

mod common;
use common::*;
use novo_site::interface::*;
use novo_site::matcher::*;

fn conv(p: &Proposal) -> &[Converter] {
    &p.converters
}

// ---------- general ----------

#[test]
fn kind_direction_and_order() {
    let a = power_out(pw(400.0, 3, 16.0));
    let b = sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp));
    assert!(connect(&a, &b).has(Code::KindMismatch));
    let two_out = power_out(pw(400.0, 3, 16.0));
    assert!(connect(&a, &two_out).has(Code::DirectionConflict));
    let l = power_in(pw(400.0, 3, 5.0));
    assert_eq!(
        connect(&a, &l),
        connect(&l, &a),
        "argument order must not matter"
    );
    assert_eq!(connect(&a, &l).verdict, Verdict::Direct);
}

#[test]
fn air_and_fluid_do_not_mix() {
    let f = port("f", Direction::Out, PortSpec::Fluid(fl("air", 25.0)));
    let a = port("a", Direction::In, PortSpec::Air(fl("air", 25.0)));
    assert!(connect(&f, &a).has(Code::KindMismatch));
}

#[test]
fn mismatch_clears_converters() {
    // 400 V to 230 V would be a transformer, but the phase count already fails.
    let p = connect(&power_out(pw(400.0, 3, 16.0)), &power_in(pw(230.0, 1, 5.0)));
    assert_eq!(p.verdict, Verdict::Mismatch);
    assert!(conv(&p).is_empty());
    assert!(p.has(Code::PhaseCount));
}

// ---------- power ----------

#[test]
fn power_direct_and_utilisation() {
    let src = power_out(pw(400.0, 3, 16.0));
    assert_eq!(
        connect(&src, &power_in(pw(400.0, 3, 11.0))).verdict,
        Verdict::Direct
    ); // 69 %
    let near = connect(&src, &power_in(pw(400.0, 3, 15.0))); // 94 %
    assert_eq!(near.verdict, Verdict::Direct);
    assert!(near.has(Code::HighUtilisation));
    let over = connect(&src, &power_in(pw(400.0, 3, 17.0)));
    assert_eq!(over.verdict, Verdict::Mismatch);
    assert!(over.has(Code::Capacity));
}

#[test]
fn power_voltage_tolerance_is_ten_percent() {
    let src = power_out(pw(400.0, 3, 16.0));
    assert_eq!(
        connect(&src, &power_in(pw(380.0, 3, 5.0))).verdict,
        Verdict::Direct
    ); // 5 %
    assert_eq!(
        connect(&src, &power_in(pw(360.0, 3, 5.0))).verdict,
        Verdict::Direct
    ); // 10 %
    let far = connect(&src, &power_in(pw(230.0, 3, 5.0)));
    assert_eq!(far.verdict, Verdict::Converter);
    assert_eq!(
        conv(&far),
        &[Converter::Transformer {
            primary_v: 400.0,
            secondary_v: 230.0,
            phases: 3
        }]
    );
}

#[test]
fn transformer_current_is_converted_to_the_source_side() {
    // 230 V 3-phase 10 A load: 230*sqrt3*10 = 3983.7 VA, over 0.98 = 4065 VA, over 400*sqrt3 = 5.867 A.
    let load = power_in(pw(230.0, 3, 10.0));
    assert!(connect(&power_out(pw(400.0, 3, 5.8)), &load).has(Code::Capacity));
    let ok = connect(&power_out(pw(400.0, 3, 6.0)), &load);
    assert!(ok.is_ok(), "{ok:?}");
}

#[test]
fn power_supply_current_on_the_ac_side() {
    // 24 V DC 5 A = 120 W, over 0.9 = 133.3 W, on 400 V 3-phase = 0.1924 A.
    let load = power_in(pw_dc(24.0, 5.0));
    let tight = connect(&power_out(pw(400.0, 3, 0.19)), &load);
    assert!(tight.has(Code::Capacity));
    let ok = connect(&power_out(pw(400.0, 3, 6.3)), &load);
    assert_eq!(ok.verdict, Verdict::Converter);
    assert_eq!(
        conv(&ok),
        &[Converter::PowerSupply {
            ac_v: 400.0,
            dc_v: 24.0
        }]
    );
}

#[test]
fn dc_to_dc_converter_and_dc_to_ac() {
    let c = connect(&power_out(pw_dc(48.0, 10.0)), &power_in(pw_dc(24.0, 2.0)));
    assert_eq!(
        conv(&c),
        &[Converter::DcDcConverter {
            from_v: 48.0,
            to_v: 24.0
        }]
    );
    assert_eq!(
        connect(&power_out(pw_dc(24.0, 10.0)), &power_in(pw_dc(26.0, 2.0))).verdict,
        Verdict::Direct
    );
    let bad = connect(&power_out(pw_dc(24.0, 10.0)), &power_in(pw(230.0, 1, 1.0)));
    assert!(bad.has(Code::CurrentKind));
}

#[test]
fn phases_and_frequency_must_match() {
    assert!(
        connect(&power_out(pw(400.0, 3, 16.0)), &power_in(pw(230.0, 1, 5.0))).has(Code::PhaseCount)
    );
    let mut hz60 = pw(400.0, 3, 16.0);
    hz60.frequency_hz = Some(60.0);
    assert!(connect(&power_out(hz60), &power_in(pw(400.0, 3, 5.0))).has(Code::Frequency));
    let mut hz50 = pw(400.0, 3, 16.0);
    hz50.frequency_hz = Some(50.0);
    assert!(connect(&power_out(hz50), &power_in(pw(400.0, 3, 5.0))).is_ok());
}

#[test]
fn feeder_kinds() {
    let mut offered = pw(400.0, 3, 16.0);
    offered.feeders = vec![FeederKind::BreakerContactor, FeederKind::Direct];
    let src = power_out(offered);
    let mut wants_drive = pw(400.0, 3, 5.0);
    wants_drive.feeders = vec![FeederKind::Drive];
    assert!(connect(&src, &power_in(wants_drive)).has(Code::FeederKind));
    let mut wants_starter = pw(400.0, 3, 5.0);
    wants_starter.feeders = vec![FeederKind::Drive, FeederKind::BreakerContactor];
    assert!(connect(&src, &power_in(wants_starter)).is_ok());
    let mut any = pw(400.0, 3, 5.0);
    any.feeders = vec![FeederKind::Any];
    assert!(connect(&src, &power_in(any)).is_ok());
    assert!(
        connect(&src, &power_in(pw(400.0, 3, 5.0))).is_ok(),
        "an empty list means any"
    );
}

#[test]
fn earthing_and_peak_warn_but_do_not_block() {
    let mut s = pw(400.0, 3, 16.0);
    s.earthing = Some(Earthing::Tn);
    s.peak_current_a = Some(40.0);
    let mut l = pw(400.0, 3, 5.0);
    l.earthing = Some(Earthing::It);
    l.peak_current_a = Some(60.0);
    let p = connect(&power_out(s), &power_in(l));
    assert_eq!(p.verdict, Verdict::Direct);
    assert!(p.has(Code::Earthing) && p.has(Code::PeakCurrent));
    assert_eq!(p.warnings().count(), 2);
}

// ---------- signal ----------

#[test]
fn signal_direct_and_roles() {
    let out = sig_out(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp));
    assert_eq!(
        connect(
            &out,
            &sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp))
        )
        .verdict,
        Verdict::Direct
    );
    assert!(
        connect(
            &out,
            &sig_in(dig(SignalRole::Fault, 24.0, DigitalLogic::Pnp))
        )
        .has(Code::SignalRole)
    );
    assert!(
        connect(
            &out,
            &sig_in(dig(SignalRole::Generic, 24.0, DigitalLogic::Pnp))
        )
        .is_ok(),
        "generic input takes any role"
    );
    let generic_out = sig_out(dig(SignalRole::Generic, 24.0, DigitalLogic::Pnp));
    assert!(
        connect(
            &generic_out,
            &sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp))
        )
        .has(Code::SignalRole)
    );
}

#[test]
fn digital_levels_and_logic() {
    let out = sig_out(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp));
    let to_npn = connect(
        &out,
        &sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Npn)),
    );
    assert_eq!(
        conv(&to_npn),
        &[Converter::InterposingRelay {
            coil_v: 24.0,
            contact_v: 24.0
        }]
    );
    let to_5v = connect(
        &out,
        &sig_in(dig(SignalRole::RunCmd, 5.0, DigitalLogic::Pnp)),
    );
    assert_eq!(
        conv(&to_5v),
        &[Converter::LevelConverter {
            from_v: 24.0,
            to_v: 5.0
        }]
    );
    let mut ac_in = dig(SignalRole::RunCmd, 230.0, DigitalLogic::Pnp);
    ac_in.current = CurrentKind::Ac;
    let to_ac = connect(&out, &sig_in(ac_in));
    assert_eq!(
        conv(&to_ac),
        &[Converter::InterposingRelay {
            coil_v: 24.0,
            contact_v: 230.0
        }]
    );
}

#[test]
fn contact_outputs_and_inputs() {
    let c250 = sig_out(dig(SignalRole::Fault, 250.0, DigitalLogic::Contact));
    assert_eq!(
        connect(
            &c250,
            &sig_in(dig(SignalRole::Fault, 24.0, DigitalLogic::Pnp))
        )
        .verdict,
        Verdict::Direct
    );
    let c24 = sig_out(dig(SignalRole::Fault, 24.0, DigitalLogic::Contact));
    let rated_low = connect(
        &c24,
        &sig_in(dig(SignalRole::Fault, 230.0, DigitalLogic::Pnp)),
    );
    assert_eq!(
        conv(&rated_low),
        &[Converter::InterposingRelay {
            coil_v: 24.0,
            contact_v: 230.0
        }]
    );
    // A transistor output cannot drive an input that expects a dry contact.
    let pnp = sig_out(dig(SignalRole::Fault, 24.0, DigitalLogic::Pnp));
    let dry_in = connect(
        &pnp,
        &sig_in(dig(SignalRole::Fault, 24.0, DigitalLogic::Contact)),
    );
    assert_eq!(dry_in.verdict, Verdict::Converter);
}

#[test]
fn analog_ranges() {
    let out = sig_out(ana(SignalRole::FlowPv, AnalogRange::Current4To20Ma));
    assert_eq!(
        connect(
            &out,
            &sig_in(ana(SignalRole::FlowPv, AnalogRange::Current4To20Ma))
        )
        .verdict,
        Verdict::Direct
    );
    let v = connect(
        &out,
        &sig_in(ana(SignalRole::FlowPv, AnalogRange::Voltage0To10V)),
    );
    assert_eq!(v.verdict, Verdict::Converter);
    assert!(matches!(conv(&v), [Converter::SignalIsolator { .. }]));
    let d = connect(
        &out,
        &sig_in(dig(SignalRole::FlowPv, 24.0, DigitalLogic::Pnp)),
    );
    assert!(
        d.has(Code::SignalForm),
        "4-20 mA into a digital input is refused"
    );
}

#[test]
fn slow_signal_into_fast_input_warns() {
    let mut s = dig(SignalRole::RunFb, 24.0, DigitalLogic::Pnp);
    s.response = Some(ResponseClass::Slow);
    let mut d = dig(SignalRole::RunFb, 24.0, DigitalLogic::Pnp);
    d.response = Some(ResponseClass::Fast);
    let p = connect(&sig_out(s), &sig_in(d));
    assert_eq!(p.verdict, Verdict::Direct);
    assert!(p.has(Code::SignalResponse));
}

#[test]
fn incomplete_digital_is_refused() {
    let mut s = dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp);
    s.level_v = None;
    assert!(
        connect(
            &sig_out(s),
            &sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp))
        )
        .has(Code::Incomplete)
    );
}

// ---------- interlock ----------

fn ilk(role: InterlockRole, dir: Direction) -> Port {
    port(
        "i",
        dir,
        PortSpec::Interlock(InterlockSpec {
            role,
            condition: "x".into(),
        }),
    )
}

#[test]
fn interlock_roles() {
    assert!(
        connect(
            &ilk(InterlockRole::CraneInZone, Direction::Out),
            &ilk(InterlockRole::CraneInZone, Direction::In)
        )
        .is_ok()
    );
    assert!(
        connect(
            &ilk(InterlockRole::CraneInZone, Direction::Out),
            &ilk(InterlockRole::PermitRun, Direction::In)
        )
        .has(Code::InterlockRole)
    );
    assert!(
        connect(
            &ilk(InterlockRole::PermitRun, Direction::In),
            &ilk(InterlockRole::PermitRun, Direction::In)
        )
        .has(Code::DirectionConflict)
    );
}

// ---------- safety ----------

fn saf(dir: Direction, s: SafetySpec) -> Port {
    port("s", dir, PortSpec::Safety(s))
}

#[test]
fn safety_category_channels_state_reset_function() {
    let out = saf(Direction::Out, safety(SafetyFunction::EStop, 3));
    assert_eq!(
        connect(&out, &saf(Direction::In, safety(SafetyFunction::EStop, 3))).verdict,
        Verdict::Direct
    );
    assert_eq!(
        connect(&out, &saf(Direction::In, safety(SafetyFunction::EStop, 1))).verdict,
        Verdict::Direct,
        "a better chain may serve a lower need"
    );
    assert!(
        connect(&out, &saf(Direction::In, safety(SafetyFunction::EStop, 4)))
            .has(Code::SafetyCategory)
    );
    assert!(
        connect(
            &out,
            &saf(Direction::In, safety(SafetyFunction::GuardDoor, 3))
        )
        .has(Code::SafetyFunction)
    );
    let mut one = safety(SafetyFunction::EStop, 3);
    one.channels = 1;
    assert!(
        connect(
            &saf(Direction::Out, one.clone()),
            &saf(Direction::In, safety(SafetyFunction::EStop, 3))
        )
        .has(Code::SafetyChannels)
    );
    let mut ss1 = safety(SafetyFunction::EStop, 3);
    ss1.safe_state = SafeState::Ss1;
    assert!(connect(&out, &saf(Direction::In, ss1)).has(Code::SafetyState));
    let mut auto = safety(SafetyFunction::EStop, 3);
    auto.reset = ResetKind::Automatic;
    assert!(
        connect(
            &saf(Direction::Out, auto.clone()),
            &saf(Direction::In, safety(SafetyFunction::EStop, 3))
        )
        .has(Code::SafetyReset)
    );
    // Automatic need, manual chain: stricter than asked, fine.
    assert!(connect(&out, &saf(Direction::In, auto)).is_ok());
}

#[test]
fn safety_zones_cross_with_a_warning() {
    let mut a = safety(SafetyFunction::ZoneStop, 3);
    a.zone = "packaging".into();
    let mut b = safety(SafetyFunction::ZoneStop, 3);
    b.zone = "crane-bay".into();
    let p = connect(&saf(Direction::Out, a), &saf(Direction::In, b));
    assert_eq!(p.verdict, Verdict::Direct);
    assert!(p.has(Code::CrossZone));
}

// ---------- bus ----------

#[test]
fn bus_protocol_and_roles() {
    let m = bus_port("m", bus(BusProtocol::Profinet, BusRole::Master));
    assert!(
        connect(
            &m,
            &bus_port("d", bus(BusProtocol::Profinet, BusRole::Slave))
        )
        .is_ok()
    );
    assert!(
        connect(
            &m,
            &bus_port("d", bus(BusProtocol::Profinet, BusRole::Node))
        )
        .is_ok()
    );
    assert!(
        connect(
            &m,
            &bus_port("d", bus(BusProtocol::Ethercat, BusRole::Slave))
        )
        .has(Code::BusProtocol)
    );
    assert!(
        connect(
            &m,
            &bus_port("d", bus(BusProtocol::Profinet, BusRole::Master))
        )
        .has(Code::BusRoles)
    );
    let s1 = bus_port("a", bus(BusProtocol::Profinet, BusRole::Slave));
    assert!(
        connect(
            &s1,
            &bus_port("b", bus(BusProtocol::Profinet, BusRole::Slave))
        )
        .has(Code::BusRoles)
    );
    // Nodes chain on switched Ethernet protocols only.
    let n = |p| bus_port("n", bus(p, BusRole::Node));
    assert!(connect(&n(BusProtocol::Profinet), &n(BusProtocol::Profinet)).is_ok());
    assert!(connect(&n(BusProtocol::Profibus), &n(BusProtocol::Profibus)).has(Code::BusRoles));
    let other = |name: &str| bus_port("o", bus(BusProtocol::Other(name.into()), BusRole::Slave));
    assert!(connect(&m, &other("x")).has(Code::BusProtocol));
}

#[test]
fn bus_cycle_against_device_limit() {
    let mut m = bus(BusProtocol::Profinet, BusRole::Master);
    m.update_ms = Some(8.0);
    let mut d = bus(BusProtocol::Profinet, BusRole::Slave);
    d.update_ms = Some(4.0);
    assert!(connect(&bus_port("m", m.clone()), &bus_port("d", d)).has(Code::BusUpdateTime));
    let mut d2 = bus(BusProtocol::Profinet, BusRole::Slave);
    d2.update_ms = Some(16.0);
    assert!(connect(&bus_port("m", m), &bus_port("d", d2)).is_ok());
}

// ---------- fluid ----------

fn fluid_out() -> FluidSpec {
    FluidSpec {
        pressure_bar: Some(4.0),
        flow_m3h: Some(30.0),
        temp_c: Some(20.0),
        ..fl("seed-oil", 50.0)
    }
}
fn fluid_in() -> FluidSpec {
    FluidSpec {
        pressure_bar: Some(2.0),
        max_pressure_bar: Some(6.0),
        flow_m3h: Some(25.0),
        max_temp_c: Some(60.0),
        ..fl("seed-oil", 50.0)
    }
}
fn f_out(s: FluidSpec) -> Port {
    port("f_out", Direction::Out, PortSpec::Fluid(s))
}
fn f_in(s: FluidSpec) -> Port {
    port("f_in", Direction::In, PortSpec::Fluid(s))
}

#[test]
fn fluid_direct() {
    assert_eq!(
        connect(&f_out(fluid_out()), &f_in(fluid_in())).verdict,
        Verdict::Direct
    );
}

#[test]
fn fluid_medium_must_match_ignoring_case() {
    let mut i = fluid_in();
    i.medium = "Seed-Oil".into();
    assert!(connect(&f_out(fluid_out()), &f_in(i)).is_ok());
    let mut j = fluid_in();
    j.medium = "water".into();
    assert!(connect(&f_out(fluid_out()), &f_in(j)).has(Code::Medium));
}

#[test]
fn fluid_dn_offers_a_reducer() {
    let mut i = fluid_in();
    i.dn_mm = 40.0;
    let p = connect(&f_out(fluid_out()), &f_in(i));
    assert_eq!(
        conv(&p),
        &[Converter::Reducer {
            from_dn_mm: 50.0,
            to_dn_mm: 40.0
        }]
    );
}

#[test]
fn fluid_pressure_temperature_flow() {
    let mut low = fluid_out();
    low.pressure_bar = Some(1.5);
    assert!(connect(&f_out(low), &f_in(fluid_in())).has(Code::Pressure));
    let mut high = fluid_out();
    high.pressure_bar = Some(7.0);
    assert!(connect(&f_out(high), &f_in(fluid_in())).has(Code::Pressure));
    let mut hot = fluid_out();
    hot.temp_c = Some(80.0);
    assert!(connect(&f_out(hot), &f_in(fluid_in())).has(Code::Temperature));
    let mut weak = fluid_out();
    weak.flow_m3h = Some(10.0);
    let p = connect(&f_out(weak), &f_in(fluid_in()));
    assert_eq!(p.verdict, Verdict::Direct);
    assert!(p.has(Code::Flow));
}

// ---------- product ----------

fn p_out(s: ProductSpec) -> Port {
    port("p_out", Direction::Out, PortSpec::Product(s))
}
fn p_in(s: ProductSpec) -> Port {
    port("p_in", Direction::In, PortSpec::Product(s))
}

#[test]
fn product_direct_and_limits() {
    assert_eq!(
        connect(&p_out(prod("bottle-1l")), &p_in(prod("bottle-1l"))).verdict,
        Verdict::Direct
    );
    assert!(connect(&p_out(prod("bottle-1l")), &p_in(prod("drum-200l"))).has(Code::ItemKind));
    assert!(connect(&p_out(prod("bottle-1l")), &p_in(prod("any"))).is_ok());
    let mut small = prod("bottle-1l");
    small.size_mm = [100.0, 60.0, 150.0];
    assert!(connect(&p_out(prod("bottle-1l")), &p_in(small)).has(Code::ItemSize));
    let mut light = prod("bottle-1l");
    light.mass_kg = 0.5;
    assert!(connect(&p_out(prod("bottle-1l")), &p_in(light)).has(Code::ItemMass));
}

#[test]
fn product_rate_and_height_need_adapters() {
    let mut fast = prod("bottle-1l");
    fast.rate_per_min = 120.0;
    let p = connect(&p_out(fast), &p_in(prod("bottle-1l")));
    assert_eq!(
        conv(&p),
        &[Converter::Buffer {
            offered_per_min: 120.0,
            accepted_per_min: 60.0
        }]
    );
    let mut high = prod("bottle-1l");
    high.height_mm = 1000.0;
    let p = connect(&p_out(prod("bottle-1l")), &p_in(high));
    assert_eq!(conv(&p), &[Converter::HeightAdapter { delta_mm: 100.0 }]);
    let mut near = prod("bottle-1l");
    near.height_mm = 920.0;
    assert_eq!(
        connect(&p_out(prod("bottle-1l")), &p_in(near)).verdict,
        Verdict::Direct,
        "20 mm is within the transfer tolerance"
    );
}

// ---------- lift zone and heat ----------

#[test]
fn lift_zone_capacity() {
    let crane = port(
        "z",
        Direction::Out,
        PortSpec::LiftZone(LiftZoneSpec {
            capacity_kg: Some(5000.0),
            load_kg: None,
            zone: "bay".into(),
        }),
    );
    let pick = |kg| {
        port(
            "pick",
            Direction::In,
            PortSpec::LiftZone(LiftZoneSpec {
                capacity_kg: None,
                load_kg: Some(kg),
                zone: "bay".into(),
            }),
        )
    };
    assert!(connect(&crane, &pick(4800.0)).is_ok());
    assert!(connect(&crane, &pick(5200.0)).has(Code::LiftCapacity));
}

#[test]
fn heat_into_a_smaller_sink_warns() {
    let h = |dir, w| port("h", dir, PortSpec::Heat(HeatSpec { power_w: w }));
    assert_eq!(
        connect(&h(Direction::Out, 800.0), &h(Direction::In, 1000.0)).verdict,
        Verdict::Direct
    );
    let p = connect(&h(Direction::Out, 1200.0), &h(Direction::In, 1000.0));
    assert!(p.is_ok() && p.has(Code::HeatLoad));
}

#[test]
fn tank_level_analog_role() {
    let out = sig_out(ana(SignalRole::LevelPv, AnalogRange::Current4To20Ma));
    assert!(
        connect(
            &out,
            &sig_in(ana(SignalRole::LevelPv, AnalogRange::Current4To20Ma))
        )
        .is_ok()
    );
    assert!(
        connect(
            &out,
            &sig_in(ana(SignalRole::FlowPv, AnalogRange::Current4To20Ma))
        )
        .has(Code::SignalRole)
    );
}
