//! The port matcher (`site::connect`): pure functions with known-case tests, so every kit can test its own
//! descriptors against it.

pub mod group;
pub mod pair;
pub mod proposal;

pub use group::connect_group;
pub use pair::connect;
pub use proposal::*;

use crate::interface::{ModuleDescriptor, Port};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConnectError {
    #[error("module `{module}` has no port `{port}`")]
    UnknownPort { module: String, port: String },
}

/// `connect` by module and port id, as the site configurator and kit tests call it.
pub fn connect_ports(
    ma: &ModuleDescriptor,
    pa: &str,
    mb: &ModuleDescriptor,
    pb: &str,
) -> Result<Proposal, ConnectError> {
    let find = |m: &ModuleDescriptor, p: &str| -> Result<Port, ConnectError> {
        m.port(p).cloned().ok_or_else(|| ConnectError::UnknownPort {
            module: m.id().to_string(),
            port: p.to_string(),
        })
    };
    Ok(connect(&find(ma, pa)?, &find(mb, pb)?))
}

/// The ideal partner of a port: the port that connects to it directly. Kits use it in CI: every port of a
/// descriptor must connect `Direct` to its mirror, which proves the descriptor says what the matcher reads.
pub fn mirror(p: &Port) -> Port {
    use crate::interface::*;
    let mut m = p.clone();
    m.id = crate::interface::PortId(format!("{}_mirror", p.id));
    m.direction = p.direction.flipped();
    let is_out = p.direction == Direction::Out;
    match &mut m.spec {
        PortSpec::Power(s) => {
            s.rated_current_a = if is_out {
                s.rated_current_a * 0.5
            } else {
                s.rated_current_a * 2.0
            };
            s.peak_current_a = s
                .peak_current_a
                .map(|x| if is_out { x * 0.5 } else { x * 2.0 });
            s.simultaneity = 1.0;
            s.feeders.clear();
        }
        PortSpec::Signal(s) => {
            if s.role == SignalRole::Generic && is_out {
                // A generic input takes any role: the mirror of a generic output is a generic input.
            }
        }
        PortSpec::Safety(_) | PortSpec::Interlock(_) => {}
        PortSpec::Bus(s) => {
            s.role = match s.role {
                BusRole::Master => BusRole::Slave,
                BusRole::Slave => BusRole::Master,
                BusRole::Node => BusRole::Node,
            };
        }
        PortSpec::Fluid(s) | PortSpec::Air(s) => {
            if is_out {
                s.max_pressure_bar = s.pressure_bar.map(|x| x * 2.0);
                s.max_temp_c = s.temp_c.map(|x| x + 10.0);
                s.pressure_bar = s.pressure_bar.map(|x| x * 0.5);
            } else {
                let min = s.pressure_bar;
                s.pressure_bar = min.map(|x| x * 1.1);
                s.max_pressure_bar = None;
                s.temp_c = s.max_temp_c.map(|x| x - 10.0);
                s.max_temp_c = None;
                s.flow_m3h = s.flow_m3h.map(|x| x * 1.5);
            }
        }
        PortSpec::Product(s) => {
            s.merge = p.direction == Direction::Out;
            s.split = p.direction == Direction::In;
            if is_out {
                s.size_mm = s.size_mm.map(|x| x * 1.2);
                s.mass_kg *= 1.2;
                s.rate_per_min *= 1.2;
            } else {
                s.size_mm = s.size_mm.map(|x| x * 0.8);
                s.mass_kg *= 0.8;
                s.rate_per_min *= 0.8;
            }
        }
        PortSpec::LiftZone(s) => {
            if is_out {
                s.load_kg = s.capacity_kg.map(|x| x * 0.5);
                s.capacity_kg = None;
            } else {
                s.capacity_kg = s.load_kg.map(|x| x * 2.0);
                s.load_kg = None;
            }
        }
        PortSpec::Heat(s) => {
            s.power_w = if is_out {
                s.power_w * 2.0
            } else {
                s.power_w * 0.5
            }
        }
    }
    m
}

/// Check a descriptor against the matcher: its validation errors, and every port against its own mirror.
pub fn self_test(d: &ModuleDescriptor) -> Vec<Finding> {
    let mut out = Vec::new();
    for issue in d.validate() {
        if issue.severity == crate::interface::Severity::Error {
            out.push(Finding {
                severity: crate::interface::Severity::Error,
                code: Code::Incomplete,
                detail: issue.to_string(),
            });
        }
    }
    for p in &d.ports {
        let r = connect(p, &mirror(p));
        if r.verdict != Verdict::Direct {
            out.push(Finding {
                severity: crate::interface::Severity::Error,
                code: r
                    .findings
                    .first()
                    .map(|f| f.code)
                    .unwrap_or(Code::Incomplete),
                detail: format!(
                    "port `{}` does not connect directly to its mirror: {:?}",
                    p.id, r.verdict
                ),
            });
        }
    }
    out
}
