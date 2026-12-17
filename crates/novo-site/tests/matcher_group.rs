//! Known cases for `connect_group`: fan-out, fan-in, buses and summed loads.

mod common;
use common::*;
use novo_site::interface::*;
use novo_site::matcher::*;

fn refs(v: &[Port]) -> Vec<&Port> {
    v.iter().collect()
}

#[test]
fn empty_and_mixed_and_many_to_many() {
    let a = power_out(pw(400.0, 3, 16.0));
    let b = power_in(pw(400.0, 3, 4.0));
    assert!(connect_group(&[], &[&b]).has(Code::NoMembers));
    assert!(connect_group(&[&a], &[]).has(Code::NoMembers));
    let s = sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp));
    assert!(connect_group(&[&a], &[&b, &s]).has(Code::MixedKinds));
    let a2 = power_out(pw(400.0, 3, 16.0));
    let b2 = power_in(pw(400.0, 3, 4.0));
    let g = connect_group(&[&a, &a2], &[&b, &b2]);
    assert!(g.has(Code::ManyToMany));
    assert_eq!(g.verdict, Verdict::Mismatch);
}

#[test]
fn one_to_one_group_equals_pair() {
    let a = power_out(pw(400.0, 3, 16.0));
    let b = power_in(pw(400.0, 3, 4.0));
    let g = connect_group(&[&a], &[&b]);
    assert_eq!(g.verdict, Verdict::Direct);
    assert_eq!(g.pairs.len(), 1);
    assert_eq!(g.pairs[0].1, connect(&a, &b));
}

// ---------- power ----------

#[test]
fn feeder_sums_loads_with_simultaneity() {
    let src = power_out(pw(400.0, 3, 20.0));
    let loads: Vec<Port> = (0..4).map(|_| power_in(pw(400.0, 3, 8.0))).collect(); // 32 A together
    let g = connect_group(&[&src], &refs(&loads));
    assert!(g.has(Code::Capacity), "4 x 8 A on a 20 A feeder");
    assert_eq!(g.verdict, Verdict::Mismatch);
    // Only half of the load runs at once: 4 x 8 x 0.5 = 16 A, 80 % exactly is not above the warning limit.
    let part: Vec<Port> = (0..4)
        .map(|_| {
            let mut l = pw(400.0, 3, 8.0);
            l.simultaneity = 0.5;
            power_in(l)
        })
        .collect();
    let g = connect_group(&[&src], &refs(&part));
    assert_eq!(g.verdict, Verdict::Direct);
    assert!(!g.has(Code::Capacity) && !g.has(Code::HighUtilisation));
    // 18 A of running load warns.
    let loads: Vec<Port> = (0..3).map(|_| power_in(pw(400.0, 3, 6.0))).collect();
    assert!(connect_group(&[&src], &refs(&loads)).has(Code::HighUtilisation));
}

#[test]
fn worst_start_is_found() {
    let mut s = pw(400.0, 3, 40.0);
    s.peak_current_a = Some(60.0);
    let src = power_out(s);
    let mk = |run, peak| {
        let mut l = pw(400.0, 3, run);
        l.peak_current_a = Some(peak);
        power_in(l)
    };
    // Running 10 + 10 + 10 = 30 A; one starts at 50 A: 30 - 10 + 50 = 70 A > 60 A.
    let loads = [mk(10.0, 30.0), mk(10.0, 50.0), mk(10.0, 30.0)];
    let g = connect_group(&[&src], &refs(&loads));
    assert!(g.has(Code::PeakCurrent));
    assert_eq!(
        g.verdict,
        Verdict::Direct,
        "a start peak is a warning, not an error"
    );
    let soft = [mk(10.0, 30.0), mk(10.0, 35.0), mk(10.0, 30.0)];
    assert!(!connect_group(&[&src], &refs(&soft)).has(Code::PeakCurrent)); // 30-10+35 = 55 A
}

#[test]
fn sources_cannot_be_paralleled_onto_one_load() {
    let a = power_out(pw(400.0, 3, 16.0));
    let b = power_out(pw(400.0, 3, 16.0));
    let l = power_in(pw(400.0, 3, 5.0));
    assert!(connect_group(&[&a, &b], &[&l]).has(Code::ParallelSources));
}

// ---------- signal ----------

#[test]
fn faults_fan_in_as_or_ready_as_and() {
    let faults: Vec<Port> = (0..3)
        .map(|_| sig_out(dig(SignalRole::Fault, 24.0, DigitalLogic::Contact)))
        .collect();
    let plc = sig_in(dig(SignalRole::Fault, 24.0, DigitalLogic::Pnp));
    let g = connect_group(&refs(&faults), &[&plc]);
    assert_eq!(g.verdict, Verdict::Direct);
    assert_eq!(g.combine, Some(Combine::Or));
    let ready: Vec<Port> = (0..2)
        .map(|_| sig_out(dig(SignalRole::Ready, 24.0, DigitalLogic::Pnp)))
        .collect();
    let plc_r = sig_in(dig(SignalRole::Ready, 24.0, DigitalLogic::Pnp));
    assert_eq!(
        connect_group(&refs(&ready), &[&plc_r]).combine,
        Some(Combine::And)
    );
}

#[test]
fn commands_and_analogs_do_not_share_an_input() {
    let cmds: Vec<Port> = (0..2)
        .map(|_| sig_out(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp)))
        .collect();
    let i = sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp));
    assert!(connect_group(&refs(&cmds), &[&i]).has(Code::FanIn));
    let an: Vec<Port> = (0..2)
        .map(|_| sig_out(ana(SignalRole::FlowPv, AnalogRange::Current4To20Ma)))
        .collect();
    let ai = sig_in(ana(SignalRole::FlowPv, AnalogRange::Current4To20Ma));
    assert!(connect_group(&refs(&an), &[&ai]).has(Code::FanIn));
    let mixed = [
        sig_out(dig(SignalRole::Fault, 24.0, DigitalLogic::Pnp)),
        sig_out(dig(SignalRole::Ready, 24.0, DigitalLogic::Pnp)),
    ];
    let any_in = sig_in(dig(SignalRole::Generic, 24.0, DigitalLogic::Pnp));
    assert!(
        connect_group(&refs(&mixed), &[&any_in]).has(Code::FanIn),
        "different roles never merge"
    );
}

#[test]
fn fan_out_only_for_selector_like_roles() {
    let sel = sig_out(dig(SignalRole::RemoteSelect, 24.0, DigitalLogic::Pnp));
    let ins: Vec<Port> = (0..3)
        .map(|_| sig_in(dig(SignalRole::RemoteSelect, 24.0, DigitalLogic::Pnp)))
        .collect();
    assert_eq!(connect_group(&[&sel], &refs(&ins)).verdict, Verdict::Direct);
    let cmd = sig_out(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp));
    let cins: Vec<Port> = (0..2)
        .map(|_| sig_in(dig(SignalRole::RunCmd, 24.0, DigitalLogic::Pnp)))
        .collect();
    assert!(connect_group(&[&cmd], &refs(&cins)).has(Code::FanOut));
}

// ---------- interlock and safety ----------

fn ilk(role: InterlockRole, dir: Direction) -> Port {
    port(
        "i",
        dir,
        PortSpec::Interlock(InterlockSpec {
            role,
            condition: String::new(),
        }),
    )
}

#[test]
fn interlocks_combine_by_role() {
    let permits: Vec<Port> = (0..3)
        .map(|_| ilk(InterlockRole::PermitRun, Direction::Out))
        .collect();
    let g = connect_group(
        &refs(&permits),
        &[&ilk(InterlockRole::PermitRun, Direction::In)],
    );
    assert_eq!(
        (g.verdict, g.combine),
        (Verdict::Direct, Some(Combine::And))
    );
    let trips: Vec<Port> = (0..3)
        .map(|_| ilk(InterlockRole::TripRequest, Direction::Out))
        .collect();
    let g = connect_group(
        &refs(&trips),
        &[&ilk(InterlockRole::TripRequest, Direction::In)],
    );
    assert_eq!(g.combine, Some(Combine::Or));
    // One crane-in-zone feeds every conveyor discharge.
    let ins: Vec<Port> = (0..4)
        .map(|_| ilk(InterlockRole::CraneInZone, Direction::In))
        .collect();
    assert!(
        connect_group(
            &[&ilk(InterlockRole::CraneInZone, Direction::Out)],
            &refs(&ins)
        )
        .is_ok()
    );
}

#[test]
fn one_estop_serves_many_and_chains_run_in_series() {
    let chain = port(
        "c",
        Direction::Out,
        PortSpec::Safety(safety(SafetyFunction::EStop, 3)),
    );
    let ins: Vec<Port> = (0..5)
        .map(|_| {
            port(
                "m",
                Direction::In,
                PortSpec::Safety(safety(SafetyFunction::EStop, 3)),
            )
        })
        .collect();
    assert_eq!(
        connect_group(&[&chain], &refs(&ins)).verdict,
        Verdict::Direct
    );
    let outs: Vec<Port> = (0..3)
        .map(|_| {
            port(
                "e",
                Direction::Out,
                PortSpec::Safety(safety(SafetyFunction::EStop, 3)),
            )
        })
        .collect();
    let sink = port(
        "r",
        Direction::In,
        PortSpec::Safety(safety(SafetyFunction::EStop, 3)),
    );
    assert_eq!(
        connect_group(&refs(&outs), &[&sink]).combine,
        Some(Combine::And)
    );
    // A weak link in the series still fails its own pair.
    let weak = [
        outs[0].clone(),
        port(
            "w",
            Direction::Out,
            PortSpec::Safety(safety(SafetyFunction::EStop, 1)),
        ),
    ];
    let g = connect_group(&refs(&weak), &[&sink]);
    assert_eq!(g.verdict, Verdict::Mismatch);
    assert!(g.has(Code::SafetyCategory));
}

// ---------- bus ----------

fn dev(start: u32, count: u32) -> Port {
    let mut s = bus(BusProtocol::Profinet, BusRole::Slave);
    s.address_start = Some(start);
    s.address_count = count;
    bus_port("d", s)
}

#[test]
fn bus_node_count_and_addresses() {
    let mut m = bus(BusProtocol::Profinet, BusRole::Master);
    m.max_nodes = Some(3);
    let master = bus_port("m", m);
    let ok = [dev(1, 4), dev(5, 4), dev(9, 4)];
    assert_eq!(
        connect_group(&[&master], &refs(&ok)).verdict,
        Verdict::Direct
    );
    let many = [dev(1, 4), dev(5, 4), dev(9, 4), dev(13, 4)];
    assert!(connect_group(&[&master], &refs(&many)).has(Code::TooManyNodes));
    let overlap = [dev(1, 4), dev(4, 4)];
    assert!(connect_group(&[&master], &refs(&overlap)).has(Code::AddressOverlap));
    let touching = [dev(1, 4), dev(5, 1)];
    assert!(!connect_group(&[&master], &refs(&touching)).has(Code::AddressOverlap));
}

#[test]
fn bus_needs_exactly_one_master() {
    let m = bus_port("m", bus(BusProtocol::Profinet, BusRole::Master));
    let m2 = bus_port("m2", bus(BusProtocol::Profinet, BusRole::Master));
    let devs = [dev(1, 2)];
    assert!(connect_group(&[&m, &m2], &refs(&devs)).has(Code::ParallelSources));
    let slaves = [dev(1, 2), dev(3, 2)];
    let g = connect_group(&[&devs[0]], &refs(&slaves));
    assert!(g.has(Code::BusRoles), "no master in the group");
}

// ---------- fluid, product, heat ----------

#[test]
fn pump_into_several_consumers_checks_total_flow() {
    let pump = port(
        "p",
        Direction::Out,
        PortSpec::Fluid(FluidSpec {
            flow_m3h: Some(30.0),
            pressure_bar: Some(4.0),
            ..fl("water", 50.0)
        }),
    );
    let mk = |q| {
        port(
            "c",
            Direction::In,
            PortSpec::Fluid(FluidSpec {
                flow_m3h: Some(q),
                pressure_bar: Some(2.0),
                ..fl("water", 50.0)
            }),
        )
    };
    let two = [mk(12.0), mk(15.0)];
    let g = connect_group(&[&pump], &refs(&two));
    assert_eq!(
        (g.verdict, g.combine),
        (Verdict::Direct, Some(Combine::Sum))
    );
    assert!(!g.has(Code::Flow));
    let three = [mk(12.0), mk(15.0), mk(10.0)];
    let g = connect_group(&[&pump], &refs(&three));
    assert!(g.has(Code::Flow));
    assert_eq!(g.verdict, Verdict::Direct, "short flow is a warning");
}

#[test]
fn product_split_and_merge_must_be_declared() {
    let out = |split| {
        port(
            "o",
            Direction::Out,
            PortSpec::Product(ProductSpec {
                split,
                ..prod("bottle-1l")
            }),
        )
    };
    let inn = |merge| {
        port(
            "i",
            Direction::In,
            PortSpec::Product(ProductSpec {
                merge,
                ..prod("bottle-1l")
            }),
        )
    };
    let two = [inn(false), inn(false)];
    assert!(connect_group(&[&out(false)], &refs(&two)).has(Code::FanOut));
    let g = connect_group(&[&out(true)], &refs(&two));
    assert_eq!(g.verdict, Verdict::Direct);
    assert!(
        !g.has(Code::RateExceeded),
        "60 items/min offered, 2 x 60 = 120 taken"
    );
}

#[test]
fn product_merge_adds_rates() {
    let feeders = [
        port("a", Direction::Out, PortSpec::Product(prod("bottle-1l"))),
        port("b", Direction::Out, PortSpec::Product(prod("bottle-1l"))),
    ];
    let no_merge = port("i", Direction::In, PortSpec::Product(prod("bottle-1l")));
    assert!(connect_group(&refs(&feeders), &[&no_merge]).has(Code::FanIn));
    let merge = port(
        "i",
        Direction::In,
        PortSpec::Product(ProductSpec {
            merge: true,
            ..prod("bottle-1l")
        }),
    );
    let g = connect_group(&refs(&feeders), &[&merge]);
    assert!(
        g.has(Code::RateExceeded),
        "2 x 60 items/min into a 60 items/min input"
    );
    assert!(g.is_ok());
}

#[test]
fn heat_adds_up() {
    let h = |dir, w| port("h", dir, PortSpec::Heat(HeatSpec { power_w: w }));
    let outs = [
        h(Direction::Out, 400.0),
        h(Direction::Out, 400.0),
        h(Direction::Out, 400.0),
    ];
    let sink = h(Direction::In, 1000.0);
    let g = connect_group(&refs(&outs), &[&sink]);
    assert!(g.has(Code::HeatLoad));
    assert_eq!(g.combine, Some(Combine::Sum));
}
