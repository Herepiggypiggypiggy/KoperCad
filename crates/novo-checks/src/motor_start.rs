//! Reads a motor's starting method and the supply behind it from the drawing's properties and
//! runs [`calc::start`](crate::calc::start): the line current, the voltage dip and the torque
//! of the method the motor uses, and the other methods for comparison.
//!
//! Inputs, all optional (what is missing is named and estimated, never hidden):
//!
//! | Where | Key | Meaning |
//! | --- | --- | --- |
//! | Project | `supply.short_circuit_ka` or `supply.transformer_kva` + `supply.uk_percent` | the supply (as the other calculations) |
//! | Project | `supply.running_load_a`, `supply.running_load_cos` | what else keeps running on the busbar |
//! | Project | `check.start_dip_pct`, `check.start_min_bus_pct` | limits (10 % step, 85 % busbar) |
//! | Motor | `start_method` | `dol`, `star-delta`, `autotransformer`, `soft`, `drive` (default `dol`) |
//! | Motor | `start_tap`, `soft_current_limit_x`, `drive_line_x` | method parameters |
//! | Motor | `locked_current_ratio`, `locked_torque_ratio`, `locked_cos_phi` | plate data; typical values otherwise |
//! | Motor | `load_torque_ratio` | breakaway load torque over rated torque; torque is judged only when stated |
//! | Motor | `power_kw`, `rated_current_a` | size |

use novo_core::{DeviceId, Endpoint, Project, WireId};

use crate::Context;
use crate::calc::Insulation;
use crate::calc::network::{Branch, SourceModel};
use crate::calc::short_circuit::{C_MAX, C_MIN, Impedance};
use crate::calc::start::{self, Limits, Method, MotorData, Outcome, Supply};
use crate::calc::starter::{MotorSpec, motor_current};
use crate::calc_checks::{
    device_number, device_text, number, supply_source, supply_voltage, wire_insulation,
    wire_length, wire_section,
};

pub const RUNNING_LOAD_A: &str = "supply.running_load_a";
pub const RUNNING_LOAD_COS: &str = "supply.running_load_cos";
pub const START_DIP_PCT: &str = "check.start_dip_pct";
pub const START_MIN_BUS_PCT: &str = "check.start_min_bus_pct";
pub const START_METHOD: &str = "start_method";
pub const START_TAP: &str = "start_tap";
pub const SOFT_CURRENT_LIMIT_X: &str = "soft_current_limit_x";
pub const DRIVE_LINE_X: &str = "drive_line_x";
pub const LOCKED_CURRENT_RATIO: &str = "locked_current_ratio";
pub const LOCKED_TORQUE_RATIO: &str = "locked_torque_ratio";
pub const LOCKED_COS_PHI: &str = "locked_cos_phi";
pub const LOAD_TORQUE_RATIO: &str = "load_torque_ratio";

/// The starting study of one motor.
#[derive(Debug, Clone)]
pub struct StartEntry {
    pub motor: DeviceId,
    pub tag: String,
    /// The method the motor is set to, judged.
    pub chosen: Outcome,
    /// All methods, simplest first, for comparison.
    pub compared: Vec<Outcome>,
    /// The simplest method that passes every limit.
    pub recommended: Option<Method>,
    pub limits: Limits,
    /// What was estimated or left out, one line each.
    pub notes: Vec<String>,
}

/// The weakest supply the project states, as an impedance per phase without the voltage factor.
fn weak_source(source: &SourceModel) -> Impedance {
    if source.z1_min == source.z1_max {
        source.z1_max.scaled(1.0 / C_MAX)
    } else {
        source.z1_min.scaled(1.0 / C_MIN)
    }
}

/// The longest wire with a stated length at the motor.
fn route_wire(cx: &Context<'_>, device: DeviceId) -> Option<(f64, WireId)> {
    let project = cx.project;
    let mut best: Option<(f64, WireId)> = None;
    for s in cx.by_device.get(&device).into_iter().flatten() {
        for index in 0..s.pins.len() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            for w in project.wires_at(Endpoint::pin(s.id, index)) {
                let Some(wire) = project.wire(w) else {
                    continue;
                };
                if let Some(l) = wire_length(project, wire)
                    && best.is_none_or(|(len, _)| l > len)
                {
                    best = Some((l, wire.id));
                }
            }
        }
    }
    best
}

/// The starting study of a motor, or `None` when the supply or the motor size is not stated.
pub(crate) fn motor_start(cx: &Context<'_>, device: DeviceId) -> Option<StartEntry> {
    let project: &Project = cx.project;
    let props = &project.info().properties;
    let source = supply_source(project)?;
    let un = supply_voltage(project);
    let mut notes = vec![
        "source impedance taken from the weakest supply stated, without the voltage factor c (about 5 % uncertain)"
            .to_owned(),
    ];

    let power = device_number(project, device, "power_kw").filter(|p| *p > 0.0);
    let plate = project
        .rated_current_a(device)
        .or_else(|| device_number(project, device, "rated_current_a"))
        .filter(|a| *a > 0.0);
    let (rated_a, power_kw) = match (plate, power) {
        (Some(i), Some(p)) => (i, p),
        (Some(i), None) => {
            let p = 3.0_f64.sqrt() * un * i * 0.85 * 0.9 / 1000.0;
            notes.push(format!(
                "power_kw not stated: about {p:.1} kW taken from the current, only to pick typical locked-rotor values"
            ));
            (i, p)
        }
        (None, Some(p)) => {
            let spec = MotorSpec {
                power_kw: p,
                voltage: un,
                rated_current_a: None,
                efficiency: None,
                cos_phi: None,
                start_time_s: None,
            };
            let (i, mut n) = motor_current(&spec)?;
            notes.append(&mut n);
            (i, p)
        }
        (None, None) => return None,
    };

    let mut data = MotorData::typical(rated_a, power_kw);
    let mut stated = 0;
    if let Some(v) = device_number(project, device, LOCKED_CURRENT_RATIO).filter(|v| *v > 0.0) {
        data.locked_current_ratio = v;
        stated += 1;
    }
    if let Some(v) = device_number(project, device, LOCKED_TORQUE_RATIO).filter(|v| *v > 0.0) {
        data.locked_torque_ratio = v;
        stated += 1;
    }
    if let Some(v) =
        device_number(project, device, LOCKED_COS_PHI).filter(|v| (0.05..=1.0).contains(v))
    {
        data.locked_cos_phi = v;
        stated += 1;
    }
    data.estimated = stated < 3;
    if data.estimated {
        notes.push(format!(
            "locked-rotor current {:.1}x, torque {:.1}x and power factor {:.2} are typical values (estimate): state {LOCKED_CURRENT_RATIO}, {LOCKED_TORQUE_RATIO} and {LOCKED_COS_PHI} on the motor from the plate or the maker",
            data.locked_current_ratio, data.locked_torque_ratio, data.locked_cos_phi
        ));
    }
    data.load_torque_ratio = device_number(project, device, LOAD_TORQUE_RATIO).filter(|v| *v > 0.0);
    if data.load_torque_ratio.is_none() {
        notes.push(format!(
            "load torque not stated ({LOAD_TORQUE_RATIO}): torque is shown but not judged"
        ));
    }

    let feeder = match route_wire(cx, device) {
        Some((length, wire)) => {
            let wire = project.wire(wire);
            let section = wire.and_then(|w| wire_section(project, w));
            let insulation = wire.map_or(Insulation::Pvc, |w| wire_insulation(project, w));
            match section.and_then(|s| Branch::cable(s, length, 1, insulation, None)) {
                Some(b) => b.hot,
                None => {
                    notes.push("wire section not stated: feeder impedance left out".to_owned());
                    Impedance::default()
                }
            }
        }
        None => {
            notes.push("no wire length at the motor: feeder impedance left out".to_owned());
            Impedance::default()
        }
    };
    let running_a = number(props, RUNNING_LOAD_A).filter(|a| *a >= 0.0);
    if running_a.is_none() {
        notes.push(format!(
            "no other running load stated ({RUNNING_LOAD_A}): the busbar is taken as unloaded before the start"
        ));
    }
    let supply = Supply {
        un,
        source: weak_source(&source),
        feeder,
        running_a: running_a.unwrap_or(0.0),
        running_cos: number(props, RUNNING_LOAD_COS)
            .filter(|c| (0.05..=1.0).contains(c))
            .unwrap_or(0.85),
    };
    let limits = Limits {
        max_dip_pct: number(props, START_DIP_PCT)
            .filter(|l| *l > 0.0)
            .unwrap_or(Limits::DEFAULT_DIP_PCT),
        min_bus_pct: number(props, START_MIN_BUS_PCT)
            .filter(|l| *l > 0.0)
            .unwrap_or(Limits::DEFAULT_MIN_BUS_PCT),
        ..Limits::DEFAULT
    };

    let method_text = device_text(project, device, START_METHOD);
    let mut chosen = match method_text.as_deref().and_then(Method::parse) {
        Some(m) => m,
        None => {
            notes.push(match method_text {
                Some(t) => format!("start_method \"{t}\" not recognised: direct on line assumed"),
                None => format!(
                    "{START_METHOD} not stated: direct on line assumed (dol, star-delta, autotransformer, soft, drive)"
                ),
            });
            Method::Dol
        }
    };
    let param = |key: &str| device_number(project, device, key).filter(|v| *v > 0.0);
    chosen = match chosen {
        Method::Autotransformer { tap } => Method::Autotransformer {
            tap: param(START_TAP).unwrap_or(tap),
        },
        Method::Soft { limit_x_in } => Method::Soft {
            limit_x_in: param(SOFT_CURRENT_LIMIT_X).unwrap_or(limit_x_in),
        },
        Method::Drive { line_x_in } => Method::Drive {
            line_x_in: param(DRIVE_LINE_X).unwrap_or(line_x_in),
        },
        m => m,
    };
    if matches!(chosen, Method::StarDelta) {
        notes.push("the star-delta changeover spike is not modelled".to_owned());
    }
    if matches!(chosen, Method::Drive { .. }) {
        notes.push("drive: start torque taken as 150 % of rated (estimate); line current as stated or 1.1x".to_owned());
    }
    let chosen_outcome = start::evaluate(&supply, &data, chosen, &limits)?;
    let compared = start::compare(&supply, &data, &limits);
    let recommended = start::recommend(&compared);
    let tag = project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    Some(StartEntry {
        motor: device,
        tag,
        chosen: chosen_outcome,
        compared,
        recommended,
        limits,
        notes,
    })
}
