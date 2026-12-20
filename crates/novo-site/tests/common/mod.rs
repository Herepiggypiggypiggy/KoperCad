#![allow(dead_code)]
use novo_site::interface::*;

pub fn port(id: &str, dir: Direction, spec: PortSpec) -> Port {
    Port {
        id: id.into(),
        name: id.into(),
        direction: dir,
        spec,
        behaviour: "test".into(),
        failure_modes: vec![],
        basis: Basis::Exact,
        source: None,
    }
}

pub fn pw(v: f64, phases: u8, a: f64) -> PowerSpec {
    PowerSpec {
        voltage_v: v,
        phases,
        current: CurrentKind::Ac,
        frequency_hz: None,
        earthing: None,
        rated_current_a: a,
        peak_current_a: None,
        simultaneity: 1.0,
        feeders: vec![],
    }
}

pub fn pw_dc(v: f64, a: f64) -> PowerSpec {
    PowerSpec {
        current: CurrentKind::Dc,
        ..pw(v, 1, a)
    }
}

pub fn power_out(s: PowerSpec) -> Port {
    port("p_out", Direction::Out, PortSpec::Power(s))
}
pub fn power_in(s: PowerSpec) -> Port {
    port("p_in", Direction::In, PortSpec::Power(s))
}

pub fn dig(role: SignalRole, v: f64, logic: DigitalLogic) -> SignalSpec {
    SignalSpec {
        form: SignalForm::Digital,
        role,
        level_v: Some(v),
        logic: Some(logic),
        current: CurrentKind::Dc,
        range: None,
        response: None,
    }
}
pub fn ana(role: SignalRole, r: AnalogRange) -> SignalSpec {
    SignalSpec {
        form: SignalForm::Analog,
        role,
        level_v: None,
        logic: None,
        current: CurrentKind::Dc,
        range: Some(r),
        response: None,
    }
}
pub fn sig_out(s: SignalSpec) -> Port {
    port("s_out", Direction::Out, PortSpec::Signal(s))
}
pub fn sig_in(s: SignalSpec) -> Port {
    port("s_in", Direction::In, PortSpec::Signal(s))
}

pub fn safety(function: SafetyFunction, category: u8) -> SafetySpec {
    SafetySpec {
        function,
        category,
        channels: 2,
        zone: String::new(),
        reset: ResetKind::Manual,
        safe_state: SafeState::Sto,
    }
}

pub fn bus(protocol: BusProtocol, role: BusRole) -> BusSpec {
    BusSpec {
        protocol,
        role,
        address_start: None,
        address_count: 0,
        update_ms: None,
        max_nodes: None,
    }
}
pub fn bus_port(id: &str, s: BusSpec) -> Port {
    port(id, Direction::Both, PortSpec::Bus(s))
}

pub fn fl(medium: &str, dn: f64) -> FluidSpec {
    FluidSpec {
        medium: medium.into(),
        dn_mm: dn,
        pressure_bar: None,
        max_pressure_bar: None,
        flow_m3h: None,
        temp_c: None,
        max_temp_c: None,
    }
}

pub fn prod(item: &str) -> ProductSpec {
    ProductSpec {
        item: item.into(),
        size_mm: [100.0, 60.0, 200.0],
        mass_kg: 1.0,
        rate_per_min: 60.0,
        height_mm: 900.0,
        merge: false,
        split: false,
    }
}
