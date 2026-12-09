//! The stored safety documentation record.

use std::collections::BTreeMap;

use novo_core::{Project, Value};
use serde::{Deserialize, Serialize};

use crate::assembly::verification::Outcome;

/// Project information key holding the JSON record.
pub const DOC_KEY: &str = "safety.doc";

/// Machine limits: the frame the risk assessment is made in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MachineLimits {
    /// Machine name and type as it will be on the plate.
    #[serde(default)]
    pub machine: String,
    /// Intended use and the operator groups.
    #[serde(default)]
    pub intended_use: String,
    /// Foreseeable misuse.
    #[serde(default)]
    pub misuse: String,
    /// Space limits: reach, zone, access.
    #[serde(default)]
    pub space: String,
    /// Time limits: service life, maintenance intervals.
    #[serde(default)]
    pub time: String,
    /// Who made the assessment and when.
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub date: String,
}

/// How a hazard is reduced, in the order of preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Measure {
    /// Inherently safe design.
    #[default]
    Design,
    /// Safeguarding, a safety function of the control system.
    Safeguard,
    /// Information for use: signs, instructions, training.
    Information,
}

impl Measure {
    pub const ALL: [Measure; 3] = [Measure::Design, Measure::Safeguard, Measure::Information];

    pub fn label(self) -> &'static str {
        match self {
            Measure::Design => "Safe design",
            Measure::Safeguard => "Safeguard (safety function)",
            Measure::Information => "Information for use",
        }
    }
}

/// One line of the hazard register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hazard {
    /// `H1`, `H2`: the number is the line's name in the sheets.
    pub id: String,
    /// Life phase and task: operation, setup, cleaning, fault finding, maintenance.
    #[serde(default)]
    pub task: String,
    #[serde(default)]
    pub description: String,
    /// Risk graph choice before the measure.
    pub severity: String,
    pub frequency: String,
    pub avoidance: String,
    #[serde(default)]
    pub measure: Measure,
    #[serde(default)]
    pub measure_text: String,
    /// Name of the safety function that handles it (a safeguard measure).
    #[serde(default)]
    pub function: Option<String>,
    /// Risk graph choice that remains after the measure; empty = not assessed.
    #[serde(default)]
    pub after: Option<[String; 3]>,
}

impl Hazard {
    pub fn new(id: impl Into<String>) -> Hazard {
        Hazard {
            id: id.into(),
            task: String::new(),
            description: String::new(),
            severity: "S2".into(),
            frequency: "F1".into(),
            avoidance: "P1".into(),
            measure: Measure::Safeguard,
            measure_text: String::new(),
            function: None,
            after: None,
        }
    }
}

/// The requirements record of one safety function, besides what the
/// function itself already states (stop category, reset, risk graph, duty).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Srs {
    /// What starts the function: guard opened, e-stop pressed, beam broken.
    #[serde(default)]
    pub trigger: String,
    /// What the machine does: power off, brake, safe torque off.
    #[serde(default)]
    pub reaction: String,
    /// Response time budget from trigger to the end of the reaction, ms.
    #[serde(default)]
    pub response_ms: Option<f64>,
    /// Modes in which the function is active.
    #[serde(default)]
    pub modes: String,
    /// What it overrides or is overridden by.
    #[serde(default)]
    pub priority: String,
    /// What happens when a fault is detected.
    #[serde(default)]
    pub fault_reaction: String,
    /// Mission time in years; empty takes 20.
    #[serde(default)]
    pub mission_years: Option<f64>,
    /// Proof test interval in years, for the operating instructions.
    #[serde(default)]
    pub test_interval_years: Option<f64>,
    #[serde(default)]
    pub notes: String,
}

impl Srs {
    pub fn mission(&self) -> f64 {
        self.mission_years.filter(|y| *y > 0.0).unwrap_or(20.0)
    }

    /// Fields the requirements record still lacks to be a usable
    /// specification, by name.
    pub fn gaps(&self) -> Vec<&'static str> {
        let mut g = Vec::new();
        for (v, name) in [
            (&self.trigger, "trigger"),
            (&self.reaction, "reaction"),
            (&self.modes, "modes"),
            (&self.fault_reaction, "fault reaction"),
        ] {
            if v.trim().is_empty() {
                g.push(name);
            }
        }
        if self.response_ms.is_none_or(|ms| ms <= 0.0) {
            g.push("response time");
        }
        g
    }
}

/// A person's record of one validation test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestRecord {
    pub by: String,
    pub date: String,
    /// `pass`, `fail` or `n/a`, as [`Outcome::key`].
    pub result: String,
    /// A measured value as typed: response time in ms, voltage.
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub note: String,
    /// Fingerprint of the function when it was recorded; a different one
    /// now marks the record stale.
    #[serde(default)]
    pub fingerprint: String,
}

impl TestRecord {
    pub fn outcome(&self) -> Option<Outcome> {
        Outcome::parse(&self.result)
    }
}

/// The whole record.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SafetyDoc {
    #[serde(default)]
    pub limits: MachineLimits,
    #[serde(default)]
    pub hazards: Vec<Hazard>,
    /// Requirements by safety function name.
    #[serde(default)]
    pub srs: BTreeMap<String, Srs>,
    /// Validation records by function name, then test id.
    #[serde(default)]
    pub records: BTreeMap<String, BTreeMap<String, TestRecord>>,
}

impl SafetyDoc {
    pub fn is_empty(&self) -> bool {
        *self == SafetyDoc::default()
    }

    pub fn srs_of(&self, function: &str) -> Srs {
        self.srs.get(function).cloned().unwrap_or_default()
    }

    /// The next free hazard id.
    pub fn next_hazard_id(&self) -> String {
        let n = self
            .hazards
            .iter()
            .filter_map(|h| h.id.strip_prefix('H')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("H{}", n + 1)
    }

    /// A function was renamed: its requirements, records and hazard links follow.
    pub fn rename_function(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        if let Some(v) = self.srs.remove(from) {
            self.srs.insert(to.to_owned(), v);
        }
        if let Some(v) = self.records.remove(from) {
            self.records.insert(to.to_owned(), v);
        }
        for h in &mut self.hazards {
            if h.function.as_deref() == Some(from) {
                h.function = Some(to.to_owned());
            }
        }
    }
}

/// The stored record; empty when none or unreadable.
pub fn read(project: &Project) -> SafetyDoc {
    match project.info().properties.get(DOC_KEY) {
        Some(Value::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
        _ => SafetyDoc::default(),
    }
}

/// Whether a value is stored that cannot be read back.
pub fn unreadable(project: &Project) -> bool {
    match project.info().properties.get(DOC_KEY) {
        Some(Value::Text(t)) => serde_json::from_str::<SafetyDoc>(t).is_err(),
        Some(_) => true,
        None => false,
    }
}

/// The value to store; `None` removes the property.
pub fn encode(doc: &SafetyDoc) -> Option<Value> {
    (!doc.is_empty()).then(|| Value::Text(serde_json::to_string(doc).unwrap_or_default()))
}
