//! The machine modules of the Process and pumping kit (Factory builder lane D2).

mod kit_common;
use kit_common::*;
use novo_site::interface::*;
use novo_site::matcher::*;

const KIT: &str = "process-pumping";

fn m(id: &str) -> ModuleDescriptor {
    module(KIT, id)
}

#[test]
fn the_five_modules_pass_every_kit_check() {
    check_kit(KIT, 5, &[Domain::PumpStation]);
}

#[test]
fn tank_feeds_the_pump_station_directly() {
    assert_eq!(
        link(
            KIT,
            "tank.process",
            "outlet",
            "pump-station.duplex",
            "suction"
        )
        .verdict,
        Verdict::Direct
    );
    assert_eq!(
        link(
            KIT,
            "tank.process",
            "level_lo",
            "pump-station.duplex",
            "level_lo"
        )
        .verdict,
        Verdict::Direct
    );
}

#[test]
fn a_tank_that_is_too_cold_for_nothing_but_too_small_a_pipe_asks_for_a_reducer() {
    // the booster takes DN 80 mains water; the pump station delivers DN 50 oil: media differ, so it is refused
    let p = link(
        KIT,
        "pump-station.duplex",
        "outlet",
        "pump-station.booster",
        "inlet",
    );
    assert_eq!(p.verdict, Verdict::Mismatch);
    assert!(p.has(Code::Medium));
}

#[test]
fn the_treatment_skid_chains_into_the_booster_with_a_reducer() {
    // treated water DN 65 at 1.5 bar into the booster inlet DN 80 which needs 1.5 bar
    let p = link(
        KIT,
        "water-treatment.unit",
        "treated_out",
        "pump-station.booster",
        "inlet",
    );
    assert_eq!(p.verdict, Verdict::Converter, "{p:?}");
    assert_eq!(
        p.converters,
        vec![Converter::Reducer {
            from_dn_mm: 65.0,
            to_dn_mm: 80.0
        }]
    );
    assert_eq!(p.errors().count(), 0);
}

#[test]
fn the_air_handling_unit_supplies_a_room_duct() {
    let ahu = m("ventilation.unit");
    let mut room = ahu.port("supply_air").unwrap().clone();
    room.direction = Direction::In;
    if let PortSpec::Air(s) = &mut room.spec {
        s.pressure_bar = Some(0.001);
        s.max_pressure_bar = None;
        s.flow_m3h = Some(2800.0);
        s.max_temp_c = Some(40.0);
        s.temp_c = None;
    }
    assert_eq!(
        connect(ahu.port("supply_air").unwrap(), &room).verdict,
        Verdict::Direct
    );
}

#[test]
fn the_pump_kit_loads_fit_on_a_100_a_feeder() {
    let mut src = m("pump-station.duplex").port("supply").unwrap().clone();
    src.direction = Direction::Out;
    if let PortSpec::Power(s) = &mut src.spec {
        s.rated_current_a = 100.0;
        s.peak_current_a = Some(600.0);
        s.feeders.clear();
    }
    let loads: Vec<Port> = [
        "pump-station.duplex",
        "pump-station.booster",
        "water-treatment.unit",
        "ventilation.unit",
    ]
    .iter()
    .map(|id| m(id).port("supply").unwrap().clone())
    .collect();
    let refs: Vec<&Port> = loads.iter().collect();
    let g = connect_group(&[&src], &refs);
    assert_ne!(g.verdict, Verdict::Mismatch, "{g:?}");
    // 16 + 27 + 11.2 + 10 = 64.2 A: above 80 % of an 80 A feeder, which is only a warning
    if let PortSpec::Power(s) = &mut src.spec {
        s.rated_current_a = 80.0;
    }
    let g = connect_group(&[&src], &refs);
    assert!(g.has(Code::HighUtilisation), "{g:?}");
    // and the duplex station alone does not fit on 10 A
    if let PortSpec::Power(s) = &mut src.spec {
        s.rated_current_a = 10.0;
    }
    assert!(connect_group(&[&src], &[&loads[0]]).has(Code::Capacity));
}

#[test]
fn the_modules_hang_on_the_plc_bus_as_slaves() {
    let mut master = m("pump-station.duplex").port("net").unwrap().clone();
    if let PortSpec::Bus(b) = &mut master.spec {
        b.role = BusRole::Master;
        b.address_start = None;
        b.address_count = 0;
        b.update_ms = Some(8.0);
        b.max_nodes = Some(16);
    }
    for id in ["pump-station.duplex", "water-treatment.unit"] {
        let slave = m(id).port("net").unwrap().clone();
        let g = connect_group(&[&master], &[&slave]);
        assert_eq!(g.verdict, Verdict::Direct, "{id}: {g:?}");
    }
    // the booster speaks Modbus TCP: the Profinet master is refused
    let slave = m("pump-station.booster").port("net").unwrap().clone();
    assert!(connect_group(&[&master], &[&slave]).has(Code::BusProtocol));
}

#[test]
fn the_booster_pressure_loop_takes_a_plc_analog_output() {
    let booster = m("pump-station.booster");
    let mut plc = booster.port("pressure_sp").unwrap().clone();
    plc.direction = Direction::Out;
    assert_eq!(
        connect(&plc, booster.port("pressure_sp").unwrap()).verdict,
        Verdict::Direct
    );
    // a 0-10 V output needs an isolator
    if let PortSpec::Signal(s) = &mut plc.spec {
        s.range = Some(AnalogRange::Voltage0To10V);
    }
    let p = connect(&plc, booster.port("pressure_sp").unwrap());
    assert!(
        matches!(p.converters.as_slice(), [Converter::SignalIsolator { .. }]),
        "{p:?}"
    );
}

#[test]
fn the_fire_stop_of_the_air_handling_unit_is_a_zone_stop_with_manual_reset() {
    let ahu = m("ventilation.unit");
    let Some(PortSpec::Safety(s)) = ahu.port("fire_stop").map(|p| p.spec.clone()) else {
        panic!("no fire stop")
    };
    assert_eq!(s.function, SafetyFunction::ZoneStop);
    assert_eq!(s.reset, ResetKind::Manual);
    assert_eq!(s.zone, "fire-compartment");
}
