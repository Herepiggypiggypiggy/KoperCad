//! Safety functions of the project: sensor, logic and actuator blocks bound
//! to project devices, their stored form and the check that raises Problems
//! when the achieved performance level is below the required one.
//!
//! **Calculation aid, not a certification.** The numbers come from
//! `novo-safety` (ISO 13849-1 simplified method; PFHd of categories 2 to 4 is
//! a closed-form model, not Table K.1). A part states its reliability
//! itself or takes it from the bound device's properties
//! [`B10D_CYCLES`] and [`MTTFD_YEARS`] (a device's own property, else the
//! first of its parts that has it). A part with neither is reported, and the
//! function is not rated until it is filled in.
//!
//! The functions live in the project information as one JSON text under
//! [`FUNCTIONS_KEY`], so they save, undo and travel with the project.

use std::collections::BTreeSet;

use novo_core::{AnyId, DeviceId, DeviceTag, Project, Value};
use novo_safety::{
    Arch, Category, Combined, Component, Frequency, Kind, PerformanceLevel, Probability, Reset,
    Severity, Sil, SilCombined, SilResult, SilSubsystem, StopCategory, StopFacts, Subsystem,
    SubsystemResult, cat2_max_test_interval_hours, channel_mttfd, combine_series,
    combine_sil_series, lambda_d_from_mttfd, mttfd_from_b10d, operations_per_year,
    replace_after_years, required_pl, stop_findings, wear_out_years,
};
use serde::{Deserialize, Serialize};

use crate::{Context, Problem, ProblemKind};

/// Project information key holding the JSON list of safety functions.
pub const FUNCTIONS_KEY: &str = "safety.functions";
/// Device or part property: B10d in cycles.
pub const B10D_CYCLES: &str = "b10d_cycles";
/// Device or part property: MTTFd in years.
pub const MTTFD_YEARS: &str = "mttfd_years";
/// Device or part property: response time in milliseconds.
pub const RESPONSE_MS: &str = "response_ms";

/// The role of a block in the chain from detection to action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Sensor,
    Logic,
    Actuator,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Sensor => "Sensor",
            Role::Logic => "Logic",
            Role::Actuator => "Actuator",
        }
    }
}

/// How a part's reliability is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Basis {
    /// MTTFd in years.
    Mttfd,
    /// B10d in cycles; MTTFd follows from the duty.
    B10d,
}

/// One part of a channel, optionally bound to a project device by its tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartRef {
    pub name: String,
    /// Tag text of the bound device (`-S1`); `None` for a part not in the project.
    #[serde(default)]
    pub device: Option<String>,
    pub basis: Basis,
    /// Reliability value; `None` takes it from the bound device. Zero or
    /// less means an own value was chosen and is not typed yet.
    #[serde(default)]
    pub value: Option<f64>,
    /// Own response time in ms; `None` takes it from the bound device
    /// (property [`RESPONSE_MS`]). Summed along the chain by
    /// [`crate::safety_response::sum`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_ms: Option<f64>,
}

impl PartRef {
    pub fn new(name: impl Into<String>) -> Self {
        PartRef {
            name: name.into(),
            device: None,
            basis: Basis::B10d,
            value: None,
            response_ms: None,
        }
    }
}

/// A sensor, logic or actuator block: one subsystem of the function.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub role: Role,
    pub name: String,
    /// Category label: `B`, `1`, `2`, `3` or `4`.
    pub category: String,
    pub dc_percent: f64,
    pub ccf: u32,
    pub channel1: Vec<PartRef>,
    #[serde(default)]
    pub channel2: Vec<PartRef>,
}

impl Block {
    pub fn new(role: Role, name: impl Into<String>) -> Self {
        Block {
            role,
            name: name.into(),
            category: "3".into(),
            dc_percent: 90.0,
            ccf: 65,
            channel1: vec![PartRef::new("Part 1")],
            channel2: Vec::new(),
        }
    }

    fn category(&self) -> Category {
        match self.category.as_str() {
            "B" => Category::B,
            "1" => Category::C1,
            "2" => Category::C2,
            "4" => Category::C4,
            _ => Category::C3,
        }
    }
}

/// A fault exclusion the claim leans on, with why it holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaultExclusion {
    /// What is excluded, for example "contact fails to open" or "short circuit between channels".
    pub what: String,
    /// Why the exclusion holds (routing, device type, mounting conditions).
    #[serde(default)]
    pub reason: String,
}

/// One safety function with its risk graph, duty and blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafetyFunction {
    pub name: String,
    /// `S1` or `S2`.
    pub severity: String,
    /// `F1` or `F2`.
    pub frequency: String,
    /// `P1` or `P2`.
    pub avoidance: String,
    pub days: f64,
    pub hours: f64,
    pub cycle_s: f64,
    pub blocks: Vec<Block>,
    /// `pl` (ISO 13849-1, the default) or `sil` (IEC 62061).
    #[serde(default = "default_route")]
    pub route: String,
    /// Required SIL 0 to 3 for the `sil` route; `None` takes it from the
    /// required PL of the risk graph.
    #[serde(default)]
    pub required_sil: Option<u8>,
    /// `estop`, `protective` or `other`.
    #[serde(default = "default_kind")]
    pub kind: String,
    /// Stop category 0, 1 or 2 (IEC 60204-1, 9.2.2).
    #[serde(default)]
    pub stop_category: Option<u8>,
    /// Stop delay or standstill monitoring time for category 1.
    #[serde(default)]
    pub stop_delay_s: Option<f64>,
    /// `manual` or `auto`.
    #[serde(default = "default_reset")]
    pub reset: String,
    /// Resetting restarts the machine by itself.
    #[serde(default)]
    pub restart_on_reset: bool,
    /// The stop device stays stopped until reset by hand.
    #[serde(default = "default_true")]
    pub latching: bool,
    /// The written requirements of the function, compared with the design
    /// by [`crate::safety_spec::findings`]; `None` until one is started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<crate::safety_spec::Spec>,
    /// Guard switches or other stop devices on the one input pair (series
    /// connection); 0 or 1 is a device of its own.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub series_devices: u32,
    /// The output contactors are read back (external device monitoring);
    /// `None` is not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<bool>,
    /// Days between function tests of the outputs or guards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test_interval_days: Option<f64>,
    /// Fault exclusions the claim leans on, each with its reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fault_exclusions: Vec<FaultExclusion>,
    /// Contacts of the input devices: `NC+NC`, `NC+NO` (diverse) or `NC`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_set: Option<String>,
    /// The read-back contacts are mechanically linked (mirror or positively
    /// driven) with the load contacts; `None` is not stated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_contacts: Option<bool>,
    /// The guard is held by one guard-locking unit with one locking monitor
    /// and no separate position switch for the door.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single_locking_unit: bool,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn default_route() -> String {
    "pl".into()
}
fn default_kind() -> String {
    "other".into()
}
fn default_reset() -> String {
    "manual".into()
}
fn default_true() -> bool {
    true
}

impl SafetyFunction {
    /// A new function with an E-stop, a safety relay and contactors.
    pub fn new(name: impl Into<String>) -> Self {
        SafetyFunction {
            name: name.into(),
            severity: "S2".into(),
            frequency: "F1".into(),
            avoidance: "P1".into(),
            days: 220.0,
            hours: 16.0,
            cycle_s: 600.0,
            blocks: vec![
                Block::new(Role::Sensor, "E-stop"),
                Block::new(Role::Logic, "Safety relay"),
                Block::new(Role::Actuator, "Contactors"),
            ],
            route: default_route(),
            required_sil: None,
            kind: "estop".into(),
            stop_category: None,
            stop_delay_s: None,
            reset: default_reset(),
            restart_on_reset: false,
            latching: true,
            spec: None,
            series_devices: 0,
            feedback: None,
            test_interval_days: None,
            fault_exclusions: Vec::new(),
            contact_set: None,
            mirror_contacts: None,
            single_locking_unit: false,
        }
    }

    /// What caps or doubts the result beyond the numbers: the highest PL
    /// the wiring allows, if any, and one sentence per reason. A relay's own
    /// PL is only a ceiling; these are the things the drawing can lower.
    pub fn limits(&self) -> (Option<PerformanceLevel>, Vec<String>) {
        let mut cap: Option<PerformanceLevel> = None;
        let mut why = Vec::new();
        fn lower(
            cap: &mut Option<PerformanceLevel>,
            why: &mut Vec<String>,
            level: PerformanceLevel,
            text: String,
        ) {
            *cap = Some(cap.map_or(level, |c| c.min(level)));
            why.push(text);
        }
        for x in &self.fault_exclusions {
            if x.reason.trim().is_empty() {
                why.push(format!(
                    "fault exclusion \"{}\" has no reason written down",
                    x.what
                ));
            }
            let what = x.what.to_ascii_lowercase();
            if what.contains("contact") && self.kind != "estop" {
                lower(
                    &mut cap,
                    &mut why,
                    PerformanceLevel::D,
                    format!(
                        "\"{}\" is a fault exclusion that holds up to PL d only; PL e needs a second independent switch",
                        x.what
                    ),
                );
            }
        }
        if self.series_devices >= 2 {
            lower(
                &mut cap,
                &mut why,
                PerformanceLevel::D,
                format!(
                    "{} devices in series on one input pair hide faults; PL e needs a read-back per device or devices with their own diagnostics",
                    self.series_devices
                ),
            );
        }
        if self.single_locking_unit {
            lower(
                &mut cap,
                &mut why,
                PerformanceLevel::D,
                "one guard-locking unit has one locking monitor: PL d at most; PL e needs a separate position switch on the door"
                    .to_owned(),
            );
        }
        if self.feedback == Some(true) && self.mirror_contacts == Some(false) {
            why.push(
                "the read-back contacts are not mirror or positively driven contacts, so a welded contactor may not be seen: the feedback does not count"
                    .to_owned(),
            );
        }
        if self.contact_set.as_deref() == Some("NC") && self.series_devices < 2 {
            why.push(
                "one break contact per input device: one channel, a contact that fails shut is not seen"
                    .to_owned(),
            );
        }
        if self.feedback == Some(false) {
            why.push(
                "output contactors are not read back: one welded contactor goes unnoticed, so the output counts as one channel"
                    .to_owned(),
            );
        }
        if self.test_interval_days.is_some_and(|d| d > 31.0)
            && self.blocks.iter().any(|b| b.category == "4")
        {
            why.push(
                "category 4 outputs with contactors need a function test about monthly; the test interval is longer"
                    .to_owned(),
            );
        }
        (cap, why)
    }

    /// Whether the IEC 62061 route is chosen.
    pub fn sil_route(&self) -> bool {
        self.route == "sil"
    }

    /// Required SIL: typed, else mapped from the required PL.
    pub fn required_sil(&self) -> Sil {
        self.required_sil
            .and_then(Sil::from_number)
            .unwrap_or_else(|| Sil::from_pl(self.required()))
    }

    /// The stop side of the function as the engine reads it.
    pub fn stop_facts(&self) -> StopFacts {
        StopFacts {
            kind: match self.kind.as_str() {
                "estop" => Kind::EmergencyStop,
                "protective" => Kind::ProtectiveStop,
                _ => Kind::Other,
            },
            category: self
                .stop_category
                .and_then(|n| StopCategory::from_number(n.into())),
            delay_s: self.stop_delay_s,
            reset: if self.reset == "auto" {
                Reset::Automatic
            } else {
                Reset::Manual
            },
            restart_on_reset: self.restart_on_reset,
            latching: self.latching,
        }
    }

    pub fn required(&self) -> PerformanceLevel {
        let s = if self.severity == "S1" {
            Severity::S1
        } else {
            Severity::S2
        };
        let f = if self.frequency == "F2" {
            Frequency::F2
        } else {
            Frequency::F1
        };
        let p = if self.avoidance == "P2" {
            Probability::P2
        } else {
            Probability::P1
        };
        required_pl(s, f, p)
    }

    /// What is wrong with the labels this function carries: a severity,
    /// frequency, avoidance or block category that is none of the values the
    /// method knows would otherwise be read as a default and rated.
    pub fn label_problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.stop_category.is_some_and(|c| c > 2) {
            out.push("stop category is not 0, 1 or 2".to_owned());
        }
        if self.required_sil.is_some_and(|n| n > 3) {
            out.push("required SIL is not 0 to 3".to_owned());
        }
        let mut check = |what: &str, value: &str, allowed: &[&str]| {
            if !allowed.contains(&value) {
                out.push(format!(
                    "{what} \"{value}\" is not one of {}",
                    allowed.join(", ")
                ));
            }
        };
        check("severity", &self.severity, &["S1", "S2"]);
        check("frequency", &self.frequency, &["F1", "F2"]);
        check("avoidance", &self.avoidance, &["P1", "P2"]);
        check("route", &self.route, &["pl", "sil"]);
        check("kind", &self.kind, &["estop", "protective", "other"]);
        check("reset", &self.reset, &["manual", "auto"]);
        for b in &self.blocks {
            check(
                &format!("category of \"{}\"", b.name),
                &b.category,
                &["B", "1", "2", "3", "4"],
            );
        }
        if self.blocks.is_empty() {
            out.push("it has no blocks".to_owned());
        }
        out
    }

    pub fn nop(&self) -> f64 {
        operations_per_year(self.days, self.hours, self.cycle_s)
    }
}

/// Reads the stored functions; an empty or unreadable value gives none.
pub fn functions(project: &Project) -> Vec<SafetyFunction> {
    match project.info().properties.get(FUNCTIONS_KEY) {
        Some(Value::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Whether a value is stored under [`FUNCTIONS_KEY`] that cannot be read
/// back (hand-edited or from a newer version). [`functions`] then gives none.
pub fn unreadable(project: &Project) -> bool {
    match project.info().properties.get(FUNCTIONS_KEY) {
        Some(Value::Text(t)) => serde_json::from_str::<Vec<SafetyFunction>>(t).is_err(),
        Some(_) => true,
        None => false,
    }
}

/// The stored form of `list`; `None` (remove the property) when empty.
pub fn encode(list: &[SafetyFunction]) -> Option<Value> {
    (!list.is_empty()).then(|| Value::Text(serde_json::to_string(list).unwrap_or_default()))
}

/// The devices carrying exactly the tag a part is bound to.
pub fn devices_with_tag(project: &Project, tag: &str) -> Vec<DeviceId> {
    DeviceTag::parse(tag)
        .map(|t| project.devices_by_tag(&t))
        .unwrap_or_default()
}

/// Finds the device a bound tag names: an exact tag match, and only when
/// exactly one device has it.
pub fn find_device(project: &Project, tag: &str) -> Option<DeviceId> {
    match devices_with_tag(project, tag).as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

/// A number stored under `key` on a device or, failing that, on one of its
/// parts. Text with a decimal comma is read too; zero or less is no value.
pub(crate) fn device_number(project: &Project, device: DeviceId, key: &str) -> Option<f64> {
    let dev = project.device(device)?;
    let num = |v: &Value| match v {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        Value::Text(t) => t.trim().replace(',', ".").parse().ok(),
        Value::Bool(_) => None,
    };
    dev.properties
        .get(key)
        .and_then(num)
        .or_else(|| {
            dev.parts
                .iter()
                .filter_map(|p| project.part(*p))
                .find_map(|p| p.properties.get(key).and_then(num))
        })
        .filter(|v| *v > 0.0)
}

/// B10d or MTTFd from a device or, failing that, its parts.
fn device_data(project: &Project, device: DeviceId, basis: Basis) -> Option<f64> {
    let key = match basis {
        Basis::B10d => B10D_CYCLES,
        Basis::Mttfd => MTTFD_YEARS,
    };
    device_number(project, device, key)
}

/// What a part resolves to.
#[derive(Debug, Clone, PartialEq)]
pub enum Resolved {
    Component(Component),
    /// Bound tag matches no device (0) or several (n).
    NoDevice(String, usize),
    /// No value given and none on the device.
    NoData,
    /// "Own value" was chosen but no positive number has been typed yet.
    NotEntered,
}

/// Resolves one part to a component for the engine.
pub fn resolve(project: &Project, part: &PartRef, nop: f64) -> Resolved {
    let device = match part.device.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(tag) => match find_device(project, tag) {
            Some(id) => Some(id),
            None => {
                return Resolved::NoDevice(tag.to_owned(), devices_with_tag(project, tag).len());
            }
        },
        None => None,
    };
    // `Some(v)` is the part's own value; zero or less means "own value"
    // was chosen and nothing is typed yet, which never falls back to the
    // device or to a placeholder.
    let value = match part.value {
        Some(v) if v > 0.0 => Some(v),
        Some(_) => return Resolved::NotEntered,
        None => device.and_then(|d| device_data(project, d, part.basis)),
    };
    match value {
        None => Resolved::NoData,
        Some(v) => Resolved::Component(match part.basis {
            Basis::Mttfd => Component::new(&part.name, v),
            Basis::B10d => Component::new(&part.name, mttfd_from_b10d(v, nop)),
        }),
    }
}

/// The rating of one block.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockRating {
    pub name: String,
    pub role: Role,
    /// `None` while a part has no data or a missing device.
    pub result: Option<SubsystemResult>,
    /// The same block by the IEC 62061 route (estimate).
    pub sil: Option<SilResult>,
    /// What stops the rating or needs a look, one sentence each.
    pub binding: Vec<String>,
    /// The devices bound in this block.
    pub devices: Vec<DeviceId>,
    /// Wear-out of each part given by B10d: when to replace it.
    pub wear_out: Vec<String>,
    /// Category 2: the longest time between two tests of the test channel, in seconds.
    pub test_interval_s: Option<f64>,
}

/// The rating of one function.
#[derive(Debug, Clone, PartialEq)]
pub struct Rating {
    pub name: String,
    pub required: PerformanceLevel,
    pub blocks: Vec<BlockRating>,
    /// Series total; `None` while a block cannot be rated or none exists.
    pub total: Option<Combined>,
    /// The IEC 62061 route is chosen: `sil_blocks` and `sil_total` hold its
    /// numbers and decide [`Rating::met`].
    pub sil_route: bool,
    pub required_sil: Sil,
    /// One entry per block, `None` while the block cannot be rated.
    pub sil_blocks: Vec<Option<SilResult>>,
    pub sil_total: Option<SilCombined>,
    /// Findings about the stop side (category, reset, restart).
    pub stop: Vec<String>,
    /// The highest PL the wiring allows, from [`SafetyFunction::limits`].
    pub pl_cap: Option<PerformanceLevel>,
    /// "Limited by": one sentence per cap or doubt.
    pub limited_by: Vec<String>,
}

impl Rating {
    /// `Some(true)` met, `Some(false)` not met, `None` not rated yet.
    pub fn met(&self) -> Option<bool> {
        if self.sil_route {
            self.sil_total.as_ref().map(|t| t.sil >= self.required_sil)
        } else {
            self.total
                .as_ref()
                .map(|t| t.pl.min(self.pl_cap.unwrap_or(t.pl)) >= self.required)
        }
    }
}

/// The architecture a block's category stands for in the IEC 62061 route:
/// B and 1 are basic (A), 2 has a test channel (C), 3 is 1oo2 (B) or 1oo2D
/// (D) when it has diagnostics, 4 is 1oo2D.
fn arch_of(category: Category, dc_percent: f64) -> Arch {
    match category {
        Category::B | Category::C1 => Arch::A,
        Category::C2 => Arch::C,
        Category::C3 if dc_percent <= 0.0 => Arch::B,
        Category::C3 | Category::C4 => Arch::D,
    }
}

fn sil_block(block: &Block, c1: &[Component], c2: &[Component]) -> SilResult {
    let lambda = |c: &[Component]| lambda_d_from_mttfd(channel_mttfd(c));
    let l1 = lambda(c1);
    let arch = arch_of(block.category(), block.dc_percent);
    SilSubsystem {
        arch,
        lambda_d1: l1,
        lambda_d2: (!c2.is_empty()).then(|| lambda(c2)),
        dc1: block.dc_percent / 100.0,
        dc2: block.dc_percent / 100.0,
        ccf_score: block.ccf,
        ..SilSubsystem::basic(block.name.clone(), l1)
    }
    .calculate()
}

fn rate_block(project: &Project, block: &Block, nop: f64, demands_per_hour: f64) -> BlockRating {
    let mut binding = Vec::new();
    let mut wear_out = Vec::new();
    let mut devices = BTreeSet::new();
    let sane = nop.is_finite()
        && nop > 0.0
        && (0.0..=100.0).contains(&block.dc_percent)
        && block.ccf <= 100;
    if !sane {
        binding.push(format!(
            "{} block \"{}\" has a duty, DCavg or CCF value out of range, so it is not rated",
            block.role.label(),
            block.name
        ));
    }
    let mut channel = |parts: &[PartRef]| -> Vec<Component> {
        let mut out = Vec::new();
        for p in parts {
            if let Some(d) = p.device.as_deref().and_then(|t| find_device(project, t)) {
                devices.insert(d);
            }
            match resolve(project, p, nop) {
                Resolved::Component(c) => {
                    if p.basis == Basis::B10d {
                        // B10d in cycles follows from MTTFd = B10d / (0.1 nop).
                        let t10d = wear_out_years(c.mttfd_years * 0.1 * nop, nop);
                        let replace = replace_after_years(c.mttfd_years * 0.1 * nop, nop);
                        wear_out.push(if t10d < 20.0 {
                            format!(
                                "{}: wear-out {t10d:.1} y, replace after {replace:.1} y (estimate)",
                                p.name
                            )
                        } else {
                            format!(
                                "{}: wear-out {t10d:.0} y, replace at 20 y (estimate)",
                                p.name
                            )
                        });
                    }
                    out.push(c);
                }
                Resolved::NoDevice(tag, 0) => binding.push(format!(
                    "{} part \"{}\" is bound to {tag}, which is not a device in the project",
                    block.role.label(),
                    p.name
                )),
                Resolved::NoDevice(tag, n) => binding.push(format!(
                    "{} part \"{}\" is bound to {tag}, which matches {n} devices",
                    block.role.label(),
                    p.name
                )),
                Resolved::NotEntered => binding.push(format!(
                    "{} part \"{}\" has an own value that is not entered yet",
                    block.role.label(),
                    p.name
                )),
                Resolved::NoData => binding.push(format!(
                    "{} part \"{}\" has no B10d or MTTFd{}",
                    block.role.label(),
                    p.name,
                    p.device
                        .as_deref()
                        .map(|t| format!(" on {t}"))
                        .unwrap_or_default()
                )),
            }
        }
        out
    };
    let c1 = channel(&block.channel1);
    let c2 = channel(&block.channel2);
    let complete = binding.is_empty() && !c1.is_empty();
    if block.channel1.is_empty() {
        binding.push(format!(
            "{} block \"{}\" has no parts",
            block.role.label(),
            block.name
        ));
    }
    let sil = (complete && sane).then(|| sil_block(block, &c1, &c2));
    let result = complete.then(|| {
        Subsystem {
            name: block.name.clone(),
            category: block.category(),
            channel1: c1,
            channel2: c2,
            dc_avg_percent: block.dc_percent,
            ccf_score: block.ccf,
        }
        .calculate()
    });
    BlockRating {
        name: block.name.clone(),
        role: block.role,
        result,
        sil,
        binding,
        devices: devices.into_iter().collect(),
        wear_out,
        test_interval_s: (block.category() == Category::C2)
            .then(|| cat2_max_test_interval_hours(demands_per_hour) * 3600.0)
            .filter(|t| t.is_finite()),
    }
}

/// Rates one function against the project.
pub fn rate(project: &Project, f: &SafetyFunction) -> Rating {
    let nop = f.nop();
    let demands_per_hour = if f.cycle_s > 0.0 {
        3600.0 / f.cycle_s
    } else {
        0.0
    };
    let blocks: Vec<BlockRating> = f
        .blocks
        .iter()
        .map(|b| rate_block(project, b, nop, demands_per_hour))
        .collect();
    let results: Option<Vec<SubsystemResult>> = blocks.iter().map(|b| b.result.clone()).collect();
    // A label the method does not know is not read as a default: nothing is
    // rated until it is fixed.
    let total = results
        .filter(|r| !r.is_empty() && f.label_problems().is_empty())
        .map(|r| combine_series(&r));
    let sil_results: Option<Vec<SilResult>> = blocks.iter().map(|b| b.sil.clone()).collect();
    let sil_total = sil_results
        .filter(|r| !r.is_empty() && f.label_problems().is_empty())
        .map(|r| combine_sil_series(&r));
    let (pl_cap, limited_by) = f.limits();
    Rating {
        pl_cap,
        limited_by,
        name: f.name.clone(),
        required: f.required(),
        sil_route: f.sil_route(),
        required_sil: f.required_sil(),
        sil_blocks: blocks.iter().map(|b| b.sil.clone()).collect(),
        sil_total,
        stop: stop_findings(&f.stop_facts()),
        blocks,
        total,
    }
}

/// What a function lacks to be a chain from detection to action: it needs
/// something that detects the demand and something that removes the hazard.
/// A logic block is not required, since a hard-wired stop has none. Each
/// text names the missing part and not the device that would fill it.
pub fn missing_parts(f: &SafetyFunction) -> Vec<&'static str> {
    let has = |role| f.blocks.iter().any(|b| b.role == role);
    let mut out = Vec::new();
    if !has(Role::Sensor) {
        out.push("it has no input (sensor) block, so nothing in it detects the demand");
    }
    if !has(Role::Actuator) {
        out.push("it has no output (actuator) block, so nothing in it removes the hazard");
    }
    out
}

/// Raises the safety Problems; silent when the project has no functions.
pub(crate) fn run(cx: &Context<'_>, out: &mut Vec<Problem>) {
    if unreadable(cx.project) {
        out.push(Problem::new(
            ProblemKind::SafetyBinding,
            Vec::new(),
            format!("The stored safety functions ({FUNCTIONS_KEY}) cannot be read and are ignored"),
        ));
    }
    for f in functions(cx.project) {
        let rating = rate(cx.project, &f);
        for why in f.label_problems() {
            out.push(Problem::new(
                ProblemKind::SafetyBinding,
                Vec::new(),
                format!("Safety function \"{}\": {why}, so it is not rated", f.name),
            ));
        }
        for why in missing_parts(&f) {
            out.push(Problem::new(
                ProblemKind::SafetyBinding,
                Vec::new(),
                format!("Safety function \"{}\" is incomplete: {why}", f.name),
            ));
        }
        let mut devices: Vec<AnyId> = Vec::new();
        for b in &rating.blocks {
            devices.extend(b.devices.iter().map(|d| AnyId::from(*d)));
            for text in &b.binding {
                out.push(Problem::new(
                    ProblemKind::SafetyBinding,
                    b.devices.iter().map(|d| AnyId::from(*d)).collect(),
                    format!("Safety function \"{}\": {text}", f.name),
                ));
            }
            if let Some(r) = &b.result {
                for p in &r.problems {
                    out.push(Problem::new(
                        ProblemKind::SafetyBinding,
                        b.devices.iter().map(|d| AnyId::from(*d)).collect(),
                        format!("Safety function \"{}\", {}: {}", f.name, b.name, p.message),
                    ));
                }
            }
        }
        for why in &rating.limited_by {
            out.push(Problem::new(
                ProblemKind::SafetyBinding,
                devices.clone(),
                format!("Safety function \"{}\" is limited: {why}", f.name),
            ));
        }
        for why in &rating.stop {
            out.push(Problem::new(
                ProblemKind::SafetyBinding,
                devices.clone(),
                format!("Safety function \"{}\": {why}", f.name),
            ));
        }
        if let Some(found) = crate::safety_spec::findings(cx.project, &f, &rating) {
            use crate::safety_spec::Weight;
            for item in found {
                let kind = if item.weight == Weight::Conflict && item.text.contains("achieves") {
                    ProblemKind::SafetyLevelNotMet
                } else {
                    ProblemKind::SafetyBinding
                };
                out.push(Problem::new(
                    kind,
                    devices.clone(),
                    format!(
                        "Safety function \"{}\", specification: {}",
                        f.name, item.text
                    ),
                ));
            }
        }
        if rating.sil_route {
            for (b, r) in rating.blocks.iter().zip(&rating.sil_blocks) {
                for p in r.iter().flat_map(|r| &r.problems) {
                    out.push(Problem::new(
                        ProblemKind::SafetyBinding,
                        b.devices.iter().map(|d| AnyId::from(*d)).collect(),
                        format!("Safety function \"{}\", {}: {p}", f.name, b.name),
                    ));
                }
            }
            if let (Some(total), Some(false)) = (&rating.sil_total, rating.met()) {
                out.push(Problem::new(
                    ProblemKind::SafetyLevelNotMet,
                    devices,
                    format!(
                        "Safety function \"{}\" achieves {} but requires {} (IEC 62061 route, PFH {:.2e} /h, estimate)",
                        f.name, total.sil, rating.required_sil, total.pfh
                    ),
                ));
            }
            continue;
        }
        if let (Some(total), Some(false)) = (&rating.total, rating.met()) {
            out.push(Problem::new(
                ProblemKind::SafetyLevelNotMet,
                devices,
                format!(
                    "Safety function \"{}\" achieves {} but requires {} (PFHd {:.2e} /h, model, not exact)",
                    f.name, total.pl, rating.required, total.pfhd
                ),
            ));
        }
    }
}
