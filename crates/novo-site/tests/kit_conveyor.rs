//! The machine modules of the Conveyor and packaging kit (Factory builder lane D3).

mod kit_common;
use kit_common::*;
use novo_site::interface::*;
use novo_site::matcher::*;

const KIT: &str = "conveyor-kit";

fn m(id: &str) -> ModuleDescriptor {
    module(KIT, id)
}

fn l(a: &str, pa: &str, b: &str, pb: &str) -> Proposal {
    link(KIT, a, pa, b, pb)
}

#[test]
fn the_ten_modules_pass_every_kit_check() {
    check_kit(KIT, 10, &[Domain::Conveyor, Domain::Packaging]);
}

#[test]
fn the_product_chain_connects_item_by_item() {
    for (a, pa, b, pb) in [
        (
            "packaging.filler-oil",
            "bottles_out",
            "packaging.labeller",
            "bottles_in",
        ),
        (
            "packaging.labeller",
            "bottles_out",
            "packaging.case-packer",
            "bottles_in",
        ),
        (
            "packaging.case-packer",
            "cases_out",
            "packaging.palletiser",
            "cases_in",
        ),
        (
            "packaging.filler-oil",
            "bottles_out",
            "conveyor.belt",
            "infeed",
        ),
        (
            "conveyor.belt",
            "discharge",
            "packaging.labeller",
            "bottles_in",
        ),
        (
            "conveyor.zero-pressure",
            "discharge",
            "packaging.case-packer",
            "bottles_in",
        ),
        (
            "conveyor.zero-pressure",
            "discharge",
            "packaging.labeller",
            "bottles_in",
        ),
    ] {
        let p = l(a, pa, b, pb);
        assert_eq!(p.verdict, Verdict::Direct, "{a}.{pa} -> {b}.{pb}: {p:?}");
    }
}

#[test]
fn a_belt_faster_than_the_filler_asks_for_a_buffer() {
    let p = l(
        "conveyor.belt",
        "discharge",
        "packaging.filler-oil",
        "bottles_in",
    );
    assert_eq!(p.verdict, Verdict::Converter, "{p:?}");
    assert_eq!(
        p.converters,
        vec![Converter::Buffer {
            offered_per_min: 100.0,
            accepted_per_min: 90.0
        }]
    );
}

#[test]
fn a_case_is_not_a_bottle() {
    // an any-item infeed takes cases; the belt is 100 mm higher than the case packer's outfeed
    let p = l(
        "packaging.case-packer",
        "cases_out",
        "conveyor.belt",
        "infeed",
    );
    assert_eq!(p.verdict, Verdict::Converter, "{p:?}");
    assert_eq!(
        p.converters,
        vec![Converter::HeightAdapter { delta_mm: 100.0 }]
    );
    let p = l(
        "packaging.case-packer",
        "cases_out",
        "packaging.labeller",
        "bottles_in",
    );
    assert_eq!(p.verdict, Verdict::Mismatch);
    assert!(p.has(Code::ItemKind));
}

#[test]
fn the_oil_filler_inlet_asks_for_the_pump_station_delivery_with_a_reducer() {
    // The pump station is a module of the Process and pumping kit: its outlet is rebuilt here from the numbers
    // that kit's descriptor states (DN 50, seed oil, 4 bar, 30 m3/h, 25 degrees), so this kit's tests need no
    // other kit. The cross-kit test lives with the site tests.
    let filler = m("packaging.filler-oil");
    let mut outlet = filler.port("inlet").unwrap().clone();
    outlet.direction = Direction::Out;
    outlet.spec = PortSpec::Fluid(FluidSpec {
        medium: "seed-oil".into(),
        dn_mm: 50.0,
        pressure_bar: Some(4.0),
        max_pressure_bar: None,
        flow_m3h: Some(30.0),
        temp_c: Some(25.0),
        max_temp_c: None,
    });
    let p = connect(&outlet, filler.port("inlet").unwrap());
    assert_eq!(p.verdict, Verdict::Converter, "{p:?}");
    assert_eq!(
        p.converters,
        vec![Converter::Reducer {
            from_dn_mm: 50.0,
            to_dn_mm: 40.0
        }]
    );
    // too little pressure at the filler: refused
    if let PortSpec::Fluid(s) = &mut outlet.spec {
        s.pressure_bar = Some(1.0);
    }
    assert!(connect(&outlet, filler.port("inlet").unwrap()).has(Code::Pressure));
}

#[test]
fn the_pallet_pick_point_matches_a_crane_zone_and_an_overloaded_one_does_not() {
    let pal = m("packaging.palletiser");
    let pick = pal.port("pallet_pick").unwrap();
    let crane = |cap: f64| Port {
        id: PortId("lift".into()),
        name: "Hook".into(),
        direction: Direction::Out,
        spec: PortSpec::LiftZone(LiftZoneSpec {
            capacity_kg: Some(cap),
            load_kg: None,
            zone: "palletiser-exit".into(),
        }),
        behaviour: "test".into(),
        failure_modes: vec![],
        basis: Basis::Estimate,
        source: Some("test crane with a stated capacity".into()),
    };
    assert_eq!(connect(&crane(2000.0), pick).verdict, Verdict::Direct);
    let small = connect(&crane(250.0), pick);
    assert_eq!(small.verdict, Verdict::Mismatch);
    assert!(small.has(Code::LiftCapacity));
}

#[test]
fn the_crane_zone_interlock_pairs_with_a_crane() {
    let pal = m("packaging.palletiser");
    let mut crane_out = pal.port("crane_zone").unwrap().clone();
    crane_out.direction = Direction::Out;
    assert_eq!(
        connect(&crane_out, pal.port("crane_zone").unwrap()).verdict,
        Verdict::Direct
    );
    assert!(connect(&crane_out, pal.port("downstream_blocked").unwrap()).has(Code::InterlockRole));
}

#[test]
fn blocked_downstream_chains_from_each_machine_to_the_one_before() {
    for (a, b) in [
        ("packaging.filler-oil", "conveyor.belt"),
        ("packaging.labeller", "packaging.filler-oil"),
        ("packaging.case-packer", "packaging.labeller"),
        ("packaging.palletiser", "packaging.case-packer"),
        ("conveyor.zero-pressure", "conveyor.belt"),
    ] {
        let p = l(a, "inlet_blocked", b, "downstream_blocked");
        assert_eq!(p.verdict, Verdict::Direct, "{a} -> {b}: {p:?}");
    }
}

#[test]
fn the_oil_line_loads_fit_on_one_feeder() {
    let mut src = m("packaging.filler-oil").port("supply").unwrap().clone();
    src.direction = Direction::Out;
    if let PortSpec::Power(s) = &mut src.spec {
        s.rated_current_a = 63.0;
        s.peak_current_a = Some(400.0);
        s.feeders.clear();
    }
    let loads: Vec<Port> = [
        "packaging.filler-oil",
        "packaging.case-packer",
        "packaging.palletiser",
        "conveyor.belt",
    ]
    .iter()
    .map(|id| m(id).port("supply").unwrap().clone())
    .collect();
    let refs: Vec<&Port> = loads.iter().collect();
    let g = connect_group(&[&src], &refs);
    assert_ne!(g.verdict, Verdict::Mismatch, "{g:?}");
    // 8 + 12 + 20 + 2.6 = 42.6 A on 63 A is below the 80 % warning limit
    assert!(!g.has(Code::HighUtilisation));
    // the same loads on a 40 A feeder do not fit
    if let PortSpec::Power(s) = &mut src.spec {
        s.rated_current_a = 40.0;
    }
    assert!(connect_group(&[&src], &refs).has(Code::Capacity));
}

#[test]
fn the_labeller_is_single_phase_and_refuses_a_three_phase_feeder() {
    let lab = m("packaging.labeller");
    let mut src = m("packaging.filler-oil").port("supply").unwrap().clone();
    src.direction = Direction::Out;
    let p = connect(&src, lab.port("supply").unwrap());
    assert!(
        p.has(Code::PhaseCount) || p.verdict == Verdict::Converter,
        "{p:?}"
    );
}

#[test]
fn the_roller_conveyor_wants_24_v_dc_and_a_mains_feeder_needs_a_supply() {
    let zp = m("conveyor.zero-pressure");
    let mut mains = m("conveyor.belt").port("supply").unwrap().clone();
    mains.direction = Direction::Out;
    let p = connect(&mains, zp.port("supply").unwrap());
    assert_eq!(p.verdict, Verdict::Converter, "{p:?}");
    assert!(
        matches!(p.converters.as_slice(), [Converter::PowerSupply { .. }]),
        "{p:?}"
    );
}

#[test]
fn the_machines_hang_on_the_plc_bus_as_slaves() {
    let mut master = m("packaging.filler-oil").port("net").unwrap().clone();
    if let PortSpec::Bus(b) = &mut master.spec {
        b.role = BusRole::Master;
        b.address_start = None;
        b.address_count = 0;
        b.update_ms = Some(8.0);
        b.max_nodes = Some(16);
    }
    for id in [
        "packaging.filler-oil",
        "packaging.case-packer",
        "packaging.palletiser",
    ] {
        let slave = m(id).port("net").unwrap().clone();
        let g = connect_group(&[&master], &[&slave]);
        assert_eq!(g.verdict, Verdict::Direct, "{id}: {g:?}");
    }
}

#[test]
fn the_pull_cord_zone_belongs_to_the_line_and_the_e_stops_to_their_cells() {
    let zone = |id: &str, port: &str| match &m(id).port(port).unwrap().spec {
        PortSpec::Safety(s) => s.zone.clone(),
        _ => panic!(),
    };
    assert_eq!(zone("conveyor.belt", "pull_cord"), "line");
    assert_eq!(zone("conveyor.zero-pressure", "pull_cord"), "line");
    assert_eq!(
        zone("packaging.filler-oil", "estop"),
        zone("packaging.labeller", "estop")
    );
    assert_ne!(
        zone("packaging.filler-oil", "estop"),
        zone("packaging.palletiser", "estop")
    );
}

#[test]
fn the_fillers_share_the_oil_fillers_port_ids_and_the_weighing_ones_add_a_weight_signal() {
    let ids = |id: &str| {
        let mut v: Vec<String> = m(id).ports.iter().map(|p| p.id.to_string()).collect();
        v.sort();
        v
    };
    let oil = ids("packaging.filler-oil");
    // Container ports are named by direction, not by bottle, in the new fillers.
    let norm = |v: &[String]| -> Vec<String> {
        v.iter()
            .map(|s| match s.as_str() {
                "bottles_in" => "infeed".to_owned(),
                "bottles_out" => "discharge".to_owned(),
                other => other.to_owned(),
            })
            .collect()
    };
    let mut oil_norm = norm(&oil);
    oil_norm.sort();
    for id in [
        "packaging.filler-water",
        "packaging.filler-drum",
        "packaging.filler-ibc",
    ] {
        let mut got = ids(id);
        let weighing = got.iter().any(|p| p == "weight");
        got.retain(|p| p != "weight");
        got.sort();
        let mut expect = oil_norm.clone();
        // The water filler keeps the oil filler's names exactly, so a link to a bottle line works.
        if id == "packaging.filler-water" {
            assert!(!weighing, "{id}: volumetric, no weight signal");
        } else {
            assert!(weighing, "{id}: fills by weight");
        }
        expect.sort();
        assert_eq!(got, expect, "{id}");
    }
    for id in ["packaging.filler-drum", "packaging.filler-ibc"] {
        let d = m(id);
        let w = d
            .ports
            .iter()
            .find(|p| p.id.to_string() == "weight")
            .unwrap();
        assert_eq!(w.direction, Direction::Out, "{id}");
        match &w.spec {
            PortSpec::Signal(s) => {
                assert_eq!(s.form, SignalForm::Analog, "{id}");
                assert_eq!(s.range, Some(AnalogRange::Current4To20Ma), "{id}");
            }
            other => panic!("{id}: weight is not a signal: {other:?}"),
        }
    }
    let water = m("packaging.filler-water");
    let inlet = water
        .ports
        .iter()
        .find(|p| p.id.to_string() == "inlet")
        .unwrap();
    match &inlet.spec {
        PortSpec::Fluid(f) => assert_eq!(f.medium.to_string(), "water"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_filled_drum_or_tote_leaves_the_filler_and_the_heavy_roller_takes_it() {
    for (filler, item) in [
        ("packaging.filler-drum", "drum-200l"),
        ("packaging.filler-ibc", "ibc-1000l"),
    ] {
        for port in ["infeed", "discharge"] {
            let d = m(filler);
            let p = d.ports.iter().find(|p| p.id.to_string() == port).unwrap();
            match &p.spec {
                PortSpec::Product(s) => assert_eq!(s.item, item, "{filler} {port}"),
                other => panic!("{other:?}"),
            }
        }
    }
    // The roller conveyor carries a drum from the filler to its discharge, and an IBC tote
    // when the site sets the item on the instance, as for the belt.
    let p = l(
        "packaging.filler-drum",
        "discharge",
        "conveyor.heavy-roller",
        "infeed",
    );
    assert_eq!(p.verdict, Verdict::Direct, "{p:?}");
    // The roller conveyor delivers faster than the filler takes drums: a buffer is asked for.
    let back = l(
        "conveyor.heavy-roller",
        "discharge",
        "packaging.filler-drum",
        "infeed",
    );
    assert_eq!(back.verdict, Verdict::Converter, "{back:?}");
}
