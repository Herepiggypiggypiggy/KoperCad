//! Matching of one port against one port.

use super::proposal::*;
use crate::interface::*;

const VOLTAGE_TOL: f64 = 0.10;
const HEIGHT_TOL_MM: f64 = 25.0;
const UTILISATION_WARN: f64 = 0.80;
const EFF_TRANSFORMER: f64 = 0.98;
const EFF_SUPPLY: f64 = 0.90;

pub(crate) fn within(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * a.abs().max(b.abs())
}

/// Decide whether two ports may be connected and what must sit between them. The order of the arguments does not
/// matter. Nothing is forced: a failing pair comes back as `Mismatch` with the reasons.
pub fn connect(a: &Port, b: &Port) -> Proposal {
    if a.kind() != b.kind() {
        return Proposal::mismatch(
            Code::KindMismatch,
            format!(
                "`{}` is a {:?} port and `{}` is a {:?} port",
                a.id,
                a.kind(),
                b.id,
                b.kind()
            ),
        );
    }
    let (src, dst) = match (a.direction, b.direction) {
        (Direction::Both, Direction::Both) if a.kind() == PortKind::Bus => (a, b),
        (Direction::Out, Direction::In) => (a, b),
        (Direction::In, Direction::Out) => (b, a),
        _ => {
            return Proposal::mismatch(
                Code::DirectionConflict,
                format!(
                    "`{}` ({:?}) and `{}` ({:?}) cannot be joined: one must give and the other take",
                    a.id, a.direction, b.id, b.direction
                ),
            );
        }
    };
    let mut c = Vec::new();
    let mut f = Vec::new();
    match (&src.spec, &dst.spec) {
        (PortSpec::Power(s), PortSpec::Power(d)) => power(s, d, &mut c, &mut f),
        (PortSpec::Signal(s), PortSpec::Signal(d)) => signal(s, d, &mut c, &mut f),
        (PortSpec::Interlock(s), PortSpec::Interlock(d)) => interlock(s, d, &mut f),
        (PortSpec::Safety(s), PortSpec::Safety(d)) => safety(s, d, &mut f),
        (PortSpec::Bus(s), PortSpec::Bus(d)) => bus(s, d, &mut f),
        (PortSpec::Fluid(s), PortSpec::Fluid(d)) | (PortSpec::Air(s), PortSpec::Air(d)) => {
            fluid(s, d, &mut c, &mut f)
        }
        (PortSpec::Product(s), PortSpec::Product(d)) => product(s, d, &mut c, &mut f),
        (PortSpec::LiftZone(s), PortSpec::LiftZone(d)) => lift(s, d, &mut f),
        (PortSpec::Heat(s), PortSpec::Heat(d)) => heat(s, d, &mut f),
        _ => f.push(Finding::error(Code::KindMismatch, "port kinds differ")),
    }
    Proposal::new(c, f)
}

/// Current the source must deliver for a load of `load_a` at `load`, through a converter of efficiency `eff`.
/// Apparent power, no power factor: the figure is a planning check.
pub(crate) fn source_current(src: &PowerSpec, load: &PowerSpec, load_a: f64) -> f64 {
    let app = |v: f64, phases: u8| if phases == 3 { v * 3f64.sqrt() } else { v };
    let same = within(src.voltage_v, load.voltage_v, VOLTAGE_TOL)
        && src.current == load.current
        && src.phases == load.phases;
    let eff = if same {
        1.0
    } else if src.current == CurrentKind::Ac && load.current == CurrentKind::Dc {
        EFF_SUPPLY
    } else if src.current == CurrentKind::Dc {
        EFF_SUPPLY
    } else {
        EFF_TRANSFORMER
    };
    let load_va = app(load.voltage_v, load.phases) * load_a;
    if same {
        load_a
    } else {
        load_va / eff / app(src.voltage_v, src.phases)
    }
}

fn power(s: &PowerSpec, d: &PowerSpec, c: &mut Vec<Converter>, f: &mut Vec<Finding>) {
    let mut ok = true;
    let v_ok = within(s.voltage_v, d.voltage_v, VOLTAGE_TOL);
    match (s.current, d.current) {
        (CurrentKind::Ac, CurrentKind::Ac) => {
            let (fs, fd) = (
                s.frequency_hz.unwrap_or(50.0),
                d.frequency_hz.unwrap_or(50.0),
            );
            if !within(fs, fd, 0.02) {
                f.push(Finding::error(
                    Code::Frequency,
                    format!("source {fs} Hz, load {fd} Hz"),
                ));
                ok = false;
            }
            if s.phases != d.phases {
                f.push(Finding::error(
                    Code::PhaseCount,
                    format!("source {} phase(s), load {} phase(s)", s.phases, d.phases),
                ));
                ok = false;
            }
            if ok && !v_ok {
                c.push(Converter::Transformer {
                    primary_v: s.voltage_v,
                    secondary_v: d.voltage_v,
                    phases: s.phases,
                });
            }
        }
        (CurrentKind::Ac, CurrentKind::Dc) => c.push(Converter::PowerSupply {
            ac_v: s.voltage_v,
            dc_v: d.voltage_v,
        }),
        (CurrentKind::Dc, CurrentKind::Dc) => {
            if !v_ok {
                c.push(Converter::DcDcConverter {
                    from_v: s.voltage_v,
                    to_v: d.voltage_v,
                });
            }
        }
        (CurrentKind::Dc, CurrentKind::Ac) => {
            f.push(Finding::error(
                Code::CurrentKind,
                "a DC source cannot feed an AC load without an inverter, which is not proposed",
            ));
            ok = false;
        }
    }
    if ok {
        let need = source_current(s, d, d.rated_current_a);
        if need > s.rated_current_a {
            f.push(Finding::error(
                Code::Capacity,
                format!(
                    "load needs {need:.1} A from the source, which carries {:.1} A",
                    s.rated_current_a
                ),
            ));
        } else if need > UTILISATION_WARN * s.rated_current_a {
            f.push(Finding::warn(
                Code::HighUtilisation,
                format!(
                    "load takes {:.0} % of the source rating",
                    100.0 * need / s.rated_current_a
                ),
            ));
        }
        if let (Some(sp), Some(dp)) = (s.peak_current_a, d.peak_current_a) {
            let peak = source_current(s, d, dp);
            if peak > sp {
                f.push(Finding::warn(
                    Code::PeakCurrent,
                    format!("start current {peak:.1} A exceeds the source overload {sp:.1} A"),
                ));
            }
        }
    }
    if !s.feeders.is_empty() && !d.feeders.is_empty() {
        let any = s.feeders.contains(&FeederKind::Any) || d.feeders.contains(&FeederKind::Any);
        if !any && !s.feeders.iter().any(|k| d.feeders.contains(k)) {
            f.push(Finding::error(
                Code::FeederKind,
                format!(
                    "source offers {:?}, load accepts {:?}",
                    s.feeders, d.feeders
                ),
            ));
        }
    }
    if let (Some(es), Some(ed)) = (s.earthing, d.earthing) {
        if es != ed {
            f.push(Finding::warn(
                Code::Earthing,
                format!("source is {es:?}, load is made for {ed:?}"),
            ));
        }
    }
}

fn role_fits(out: SignalRole, inn: SignalRole) -> bool {
    out == inn || inn == SignalRole::Generic
}

fn signal(s: &SignalSpec, d: &SignalSpec, c: &mut Vec<Converter>, f: &mut Vec<Finding>) {
    if s.form != d.form {
        f.push(Finding::error(
            Code::SignalForm,
            "a digital signal cannot meet an analog one",
        ));
        return;
    }
    if !role_fits(s.role, d.role) {
        f.push(Finding::error(
            Code::SignalRole,
            format!(
                "output role {:?} does not meet input role {:?}",
                s.role, d.role
            ),
        ));
    }
    if let (Some(rs), Some(rd)) = (s.response, d.response) {
        if rs > rd {
            f.push(Finding::warn(
                Code::SignalResponse,
                format!("signal is {rs:?}, input needs {rd:?}"),
            ));
        }
    }
    match s.form {
        SignalForm::Analog => match (s.range, d.range) {
            (Some(a), Some(b)) if a == b => {}
            (Some(a), Some(b)) => c.push(Converter::SignalIsolator {
                from: format!("{a:?}"),
                to: format!("{b:?}"),
            }),
            _ => f.push(Finding::error(Code::Incomplete, "analog range missing")),
        },
        SignalForm::Digital => {
            let (Some(ls), Some(ld), Some(vs), Some(vd)) = (s.logic, d.logic, s.level_v, d.level_v)
            else {
                f.push(Finding::error(
                    Code::Incomplete,
                    "digital logic or level missing",
                ));
                return;
            };
            match (ls, ld) {
                (DigitalLogic::Contact, _) => {
                    // The input's own circuit wets the contact. The contact must be rated for that circuit.
                    if vd > vs {
                        c.push(Converter::InterposingRelay {
                            coil_v: vs,
                            contact_v: vd,
                        });
                    }
                }
                (_, DigitalLogic::Contact) => c.push(Converter::InterposingRelay {
                    coil_v: vs,
                    contact_v: vd,
                }),
                (a, b) if a != b => c.push(Converter::InterposingRelay {
                    coil_v: vs,
                    contact_v: vd,
                }),
                _ => {
                    if s.current != d.current {
                        c.push(Converter::InterposingRelay {
                            coil_v: vs,
                            contact_v: vd,
                        });
                    } else if !within(vs, vd, VOLTAGE_TOL) {
                        c.push(Converter::LevelConverter {
                            from_v: vs,
                            to_v: vd,
                        });
                    }
                }
            }
        }
    }
}

fn interlock(s: &InterlockSpec, d: &InterlockSpec, f: &mut Vec<Finding>) {
    if s.role != d.role {
        f.push(Finding::error(
            Code::InterlockRole,
            format!("{:?} does not meet {:?}", s.role, d.role),
        ));
    }
}

fn safety(s: &SafetySpec, d: &SafetySpec, f: &mut Vec<Finding>) {
    if s.function != d.function {
        f.push(Finding::error(
            Code::SafetyFunction,
            format!("{:?} does not meet {:?}", s.function, d.function),
        ));
    }
    if s.category < d.category {
        f.push(Finding::error(
            Code::SafetyCategory,
            format!(
                "chain provides category {}, the receiver requires {}",
                s.category, d.category
            ),
        ));
    }
    if s.channels < d.channels {
        f.push(Finding::error(
            Code::SafetyChannels,
            format!(
                "{} channel(s) provided, {} required",
                s.channels, d.channels
            ),
        ));
    }
    if s.safe_state != d.safe_state {
        f.push(Finding::error(
            Code::SafetyState,
            format!(
                "chain leaves {:?}, the receiver expects {:?}",
                s.safe_state, d.safe_state
            ),
        ));
    }
    if d.reset == ResetKind::Manual && s.reset == ResetKind::Automatic {
        f.push(Finding::error(
            Code::SafetyReset,
            "the receiver requires a manual reset, the chain resets automatically",
        ));
    }
    if !s.zone.is_empty() && !d.zone.is_empty() && s.zone != d.zone {
        f.push(Finding::warn(
            Code::CrossZone,
            format!("chain of zone `{}` acts on zone `{}`", s.zone, d.zone),
        ));
    }
}

fn bus(s: &BusSpec, d: &BusSpec, f: &mut Vec<Finding>) {
    if s.protocol != d.protocol {
        f.push(Finding::error(
            Code::BusProtocol,
            format!("{:?} does not meet {:?}", s.protocol, d.protocol),
        ));
        return;
    }
    use BusRole::*;
    let (master, other) = match (s.role, d.role) {
        (Master, Slave | Node) => (Some(s), d),
        (Slave | Node, Master) => (Some(d), s),
        (Node, Node) | (Node, Slave) | (Slave, Node) if s.protocol.chains() => (None, d),
        _ => {
            f.push(Finding::error(
                Code::BusRoles,
                format!(
                    "{:?} cannot be joined to {:?} on {:?}",
                    s.role, d.role, s.protocol
                ),
            ));
            return;
        }
    };
    if let Some(m) = master {
        if let (Some(cycle), Some(limit)) = (m.update_ms, other.update_ms) {
            if cycle > limit {
                f.push(Finding::error(
                    Code::BusUpdateTime,
                    format!(
                        "master cycle {cycle} ms is longer than the device accepts ({limit} ms)"
                    ),
                ));
            }
        }
    }
}

fn fluid(s: &FluidSpec, d: &FluidSpec, c: &mut Vec<Converter>, f: &mut Vec<Finding>) {
    if !s.medium.eq_ignore_ascii_case(&d.medium) {
        f.push(Finding::error(
            Code::Medium,
            format!("`{}` into `{}`", s.medium, d.medium),
        ));
    }
    if !within(s.dn_mm, d.dn_mm, 0.01) {
        c.push(Converter::Reducer {
            from_dn_mm: s.dn_mm,
            to_dn_mm: d.dn_mm,
        });
    }
    if let (Some(p), Some(need)) = (s.pressure_bar, d.pressure_bar) {
        if p < need {
            f.push(Finding::error(
                Code::Pressure,
                format!("delivers {p} bar, needs {need} bar"),
            ));
        }
    }
    if let (Some(p), Some(max)) = (s.pressure_bar, d.max_pressure_bar) {
        if p > max {
            f.push(Finding::error(
                Code::Pressure,
                format!("delivers {p} bar, rated for {max} bar"),
            ));
        }
    }
    if let (Some(t), Some(max)) = (s.temp_c, d.max_temp_c) {
        if t > max {
            f.push(Finding::error(
                Code::Temperature,
                format!("medium at {t} C, accepted up to {max} C"),
            ));
        }
    }
    if let (Some(q), Some(need)) = (s.flow_m3h, d.flow_m3h) {
        if q < need {
            f.push(Finding::warn(
                Code::Flow,
                format!("delivers {q} m3/h, wanted {need} m3/h"),
            ));
        }
    }
}

fn product(s: &ProductSpec, d: &ProductSpec, c: &mut Vec<Converter>, f: &mut Vec<Finding>) {
    if !d.item.eq_ignore_ascii_case("any") && !s.item.eq_ignore_ascii_case(&d.item) {
        f.push(Finding::error(
            Code::ItemKind,
            format!("`{}` into a port for `{}`", s.item, d.item),
        ));
    }
    if s.size_mm.iter().zip(d.size_mm.iter()).any(|(a, b)| a > b) {
        f.push(Finding::error(
            Code::ItemSize,
            format!(
                "item {:?} mm is larger than the {:?} mm accepted",
                s.size_mm, d.size_mm
            ),
        ));
    }
    if s.mass_kg > d.mass_kg {
        f.push(Finding::error(
            Code::ItemMass,
            format!("item of {} kg, accepted up to {} kg", s.mass_kg, d.mass_kg),
        ));
    }
    if s.rate_per_min > d.rate_per_min {
        c.push(Converter::Buffer {
            offered_per_min: s.rate_per_min,
            accepted_per_min: d.rate_per_min,
        });
    }
    let delta = d.height_mm - s.height_mm;
    if delta.abs() > HEIGHT_TOL_MM {
        c.push(Converter::HeightAdapter { delta_mm: delta });
    }
}

fn lift(s: &LiftZoneSpec, d: &LiftZoneSpec, f: &mut Vec<Finding>) {
    match (s.capacity_kg, d.load_kg) {
        (Some(cap), Some(load)) if load > cap => {
            f.push(Finding::error(
                Code::LiftCapacity,
                format!("load of {load} kg exceeds the {cap} kg capacity"),
            ));
        }
        (Some(_), Some(_)) => {}
        _ => f.push(Finding::error(Code::Incomplete, "capacity or load missing")),
    }
}

fn heat(s: &HeatSpec, d: &HeatSpec, f: &mut Vec<Finding>) {
    if s.power_w > d.power_w {
        f.push(Finding::warn(
            Code::HeatLoad,
            format!(
                "{} W of heat into a sink that removes {} W",
                s.power_w, d.power_w
            ),
        ));
    }
}
