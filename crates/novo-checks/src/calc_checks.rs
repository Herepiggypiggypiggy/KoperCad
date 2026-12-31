//! Reads the project into the pure calculations of [`crate::calc`] and
//! turns their findings into problems. Every check here says nothing when a
//! number it needs is missing, so a project that has not entered lengths,
//! currents or ratings stays quiet.
//!
//! Numbers come from properties:
//!
//! | Key | On | Meaning |
//! | --- | --- | --- |
//! | `length_m` | wire (else its cable's length) | run length, m |
//! | `load_current_a` | wire | design current, A |
//! | `rated_current_a` | device or part | rated current, A |
//! | `breaking_capacity_ka` | device or part | breaking capacity, kA |
//! | `trip_curve` | device or part | `B`, `C` or `D` |
//! | `trip_factor` | device or part | instantaneous trip as a multiple of the rating |
//! | `let_through_i2t` | device or part | let-through energy at the supply, A²s |
//! | `setting_min_a`, `setting_max_a` | overload relay | setting range, A |
//! | `ac3_current_a` | contactor | AC-3 current, A |
//! | `max_scpd_a` | contactor or relay | largest coordinated fuse, A |
//! | `instantaneous_trip_a` | breaker | current for instant tripping, A |
//! | `insulation` | wire or cable | `PVC` (default) or `XLPE` |
//! | `install_method` | wire or cable | reference method `B1`, `B2` or `C` for the cable rating (silent without it) |
//! | `ambient_c` | wire or cable | ambient air temperature, °C (30) |
//! | `grouped_circuits` | wire or cable | circuits bunched together, this one included (1) |
//! | `supply.short_circuit_ka` | project | prospective short-circuit current, kA |
//! | `supply.min_short_circuit_ka` | project | smallest short-circuit current the supply can deliver, kA |
//! | `supply.transformer_kva`, `supply.uk_percent` | project | feeding transformer; replaces `supply.short_circuit_ka` |
//! | `supply.transformer_pk_w` | project | transformer load losses, W (else R/X 0.2) |
//! | `supply.network_sk_mva_max`, `supply.network_sk_mva_min` | project | fault level of the network behind the transformer, MVA |
//! | `supply.voltage_v` | project | line-to-line voltage for the loop, V (400) |
//! | `check.voltage_drop_pct` | project | drop limit, percent (5) |
//! | `check.pe_resistance_ohm` | project | limit for the protective core of one cable at 20 °C, Ω (silent without it) |

use std::collections::{BTreeMap, BTreeSet, HashMap};

use novo_core::{
    AnyId, DeviceId, Endpoint, NetId, Netlist, PotentialKind, Project, Properties, SymbolId,
    SymbolInstance, SymbolRole, Value, Wire, WireId,
};

use crate::calc::cable::{Circuit, Loaded, Method, check_overload};
use crate::calc::circuit::I2tSource;
use crate::calc::drop::{Run, Supply, check_drop};
use crate::calc::motor::{ShortCircuitDevice, Starter, check_starter};
use crate::calc::network::{Network, SourceModel, Transformer};
use crate::calc::pe::{check_continuity, check_pe_section, path_resistance};
use crate::calc::short_circuit::{Trip, check_breaking_capacity};
use crate::calc::{Finding, Insulation, Rule};
use crate::checks::protects_against_overload;
use crate::protection::model::Study;
use crate::protection::selectivity::{Backup, BackupBasis, Settings};
use crate::{Context, Problem, ProblemKind, Severity};

pub const LENGTH_M: &str = "length_m";
pub const LOAD_CURRENT_A: &str = "load_current_a";
pub const BREAKING_CAPACITY_KA: &str = "breaking_capacity_ka";
pub const TRIP_CURVE: &str = "trip_curve";
pub const TRIP_FACTOR: &str = "trip_factor";
pub const LET_THROUGH_I2T: &str = "let_through_i2t";
/// `maker` or `estimated`: where [`LET_THROUGH_I2T`] comes from.
pub const LET_THROUGH_I2T_SOURCE: &str = "let_through_i2t_source";
pub const SETTING_MIN_A: &str = "setting_min_a";
pub const SETTING_MAX_A: &str = "setting_max_a";
const RATED_CURRENT_A: &str = "rated_current_a";
pub const AC3_CURRENT_A: &str = "ac3_current_a";
pub const MAX_SCPD_A: &str = "max_scpd_a";
pub const INSTANTANEOUS_TRIP_A: &str = "instantaneous_trip_a";
pub const INSULATION: &str = "insulation";
pub const INSTALL_METHOD: &str = "install_method";
pub const AMBIENT_C: &str = "ambient_c";
pub const GROUPED_CIRCUITS: &str = "grouped_circuits";
pub const SUPPLY_MIN_SHORT_CIRCUIT_KA: &str = "supply.min_short_circuit_ka";
pub const SUPPLY_TRANSFORMER_KVA: &str = "supply.transformer_kva";
pub const SUPPLY_UK_PERCENT: &str = "supply.uk_percent";
pub const SUPPLY_TRANSFORMER_PK_W: &str = "supply.transformer_pk_w";
pub const SUPPLY_NETWORK_SK_MVA_MAX: &str = "supply.network_sk_mva_max";
pub const SUPPLY_NETWORK_SK_MVA_MIN: &str = "supply.network_sk_mva_min";
pub const SUPPLY_SHORT_CIRCUIT_KA: &str = "supply.short_circuit_ka";
pub const SUPPLY_VOLTAGE_V: &str = "supply.voltage_v";
/// Wire or cable property: `Cu` (default) or `Al`.
pub const CONDUCTOR_MATERIAL: &str = "conductor_material";
pub const VOLTAGE_DROP_PCT: &str = "check.voltage_drop_pct";
pub const PE_RESISTANCE_OHM: &str = "check.pe_resistance_ohm";

const DEFAULT_SUPPLY_VOLTAGE: f64 = 400.0;

pub(crate) fn run(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    voltage_drop(cx, netlist, out);
    breaking_capacity(cx, netlist, out);
    let circuits = disconnection_checks(cx, netlist, out);
    not_checked(cx, netlist, &circuits, out);
    protected_wires_checks(cx, netlist, out);
    motor_starters(cx, netlist, out);
    motor_start_dip(cx, netlist, out);
    protective_conductors(cx, out);
    cable_rating(cx, netlist, out);
}

pub(crate) fn number(properties: &Properties, key: &str) -> Option<f64> {
    match properties.get(key)? {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

pub(crate) fn text<'a>(properties: &'a Properties, key: &str) -> Option<&'a str> {
    match properties.get(key)? {
        Value::Text(t) => Some(t.as_str()),
        _ => None,
    }
}

/// Where the rating of a device came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RatingSource {
    /// `rated_current_a` on the device or its part.
    Stated,
    /// No rating stated: the top of the setting range (an adjustable motor
    /// breaker or relay states only its range).
    TopOfRange,
    /// Only a planning estimate on the device.
    Estimate,
}

/// The rating `In` of a device for the checks: what it or its part states,
/// else a planning estimate on the device, else the top of its setting range.
/// `None` means a check that needs `In` cannot judge the device, and must say so.
pub(crate) fn rating(project: &Project, device: DeviceId) -> Option<(f64, RatingSource)> {
    let valid = |a: &f64| a.is_finite() && *a > 0.0;
    let data = project.device(device)?;
    let estimated = is_estimate(&data.properties, RATED_CURRENT_A);
    let on_device = number(&data.properties, RATED_CURRENT_A).filter(valid);
    let on_part = data
        .parts
        .iter()
        .filter_map(|p| project.part(*p))
        .find_map(|p| number(&p.properties, RATED_CURRENT_A))
        .filter(valid);
    // A planning estimate never hides a figure that was read from something.
    let stated = if estimated {
        on_part
    } else {
        on_device.or(on_part)
    };
    stated
        .map(|a| (a, RatingSource::Stated))
        .or_else(|| on_device.map(|a| (a, RatingSource::Estimate)))
        .or_else(|| {
            device_number(project, device, SETTING_MAX_A)
                .filter(valid)
                .map(|a| (a, RatingSource::TopOfRange))
        })
}

/// [`rating`] without its source.
pub(crate) fn rating_a(project: &Project, device: DeviceId) -> Option<f64> {
    rating(project, device).map(|(a, _)| a)
}

/// The sentence that names the assumption when `In` is the top of the setting
/// range, for the detail of a finding.
pub(crate) fn rating_note(project: &Project, device: DeviceId) -> Option<String> {
    match rating(project, device)? {
        (a, RatingSource::TopOfRange) => Some(format!(
            "In taken as {} A, the top of the setting range",
            crate::calc::num(a)
        )),
        _ => None,
    }
}

/// A number on a device, else on the first of its parts that has it. The rated
/// current goes through [`rating`].
pub(crate) fn device_number(project: &Project, device: DeviceId, key: &str) -> Option<f64> {
    if key == RATED_CURRENT_A {
        return rating_a(project, device);
    }
    stored_number(project, device, key)
}

/// [`device_number`] without the fallback of [`rating`]: only what the device
/// or its part holds under `key`. For the planner, which writes down what is
/// missing.
pub(crate) fn stored_number(project: &Project, device: DeviceId, key: &str) -> Option<f64> {
    let device = project.device(device)?;
    if key == "power_kw" {
        // Either field, on the device first, then on its parts.
        let own = novo_util::power::stated_kw(|k| number(&device.properties, k));
        let part = || {
            device
                .parts
                .iter()
                .filter_map(|p| project.part(*p))
                .find_map(|p| novo_util::power::stated_kw(|k| number(&p.properties, k)))
        };
        return if is_estimate(&device.properties, key) {
            part().or(own)
        } else {
            own.or_else(part)
        };
    }
    let part = || {
        device
            .parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| number(&p.properties, key))
    };
    // A planning estimate on the device never hides the assigned part's figure.
    if is_estimate(&device.properties, key) {
        part().or_else(|| number(&device.properties, key))
    } else {
        number(&device.properties, key).or_else(part)
    }
}

/// The current an adjustable breaker or relay is set to (`setting_a`), when that
/// is usable as its rating `In` for a circuit carrying `load_a`: the device
/// states its range, the setting lies inside it and not above
/// `rated_current_a`, and it is not below a known load. Anything else leaves
/// the circuit judged on the device's rating. Only for overload coordination
/// and cable sizing: fault checks keep their own values.
pub(crate) fn stated_setting_a(
    project: &Project,
    device: DeviceId,
    load_a: Option<f64>,
) -> Option<f64> {
    let get = |key| device_number(project, device, key).filter(|a| a.is_finite() && *a > 0.0);
    let (setting, low, high) = (get("setting_a")?, get(SETTING_MIN_A)?, get(SETTING_MAX_A)?);
    // An unknown load says nothing against the setting: the breaker lets no
    // more than it through, and the wire sizing compares it with the load.
    let load = load_a.filter(|a| *a > 0.0).unwrap_or(0.0);
    let slack = 1e-9;
    let rated = get("rated_current_a").map_or(high, |r| r.min(high));
    (setting >= low - slack && setting <= rated + slack && setting >= load - slack)
        .then_some(setting)
}

/// Whether the value of `key` was written by the planner (`calc_plan`), not read from anything.
pub(crate) fn is_estimate(properties: &Properties, key: &str) -> bool {
    text(
        properties,
        &format!("{key}{}", crate::calc_plan::BASIS_SUFFIX),
    ) == Some("estimated")
}

/// The breaking capacity of this device, kA. A figure in a part's properties counts, or a lower
/// one entered on the device. Without it, what was entered on the device; without that, the
/// "6 kA" in a part's description. A planning estimate is never counted.
pub(crate) fn breaking_ka(project: &Project, device: DeviceId) -> Option<f64> {
    let data = project.device(device)?;
    let valid = |k: &f64| k.is_finite() && *k > 0.0;
    let parts = || data.parts.iter().filter_map(|p| project.part(*p));
    let stated = parts()
        .filter_map(|p| {
            number(&p.properties, BREAKING_CAPACITY_KA)
                .or_else(|| number(&p.properties, "breaking_capacity_icu_ka"))
        })
        .filter(valid)
        .reduce(f64::min);
    let entered = (!is_estimate(&data.properties, BREAKING_CAPACITY_KA))
        .then(|| number(&data.properties, BREAKING_CAPACITY_KA))
        .flatten()
        .filter(valid);
    if let Some(stated) = stated {
        return Some(entered.map_or(stated, |e| e.min(stated)));
    }
    let protective = project.symbols().any(|s| {
        matches!(s.role, SymbolRole::Device { device: d, .. } if d == device) && breaks_faults(s)
    });
    entered.or_else(|| {
        parts()
            .filter(|_| protective)
            .filter_map(|p| ka_in_description(&p.description))
            .reduce(f64::min)
    })
}

/// A device that interrupts a short circuit itself: its description's kA is a breaking capacity.
fn breaks_faults(symbol: &SymbolInstance) -> bool {
    let name = symbol.symbol.0.rsplit('/').next().unwrap_or_default();
    name.starts_with("circuit_breaker")
        || (protects_against_overload(symbol) && !name.starts_with("overload_relay"))
}

/// The smallest "`N` kA" written in a part description.
fn ka_in_description(description: &str) -> Option<f64> {
    description
        .match_indices("kA")
        .filter_map(|(at, _)| {
            let before = description[..at].trim_end();
            let start = before
                .rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
                .map_or(0, |i| {
                    i + before[i..].chars().next().map_or(1, char::len_utf8)
                });
            before[start..].replace(',', ".").parse::<f64>().ok()
        })
        .filter(|k| *k > 0.0)
        .reduce(f64::min)
}

/// Devices that a maker's back-up table covers behind every device feeding them, with the name
/// of one of those.
pub(crate) fn backed_up(project: &Project, netlist: &Netlist) -> BTreeMap<DeviceId, String> {
    let study = Study::read(project, netlist);
    let (tables, _) = crate::protection::pairs::project_tables(project);
    let report = study.report(&tables, &Settings::default());
    let mut covered = BTreeMap::new();
    for (i, device) in study.devices.iter().enumerate() {
        let mut feeding = report.pairs.iter().filter(|p| p.downstream == i).peekable();
        let Some(first) = feeding.peek().map(|p| p.upstream) else {
            continue;
        };
        if feeding.all(|p| matches!(p.backup, Backup::Covered(BackupBasis::MakerTable))) {
            covered.insert(device.id, study.devices[first].tag.clone());
        }
    }
    covered
}

/// A device's let-through energy with its source. The source belongs to the
/// figure: the device's own value takes the device's, else the part's.
pub(crate) fn device_let_through(project: &Project, device: DeviceId) -> Option<(f64, I2tSource)> {
    let device = project.device(device)?;
    std::iter::once(&device.properties)
        .chain(
            device
                .parts
                .iter()
                .filter_map(|p| project.part(*p))
                .map(|p| &p.properties),
        )
        .find_map(|properties| {
            let value = number(properties, LET_THROUGH_I2T)?;
            let source = text(properties, LET_THROUGH_I2T_SOURCE)
                .map_or(I2tSource::Unstated, I2tSource::from_word);
            Some((value, source))
        })
}

pub(crate) fn device_text(project: &Project, device: DeviceId, key: &str) -> Option<String> {
    let device = project.device(device)?;
    let own = || text(&device.properties, key).map(str::to_owned);
    let part = || {
        device
            .parts
            .iter()
            .filter_map(|p| project.part(*p))
            .find_map(|p| text(&p.properties, key).map(str::to_owned))
    };
    if is_estimate(&device.properties, key) {
        part().or_else(own)
    } else {
        own().or_else(part)
    }
}

pub(crate) fn wire_length(project: &Project, wire: &Wire) -> Option<f64> {
    number(&wire.properties, LENGTH_M)
        .or_else(|| {
            let (cable, _) = project.core_of_wire(wire.id)?;
            project.cable(cable)?.length_m
        })
        .or_else(|| crate::plant::wire_distance_m(project, wire))
        .filter(|l| *l > 0.0)
}

pub(crate) fn wire_section(project: &Project, wire: &Wire) -> Option<f64> {
    wire.cross_section_mm2
        .or_else(|| {
            let (cable, core) = project.core_of_wire(wire.id)?;
            project.cable(cable)?.cores.get(core)?.cross_section_mm2
        })
        .filter(|s| *s > 0.0)
}

/// The conductor material of a wire: its own `conductor_material`, else the
/// cable's, else copper.
pub(crate) fn wire_conductor(project: &Project, wire: &Wire) -> crate::calc::Conductor {
    text(&wire.properties, CONDUCTOR_MATERIAL)
        .or_else(|| {
            let (cable, _) = project.core_of_wire(wire.id)?;
            text(&project.cable(cable)?.properties, CONDUCTOR_MATERIAL)
        })
        .and_then(crate::calc::Conductor::parse)
        .unwrap_or_default()
}

pub(crate) fn wire_insulation(project: &Project, wire: &Wire) -> Insulation {
    let name = text(&wire.properties, INSULATION)
        .or_else(|| {
            let (cable, _) = project.core_of_wire(wire.id)?;
            text(&project.cable(cable)?.properties, INSULATION)
        })
        .unwrap_or_default()
        .to_ascii_uppercase();
    if name == "XLPE" || name == "EPR" {
        Insulation::Xlpe
    } else {
        Insulation::Pvc
    }
}

/// A finding as a problem on `at`, keeping the finding's own severity (a
/// drop far above the limit is an error, a little above a warning).
fn problem(kind: ProblemKind, finding: Finding, at: Vec<AnyId>) -> Problem {
    // Every calculated figure says it is a planning value; the Calculations
    // window labels the same numbers.
    let mut message = finding.message;
    let calculated = matches!(
        kind,
        ProblemKind::VoltageDrop
            | ProblemKind::ShortCircuit
            | ProblemKind::DisconnectionTime
            | ProblemKind::ThermalWithstand
            | ProblemKind::MotorStarter
    );
    if calculated && !message.contains("planning value") {
        message.push_str(" (planning value)");
    }
    let mut problem = Problem::new(kind, at, message);
    problem.severity = finding.severity;
    problem
}

/// The symbols of a device as marks, or the device itself when undrawn.
fn marks(cx: &Context<'_>, device: DeviceId) -> Vec<AnyId> {
    let mut at: Vec<AnyId> = cx
        .by_device
        .get(&device)
        .map(|symbols| symbols.iter().map(|s| AnyId::Symbol(s.id)).collect())
        .unwrap_or_default();
    if at.is_empty() {
        at.push(AnyId::Device(device));
    }
    at
}

pub(crate) fn supply_ik_ka(project: &Project) -> Option<f64> {
    number(&project.info().properties, SUPPLY_SHORT_CIRCUIT_KA).filter(|k| *k > 0.0)
}

pub(crate) fn supply_voltage(project: &Project) -> f64 {
    number(&project.info().properties, SUPPLY_VOLTAGE_V)
        .filter(|v| *v > 0.0)
        .unwrap_or(DEFAULT_SUPPLY_VOLTAGE)
}

/// The supply as a source model: a transformer (with the network behind it
/// when stated) or a stated short-circuit current, with the smallest
/// current the supply can deliver when given. `None` when neither is.
pub(crate) fn supply_source(project: &Project) -> Option<SourceModel> {
    let props = &project.info().properties;
    let voltage = supply_voltage(project);
    if let (Some(kva), Some(uk)) = (
        number(props, SUPPLY_TRANSFORMER_KVA),
        number(props, SUPPLY_UK_PERCENT),
    ) {
        let mut t = Transformer::new(kva, uk, voltage);
        t.pk_w = number(props, SUPPLY_TRANSFORMER_PK_W);
        if let (Some(max), Some(min)) = (
            number(props, SUPPLY_NETWORK_SK_MVA_MAX),
            number(props, SUPPLY_NETWORK_SK_MVA_MIN),
        ) {
            t.network_sk_mva = Some((max, min));
        }
        return SourceModel::from_transformer(&t);
    }
    let max = supply_ik_ka(project)?;
    let min = number(props, SUPPLY_MIN_SHORT_CIRCUIT_KA).filter(|m| *m > 0.0 && *m <= max);
    SourceModel::from_short_circuit(max, min, voltage)
}

/// The largest three-phase short-circuit current the supply can deliver at
/// its terminals, kA.
pub(crate) fn supply_max_ka(project: &Project) -> Option<f64> {
    let source = supply_source(project)?;
    let network = Network::new(supply_voltage(project), source);
    network.fault(network.root()).map(|f| f.ik3_max_a / 1000.0)
}

/// Whether `end` is a motor winding connection (`U1`, `2V`, a DC motor's `A1`), not a brake
/// or sensor.
fn is_winding(project: &Project, end: Endpoint) -> bool {
    end.as_pin()
        .and_then(|p| {
            let symbol = project.symbol(p.symbol)?;
            Some((symbol, symbol.pins.get(usize::from(p.pin))?))
        })
        .is_some_and(|(symbol, pin)| {
            let name = pin.name.trim_start_matches(|c: char| c.is_ascii_digit());
            // A1 and A2 are windings on a motor symbol only: on a coil they are a brake.
            name.starts_with(['U', 'V', 'W'])
                || (matches!(pin.name.as_str(), "A1" | "A2")
                    && symbol.symbol.0.contains("/motors/"))
        })
}

/// Voltage drop of every wire with a length, a cross-section, a load and a
/// net of known voltage. Neutral, earth and DC return carry the same
/// current as the line they pair with and are counted there.
fn voltage_drop(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let stated = number(&project.info().properties, VOLTAGE_DROP_PCT).filter(|l| *l > 0.0);
    let limit = stated.unwrap_or(crate::calc::drop::DEFAULT_LIMIT_PERCENT);
    // Under the machine standard the cumulative rule `iec60204.voltage-drop`
    // judges the drop with its own limit; a limit the user stated here still
    // applies per wire, and so does the tighter limit of 24 V dc control.
    let machine_rule = stated.is_none()
        && crate::standards::selected(project).contains(&crate::standards::StandardSet::Iec60204);
    let feeds = crate::feeding::Feeds::new(project, netlist);
    let behind = overload_behind(project);
    for wire in project.wires() {
        let (Some(length), Some(section)) =
            (wire_length(project, wire), wire_section(project, wire))
        else {
            continue;
        };
        let Some(net) = netlist.net_of_wire(wire) else {
            continue;
        };
        let potential = netlist
            .net(net)
            .potential()
            .and_then(|p| project.potential(p));
        // The net's own voltage, else the network of a device the wire ends
        // on (a motor 400 m away on the 1 kV drive side).
        let network = [wire.from, wire.to]
            .into_iter()
            .filter_map(|e| crate::plant::endpoint_device(project, e))
            .find_map(|d| match crate::plant::network_of(project, d) {
                crate::plant::NetworkOf::Named(n) => Some(n),
                _ => None,
            });
        let dc_control;
        let (voltage, supply) = match (potential, &network) {
            (Some(p), _) if p.voltage.is_some_and(|v| v > 0.0) => {
                let voltage = p.voltage.unwrap_or_default();
                dc_control = voltage <= 30.0
                    && matches!(p.kind, PotentialKind::DcPositive | PotentialKind::Signal);
                match p.kind {
                    PotentialKind::Line => {
                        let (supply, voltage) =
                            crate::feeding::line_drop_basis(&feeds, wire, voltage);
                        (voltage, supply)
                    }
                    PotentialKind::DcPositive | PotentialKind::Signal => (voltage, Supply::TwoWire),
                    _ => continue,
                }
            }
            (_, Some(n)) => {
                dc_control = n.is_dc() && n.volts <= 30.0;
                (
                    n.volts,
                    if n.is_dc() || n.phases == 1 {
                        Supply::TwoWire
                    } else {
                        Supply::ThreePhase
                    },
                )
            }
            _ => continue,
        };
        // The current of a motor whose winding the wire ends on (from the one reading of it)
        // goes before any switch at the other end; else a stated full-load current of a remote
        // device. A motor's brake and sensor wires do not carry the motor current. The smallest
        // rated device on the net is the fallback.
        let ends =
            [wire.from, wire.to].map(|end| (end, crate::plant::endpoint_device(project, end)));
        let is_motor = |d: DeviceId| {
            project
                .device(d)
                .is_some_and(|x| x.tag.letter_code().starts_with('M'))
        };
        let remote = |d: DeviceId| crate::plant::device_distance_m(project, d).is_some();
        let three_phase = supply == Supply::ThreePhase;
        let motor = ends
            .iter()
            .filter_map(|(end, device)| Some((end, (*device)?)))
            .filter(|(end, d)| is_motor(*d) && is_winding(project, **end))
            .find_map(|(_, d)| motor_current_on(project, d, voltage, three_phase))
            .map(|(a, _)| a);
        let typed_amps = number(&wire.properties, LOAD_CURRENT_A);
        // A lead of one winding end of a six-lead star-delta motor carries the phase current,
        // and the winding has two of them in series: 2 R I/√3, not √3 R I.
        let share = behind.get(&wire.id).map_or(1.0, |(_, share)| *share);
        let (current, supply) = match motor {
            Some(amps) if typed_amps.is_none() && three_phase && share < 1.0 => {
                (Some(amps * share), Supply::TwoWire)
            }
            _ => {
                let remote_flc = || {
                    motor.or_else(|| {
                        ends.iter()
                            .filter_map(|(_, device)| *device)
                            .filter(|d| remote(*d) && !is_motor(*d))
                            .find_map(|d| device_number(project, d, "flc_a"))
                    })
                };
                let smallest = || {
                    netlist
                        .devices_on_net(project, net)
                        .into_iter()
                        .filter(|d| !only_auxiliary_of_protector(project, netlist, net, *d))
                        .filter_map(|d| crate::calc_checks::rating_a(project, d))
                        .filter(|a| *a > 0.0)
                        .min_by(f64::total_cmp)
                };
                (typed_amps.or_else(remote_flc).or_else(smallest), supply)
            }
        };
        let Some(current) = current else { continue };
        let mut run = Run::new(length, section, current, supply, voltage);
        run.temperature_c = wire_insulation(project, wire).max_temperature();
        // A limit the user stated is used as it is; unstated, a 24 V DC
        // control wire gets the tighter control limit.
        if machine_rule && !dc_control {
            continue;
        }
        let limit = match stated {
            None if dc_control => crate::calc::drop::DC_CONTROL_LIMIT_PERCENT,
            _ => limit,
        };
        if let Some(finding) = check_drop(&run, limit) {
            out.push(problem(
                ProblemKind::VoltageDrop,
                finding,
                vec![AnyId::Wire(wire.id)],
            ));
        }
    }
}

/// Whether a protective device is on the net only through its auxiliary contacts (a breaker's
/// make contact in a control rung). Its rating is that of the protected circuit, not the current
/// of the control wire.
fn only_auxiliary_of_protector(
    project: &Project,
    netlist: &Netlist,
    net: novo_core::NetId,
    device: DeviceId,
) -> bool {
    let is_protector = project
        .symbols_of_device(device)
        .iter()
        .any(|s| s.symbol.0.contains("/protection/"));
    is_protector
        && netlist
            .net(net)
            .endpoints
            .iter()
            .filter_map(|e| e.as_pin())
            .filter_map(|p| project.symbol(p.symbol))
            .filter(|s| s.device() == Some(device))
            .all(|s| s.symbol.0.contains("/contacts/"))
}

/// A device that cannot break the supply's short-circuit current. The
/// current is not reduced along cables, which errs on the safe side.
fn breaking_capacity(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let Some(supply) = supply_max_ka(project) else {
        return;
    };
    let mut covered = None;
    for device in project.devices() {
        if !cx.by_device.contains_key(&device.id) {
            continue;
        }
        let finding = match breaking_ka(project, device.id) {
            Some(capacity) => check_breaking_capacity(capacity, supply * 1000.0).filter(|_| {
                !covered
                    .get_or_insert_with(|| backed_up(project, netlist))
                    .contains_key(&device.id)
            }),
            // Only an estimate is stored: say that nothing was checked.
            None => number(&device.properties, BREAKING_CAPACITY_KA).map(|estimate| {
                Finding::warning(
                    Rule::BreakingCapacity,
                    format!(
                        "breaking capacity not known: the stored {} kA is a planning estimate and \
                         is not counted. Enter the data-sheet value or assign a part",
                        crate::calc::num(estimate)
                    ),
                )
            }),
        };
        if let Some(mut finding) = finding {
            finding.message = format!("{}: {}", device.tag, finding.message);
            out.push(problem(
                ProblemKind::ShortCircuit,
                finding,
                marks(cx, device.id),
            ));
        }
    }
}

/// Wires that end on a protective device or lie on its load side (the
/// even-numbered connection points, IEC 60445), through terminals and cable
/// cores up to the next device. Used to choose sizes and ratings when
/// planning; judging walks further, see
/// [`circuit_walk`](crate::circuit_walk).
pub(crate) fn protected_wires(
    project: &Project,
    netlist: &Netlist,
    symbol: &SymbolInstance,
) -> BTreeSet<WireId> {
    let mut wires = BTreeSet::new();
    // In a crane the generator sized, an auxiliary contact or a coil of the device switches a
    // control circuit, which the device's rating says nothing about (contact 13-14 is not a load
    // side). Other projects keep their planned sizes as they are.
    let sized_crane = project
        .info()
        .properties
        .contains_key(crate::sizing_mismatch::PARTS_KEY);
    let control = symbol.symbol.0.contains("/contacts/") || symbol.symbol.0.contains("/coils/");
    if sized_crane && control {
        return wires;
    }
    for (index, pin) in symbol.pins.iter().enumerate() {
        let Ok(index) = u16::try_from(index) else {
            break;
        };
        let end = Endpoint::pin(symbol.id, index);
        wires.extend(project.wires_at(end));
        let load_side = pin.name.parse::<u32>().is_ok_and(|n| n % 2 == 0);
        if load_side && let Some(net) = netlist.net_of(end) {
            wires.extend(netlist.net(net).wires.iter().copied());
        }
    }
    wires
}

/// Thermal withstand of the wires behind each overcurrent protective device.
/// One problem per device, naming the thinnest wire.
fn protected_wires_checks(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        let wires: BTreeSet<WireId> = device_conductors(cx, netlist, device)
            .iter()
            .map(|c| c.wire)
            .collect();
        let tag = project
            .device(device)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();

        // Thermal withstand: the thinnest wire against the let-through.
        if let Some((i2t, source)) = device_let_through(project, device) {
            let thinnest = wires
                .iter()
                .filter_map(|id| project.wire(*id))
                .filter_map(|w| Some((w, wire_section(project, w)?)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((wire, section)) = thinnest
                && let Some(mut finding) = crate::calc::short_circuit::check_withstand_of(
                    wire_conductor(project, wire),
                    section,
                    wire_insulation(project, wire),
                    i2t,
                )
            {
                finding.message = format!(
                    "{tag}: {} (let-through energy: {})",
                    finding.message,
                    source.phrase()
                );
                let mut at = marks(cx, device);
                at.push(AnyId::Wire(wire.id));
                out.push(problem(ProblemKind::ThermalWithstand, finding, at));
            }
        }
    }
}

/// Automatic disconnection on an earth fault, one problem per protective
/// device whose circuit is shown not to disconnect in time, from the loop
/// study of [`earth_fault`](crate::protection::earth_fault).
fn disconnection_checks(
    cx: &Context<'_>,
    netlist: &Netlist,
    out: &mut Vec<Problem>,
) -> Vec<crate::protection::earth_fault::EarthFault> {
    let circuits = crate::protection::earth_fault::study(cx.project, netlist);
    for finding in crate::protection::earth_fault::rcd_findings(cx.project, &circuits) {
        let mut problem = Problem::new(
            ProblemKind::ResidualCurrent,
            marks(cx, finding.device),
            finding.text,
        );
        problem.severity = if finding.error {
            Severity::Error
        } else {
            Severity::Warning
        };
        out.push(problem);
    }
    for circuit in &circuits {
        if circuit.status != crate::calc::circuit::Status::Fail {
            continue;
        }
        // Without a feeder the supply is taken to sit at this device's line
        // side: the real earth-fault current can be lower.
        let mut basis = if circuit.includes_feeder {
            "includes the supply and what feeds the device"
        } else {
            "feeder impedance upstream of the device is not included"
        }
        .to_owned();
        if let Some(note) = rating_note(cx.project, circuit.device) {
            basis = format!("{basis}; {note}");
        }
        let mut at = marks(cx, circuit.device);
        if let Some(wire) = circuit.far_wire {
            at.push(AnyId::Wire(wire));
        }
        let mut problem = Problem::new(
            ProblemKind::DisconnectionTime,
            at,
            short_disconnection(circuit),
        );
        problem.detail = Some(format!("{} ({basis}) (planning value)", circuit.text));
        out.push(problem);
    }
    circuits
}

/// The devices one cause left unjudged.
#[derive(Default)]
struct Unjudged {
    tags: BTreeSet<String>,
    at: Vec<AnyId>,
    /// What to fill in, then each device's own reason where they differ.
    why: BTreeSet<String>,
}

/// What could not be judged, by (check, cause).
type NotJudged = std::collections::BTreeMap<(&'static str, &'static str), Unjudged>;

fn note(
    cx: &Context<'_>,
    found: &mut NotJudged,
    device: DeviceId,
    check: &'static str,
    cause: &'static str,
    why: String,
) {
    let tag = cx
        .project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let group = found.entry((check, cause)).or_default();
    if group.tags.insert(tag) {
        group.at.extend(marks(cx, device));
    }
    group.why.insert(why);
}

/// The cause of an unknown earth fault verdict, from its sentence.
fn earth_fault_cause(text: &str) -> &'static str {
    if text.contains("fault loop is unknown") {
        "fault loop unknown"
    } else if text.contains("trip behaviour") {
        "trip behaviour unknown"
    } else if text.contains("electrode") {
        "earth electrode or first-fault current missing"
    } else if text.contains("length or cross-section") {
        "wires without length or cross-section"
    } else {
        "data missing"
    }
}

/// One line for each cause that left devices unjudged, naming them: a device
/// left out in silence reads as one that passed, and a line for every device
/// buries the findings.
fn not_checked(
    cx: &Context<'_>,
    netlist: &Netlist,
    circuits: &[crate::protection::earth_fault::EarthFault],
    out: &mut Vec<Problem>,
) {
    let project = cx.project;
    let supply = supply_max_ka(project);
    let mut found = NotJudged::new();
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        let rated = rating(project, device).is_some();
        if !rated {
            note(
                cx,
                &mut found,
                device,
                "earth fault, cable rating and selectivity",
                "rated current missing",
                "Enter Rated current in the Inspector, or choose a part that states a rating or a \
                 setting range."
                    .to_owned(),
            );
        }
        for circuit in circuits.iter().filter(|c| c.device == device) {
            if circuit.status == crate::calc::circuit::Status::Unknown {
                note(
                    cx,
                    &mut found,
                    device,
                    "earth fault",
                    earth_fault_cause(&circuit.text),
                    circuit.text.clone(),
                );
            }
        }
        let relay = symbol
            .symbol
            .0
            .rsplit('/')
            .next()
            .is_some_and(|n| n.starts_with("overload_relay"));
        let estimate = project
            .device(device)
            .and_then(|d| number(&d.properties, BREAKING_CAPACITY_KA));
        if supply.is_some()
            && !relay
            && estimate.is_none()
            && breaking_ka(project, device).is_none()
        {
            note(
                cx,
                &mut found,
                device,
                "breaking capacity",
                "not stated",
                "Enter it on the device, or choose a part that states it.".to_owned(),
            );
        }
        // Without a rating the first line already names the cable rating.
        if !rated {
            continue;
        }
        let wires: Vec<_> = device_conductors(cx, netlist, device)
            .into_iter()
            .filter_map(|c| project.wire(c.wire))
            .filter(|w| carries_load(project, netlist, w))
            .collect();
        if wires.is_empty() {
            continue;
        }
        let sized: Vec<_> = wires
            .iter()
            .filter(|w| wire_section(project, w).is_some())
            .collect();
        if sized.is_empty() {
            note(
                cx,
                &mut found,
                device,
                "cable rating",
                "no cross-section on the wires",
                "Select the wires and enter the cross-section.".to_owned(),
            );
        } else if sized
            .iter()
            .all(|w| installation_method_text(project, w).is_none())
        {
            note(
                cx,
                &mut found,
                device,
                "cable rating",
                "no installation method on the wires",
                "State the installation method on the wires. Until then only a wire that is too \
                 thin under every method is reported."
                    .to_owned(),
            );
        }
    }
    // A motor with neither a current nor a power: its overload and
    // short-circuit protection are compared with nothing.
    for Upstream {
        motor,
        found: upstream,
        ..
    } in upstream_of_motors(project, netlist, true)
    {
        if upstream.is_empty()
            || stated_current(project, motor).is_some()
            || ["power_kw", "rated_power_kw"]
                .iter()
                .any(|k| device_number(project, motor, k).is_some_and(|p| p > 0.0))
        {
            continue;
        }
        note(
            cx,
            &mut found,
            motor,
            "overload and starter coordination",
            "no current or power",
            "Enter Rated current or Power on the motor, or choose a part that states it."
                .to_owned(),
        );
    }
    for ((check, cause), group) in found {
        let n = group.tags.len();
        let tags: Vec<String> = group.tags.into_iter().collect();
        let mut problem = Problem::new(
            ProblemKind::NotChecked,
            group.at,
            format!(
                "{n} {} not checked for {check}: {cause}",
                if n == 1 { "device" } else { "devices" }
            ),
        );
        problem.severity = Severity::Info;
        // The first line is the devices: the Issues list shows it under the message.
        let why: Vec<String> = group.why.into_iter().collect();
        problem.detail = Some(format!("{}\n{}", tags.join(", "), why.join("\n")));
        out.push(problem);
    }
}

/// The line in the Issues list; the currents and their sources are the detail.
fn short_disconnection(c: &crate::protection::earth_fault::EarthFault) -> String {
    let tag = &c.tag;
    match c.time_s {
        Some(t) if t.is_finite() && t > c.limit_s => {
            let t = if t >= 1.0 {
                (t * 10.0).round() / 10.0
            } else {
                (t * 100.0).round() / 100.0
            };
            format!(
                "{tag} may trip too late on an earth fault: {} s, allowed {} s (estimate)",
                crate::calc::num(t),
                crate::calc::num(c.limit_s)
            )
        }
        Some(t) if !t.is_finite() => {
            format!("{tag} may not trip on an earth fault (estimate)")
        }
        _ => format!("{tag} does not meet the earth fault rules (estimate)"),
    }
}

/// `Ib ≤ In ≤ Iz` for the wires behind each protective device whose
/// installation is described (`install_method`, with `ambient_c` and
/// `grouped_circuits` when they differ from the reference). A wire without
/// an installation method says nothing: the rating depends on it, and a
/// default would be a guess.
fn cable_rating(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    let feeds = crate::feeding::Feeds::new(project, netlist);
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    let first = out.len();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        let Some(rated) = device_number(project, device, "rated_current_a").filter(|a| *a > 0.0)
        else {
            continue;
        };
        let tag = project
            .device(device)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        for conductor in device_conductors(cx, netlist, device) {
            let Some(wire) = project.wire(conductor.wire) else {
                continue;
            };
            let Some(section) = wire_section(project, wire) else {
                continue;
            };
            if !carries_load(project, netlist, wire) {
                continue;
            }
            // A net without a potential is read the kindest way, so that only
            // a certain failure is reported.
            let loaded = wire_loaded(project, netlist, &feeds, wire).unwrap_or(Loaded::Two);
            let stated_method = installation_method_text(project, wire)
                .as_deref()
                .and_then(Method::parse);
            let set = stated_setting_a(
                project,
                device,
                conductor.load_a.map(|a| a / conductor.share),
            );
            let limit = set.unwrap_or(rated) * conductor.share;
            let circuit = |method| Circuit {
                design_current: conductor.load_a.unwrap_or(0.0),
                device_rating: conductor.relay_setting_a.map_or(limit, |r| r.min(limit)),
                section_mm2: section,
                insulation: wire_insulation(project, wire),
                method,
                loaded,
                ambient_c: wire_number(project, wire, AMBIENT_C).unwrap_or(30.0),
                grouped_circuits: wire_number(project, wire, GROUPED_CIRCUITS)
                    .or_else(|| cx.grouping.get(&wire.id).map(|n| f64::from(*n)))
                    .filter(|n| *n >= 1.0)
                    .map_or(1, |n| n as u32),
            };
            let smallest = crate::calc::tables::TableSet::builtin().sections()[0];
            let mut suffix = "";
            // Below the table: a certain failure is one the smallest listed
            // section would give too, anything else is not checked.
            let findings = if section < smallest {
                let mut bound = circuit(stated_method.unwrap_or(Method::C));
                bound.section_mm2 = smallest;
                let certain = !check_overload(&bound).is_empty();
                let message = format!(
                    "the {} mm² wire is thinner than the rating table goes ({} mm²): {}",
                    crate::calc::num(section),
                    crate::calc::num(smallest),
                    if certain {
                        "it is too thin for this device"
                    } else {
                        "its rating is not checked"
                    }
                );
                if certain {
                    vec![Finding::error(Rule::CableRating, message)]
                } else if conductor.feeds_motor {
                    vec![Finding::warning(Rule::CableRating, message)]
                } else {
                    Vec::new()
                }
            } else {
                if stated_method.is_none() {
                    suffix = " (even in the best installation method)";
                }
                // Without a stated method the best one is taken: what fails there
                // fails anywhere.
                let findings = match stated_method {
                    Some(m) => check_overload(&circuit(m)),
                    None => Method::ALL
                        .iter()
                        .map(|&m| check_overload(&circuit(m)))
                        .min_by_key(Vec::len)
                        .unwrap_or_default(),
                };
                // Behind a relay with no setting the overload protection is not
                // known.
                if conductor.relay_unset {
                    Vec::new()
                } else {
                    findings
                }
            };
            for finding in findings {
                let mut finding = finding;
                // Counted circuits are not stated in the drawing: say so.
                let counted = cx
                    .grouping
                    .get(&wire.id)
                    .filter(|_| wire_number(project, wire, GROUPED_CIRCUITS).is_none());
                finding.message = format!("{tag}: {}{suffix}", finding.message);
                if let Some(a) = set {
                    finding
                        .message
                        .push_str(&format!(" ({tag} set to {} A)", crate::calc::num(a)));
                }
                if let Some(n) = counted {
                    finding.message.push_str(&format!(
                        " (estimate: {n} circuits counted in the duct, standby feeders included)"
                    ));
                }
                let mut at = marks(cx, device);
                at.push(AnyId::Wire(wire.id));
                let mut found = problem(ProblemKind::CableRating, finding, at);
                if counted.is_some() {
                    found.severity = crate::Severity::Warning;
                }
                out.push(found);
            }
        }
    }
    name_the_wire_where_rows_repeat(project, &mut out[first..]);
}

/// Three poles behind one fuse give three findings in the same words: each
/// then says which wire it means (B7-703).
fn name_the_wire_where_rows_repeat(project: &Project, rows: &mut [Problem]) {
    let mut times: std::collections::BTreeMap<String, usize> = Default::default();
    for row in rows.iter() {
        *times.entry(row.message.clone()).or_default() += 1;
    }
    for row in rows.iter_mut().filter(|r| times[&r.message] > 1) {
        let number = row.at.iter().find_map(|id| match id {
            AnyId::Wire(wire) => project.wire(*wire)?.number.clone(),
            _ => None,
        });
        if let Some(number) = number.filter(|n| !n.is_empty()) {
            row.message.push_str(&format!(" (wire {number})"));
        }
    }
}

/// The section every conductor behind an overload device needs for
/// `Ib ≤ In ≤ Iz`, where the drawn one is too small: the Calculations
/// sheet's rule, with method C where none is stated and the circuits counted
/// in each duct. For projects KoperCAD draws itself.
pub fn sections_for_rating(project: &Project, netlist: &Netlist) -> Vec<(WireId, f64)> {
    let tables = crate::calc::tables::TableSet::builtin();
    let grouping = crate::wire_size::duct_grouping(project, netlist, &tables);
    let cx = Context::new(project);
    let feeds = crate::feeding::Feeds::new(project, netlist);
    let mut needed: std::collections::BTreeMap<WireId, f64> = Default::default();
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        let Some(rated) = device_number(project, device, "rated_current_a").filter(|a| *a > 0.0)
        else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        for conductor in device_conductors(&cx, netlist, device) {
            let Some(wire) = project.wire(conductor.wire) else {
                continue;
            };
            let Some(section) = wire_section(project, wire) else {
                continue;
            };
            if !carries_load(project, netlist, wire) {
                continue;
            }
            let set = stated_setting_a(
                project,
                device,
                conductor.load_a.map(|a| a / conductor.share),
            );
            let limit = set.unwrap_or(rated) * conductor.share;
            let fits = |s: f64| {
                check_overload(&Circuit {
                    design_current: conductor.load_a.unwrap_or(0.0),
                    device_rating: conductor.relay_setting_a.map_or(limit, |r| r.min(limit)),
                    section_mm2: s,
                    insulation: wire_insulation(project, wire),
                    method: installation_method_text(project, wire)
                        .as_deref()
                        .and_then(Method::parse)
                        .unwrap_or(Method::C),
                    // A net with no voltage is judged as three-phase, as the sheet does.
                    loaded: wire_loaded(project, netlist, &feeds, wire).unwrap_or(Loaded::Three),
                    ambient_c: wire_number(project, wire, AMBIENT_C).unwrap_or(30.0),
                    grouped_circuits: wire_number(project, wire, GROUPED_CIRCUITS)
                        .or_else(|| grouping.get(&wire.id).map(|n| f64::from(*n)))
                        .filter(|n| *n >= 1.0)
                        .map_or(1, |n| n as u32),
                })
                .is_empty()
            };
            if section < tables.sections()[0] || fits(section) {
                continue;
            }
            if let Some(s) = tables
                .sections()
                .iter()
                .copied()
                .find(|s| *s > section && fits(*s))
            {
                let have = needed.entry(wire.id).or_insert(s);
                *have = have.max(s);
            }
        }
    }
    needed.into_iter().collect()
}

/// Neutral, earth and the like carry no load of their own.
fn carries_load(project: &Project, netlist: &Netlist, wire: &novo_core::Wire) -> bool {
    let potential = netlist
        .net_of_wire(wire)
        .and_then(|n| netlist.net(n).potential())
        .and_then(|p| project.potential(p));
    !potential.is_some_and(|p| {
        p.voltage.is_some_and(|v| v > 0.0)
            && !matches!(
                p.kind,
                PotentialKind::Line | PotentialKind::DcPositive | PotentialKind::Signal
            )
    })
}

/// What lies behind each wire that a fuse or breaker feeds: the setting of
/// the overload relays that protect it, and the part of the motor's line
/// current it carries (1/√3 on the leads of a star-delta motor).
pub(crate) fn overload_behind(project: &Project) -> BTreeMap<WireId, (Option<f64>, f64)> {
    let cx = Context::new(project);
    let netlist = project.netlist();
    let mut out: BTreeMap<WireId, (Option<f64>, f64)> = BTreeMap::new();
    let mut done: BTreeSet<DeviceId> = BTreeSet::new();
    for symbol in project.symbols().filter(|s| protects_against_overload(s)) {
        let SymbolRole::Device { device, .. } = symbol.role else {
            continue;
        };
        if !done.insert(device) {
            continue;
        }
        for c in device_conductors(&cx, &netlist, device) {
            let entry = out.entry(c.wire).or_insert((None, c.share));
            entry.0 = entry.0.or(c.relay_setting_a);
        }
    }
    out
}

fn device_conductors(
    cx: &Context<'_>,
    netlist: &Netlist,
    device: DeviceId,
) -> Vec<crate::circuit_walk::Conductor> {
    let symbols: Vec<&SymbolInstance> = cx
        .by_device
        .get(&device)
        .into_iter()
        .flatten()
        .copied()
        .collect();
    crate::circuit_walk::conductors(cx.project, netlist, cx.pieces(netlist), device, &symbols)
}

/// The installation method a wire states: `install_method`, or the
/// `installation_method` the wire panel and the standards check write.
pub(crate) fn installation_method_text(project: &Project, wire: &Wire) -> Option<String> {
    wire_text(project, wire, INSTALL_METHOD)
        .or_else(|| wire_text(project, wire, crate::standards::keys::INSTALLATION_METHOD))
}

/// A number on the wire, else on its cable.
pub(crate) fn wire_number(project: &Project, wire: &Wire, key: &str) -> Option<f64> {
    number(&wire.properties, key).or_else(|| {
        let (cable, _) = project.core_of_wire(wire.id)?;
        number(&project.cable(cable)?.properties, key)
    })
}

pub(crate) fn wire_text(project: &Project, wire: &Wire, key: &str) -> Option<String> {
    text(&wire.properties, key).map(str::to_owned).or_else(|| {
        let (cable, _) = project.core_of_wire(wire.id)?;
        text(&project.cable(cable)?.properties, key).map(str::to_owned)
    })
}

/// Two loaded conductors for single-phase and DC circuits, three for a
/// three-phase (400 V) one: a wire that feeds one line conductor only, with
/// its neutral, is single-phase even on a 400 V net. `None` when the net or
/// its potential is not known.
pub(crate) fn wire_loaded(
    project: &Project,
    netlist: &Netlist,
    feeds: &crate::feeding::Feeds<'_>,
    wire: &Wire,
) -> Option<Loaded> {
    let net = netlist.net_of_wire(wire)?;
    let potential = project.potential(netlist.net(net).potential()?)?;
    let voltage = potential.voltage?;
    match potential.kind {
        PotentialKind::Line if voltage >= 380.0 && feeds.lines(wire) != Some(1) => {
            Some(Loaded::Three)
        }
        PotentialKind::Line | PotentialKind::DcPositive | PotentialKind::Signal => {
            Some(Loaded::Two)
        }
        _ => None,
    }
}

/// The protective core's section in the cable that carries `wire`.
pub(crate) fn protective_section(project: &Project, wire: &Wire) -> Option<f64> {
    let (cable, _) = project.core_of_wire(wire.id)?;
    project
        .cable(cable)?
        .cores
        .iter()
        .find(|core| is_protective_core(&core.name))
        .and_then(|core| core.cross_section_mm2)
        .filter(|s| *s > 0.0)
}

fn is_protective_core(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_uppercase().as_str(),
        "PE" | "GNYE" | "GN/YE" | "GNGE" | "GN-YE" | "GNYL"
    )
}

/// A protective core thinner than the rule for the thickest phase core of
/// its cable.
fn protective_conductors(cx: &Context<'_>, out: &mut Vec<Problem>) {
    for cable in cx.project.cables() {
        let pe = cable
            .cores
            .iter()
            .filter(|c| !c.shield && is_protective_core(&c.name))
            .filter_map(|c| c.cross_section_mm2)
            .filter(|s| *s > 0.0)
            .min_by(f64::total_cmp);
        let phase = cable
            .cores
            .iter()
            .filter(|c| !c.shield && !is_protective_core(&c.name))
            .filter_map(|c| c.cross_section_mm2)
            .max_by(f64::total_cmp);
        let (Some(pe), Some(phase)) = (pe, phase) else {
            continue;
        };
        if let Some(mut finding) = check_pe_section(phase, pe) {
            finding.message = format!("{}: {}", cable.tag, finding.message);
            out.push(problem(
                ProblemKind::ProtectiveConductor,
                finding,
                vec![AnyId::Cable(cable.id)],
            ));
        }
        // Continuity of this cable's own protective core. A path across
        // several cables is not followed; each cable is judged alone.
        let Some(length) = cable.length_m.filter(|l| *l > 0.0) else {
            continue;
        };
        // The standards give section and loop rules, not one ohm figure,
        // so without a limit from the project there is nothing to judge.
        let Some(limit) =
            number(&cx.project.info().properties, PE_RESISTANCE_OHM).filter(|l| *l > 0.0)
        else {
            continue;
        };
        let resistance = path_resistance(&[(pe, length)], 20.0);
        if let Some(mut finding) = resistance.and_then(|r| check_continuity(r, limit)) {
            finding.message = format!(
                "{}: {} (planning value, verify)",
                cable.tag, finding.message
            );
            out.push(problem(
                ProblemKind::ProtectiveConductor,
                finding,
                vec![AnyId::Cable(cable.id)],
            ));
        }
    }
}

/// What a protective or switching symbol is in a motor starter.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Relay,
    Contactor,
    Fuse,
    Breaker,
}

fn role_of(symbol: &SymbolInstance) -> Option<Role> {
    let key = symbol.symbol.0.as_str();
    let name = key.rsplit('/').next().unwrap_or_default();
    if key.contains("/protection/") {
        if name.starts_with("overload_relay") || name.starts_with("motor_protection_breaker") {
            Some(Role::Relay)
        } else if name.starts_with("fuse") {
            Some(Role::Fuse)
        } else if name.starts_with("mcb")
            || name.starts_with("rcbo")
            || name.starts_with("motor_circuit_protector")
        {
            Some(Role::Breaker)
        } else {
            None
        }
    } else if key.contains("/contactors/") && name.starts_with("main") {
        Some(Role::Contactor)
    } else {
        None
    }
}

fn is_motor(symbol: &SymbolInstance) -> bool {
    symbol.symbol.0.contains("/motors/")
}

/// The magnetic (instantaneous) trip of a motor protection breaker (a 3RV-type motor starter
/// protector), as a multiple of its setting: about 13 in the Siemens 3RV2 documentation. It is
/// an ESTIMATE here: the value has not been read from a data sheet for this project, so the
/// calculation marks it assumed. State `trip_factor` on the device (or its part) to replace it.
pub const MOTOR_PROTECTOR_MAGNETIC_FACTOR: f64 = 13.0;

/// How a device trips for the disconnection and short-circuit rows: its stated curve letter, its
/// stated `trip_factor`, or, for a motor protection breaker, the fixed magnetic multiple (these
/// are not B/C/D breakers). The flag is true when that last, estimated value was used.
pub(crate) fn device_trip(project: &Project, device: DeviceId) -> (Option<Trip>, bool) {
    let stated = device_text(project, device, TRIP_CURVE)
        .and_then(|t| Trip::parse(&t))
        .or_else(|| {
            device_number(project, device, TRIP_FACTOR)
                .filter(|f| *f > 0.0)
                .map(Trip::Factor)
        });
    if stated.is_some() {
        return (stated, false);
    }
    let protector = project.symbols().any(|s| {
        matches!(s.role, SymbolRole::Device { device: d, .. } if d == device)
            && is_motor_protection_breaker(s)
    });
    if protector {
        (Some(Trip::Factor(MOTOR_PROTECTOR_MAGNETIC_FACTOR)), true)
    } else {
        (None, false)
    }
}

/// Says in a finding that the trip multiple was the estimated one of a motor protection breaker
/// (`MOTOR_PROTECTOR_MAGNETIC_FACTOR`), not a stated curve or `trip_factor`. The multiple applies to
/// the device's `rated_current_a`, which for a motor protector must be the top of its setting range
/// as the maker states it.
pub(crate) fn assumed_trip_note(message: String, assumed: bool) -> String {
    if assumed {
        format!(
            "{message} (assumed: motor protector magnetic trip taken as {MOTOR_PROTECTOR_MAGNETIC_FACTOR}x its rated current, the top of its setting range; state trip_factor to replace it)"
        )
    } else {
        message
    }
}

pub(crate) fn is_frequency_converter(symbol: &SymbolInstance) -> bool {
    symbol.symbol.0.contains("/drives/frequency_converter")
}

fn is_motor_protection_breaker(symbol: &SymbolInstance) -> bool {
    symbol
        .symbol
        .0
        .rsplit('/')
        .next()
        .is_some_and(|n| n.starts_with("motor_protection_breaker"))
}

/// What feeds one motor: the protective and switching devices found upstream
/// of it, at most four hops (relay, contactor, fuse or breaker).
struct Upstream<'a> {
    motor: DeviceId,
    found: BTreeMap<Role, &'a SymbolInstance>,
    /// Behind an autotransformer every contactor carries the motor's current (line, transformer
    /// and run contactor), not only the first one met. Empty for every other starter.
    contactors: Vec<DeviceId>,
    /// Those of them that switch the autotransformer and are open while the motor runs.
    on_transformer: BTreeSet<DeviceId>,
}

fn upstream_of_motors<'a>(
    project: &'a Project,
    netlist: &Netlist,
    with_drives: bool,
) -> Vec<Upstream<'a>> {
    // Net -> symbols with an even-numbered point on it.
    let mut feeders: HashMap<NetId, Vec<&SymbolInstance>> = HashMap::new();
    for symbol in project.symbols() {
        if role_of(symbol).is_none() {
            continue;
        }
        for (index, pin) in symbol.pins.iter().enumerate() {
            let Ok(index) = u16::try_from(index) else {
                break;
            };
            if pin.name.parse::<u32>().is_ok_and(|n| n % 2 == 0)
                && let Some(net) = netlist.net_of(Endpoint::pin(symbol.id, index))
            {
                feeders.entry(net).or_default().push(symbol);
            }
        }
    }
    let nets_of = |symbol: &SymbolInstance, odd: Option<bool>| -> Vec<NetId> {
        let mut nets: Vec<NetId> = symbol
            .pins
            .iter()
            .enumerate()
            .filter(|(_, pin)| {
                odd.is_none_or(|want_odd| {
                    pin.name
                        .parse::<u32>()
                        .is_ok_and(|n| (n % 2 == 1) == want_odd)
                })
            })
            .filter_map(|(i, _)| netlist.net_of(Endpoint::pin(symbol.id, u16::try_from(i).ok()?)))
            .collect();
        nets.sort();
        nets.dedup();
        nets
    };

    // Tap-side net -> line-side nets, so the walk goes on through an autotransformer starter.
    // A starter also has a contactor that joins the motor to the line directly; a transformer
    // that only matches a voltage has none, and the motor's current stops at it.
    let contactors_onto = |net: NetId| {
        feeders
            .get(&net)
            .into_iter()
            .flatten()
            .filter(|s| role_of(s) == Some(Role::Contactor))
    };
    let mut through: HashMap<NetId, Vec<NetId>> = HashMap::new();
    // Nets on the line side of a starter's transformer: a contactor onto one of them switches
    // the transformer and is open while the motor runs.
    let mut transformer_inputs: BTreeSet<NetId> = BTreeSet::new();
    for symbol in project
        .symbols()
        .filter(|s| s.symbol.0.contains("/transformers/autotransformer"))
    {
        let side = |mark: char| -> Vec<NetId> {
            symbol
                .pins
                .iter()
                .enumerate()
                .filter(|(_, pin)| pin.name.starts_with(mark))
                .filter_map(|(i, _)| {
                    netlist.net_of(Endpoint::pin(symbol.id, u16::try_from(i).ok()?))
                })
                .collect()
        };
        let line = side('1');
        // The line side and what stands before the contactor that feeds it.
        let mut supply: BTreeSet<NetId> = line.iter().copied().collect();
        supply.extend(
            line.iter()
                .flat_map(|&n| contactors_onto(n))
                .flat_map(|c| nets_of(c, Some(true))),
        );
        let taps = side('2');
        let bypassed = taps.iter().flat_map(|&n| contactors_onto(n)).any(|c| {
            nets_of(c, Some(true))
                .iter()
                .any(|net| supply.contains(net))
        });
        if !bypassed {
            continue;
        }
        transformer_inputs.extend(line.iter().copied());
        for tap in taps {
            through.entry(tap).or_default().extend(line.iter().copied());
        }
    }

    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    let mut out = Vec::new();
    for motor in project
        .symbols()
        .filter(|s| is_motor(s) || (with_drives && is_frequency_converter(s)))
    {
        let SymbolRole::Device { device, .. } = motor.role else {
            continue;
        };
        if !seen.insert(device) {
            continue;
        }

        // Walk upstream, at most four hops: relay, contactor, fuse.
        let mut found: BTreeMap<Role, &SymbolInstance> = BTreeMap::new();
        let mut frontier = nets_of(motor, None);
        let mut visited: BTreeSet<SymbolId> = BTreeSet::new();
        let mut contactors: Vec<DeviceId> = Vec::new();
        let mut transformed = false;
        for _ in 0..4 {
            let mut next = Vec::new();
            let line_side: Vec<NetId> = frontier
                .iter()
                .filter_map(|net| through.get(net))
                .flatten()
                .copied()
                .collect();
            transformed |= !line_side.is_empty();
            frontier.extend(line_side);
            for net in &frontier {
                for symbol in feeders.get(net).into_iter().flatten() {
                    if !visited.insert(symbol.id) {
                        continue;
                    }
                    if let Some(role) = role_of(symbol) {
                        found.entry(role).or_insert(symbol);
                        if let (Role::Contactor, &SymbolRole::Device { device, .. }) =
                            (role, &symbol.role)
                            && !contactors.contains(&device)
                        {
                            contactors.push(device);
                        }
                        // A motor protection breaker is relay and fuse in one.
                        next.extend(nets_of(symbol, Some(true)));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            frontier = next;
        }
        if !transformed {
            contactors.clear();
        }
        let on_transformer = contactors
            .iter()
            .copied()
            .filter(|d| {
                project
                    .symbols_of_device(*d)
                    .iter()
                    .flat_map(|s| nets_of(s, Some(false)))
                    .any(|n| transformer_inputs.contains(&n))
            })
            .collect();
        out.push(Upstream {
            motor: device,
            found,
            contactors,
            on_transformer,
        });
    }
    out
}

/// The current in amperes each device in a motor's feeder has to carry: the
/// motor's rated current, else its full-load current from its power. A device
/// feeding several motors gets the largest of them.
pub fn motor_loads(project: &Project) -> BTreeMap<DeviceId, f64> {
    let netlist = project.netlist();
    let mut loads: BTreeMap<DeviceId, f64> = BTreeMap::new();
    for feeder in upstream_of_motors(project, &netlist, false) {
        let current = motor_current(project, feeder.motor).map(|(a, _)| a);
        let Some(current) = current else {
            continue;
        };
        let first = feeder.found.values().filter_map(|s| match s.role {
            SymbolRole::Device { device, .. } => Some(device),
            _ => None,
        });
        for device in first.chain(feeder.contactors.iter().copied()) {
            let load = loads.entry(device).or_insert(current);
            *load = load.max(current);
        }
    }
    loads
}

/// A current the motor states, typed on the device or given by its part; `None` where only its
/// power says what it draws.
fn stated_current(project: &Project, motor: DeviceId) -> Option<f64> {
    motor_current(project, motor)
        .filter(|(_, source)| source.is_current())
        .map(|(a, _)| a)
}

/// Where the current of [`motor_current`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentSource {
    /// The Full-load current or Rated current typed on the device.
    Typed,
    /// Worked out from the power typed on the device.
    TypedPower,
    /// The current the part (or a planning estimate) states.
    Part,
    /// Worked out from the power the part states.
    PartPower,
}

impl CurrentSource {
    /// Whether it is a stated current rather than one worked out from a power.
    pub fn is_current(self) -> bool {
        matches!(self, CurrentSource::Typed | CurrentSource::Part)
    }
}

/// The current a motor (or another load) draws, A: the one place that says it. A current typed on
/// the device goes first, then the power typed on it (the part's current where the part states
/// that same power), then what its part states.
pub fn motor_current(project: &Project, device: DeviceId) -> Option<(f64, CurrentSource)> {
    motor_current_on(project, device, supply_voltage(project), true)
}

/// The current a part of `data` states for a motor of `kw`, when it states that power too, at
/// `volts`: a part that states a voltage must state this one; one that states none is not taken
/// for a three-phase network of its own.
fn part_current_at_power(
    project: &Project,
    data: &novo_core::Device,
    kw: f64,
    volts: f64,
    own_network: bool,
) -> Option<f64> {
    data.parts
        .iter()
        .filter_map(|p| project.part(*p))
        .find_map(|p| {
            let stated = |k: &str| number(&p.properties, k);
            let power = stated("rated_power_kw").or_else(|| novo_util::power::stated_kw(stated))?;
            let amps = stated("rated_current_a").or_else(|| stated("flc_a"))?;
            let at_volts = stated("rated_voltage_v")
                .or_else(|| stated("voltage_v"))
                .map_or(!own_network, |v| (v - volts).abs() <= volts * 0.01);
            (at_volts && (power - kw).abs() < 1e-6 && amps > 0.0).then_some(amps)
        })
}

/// [`motor_current`] for a motor on a network of its own: `volts` between lines (or the two
/// wires of a one-phase supply) is what a power is turned into amperes with.
pub(crate) fn motor_current_on(
    project: &Project,
    device: DeviceId,
    volts: f64,
    three_phase: bool,
) -> Option<(f64, CurrentSource)> {
    let data = project.device(device)?;
    let positive = |a: &f64| a.is_finite() && *a > 0.0;
    let typed = |k: &str| {
        (!is_estimate(&data.properties, k))
            .then(|| number(&data.properties, k))
            .flatten()
            .filter(positive)
    };
    if let Some(a) = typed("flc_a").or_else(|| typed(RATED_CURRENT_A)) {
        return Some((a, CurrentSource::Typed));
    }
    let amps = |kw: f64| {
        let three = novo_parts::rating::motor_current(kw, volts);
        if three_phase {
            three
        } else {
            three * 3.0_f64.sqrt()
        }
    };
    let own_power = (!is_estimate(&data.properties, "power_kw"))
        .then(|| novo_util::power::stated_kw(|k| number(&data.properties, k)))
        .flatten()
        .or_else(|| typed("rated_power_kw"));
    if let Some(kw) = own_power {
        // A part that states the same power states that motor's plate current, which is a
        // better figure than one worked out from the power.
        let own_network = three_phase && volts != supply_voltage(project);
        let plate = part_current_at_power(project, data, kw, volts, own_network);
        return Some(match plate {
            Some(a) => (a, CurrentSource::Part),
            None => (amps(kw), CurrentSource::TypedPower),
        });
    }
    if let Some(a) = rating_a(project, device)
        .or_else(|| device_number(project, device, "flc_a"))
        .filter(positive)
    {
        return Some((a, CurrentSource::Part));
    }
    device_number(project, device, "power_kw")
        .or_else(|| device_number(project, device, "rated_power_kw"))
        .filter(positive)
        .map(|kw| (amps(kw), CurrentSource::PartPower))
}

/// Checks each motor with a rated current against the relay, contactor and
/// short-circuit device found upstream of it. Upstream means: a device
/// with an even-numbered connection point on the net the motor (or the
/// next device up) hangs on, followed through its odd-numbered points.
fn motor_starters(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    let project = cx.project;
    for Upstream {
        motor: device,
        found,
        contactors,
        on_transformer,
    } in upstream_of_motors(project, netlist, true)
    {
        let drive = project
            .symbols_of_device(device)
            .iter()
            .any(|s| is_frequency_converter(s));
        // A stated current is judged against everything upstream. Without one, the motor's current
        // is estimated from its power, and a drive stands in with its rated current for the
        // current it draws; those estimates are only held against the protector's setting range,
        // as a warning that says so.
        let stated = stated_current(project, device);
        let from_power = || {
            motor_current(project, device)
                .filter(|(_, source)| !source.is_current())
                .map(|(a, _)| a)
                .or_else(|| {
                    // A drive states its own current; its power stands for what it draws.
                    let kw = device_number(project, device, "power_kw")
                        .or_else(|| device_number(project, device, "rated_power_kw"))
                        .filter(|p| *p > 0.0)?;
                    Some(novo_parts::rating::motor_current(
                        kw,
                        supply_voltage(project),
                    ))
                })
        };
        let (current, estimate) = match stated {
            // A drive draws about what a motor of its power draws; its own rated current is the
            // output side, so the power is the better figure when the part states one.
            Some(a) if drive => match from_power() {
                Some(p) => (
                    p,
                    Some("the drive is taken to draw what a motor of its power draws"),
                ),
                None => (
                    a,
                    Some("the drive's rated current stands for the current it draws"),
                ),
            },
            Some(a) => (a, None),
            None => {
                let Some(a) = from_power() else {
                    continue;
                };
                (
                    a,
                    Some(if drive {
                        "the drive is taken to draw what a motor of its power draws"
                    } else {
                        "the motor's current is estimated from its power"
                    }),
                )
            }
        };

        let device_of = |symbol: &SymbolInstance| match symbol.role {
            SymbolRole::Device { device, .. } => Some(device),
            _ => None,
        };
        let relay = found.get(&Role::Relay).copied();
        let contactor = found.get(&Role::Contactor).copied();
        let relay_device = relay.and_then(device_of);
        let contactor_device = contactor.and_then(device_of);
        let overload_range = relay_device.and_then(|d| {
            Some((
                device_number(project, d, SETTING_MIN_A)?,
                device_number(project, d, SETTING_MAX_A)?,
            ))
        });
        let short_circuit = if let Some(symbol) = relay.filter(|s| is_motor_protection_breaker(s)) {
            device_of(symbol).and_then(|d| {
                Some(ShortCircuitDevice::Breaker {
                    rated_a: device_number(project, d, "rated_current_a")?,
                    instantaneous_a: device_number(project, d, INSTANTANEOUS_TRIP_A).unwrap_or(0.0),
                })
            })
        } else if let Some(d) = found.get(&Role::Fuse).copied().and_then(device_of) {
            device_number(project, d, "rated_current_a")
                .map(|rated_a| ShortCircuitDevice::Fuse { rated_a })
        } else {
            found
                .get(&Role::Breaker)
                .copied()
                .and_then(device_of)
                .and_then(|d| {
                    Some(ShortCircuitDevice::Breaker {
                        rated_a: device_number(project, d, "rated_current_a")?,
                        instantaneous_a: device_number(project, d, INSTANTANEOUS_TRIP_A)
                            .unwrap_or(0.0),
                    })
                })
        };
        let starter = if estimate.is_some() {
            Starter {
                motor_current: current,
                overload_range,
                contactor_ac3_a: None,
                short_circuit: None,
                max_short_circuit_a: None,
            }
        } else {
            Starter {
                motor_current: current,
                overload_range,
                contactor_ac3_a: contactor_device
                    .and_then(|d| device_number(project, d, AC3_CURRENT_A)),
                short_circuit,
                max_short_circuit_a: [contactor_device, relay_device]
                    .into_iter()
                    .flatten()
                    .find_map(|d| device_number(project, d, MAX_SCPD_A)),
            }
        };
        let tag = project
            .device(device)
            .map(|d| d.tag.to_string())
            .unwrap_or_default();
        let mut chain: Vec<DeviceId> = vec![device];
        chain.extend(found.values().filter_map(|s| device_of(s)));
        chain.dedup();
        let mut findings = check_starter(&starter);
        if let Some(why) = estimate {
            // An estimate never raises an error: a warning that says what it rests on.
            for f in &mut findings {
                f.severity = Severity::Warning;
                f.message = format!("{} (estimate: {why})", f.message);
            }
        }
        // A protector rated above the top of its own setting range cannot be set to that rating:
        // said even where the rating is only an estimate, and worded as one.
        if let Some(d) = relay_device
            && let (Some(rated), Some(top)) = (
                device_number(project, d, "rated_current_a"),
                device_number(project, d, SETTING_MAX_A),
            )
            && rated > top + 1e-9
        {
            let estimated =
                device_text(project, d, "rated_current_a_basis").as_deref() == Some("estimated");
            findings.push(Finding::warning(
                Rule::MotorStarter,
                format!(
                    "the protector is rated {} A but its setting range ends at {} A{}",
                    crate::calc::num(rated),
                    crate::calc::num(top),
                    if estimated {
                        " (the rating is an estimate: choose a part whose range covers the load)"
                    } else {
                        ""
                    }
                ),
            ));
        }
        // An autotransformer starter has further contactors in the motor's current path. From a
        // stated rating they are held to it; from the power alone they are held to the very
        // figure their parts are sized with, so an assigned part is never then complained about.
        let judged = if estimate.is_some() {
            None
        } else {
            contactor_device
        };
        let (held_to, from_power_only) = match stated_current(project, device) {
            Some(a) if !drive => (a, false),
            _ => (
                motor_current(project, device).map_or(current, |(a, _)| a),
                true,
            ),
        };
        for d in contactors.iter().filter(|d| Some(**d) != judged) {
            if let Some(ac3) = device_number(project, *d, AC3_CURRENT_A)
                && ac3 + 1e-9 < held_to
            {
                let name = project
                    .device(*d)
                    .map(|x| x.tag.to_string())
                    .unwrap_or_default();
                let starting_only = on_transformer.contains(d);
                let message = format!(
                    "contactor {name} of the autotransformer starter is rated {} A AC-3, below the motor's {} A{}{}",
                    crate::calc::num(ac3),
                    crate::calc::num(held_to),
                    if from_power_only {
                        " (estimated from its power)"
                    } else {
                        ""
                    },
                    if starting_only {
                        "; it switches the transformer only while starting, no figure for that duty is worked out, so it is held to the motor's current to be on the safe side"
                    } else {
                        ""
                    }
                );
                findings.push(if from_power_only || starting_only {
                    Finding::warning(Rule::MotorStarter, message)
                } else {
                    Finding::error(Rule::MotorStarter, message)
                });
                if !chain.contains(d) {
                    chain.push(*d);
                }
            }
        }
        for mut finding in findings {
            finding.message = format!("{tag}: {}", finding.message);
            let at: Vec<AnyId> = chain.iter().flat_map(|d| marks(cx, *d)).collect();
            out.push(problem(ProblemKind::MotorStarter, finding, at));
        }
    }
}

/// A motor whose starting method drags the busbar down too far, or leaves too little torque.
/// Uses the weakest supply the project states; see [`crate::motor_start`] for the inputs.
fn motor_start_dip(cx: &Context<'_>, netlist: &Netlist, out: &mut Vec<Problem>) {
    use crate::calc::start::Fault;
    let project = cx.project;
    let mut study: Option<crate::protection::model::Study> = None;
    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    let driven = crate::calc_drive::drive_fed_motors(cx, netlist);
    for motor in project.symbols().filter(|s| is_motor(s)) {
        let SymbolRole::Device { device, .. } = motor.role else {
            continue;
        };
        if !seen.insert(device) {
            continue;
        }
        let drive = driven.get(&device);
        if let Some(drive) = drive
            && let Some(text) = device_text(project, device, crate::motor_start::START_METHOD)
            && let Some(method) = crate::calc::start::Method::parse(&text)
            && !matches!(method, crate::calc::start::Method::Drive { .. })
        {
            let tag = project
                .device(device)
                .map(|d| d.tag.to_string())
                .unwrap_or_default();
            out.push(Problem::new(
                ProblemKind::MotorStart,
                marks(cx, device),
                format!(
                    "Motor {tag} is set to start {} but is fed by the drive {drive}, which starts it: set {} to drive",
                    method.label().to_lowercase(),
                    crate::motor_start::START_METHOD,
                ),
            ));
        }
        // The cable tree is read once, and only when a supply is stated.
        if study.is_none() && supply_source(project).is_some() {
            study = Some(crate::protection::model::Study::read(project, netlist));
        }
        let Some(entry) =
            crate::motor_start::motor_start(cx, study.as_ref(), device, drive.map(String::as_str))
        else {
            continue;
        };
        let o = &entry.chosen;
        let weak: Vec<&crate::motor_start::BranchDip> =
            entry.branches.iter().filter(|b| !b.ok).collect();
        if o.ok() && weak.is_empty() {
            continue;
        }
        let mut why = Vec::new();
        for f in &o.faults {
            why.push(match f {
                // Said below, with the branch's name.
                Fault::Branch => continue,
                Fault::Dip => format!(
                    "the busbar voltage steps down {:.1} % (limit {:.0} %)",
                    o.dip_pct, entry.limits.max_dip_pct
                ),
                Fault::BusLow => format!(
                    "the busbar falls to {:.0} % of nominal (contactors need {:.0} %)",
                    o.bus_pct, entry.limits.min_bus_pct
                ),
                Fault::Torque => format!(
                    "the start torque is {:.0} % of rated, {:.2} times the load (needs {:.1})",
                    o.torque_pct,
                    o.torque_margin.unwrap_or(0.0),
                    entry.limits.torque_margin
                ),
                Fault::Stall => match o.run.as_ref().and_then(|r| r.stall_pct) {
                    Some(at) => format!("the motor stalls at {at:.0} % of speed"),
                    None => "the star step runs out of torque before the changeover".to_owned(),
                },
                Fault::Heat => format!(
                    "the start heats the rotor to {:.0} % of the allowed share of the locked-rotor withstand time",
                    o.run.as_ref().and_then(|r| r.heat_ratio).unwrap_or(0.0) * 100.0
                ),
                Fault::Starts => match o.heating.as_ref() {
                    Some(h) if h.peak_c > h.limit_c => format!(
                        "{:.0} starts per hour heat the winding to {:.0} \u{b0}C (class {} allows {:.0} \u{b0}C; about {} starts per hour fit)",
                        h.starts_per_hour,
                        h.peak_c,
                        h.class.label(),
                        h.limit_c,
                        h.permissible.map_or_else(|| "no".to_owned(), |n| format!("{n:.0}"))
                    ),
                    Some(h) => format!(
                        "{:.0} starts per hour are more than the {:.0} the plate allows",
                        h.starts_per_hour,
                        h.plate_max.unwrap_or(0.0)
                    ),
                    None => continue,
                },
                Fault::Spike => format!(
                    "the star-delta {} reaches {:.1}x rated and steps the busbar down {:.1} % (limit {:.0} %)",
                    if o.spike.as_ref().is_some_and(|s| s.closed) {
                        "closed-transition changeover"
                    } else {
                        "changeover spike"
                    },
                    o.spike.as_ref().map_or(0.0, |s| s.line_x_in),
                    o.spike.as_ref().map_or(0.0, |s| s.dip_pct),
                    entry.limits.max_dip_pct
                ),
            });
        }
        if let Some(b) = weak.first() {
            why.push(format!(
                "the branch at {} falls to {:.0} % ({}; contactors need {:.0} %)",
                b.tag,
                b.pct,
                if weak.len() > 1 {
                    format!("{} branches below the level", weak.len())
                } else {
                    "the only one".to_owned()
                },
                entry.limits.min_bus_pct
            ));
        }
        let hint = match entry.recommended {
            Some(m) if m != o.method => format!("; {} passes", m.label().to_lowercase()),
            Some(_) => String::new(),
            None if drive.is_some() => String::new(),
            None => "; no starting method passes".to_owned(),
        };
        out.push(Problem::new(
            ProblemKind::MotorStart,
            marks(cx, device),
            format!(
                "Motor {} started {} draws {:.1}x its rated current: {} (estimate{}){hint}",
                entry.tag,
                o.method.label().to_lowercase(),
                o.line_x_in,
                why.join(", "),
                if entry.notes.iter().any(|n| n.contains("typical values")) {
                    ", locked-rotor data typical"
                } else {
                    ""
                }
            ),
        ));
    }
}

#[cfg(test)]
mod motor_protector_tests {
    use super::*;
    use novo_core::{DeviceTag, Document, Pin, Placement, Point};

    fn with_symbol(key: &str) -> (Document, DeviceId) {
        let mut doc = Document::default();
        let (device, _) = doc
            .transact("Draw", |tx| {
                let page = tx.add_page("1")?;
                let device = tx.add_device(DeviceTag::product("Q1"), "")?;
                tx.place_symbol(
                    page,
                    key,
                    Placement::at(Point::new(0.0, 0.0)),
                    vec![Pin::new("1", 0.0, 0.0), Pin::new("2", 0.0, 8.0)],
                    SymbolRole::Device { device, main: true },
                )?;
                Ok(device)
            })
            .unwrap();
        (doc, device)
    }

    #[test]
    fn a_motor_protector_trips_at_a_fixed_multiple_and_says_it_is_assumed() {
        // Walk W-CALC: a 3RV was asked for a B/C/D curve it does not have.
        let (doc, q1) = with_symbol("iec/protection/motor_protection_breaker");
        let (trip, assumed) = device_trip(doc.project(), q1);
        assert_eq!(trip, Some(Trip::Factor(MOTOR_PROTECTOR_MAGNETIC_FACTOR)));
        assert!(assumed);
        let mut doc = doc;
        doc.transact("Data sheet", |tx| {
            tx.set_property(q1, "trip_factor", Some(12.0.into()))
        })
        .unwrap();
        let (trip, assumed) = device_trip(doc.project(), q1);
        assert_eq!(trip, Some(Trip::Factor(12.0)));
        assert!(!assumed, "a stated factor replaces the estimate");
    }

    #[test]
    fn the_assumed_flag_reaches_the_finding_text() {
        let said = assumed_trip_note("Q1: too slow".to_owned(), true);
        assert!(said.contains("assumed") && said.contains("13"), "{said}");
        assert!(said.contains("top of its setting range"), "{said}");
        assert_eq!(
            assumed_trip_note("Q1: too slow".to_owned(), false),
            "Q1: too slow"
        );
    }

    #[test]
    fn an_ordinary_breaker_still_needs_its_curve() {
        let (doc, q1) = with_symbol("iec/protection/circuit_breaker");
        assert_eq!(device_trip(doc.project(), q1), (None, false));
    }
}
