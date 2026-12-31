//! Site-level safety: what stops what across machines.
//!
//! The model records safety functions that span machines (emergency stop chains, guard
//! locking, light curtains with muting, safe speed, STO and SS1 on drives), the zones they
//! cover, the cross-machine stop matrix and the safety controllers they run on, and checks
//! the structure. It does not compute performance levels: that stays in `novo-safety`, and
//! a target is only recorded here. These are planning checks and a calculation aid, not a
//! certification of the machine or the site.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::site::{AreaId, InstanceId, PortKind, PortRef, Quantity, Site};

macro_rules! safety_id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub u32);
    };
}
safety_id!(
    /// A safety zone.
    ZoneId
);
safety_id!(
    /// A site-level safety function.
    FunctionId
);
safety_id!(
    /// A safety controller (safety PLC or relay).
    ControllerId
);

/// Stop category of IEC 60204-1: 0 uncontrolled removal of power, 1 controlled stop then
/// power off, 2 controlled stop with power kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopCategory {
    /// Strictest first so `min` of two categories is the stricter one.
    Cat0,
    Cat1,
    Cat2,
}

/// What a safety function does to a machine.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafeAction {
    /// Contactor or breaker drops the power.
    PowerOff,
    /// Safe torque off on a drive.
    Sto,
    /// Safe stop 1: controlled ramp, then torque off.
    Ss1,
    /// Safe stop 2: controlled ramp, standstill monitored, power kept.
    Ss2,
    /// Safely limited speed, as a percentage of rated speed.
    Sls { percent: f64 },
    /// Holding brake applies.
    Brake,
    /// Valve or damper goes to its safe position.
    SafePosition,
}

impl SafeAction {
    /// The stop category this action implements, if it is a stop.
    pub fn natural_category(self) -> Option<StopCategory> {
        match self {
            SafeAction::PowerOff
            | SafeAction::Sto
            | SafeAction::Brake
            | SafeAction::SafePosition => Some(StopCategory::Cat0),
            SafeAction::Ss1 => Some(StopCategory::Cat1),
            SafeAction::Ss2 => Some(StopCategory::Cat2),
            SafeAction::Sls { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FunctionKind {
    EmergencyStop,
    PullCord,
    GuardInterlock,
    GuardLocking,
    LightCurtain,
    TwoHand,
    EnablingDevice,
    SafeSpeed,
    SafeTorqueOff,
    /// A crane (or other mover) entering a zone stops or limits what is inside.
    ZoneInterlock,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetKind {
    Manual,
    /// Manual reset with the reset signal monitored (must be released, then pressed).
    Monitored,
    /// Restarts by itself when the cause is gone.
    Automatic,
}

/// Performance level of ISO 13849-1, a target only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceLevel {
    A,
    B,
    C,
    D,
    E,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationState {
    NotRun,
    /// Passed in the site simulation or on the real plant.
    Passed,
    Failed,
}

/// Muting of a light curtain (so a pallet can pass).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Muting {
    /// Number of muting sensors (two or four are usual).
    pub sensors: u8,
    pub max_time_s: Option<Quantity>,
    pub override_allowed: bool,
}

/// One machine a function acts on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Actuation {
    pub instance: InstanceId,
    /// The machine's safety port this acts through, when it has one.
    pub port: Option<String>,
    pub action: SafeAction,
    pub stop: StopCategory,
    /// Time from the command until the hazard is gone (s): ramp plus brake, or contactor time.
    pub stop_time_s: Option<Quantity>,
    /// Reaction time of this actuator path (ms).
    pub response_ms: Option<Quantity>,
}

impl Actuation {
    pub fn new(instance: InstanceId, action: SafeAction, stop: StopCategory) -> Self {
        Self {
            instance,
            port: None,
            action,
            stop,
            stop_time_s: None,
            response_ms: None,
        }
    }
}

/// Where the logic of a function runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Logic {
    /// Wired through contacts only.
    Hardwired,
    SafetyRelay,
    Controller(ControllerId),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafetyFunction {
    pub id: FunctionId,
    pub name: String,
    pub kind: FunctionKind,
    pub zone: Option<ZoneId>,
    /// Safety ports that detect (emergency stop buttons, door switches, curtains).
    pub sensors: Vec<PortRef>,
    pub actuations: Vec<Actuation>,
    pub reset: ResetKind,
    /// The reset button's port, for manual and monitored reset.
    pub reset_point: Option<PortRef>,
    /// Contactor or drive feedback is monitored (external device monitoring).
    pub feedback_monitored: bool,
    /// Two channels (redundant sensing and switching).
    pub channels: u8,
    pub logic: Logic,
    pub muting: Option<Muting>,
    /// Guard locking: time the lock stays closed after the stop command (s).
    pub unlock_delay_s: Option<Quantity>,
    pub required_pl: Option<PerformanceLevel>,
    pub required_sil: Option<u8>,
    /// Longest allowed time from detection to safe state (ms).
    pub response_limit_ms: Option<Quantity>,
    /// What the safe state is, in words (de-energised, brake applied, valve closed).
    pub safe_state: String,
    pub validation: ValidationState,
}

impl SafetyFunction {
    pub fn new(id: FunctionId, name: &str, kind: FunctionKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            zone: None,
            sensors: Vec::new(),
            actuations: Vec::new(),
            reset: ResetKind::Monitored,
            reset_point: None,
            feedback_monitored: false,
            channels: 2,
            logic: Logic::Hardwired,
            muting: None,
            unlock_delay_s: None,
            required_pl: None,
            required_sil: None,
            response_limit_ms: None,
            safe_state: String::new(),
            validation: ValidationState::NotRun,
        }
    }
}

/// A named part of the site with one stop domain (an area, a machine group).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: ZoneId,
    pub name: String,
    pub area: Option<AreaId>,
    pub members: Vec<InstanceId>,
}

/// A safety PLC or relay with a limited number of safe channels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Controller {
    pub id: ControllerId,
    pub name: String,
    /// The PLC or relay machine on the site, when it is one.
    pub instance: Option<InstanceId>,
    pub max_inputs: u32,
    pub max_outputs: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SafetyModel {
    pub zones: BTreeMap<ZoneId, Zone>,
    pub functions: BTreeMap<FunctionId, SafetyFunction>,
    pub controllers: BTreeMap<ControllerId, Controller>,
    next: u32,
}

impl SafetyModel {
    fn alloc(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    pub fn add_zone(
        &mut self,
        name: &str,
        area: Option<AreaId>,
        members: Vec<InstanceId>,
    ) -> ZoneId {
        let id = ZoneId(self.alloc());
        self.zones.insert(
            id,
            Zone {
                id,
                name: name.into(),
                area,
                members,
            },
        );
        id
    }

    pub fn add_controller(
        &mut self,
        name: &str,
        instance: Option<InstanceId>,
        max_inputs: u32,
        max_outputs: u32,
    ) -> ControllerId {
        let id = ControllerId(self.alloc());
        self.controllers.insert(
            id,
            Controller {
                id,
                name: name.into(),
                instance,
                max_inputs,
                max_outputs,
            },
        );
        id
    }

    /// Adds a function. Fill the rest through `functions.get_mut`.
    pub fn add_function(&mut self, name: &str, kind: FunctionKind) -> FunctionId {
        let id = FunctionId(self.alloc());
        self.functions
            .insert(id, SafetyFunction::new(id, name, kind));
        id
    }

    /// Name of the first function that senses or acts on an instance.
    pub fn references(&self, id: InstanceId) -> Option<String> {
        self.functions
            .values()
            .find(|f| {
                f.sensors.iter().any(|s| s.instance == id)
                    || f.actuations.iter().any(|a| a.instance == id)
                    || f.reset_point.as_ref().is_some_and(|r| r.instance == id)
            })
            .map(|f| f.name.clone())
    }

    /// Takes an instance out of zones and controllers (it is already unreferenced by functions).
    pub(crate) fn drop_instance(&mut self, id: InstanceId) {
        for z in self.zones.values_mut() {
            z.members.retain(|m| *m != id);
        }
        for c in self.controllers.values_mut() {
            if c.instance == Some(id) {
                c.instance = None;
            }
        }
    }
}

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// One result of a site check. `code` is stable (`SAF-04`) so documents and tests can cite it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub message: String,
    /// The held source this rule rests on, or the statement that the norm is not held.
    pub basis: &'static str,
}

/// Basis of each rule. Norms we hold readable notes of are named; a rule that touches a norm
/// we do not hold is marked so and checks only the engineer's own numbers against each other.
pub fn basis(code: &str) -> &'static str {
    match code {
        "SAF-04" | "SAF-05" | "SAF-09" => {
            "IEC 60204-1 (held): stop categories, emergency stop, restart"
        }
        "SAF-03" => "ISO 13850 (held): emergency stop function; ISO 12100 (held)",
        "SAF-08" => "ISO 13849-1/-2 (held): a PL target is recorded, not computed",
        "SAF-07" | "SAF-13" => {
            "Design practice, norm not held: a prompt to check the PL calculation, not a norm limit"
        }
        "SAF-14" => "Capacity of the entered controller; no norm limit",
        "SAF-06" => {
            "Design practice, norm not held: muting rules are prompts to check, not norm limits"
        }
        "SAF-10" => {
            "ISO 14119 not held, limit not checked: compares the entered unlock delay with the entered stop time only"
        }
        "SAF-11" => "Compares entered times; no norm limit",
        _ => "Structure of the entered model; no norm limit",
    }
}

fn f(code: &'static str, severity: Severity, message: String) -> Finding {
    Finding {
        code,
        severity,
        message,
        basis: basis(code),
    }
}

/// Structural checks of the site's safety model. Every rule has a code; see the match arms.
pub fn check(site: &Site) -> Vec<Finding> {
    let mut out = Vec::new();
    let sm = &site.safety;
    let iname = |id: InstanceId| {
        site.instances
            .get(&id)
            .map_or_else(|| format!("machine {id}"), |i| i.name.clone())
    };
    let mut estopped: BTreeSet<InstanceId> = BTreeSet::new();
    let mut controller_load: BTreeMap<ControllerId, (u32, u32)> = BTreeMap::new();

    for func in sm.functions.values() {
        let n = &func.name;
        // SAF-01: sensing ports exist and are safety ports.
        if func.sensors.is_empty() && func.kind != FunctionKind::ZoneInterlock {
            out.push(f(
                "SAF-01",
                Severity::Error,
                format!("{n}: no sensing port (nothing can trigger it)"),
            ));
        }
        // A reset point may also be the input a reset button drives.
        let resets = func.reset_point.iter().map(|s| (s, true));
        for (s, reset) in func.sensors.iter().map(|s| (s, false)).chain(resets) {
            match site.port(s) {
                Err(e) => out.push(f("SAF-01", Severity::Error, format!("{n}: {e}"))),
                Ok((i, p))
                    if !(matches!(p.kind, PortKind::Safety | PortKind::SignalOut)
                        || reset && p.kind == PortKind::SignalIn) =>
                {
                    out.push(f(
                        "SAF-01",
                        Severity::Error,
                        format!(
                            "{n}: {}, {} is not a safety or signal-out port",
                            i.name,
                            p.shown()
                        ),
                    ));
                }
                Ok(_) => {}
            }
        }
        // SAF-02: something is actuated.
        if func.actuations.is_empty() {
            out.push(f(
                "SAF-02",
                Severity::Error,
                format!("{n}: acts on no machine"),
            ));
        }
        for a in &func.actuations {
            if !site.instances.contains_key(&a.instance) {
                out.push(f(
                    "SAF-02",
                    Severity::Error,
                    format!("{n}: acts on a machine that is not on the site"),
                ));
                continue;
            }
            if func.kind == FunctionKind::EmergencyStop || func.kind == FunctionKind::PullCord {
                estopped.insert(a.instance);
                // SAF-04: an emergency stop is category 0 or 1.
                if a.stop == StopCategory::Cat2 {
                    out.push(f(
                        "SAF-04",
                        Severity::Error,
                        format!("{n}: stop category 2 on {} is not allowed for an emergency stop (category 0 or 1)", iname(a.instance)),
                    ));
                }
            }
            // SAF-09: action and category agree.
            if let Some(nat) = a.action.natural_category()
                && nat != a.stop
            {
                out.push(f(
                    "SAF-09",
                    Severity::Warning,
                    format!(
                        "{n}: {:?} on {} is category {:?}, declared {:?}",
                        a.action,
                        iname(a.instance),
                        nat,
                        a.stop
                    ),
                ));
            }
        }
        // SAF-05: reset.
        if func.reset == ResetKind::Automatic
            && matches!(
                func.kind,
                FunctionKind::EmergencyStop | FunctionKind::PullCord
            )
        {
            out.push(f(
                "SAF-05",
                Severity::Error,
                format!("{n}: an emergency stop must not restart by itself"),
            ));
        }
        if func.reset != ResetKind::Automatic && func.reset_point.is_none() {
            out.push(f(
                "SAF-05",
                Severity::Warning,
                format!("{n}: manual reset but no reset point named"),
            ));
        }
        // SAF-06: muting only on light curtains and with a time limit.
        match (&func.muting, func.kind) {
            (Some(_), k) if k != FunctionKind::LightCurtain => out.push(f(
                "SAF-06",
                Severity::Warning,
                format!("{n}: muting is normally used on light curtains; check why it is set here"),
            )),
            (Some(m), _) => {
                if m.sensors < 2 {
                    out.push(f(
                        "SAF-06",
                        Severity::Warning,
                        format!("{n}: muting with fewer than two sensors is unusual; check the muting design (design practice)"),
                    ));
                }
                if m.max_time_s.is_none() {
                    out.push(f(
                        "SAF-06",
                        Severity::Warning,
                        format!("{n}: muting has no maximum time"),
                    ));
                }
            }
            _ => {}
        }
        // SAF-07: feedback monitored for higher targets.
        if func.required_pl.is_some_and(|p| p >= PerformanceLevel::C) && !func.feedback_monitored {
            out.push(f(
                "SAF-07",
                Severity::Warning,
                format!("{n}: with a target of PL c or higher, consider monitoring the actuator feedback (design practice)"),
            ));
        }
        // SAF-08: a target exists.
        if func.required_pl.is_none() && func.required_sil.is_none() {
            out.push(f(
                "SAF-08",
                Severity::Info,
                format!("{n}: no target PL or SIL recorded (take it from the risk assessment)"),
            ));
        }
        // SAF-10: guard locking waits for the machine to stop.
        if func.kind == FunctionKind::GuardLocking {
            let worst = func
                .actuations
                .iter()
                .filter_map(|a| a.stop_time_s.map(|t| t.value))
                .fold(None::<f64>, |m, t| Some(m.map_or(t, |x| x.max(t))));
            match (func.unlock_delay_s, worst) {
                (None, _) => out.push(f("SAF-10", Severity::Warning, format!("{n}: guard locking has no unlock delay"))),
                (Some(d), Some(w)) if d.value < w => out.push(f(
                    "SAF-10",
                    Severity::Warning,
                    format!("{n}: the guard unlocks after {:.1} s but the machine needs {:.1} s to stop", d.value, w),
                )),
                (Some(_), None) => out.push(f("SAF-10", Severity::Warning, format!("{n}: no stop time known to check the unlock delay against"))),
                _ => {}
            }
        }
        // SAF-11: response time within the limit.
        if let Some(limit) = func.response_limit_ms {
            for a in &func.actuations {
                if let Some(r) = a.response_ms
                    && r.value > limit.value
                {
                    out.push(f(
                        "SAF-11",
                        Severity::Error,
                        format!(
                            "{n}: {} responds in {:.0} ms, the limit is {:.0} ms",
                            iname(a.instance),
                            r.value,
                            limit.value
                        ),
                    ));
                }
            }
        }
        // SAF-12: safe state is described.
        if func.safe_state.trim().is_empty() {
            out.push(f(
                "SAF-12",
                Severity::Warning,
                format!("{n}: safe state is not described"),
            ));
        }
        // SAF-13: architecture against target.
        if func.channels < 2 && func.required_pl.is_some_and(|p| p >= PerformanceLevel::D) {
            out.push(f("SAF-13", Severity::Warning, format!("{n}: one channel with target PL d or higher; check the architecture in the PL calculation")));
        }
        // SAF-14: controller capacity.
        if let Logic::Controller(c) = func.logic {
            if sm.controllers.contains_key(&c) {
                let e = controller_load.entry(c).or_default();
                e.0 += func.sensors.len() as u32 * u32::from(func.channels.max(1));
                e.1 += func.actuations.len() as u32 * u32::from(func.channels.max(1));
            } else {
                out.push(f(
                    "SAF-14",
                    Severity::Error,
                    format!("{n}: runs on a controller that does not exist"),
                ));
            }
        }
        // SAF-15: actuating across zones is stated.
        if let Some(z) = func.zone.and_then(|z| sm.zones.get(&z)) {
            for a in &func.actuations {
                if !z.members.contains(&a.instance) {
                    out.push(f(
                        "SAF-15",
                        Severity::Info,
                        format!(
                            "{n}: zone {} stops {} which is outside the zone",
                            z.name,
                            iname(a.instance)
                        ),
                    ));
                }
            }
        } else if func.zone.is_some() {
            out.push(f(
                "SAF-15",
                Severity::Error,
                format!("{n}: zone does not exist"),
            ));
        }
        // SAF-16: validation outcome.
        if func.validation == ValidationState::Failed {
            out.push(f(
                "SAF-16",
                Severity::Error,
                format!("{n}: failed its validation test"),
            ));
        }
    }
    for (c, (i, o)) in &controller_load {
        let ctl = &sm.controllers[c];
        if *i > ctl.max_inputs || *o > ctl.max_outputs {
            out.push(f(
                "SAF-14",
                Severity::Error,
                format!(
                    "{}: needs {i} safe inputs and {o} outputs, has {} and {}",
                    ctl.name, ctl.max_inputs, ctl.max_outputs
                ),
            ));
        }
    }
    // SAF-03: every machine that needs an emergency stop has one.
    for inst in site.instances.values() {
        if inst.needs_estop && !estopped.contains(&inst.id) {
            out.push(f(
                "SAF-03",
                Severity::Error,
                format!("{}: no emergency stop reaches this machine", inst.name),
            ));
        }
    }
    out
}

/// One cell of the cross-machine stop matrix: what a cause does to a machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StopCell {
    pub action: SafeAction,
    pub stop: StopCategory,
}

/// Cause and effect across machines: rows are safety functions, columns machines.
#[derive(Debug, Clone, PartialEq)]
pub struct StopMatrix {
    pub rows: Vec<FunctionId>,
    pub columns: Vec<InstanceId>,
    cells: BTreeMap<(FunctionId, InstanceId), StopCell>,
}

impl StopMatrix {
    pub fn cell(&self, f: FunctionId, i: InstanceId) -> Option<StopCell> {
        self.cells.get(&(f, i)).copied()
    }

    /// The strictest stop any function demands of a machine (category 0 beats 1 beats 2).
    pub fn strictest(&self, i: InstanceId) -> Option<StopCategory> {
        self.rows
            .iter()
            .filter_map(|r| self.cell(*r, i))
            .map(|c| c.stop)
            .min()
    }

    /// Machines no function can stop.
    pub fn unreachable(&self) -> Vec<InstanceId> {
        self.columns
            .iter()
            .copied()
            .filter(|i| self.rows.iter().all(|r| self.cell(*r, *i).is_none()))
            .collect()
    }

    /// A table in CSV for the documents (cause per row, machine per column).
    pub fn to_csv(&self, site: &Site) -> String {
        fn q(s: &str) -> String {
            if s.contains([',', '"', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_owned()
            }
        }
        let mut out = String::from("Safety function");
        for c in &self.columns {
            out.push(',');
            out.push_str(&q(site.instances.get(c).map_or("?", |i| i.name.as_str())));
        }
        out.push('\n');
        for r in &self.rows {
            out.push_str(&q(site
                .safety
                .functions
                .get(r)
                .map_or("?", |f| f.name.as_str())));
            for c in &self.columns {
                out.push(',');
                if let Some(cell) = self.cell(*r, *c) {
                    out.push_str(&match cell.stop {
                        StopCategory::Cat0 => "0".to_owned(),
                        StopCategory::Cat1 => "1".to_owned(),
                        StopCategory::Cat2 => "2".to_owned(),
                    });
                    if let SafeAction::Sls { percent } = cell.action {
                        out.push_str(&format!(" (SLS {percent:.0}%)"));
                    }
                }
            }
            out.push('\n');
        }
        out
    }
}

pub fn stop_matrix(site: &Site) -> StopMatrix {
    let mut cells = BTreeMap::new();
    for func in site.safety.functions.values() {
        for a in &func.actuations {
            cells.insert(
                (func.id, a.instance),
                StopCell {
                    action: a.action,
                    stop: a.stop,
                },
            );
        }
    }
    StopMatrix {
        rows: site.safety.functions.keys().copied().collect(),
        columns: site.instances.keys().copied().collect(),
        cells,
    }
}
