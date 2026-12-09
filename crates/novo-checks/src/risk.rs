//! The risk assessment of the machine (ISO 12100 style): machine limits,
//! the hazard register by life phase and task, the risk estimate before and
//! after the reduction measures, and the link from a hazard to the safety
//! function that reduces it.
//!
//! The assessment lives in the project information as one JSON text under
//! [`RISK_KEY`], so it saves, undoes and travels with the project. The
//! numbers come from `novo_safety::Estimate`; they are an estimate that
//! supports the judgement of a competent person, not a verdict.

use novo_core::{Project, Value};
use novo_safety::{Estimate, RiskLevel};
use serde::{Deserialize, Serialize};

use crate::safety::SafetyFunction;

/// Project information key holding the JSON risk assessment.
pub const RISK_KEY: &str = "risk.assessment";

/// Life phases of a machine to look at, in the order they are offered.
pub const LIFE_PHASES: [&str; 9] = [
    "Transport and installation",
    "Commissioning",
    "Normal operation",
    "Setting and changeover",
    "Cleaning",
    "Fault finding and repair",
    "Maintenance",
    "Decommissioning",
    "Foreseeable misuse",
];

/// Kinds of hazard, as a pick list.
pub const HAZARD_KINDS: [&str; 10] = [
    "Mechanical (crushing, shearing, entanglement)",
    "Mechanical (impact, ejection, falling load)",
    "Electrical (contact, arc)",
    "Thermal (hot or cold surface)",
    "Noise and vibration",
    "Radiation",
    "Materials and substances",
    "Ergonomics",
    "Slip, trip and fall",
    "Unexpected start or movement",
];

/// Kind of a risk reduction measure, in the order of preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeasureKind {
    /// Inherently safe design: remove the hazard or lower the energy.
    Design,
    /// Safeguard or protective device, including a safety function.
    Safeguard,
    /// Information for use: signs, instructions, training.
    Information,
}

impl MeasureKind {
    pub const ALL: [MeasureKind; 3] = [Self::Design, Self::Safeguard, Self::Information];

    pub fn label(self) -> &'static str {
        match self {
            Self::Design => "Safe design",
            Self::Safeguard => "Safeguard",
            Self::Information => "Information",
        }
    }
}

/// One risk reduction measure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    pub kind: MeasureKind,
    pub text: String,
}

/// A stored estimate; the same four answers as [`Estimate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rating4 {
    pub severity: u8,
    pub exposure: u8,
    pub occurrence: u8,
    pub avoidance: u8,
}

impl Rating4 {
    pub fn estimate(self) -> Estimate {
        Estimate {
            severity: self.severity,
            exposure: self.exposure,
            occurrence: self.occurrence,
            avoidance: self.avoidance,
        }
    }
}

impl From<Estimate> for Rating4 {
    fn from(e: Estimate) -> Self {
        Rating4 {
            severity: e.severity,
            exposure: e.exposure,
            occurrence: e.occurrence,
            avoidance: e.avoidance,
        }
    }
}

/// One hazard of the register.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hazard {
    /// Short id, `H1`, `H2`, ...
    pub id: String,
    pub title: String,
    pub phase: String,
    /// The task that exposes someone, such as "clear a jam".
    #[serde(default)]
    pub task: String,
    pub kind: String,
    /// Where the hazard comes from (the source) and the harm it can do.
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub harm: String,
    pub before: Rating4,
    #[serde(default)]
    pub measures: Vec<Measure>,
    /// Estimate with the measures in place.
    pub after: Rating4,
    /// Name of the safety function that reduces this hazard.
    #[serde(default)]
    pub function: Option<String>,
}

impl Hazard {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        let mid = Rating4 {
            severity: 3,
            exposure: 3,
            occurrence: 3,
            avoidance: 3,
        };
        Hazard {
            id: id.into(),
            title: title.into(),
            phase: LIFE_PHASES[2].into(),
            task: String::new(),
            kind: HAZARD_KINDS[0].into(),
            source: String::new(),
            harm: String::new(),
            before: mid,
            measures: Vec::new(),
            after: mid,
            function: None,
        }
    }

    pub fn before_level(&self) -> RiskLevel {
        self.before.estimate().level()
    }

    pub fn after_level(&self) -> RiskLevel {
        self.after.estimate().level()
    }

    pub fn has(&self, kind: MeasureKind) -> bool {
        self.measures.iter().any(|m| m.kind == kind)
    }

    /// Where the hazard stands, worst first.
    pub fn status(&self, functions: &[SafetyFunction]) -> Vec<Finding> {
        let mut out = Vec::new();
        let before = self.before_level();
        let after = self.after_level();
        if !self.before.estimate().valid() || !self.after.estimate().valid() {
            out.push(Finding::OffScale);
        }
        if !before.acceptable() && self.measures.is_empty() {
            out.push(Finding::NoMeasure);
        }
        if !after.acceptable() {
            out.push(Finding::ResidualTooHigh);
        }
        if self.after.estimate().requirement() > self.before.estimate().requirement() {
            out.push(Finding::ReductionNegative);
        }
        if !before.acceptable()
            && !self.measures.is_empty()
            && self
                .measures
                .iter()
                .all(|m| m.kind == MeasureKind::Information)
        {
            out.push(Finding::OnlyInformation);
        }
        match &self.function {
            Some(name) if !functions.iter().any(|f| &f.name == name) => {
                out.push(Finding::FunctionMissing);
            }
            None if self.has(MeasureKind::Safeguard)
                && self.before.estimate().requirement().sil_number() > 0 =>
            {
                out.push(Finding::NoFunction);
            }
            _ => {}
        }
        out
    }
}

/// Something about a hazard a reviewer wants to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    /// An answer is off its scale.
    OffScale,
    /// Risk is not low and no measure is listed.
    NoMeasure,
    /// Risk after the measures is still above low.
    ResidualTooHigh,
    /// The risk after is rated higher than before.
    ReductionNegative,
    /// Only signs and instructions are listed for a risk that is not low.
    OnlyInformation,
    /// A safeguard is listed for a risk that needs a safety function but none is linked.
    NoFunction,
    /// The linked safety function no longer exists.
    FunctionMissing,
}

impl Finding {
    pub fn text(self) -> &'static str {
        match self {
            Self::OffScale => "An answer is off its scale",
            Self::NoMeasure => "No measure listed",
            Self::ResidualTooHigh => "Risk after measures is still not low",
            Self::ReductionNegative => "Risk after is rated above risk before",
            Self::OnlyInformation => "Only information for use; try design or a safeguard first",
            Self::NoFunction => "Needs a safety function; link one",
            Self::FunctionMissing => "Linked safety function does not exist",
        }
    }

    /// Whether the finding keeps the hazard from being closed.
    pub fn blocks(self) -> bool {
        !matches!(self, Self::OnlyInformation)
    }
}

/// The whole assessment.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RiskAssessment {
    /// Intended use and foreseeable misuse of the machine.
    #[serde(default)]
    pub use_limits: String,
    /// Space: footprint, operator positions, access.
    #[serde(default)]
    pub space_limits: String,
    /// Time: service life, intervals, mission time.
    #[serde(default)]
    pub time_limits: String,
    #[serde(default)]
    pub hazards: Vec<Hazard>,
}

impl RiskAssessment {
    /// The next free hazard id.
    pub fn next_id(&self) -> String {
        let n = self
            .hazards
            .iter()
            .filter_map(|h| h.id.strip_prefix('H')?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("H{}", n + 1)
    }

    /// Hazards that still have a blocking finding.
    pub fn open(&self, functions: &[SafetyFunction]) -> usize {
        self.hazards
            .iter()
            .filter(|h| h.status(functions).iter().any(|f| f.blocks()))
            .count()
    }

    /// Highest risk level before and after across the register.
    pub fn worst(&self) -> (RiskLevel, RiskLevel) {
        let before = self.hazards.iter().map(Hazard::before_level).max();
        let after = self.hazards.iter().map(Hazard::after_level).max();
        (
            before.unwrap_or(RiskLevel::Negligible),
            after.unwrap_or(RiskLevel::Negligible),
        )
    }

    /// Life phases that have no hazard recorded, from [`LIFE_PHASES`].
    pub fn phases_without_hazard(&self) -> Vec<&'static str> {
        LIFE_PHASES
            .iter()
            .copied()
            .filter(|p| !self.hazards.iter().any(|h| h.phase == *p))
            .collect()
    }
}

/// Reads the stored assessment; an empty or unreadable value gives an empty one.
pub fn assessment(project: &Project) -> RiskAssessment {
    match project.info().properties.get(RISK_KEY) {
        Some(Value::Text(t)) => serde_json::from_str(t).unwrap_or_default(),
        _ => RiskAssessment::default(),
    }
}

/// The stored form; `None` (remove the property) while there is nothing to keep.
pub fn encode(a: &RiskAssessment) -> Option<Value> {
    let empty = a == &RiskAssessment::default();
    (!empty).then(|| Value::Text(serde_json::to_string(a).unwrap_or_default()))
}

/// Writes the risk answers of `hazard` into `function`: severity, frequency
/// and avoidance of its risk graph, and the required SIL when the function
/// uses the IEC 62061 route. The estimate used is the one before the
/// measures. Returns the required level text for a message.
pub fn apply_to_function(hazard: &Hazard, function: &mut SafetyFunction) -> String {
    let est = hazard.before.estimate();
    let (s, f, p) = est.graph();
    function.severity = format!("{s:?}");
    function.frequency = format!("{f:?}");
    function.avoidance = format!("{p:?}");
    if function.sil_route() {
        function.required_sil = Some(est.requirement().sil_number());
        format!("SIL {}", est.requirement().sil_number())
    } else {
        est.required_pl().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn high() -> Rating4 {
        Rating4 {
            severity: 4,
            exposure: 4,
            occurrence: 3,
            avoidance: 5,
        }
    }

    fn low() -> Rating4 {
        Rating4 {
            severity: 1,
            exposure: 1,
            occurrence: 1,
            avoidance: 1,
        }
    }

    #[test]
    fn round_trip_through_the_project_text() {
        let mut a = RiskAssessment::default();
        assert!(encode(&a).is_none());
        a.use_limits = "Packing line".into();
        a.hazards.push(Hazard::new("H1", "Pinch at the belt"));
        let Some(Value::Text(t)) = encode(&a) else {
            panic!("stored");
        };
        let back: RiskAssessment = serde_json::from_str(&t).unwrap();
        assert_eq!(back, a);
        assert_eq!(a.next_id(), "H2");
    }

    #[test]
    fn open_hazard_without_measure_is_found() {
        let mut h = Hazard::new("H1", "Pinch");
        h.before = high();
        h.after = high();
        let f = h.status(&[]);
        assert!(f.contains(&Finding::NoMeasure));
        assert!(f.contains(&Finding::ResidualTooHigh));
    }

    #[test]
    fn reduced_hazard_with_function_is_clean() {
        let mut h = Hazard::new("H1", "Pinch");
        h.before = high();
        h.after = low();
        h.measures.push(Measure {
            kind: MeasureKind::Safeguard,
            text: "Interlocked guard".into(),
        });
        h.function = Some("Guard".into());
        let funcs = [SafetyFunction::new("Guard")];
        assert!(h.status(&funcs).is_empty());
        // The function was deleted.
        assert_eq!(h.status(&[]), vec![Finding::FunctionMissing]);
        h.function = None;
        assert_eq!(h.status(&funcs), vec![Finding::NoFunction]);
    }

    #[test]
    fn information_alone_is_a_hint_not_a_block() {
        let mut h = Hazard::new("H1", "Hot surface");
        h.before = high();
        h.after = low();
        h.measures.push(Measure {
            kind: MeasureKind::Information,
            text: "Warning sign".into(),
        });
        let f = h.status(&[]);
        assert_eq!(f, vec![Finding::OnlyInformation]);
        let mut a = RiskAssessment::default();
        a.hazards.push(h);
        assert_eq!(a.open(&[]), 0);
    }

    #[test]
    fn applying_to_a_function_sets_the_graph() {
        let mut h = Hazard::new("H1", "Pinch");
        h.before = high();
        let mut f = SafetyFunction::new("Guard");
        let text = apply_to_function(&h, &mut f);
        assert_eq!(
            (
                f.severity.as_str(),
                f.frequency.as_str(),
                f.avoidance.as_str()
            ),
            ("S2", "F2", "P2")
        );
        assert_eq!(text, "PL e");
        f.route = "sil".into();
        let text = apply_to_function(&h, &mut f);
        assert_eq!(text, "SIL 3");
        assert_eq!(f.required_sil, Some(3));
        assert!(f.label_problems().is_empty());
    }

    #[test]
    fn phases_without_hazard_are_listed() {
        let mut a = RiskAssessment::default();
        a.hazards.push(Hazard::new("H1", "x"));
        let missing = a.phases_without_hazard();
        assert_eq!(missing.len(), LIFE_PHASES.len() - 1);
        assert!(!missing.contains(&"Normal operation"));
    }
}
