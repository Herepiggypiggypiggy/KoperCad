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
//! | Motor | `load_inertia_kgm2`, `load_type` (`constant`, `fan`), `rated_speed_rpm`, `breakdown_torque_ratio`, `locked_withstand_s` | start time and rotor heat; judged only when the load inertia or the load torque is stated |
//! | Motor | `changeover_speed_pct`, `changeover_ms` | star-delta changeover speed (85 %) and time off the supply (80 ms) |
//! | Motor | `changeover_type`, `transition_resistor_pu` | star-delta `open` (default) or `closed` transition, and the transition resistors over the locked-rotor impedance (0.5) |
//! | Motor | `starts_per_hour` | repeated starts: the winding temperature of that rate is judged (S4 duty); without it the permissible rate is shown only |
//! | Motor | `cyclic_duration_pct`, `running_load_pct`, `thermal_class`, `ambient_c` | the duty between starts (50 %, 100 %, F, 40 degrees) |
//! | Motor | `max_starts_per_hour` | the plate or datasheet value, a limit of its own |
//! | Motor | `efficiency_pct`, `thermal_tau_min` | rated losses and running thermal time constant (typical for the size otherwise) |

use novo_core::{DeviceId, Endpoint, Project, WireId};

use crate::Context;
use crate::calc::Insulation;
use crate::calc::network::{Branch, SourceModel};
use crate::calc::short_circuit::{C_MAX, C_MIN, Impedance};
use crate::calc::start::{self, Limits, Method, MotorData, Outcome, Supply};
use crate::calc::start_heat::{self, Duty, Thermal, ThermalClass};
use crate::calc::start_time::{self, Dynamics, LoadKind};
use crate::calc::starter::{MotorSpec, motor_current};
use crate::calc_checks::{
    device_number, device_text, number, supply_source, supply_voltage, wire_insulation,
    wire_length, wire_section,
};
use crate::protection::model::Study;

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
pub const LOAD_INERTIA: &str = "load_inertia_kgm2";
pub const LOAD_TYPE: &str = "load_type";
pub const RATED_SPEED_RPM: &str = "rated_speed_rpm";
pub const BREAKDOWN_TORQUE_RATIO: &str = "breakdown_torque_ratio";
pub const LOCKED_WITHSTAND_S: &str = "locked_withstand_s";
pub const CHANGEOVER_SPEED_PCT: &str = "changeover_speed_pct";
pub const CHANGEOVER_MS: &str = "changeover_ms";
pub const CHANGEOVER_TYPE: &str = "changeover_type";
pub const TRANSITION_RESISTOR_PU: &str = "transition_resistor_pu";
pub const STARTS_PER_HOUR: &str = "starts_per_hour";
pub const CYCLIC_DURATION_PCT: &str = "cyclic_duration_pct";
pub const RUNNING_LOAD_PCT: &str = "running_load_pct";
pub const THERMAL_CLASS: &str = "thermal_class";
pub const MAX_STARTS_PER_HOUR: &str = "max_starts_per_hour";
pub const EFFICIENCY_PCT: &str = "efficiency_pct";
pub const THERMAL_TAU_MIN: &str = "thermal_tau_min";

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
    /// A drive starts this motor: the other methods are only compared.
    pub drive_fed: bool,
    pub limits: Limits,
    /// What was estimated or left out, one line each.
    pub notes: Vec<String>,
    /// The voltage at every other protective device of the study while this motor starts,
    /// lowest first: the start current drops across the cable the branch shares with the motor.
    pub branches: Vec<BranchDip>,
}

/// One branch's voltage while a motor elsewhere starts.
#[derive(Debug, Clone, PartialEq)]
pub struct BranchDip {
    pub tag: String,
    /// Percent of nominal at the protective device.
    pub pct: f64,
    /// Step against its voltage before the start, percent.
    pub dip_pct: f64,
    /// Whether it stays above the contactor level.
    pub ok: bool,
}

/// The hot impedance of the cable between two neighbouring devices of the study, zero when the
/// project gives no wire data there.
fn edge_z(study: &Study, up: usize, down: usize) -> (Impedance, bool) {
    let d = &study.devices[up];
    d.downstream
        .iter()
        .position(|&n| n == down)
        .and_then(|k| d.feeds.get(k))
        .and_then(|s| s.hot)
        .map_or((Impedance::default(), false), |z| (z, true))
}

/// The devices from a root of the study down to each device, with the cable impedance after
/// each. Of several paths to one device the one with the most impedance counts (the safe side).
fn paths(study: &Study) -> Vec<(usize, Vec<(usize, Impedance)>)> {
    let mut best: std::collections::BTreeMap<usize, Vec<(usize, Impedance)>> = Default::default();
    for chain in study.chains() {
        let mut acc: Vec<(usize, Impedance)> = Vec::new();
        let mut z = Impedance::default();
        for (pos, &i) in chain.iter().enumerate() {
            if pos > 0 {
                z = z + edge_z(study, chain[pos - 1], i).0;
            }
            acc.push((i, z));
            let better = best
                .get(&i)
                .is_none_or(|old| old.last().is_none_or(|l| l.1.magnitude() < z.magnitude()));
            if better {
                best.insert(i, acc.clone());
            }
        }
    }
    best.into_iter().collect()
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
pub(crate) fn motor_start(
    cx: &Context<'_>,
    study: Option<&Study>,
    device: DeviceId,
    drive: Option<&str>,
) -> Option<StartEntry> {
    let project: &Project = cx.project;
    let props = &project.info().properties;
    let source = supply_source(project)?;
    let un = supply_voltage(project);
    let mut notes = vec![
        "source impedance taken from the weakest supply stated, without the voltage factor c (about 5 % uncertain)"
            .to_owned(),
    ];

    let power = device_number(project, device, "power_kw").filter(|p| *p > 0.0);
    let plate = crate::calc_checks::rating_a(project, device)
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
    // The protective device the motor hangs behind and the cable down to it.
    let tag_of_motor = project
        .device(device)
        .map(|d| d.tag.to_string())
        .unwrap_or_default();
    let all_paths = study.map(paths).unwrap_or_default();
    let at = study.and_then(|st| {
        st.devices
            .iter()
            .position(|d| d.motors.iter().any(|m| m.tag == tag_of_motor))
    });
    let my_path = at.and_then(|a| all_paths.iter().find(|(i, _)| *i == a).map(|(_, p)| p));
    let mut feeder = feeder;
    if let (Some(st), Some(path)) = (study, my_path) {
        if let Some((_, z)) = path.last() {
            feeder = feeder + *z;
        }
        let gaps = path
            .windows(2)
            .filter(|w| !edge_z(st, w[0].0, w[1].0).1)
            .count();
        if gaps > 0 {
            notes.push(format!(
                "{gaps} cable run(s) between the protective devices ahead of the motor have no length or section: counted as zero"
            ));
        }
    }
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
    let stated = method_text.as_deref().and_then(Method::parse);
    let drive_method = Method::Drive {
        line_x_in: Method::DEFAULT_DRIVE_LINE,
    };
    let mut chosen = match drive.map_or(stated, |_| Some(drive_method)) {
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
    if let Some(drive) = drive {
        notes.push(format!(
            "fed by the drive {drive}, which starts it: the other methods are shown for comparison only"
        ));
    }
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
    // The mechanics of the start: judged only when the load is stated.
    let mut dynamics = Dynamics::typical(power_kw);
    let num = |key: &str| device_number(project, device, key).filter(|v| *v > 0.0);
    let inertia = num(LOAD_INERTIA);
    dynamics.judged = inertia.is_some() || data.load_torque_ratio.is_some();
    if let Some(rpm) = num(RATED_SPEED_RPM).filter(|r| *r < 3600.0) {
        dynamics.rated_rpm = rpm;
        // The nearest synchronous speed above the plate speed on 50 Hz.
        dynamics.sync_rpm = [3000.0, 1500.0, 1000.0, 750.0, 600.0]
            .into_iter()
            .filter(|s| *s > rpm)
            .fold(f64::MAX, f64::min);
    }
    let motor_j = Dynamics::typical_inertia(power_kw);
    dynamics.inertia_kgm2 = motor_j + inertia.unwrap_or(motor_j);
    if let Some(b) = data.load_torque_ratio {
        dynamics.breakaway = b;
    }
    if let Some(v) = num(BREAKDOWN_TORQUE_RATIO) {
        dynamics.breakdown_ratio = v;
    }
    if let Some(v) = num(LOCKED_WITHSTAND_S) {
        dynamics.withstand_s = v;
    }
    if let Some(v) = num(CHANGEOVER_SPEED_PCT).filter(|v| *v < 100.0) {
        dynamics.changeover_pct = v;
    }
    if let Some(v) = device_number(project, device, CHANGEOVER_MS).filter(|v| *v >= 0.0) {
        dynamics.open_ms = v;
    }
    let closed = match device_text(project, device, CHANGEOVER_TYPE)
        .map(|t| t.trim().to_lowercase())
        .as_deref()
    {
        None | Some("open" | "") => false,
        Some("closed" | "closed transition" | "closed-transition") => true,
        Some(other) => {
            notes.push(format!(
                "{CHANGEOVER_TYPE} \"{other}\" not recognised: open transition assumed (open, closed)"
            ));
            false
        }
    };
    if closed {
        dynamics.closed_resistor_pu =
            Some(num(TRANSITION_RESISTOR_PU).unwrap_or(start_time::DEFAULT_TRANSITION_PU));
    }
    if let Some(kind) = device_text(project, device, LOAD_TYPE)
        .as_deref()
        .and_then(LoadKind::parse)
    {
        dynamics.load = kind;
    }
    if !dynamics.judged {
        notes.push(format!(
            "start time shown for the motor with a load of its own inertia (estimate): state {LOAD_INERTIA} or {LOAD_TORQUE_RATIO} to have it judged"
        ));
    } else {
        if inertia.is_none() {
            notes.push(format!(
                "load inertia not stated ({LOAD_INERTIA}): taken equal to the motor's (estimate)"
            ));
        }
        if data.load_torque_ratio.is_none() {
            notes.push(format!(
                "load torque not stated ({LOAD_TORQUE_RATIO}): {:.0} % of rated taken as the load (estimate)",
                dynamics.breakaway * 100.0
            ));
        }
    }
    notes.push(
        "start time and rotor heat from a simple torque curve (estimate); rotor slip loss only, stator copper and cooling left out"
            .to_owned(),
    );
    if matches!(chosen, Method::StarDelta) {
        notes.push(if let Some(r) = dynamics.closed_resistor_pu {
            format!(
                "star-delta closed transition: transition resistors {r:.2} x the locked-rotor impedance (estimate); the speed lost while they are in circuit and direct-current offset are left out"
            )
        } else {
            "star-delta changeover spike: worst phase of an open transition, no direct-current offset (estimate)".to_owned()
        });
    }
    if matches!(chosen, Method::Drive { .. }) {
        notes.push("drive: start torque taken as 150 % of rated (estimate); line current as stated or 1.1x".to_owned());
    }
    let chosen_outcome = start::evaluate(&supply, &data, chosen, &limits)?;
    let compared = start::compare(&supply, &data, &limits);
    // Repeated starts: the duty between the starts and the thermal lump of the motor.
    if let Some(v) = num(EFFICIENCY_PCT).filter(|v| (30.0..100.0).contains(v)) {
        dynamics.efficiency = v / 100.0;
    }
    let thermal = Thermal::of(power_kw, dynamics.efficiency, num(THERMAL_TAU_MIN));
    let class_text = device_text(project, device, THERMAL_CLASS);
    let class = match class_text.as_deref().map(ThermalClass::parse) {
        Some(Some(c)) => c,
        Some(None) => {
            notes.push(format!(
                "{THERMAL_CLASS} \"{}\" not recognised: class F assumed (B, F, H)",
                class_text.unwrap_or_default()
            ));
            ThermalClass::F
        }
        None => ThermalClass::F,
    };
    let starts = num(STARTS_PER_HOUR);
    let duty = Duty {
        starts_per_hour: starts.unwrap_or(1.0),
        cyclic_duration: num(CYCLIC_DURATION_PCT).map_or(Duty::DEFAULT_CYCLIC_DURATION, |v| {
            (v / 100.0).clamp(0.0, 1.0)
        }),
        running_load: num(RUNNING_LOAD_PCT)
            .map_or(Duty::DEFAULT_RUNNING_LOAD, |v| (v / 100.0).clamp(0.0, 1.2)),
        ambient_c: device_number(project, device, crate::calc_checks::AMBIENT_C)
            .or_else(|| number(props, crate::calc_checks::AMBIENT_C))
            .filter(|t| (-40.0..120.0).contains(t))
            .unwrap_or(Duty::DEFAULT_AMBIENT_C),
        class,
    };
    let plate_max = num(MAX_STARTS_PER_HOUR);
    if starts.is_none() {
        notes.push(format!(
            "starts per hour not stated ({STARTS_PER_HOUR}): the permissible rate is shown, not judged"
        ));
    }
    notes.push(format!(
        "repeated starts: one thermal lump of the active parts, class {} ({:.0} \u{b0}C), {:.0} \u{b0}C ambient, runs {:.0} % of the cycle at {:.0} % load (estimate); the maker's starts per hour ({MAX_STARTS_PER_HOUR}) is the real limit",
        class.label(),
        class.limit_c(),
        duty.ambient_c,
        duty.cyclic_duration * 100.0,
        duty.running_load * 100.0
    ));
    // The run and the changeover spike of every method, with the faults they add.
    let with_run = |mut o: Outcome| -> Outcome {
        if let Some(run) = start_time::simulate(&supply, &data, &dynamics, o.method, &limits) {
            o.faults.extend(start_time::faults(&run, &dynamics));
            if let Some(th) = thermal {
                let energy = run.rotor_energy_j + th.stator_copper_w * run.winding_pu2_s;
                o.heating = start_heat::judge(&th, energy, run.time_s, &duty, plate_max);
                if starts.is_some() && o.heating.as_ref().is_some_and(|h| !h.ok()) {
                    o.faults.push(start::Fault::Starts);
                }
            }
            if matches!(o.method, Method::StarDelta)
                && let Some(spike) = match dynamics.closed_resistor_pu {
                    Some(r) => start_time::closed_transition(
                        &supply,
                        &data,
                        &dynamics,
                        &limits,
                        run.changeover_pct.unwrap_or(dynamics.changeover_pct),
                        r,
                    ),
                    None => start_time::changeover_spike(
                        &supply,
                        &data,
                        &limits,
                        run.changeover_pct.unwrap_or(dynamics.changeover_pct),
                        dynamics.open_ms,
                    ),
                }
            {
                o.faults.extend(spike.faults(&limits));
                o.spike = Some(spike);
            }
            o.run = Some(run);
        }
        o
    };
    let chosen_outcome = with_run(chosen_outcome);
    let compared: Vec<Outcome> = compared.into_iter().map(with_run).collect();
    let tag = tag_of_motor;
    let branches_of = |o: &Outcome| -> Vec<BranchDip> {
        let mut branches = Vec::new();
        if let (Some(st), Some(mine), Some(a)) = (study, my_path, at) {
            for (i, path) in &all_paths {
                // The protective device in front of the motor is the motor's own; every other
                // device, upstream, beside or behind it, is a branch that sees the start.
                if *i == a {
                    continue;
                }
                let shared = path
                    .iter()
                    .zip(mine.iter())
                    .take_while(|(p, m)| p.0 == m.0)
                    .last()
                    .map_or(Impedance::default(), |(p, _)| p.1);
                let b = o.voltage_behind(un, shared);
                branches.push(BranchDip {
                    tag: st.devices[*i].tag.clone(),
                    pct: b.pct,
                    dip_pct: b.dip_pct,
                    ok: b.pct >= limits.min_bus_pct,
                });
            }
            branches.sort_by(|x, y| x.pct.total_cmp(&y.pct));
        }
        branches
    };
    // A method that leaves a branch under the contactor level does not pass.
    let mut compared = compared;
    for o in &mut compared {
        if branches_of(o).iter().any(|b| !b.ok) {
            o.faults.push(start::Fault::Branch);
        }
    }
    let recommended = start::recommend(&compared);
    let mut chosen_outcome = chosen_outcome;
    let branches = branches_of(&chosen_outcome);
    if branches.iter().any(|b| !b.ok) {
        chosen_outcome.faults.push(start::Fault::Branch);
    }
    // Behind a drive there is nothing else to recommend.
    let recommended = match drive {
        Some(_) => chosen_outcome.ok().then_some(chosen),
        None => recommended,
    };
    Some(StartEntry {
        motor: device,
        tag,
        chosen: chosen_outcome,
        compared,
        recommended,
        drive_fed: drive.is_some(),
        limits,
        notes,
        branches,
    })
}
