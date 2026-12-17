//! The written safety requirements specification of one safety function,
//! in our own words: what triggers it, what it reads and drives, how it
//! reacts, the level it must reach, the stop category, how it is reset and
//! in which operating modes it works.
//!
//! The specification is data of the function (see
//! [`SafetyFunction::spec`](crate::safety::SafetyFunction)). [`findings`]
//! compares it with the design of the same function (the bound devices, the
//! stop side and the rating) and lists what does not agree, one sentence
//! each. Nothing here judges the logic itself.
//!
//! **Calculation aid, not a certification.** The structure follows the
//! simplified method of ISO 13849-1:2015 and the same idea in IEC 62061.
//! The 2023 edition of ISO 13849-1 asks for a requirements specification as
//! a clause of its own; this module does not claim to cover its full
//! content.

use serde::{Deserialize, Serialize};

use novo_core::Project;
use novo_safety::{PerformanceLevel, Sil};

use crate::safety::{Rating, Role, SafetyFunction, find_device};

/// Operating modes a function can be active in, as stored.
pub const MODES: [&str; 4] = ["automatic", "setup", "manual", "maintenance"];

/// Shown with the specification: what it is and is not.
pub const DISCLAIMER: &str = "The specification is written by you and compared with the design for agreement. It does not prove that the machine is safe. The calculation follows the simplified method of ISO 13849-1:2015; the 2023 edition asks for more.";

/// Requirements of one safety function.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    /// The hazard the function protects against.
    #[serde(default)]
    pub hazard: String,
    /// What starts the function (a guard opens, a button is pressed).
    #[serde(default)]
    pub trigger: String,
    /// Inputs read: device tags (`-S1`) or plain names.
    #[serde(default)]
    pub inputs: Vec<String>,
    /// Outputs driven: device tags or plain names.
    #[serde(default)]
    pub outputs: Vec<String>,
    /// What the machine does when the function acts.
    #[serde(default)]
    pub reaction: String,
    /// What happens when the function itself finds a fault.
    #[serde(default)]
    pub fault_reaction: String,
    /// Required performance level `a` to `e`; empty when not stated.
    #[serde(default)]
    pub required_pl: String,
    /// Required SIL 1 to 3.
    #[serde(default)]
    pub required_sil: Option<u8>,
    /// Stop category 0, 1 or 2 the reaction works as.
    #[serde(default)]
    pub stop_category: Option<u8>,
    /// Longest time from the trigger to the output switching, in ms.
    #[serde(default)]
    pub response_ms: Option<f64>,
    /// Longest time from the trigger to standstill, in seconds.
    #[serde(default)]
    pub stop_time_s: Option<f64>,
    /// `manual` or `auto`; empty when not stated.
    #[serde(default)]
    pub reset: String,
    /// Resetting may restart the machine by itself.
    #[serde(default)]
    pub restart_on_reset: bool,
    /// Modes the function is active in: values of [`MODES`].
    #[serde(default)]
    pub modes: Vec<String>,
    /// Which function wins when two act at once; free text.
    #[serde(default)]
    pub priority: String,
    /// Proof test interval in months; `None` when none is needed.
    #[serde(default)]
    pub test_interval_months: Option<f64>,
    /// Mission time in years the numbers are valid for.
    #[serde(default)]
    pub mission_years: Option<f64>,
}

impl Spec {
    /// The required PL typed in the spec, if it is `a` to `e`.
    pub fn pl(&self) -> Option<PerformanceLevel> {
        match self.required_pl.trim().to_ascii_lowercase().as_str() {
            "a" => Some(PerformanceLevel::A),
            "b" => Some(PerformanceLevel::B),
            "c" => Some(PerformanceLevel::C),
            "d" => Some(PerformanceLevel::D),
            "e" => Some(PerformanceLevel::E),
            _ => None,
        }
    }

    /// Whether the mode is active.
    pub fn has_mode(&self, mode: &str) -> bool {
        self.modes.iter().any(|m| m == mode)
    }
}

/// How serious a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// The spec and the design disagree, or the spec states something
    /// impossible.
    Conflict,
    /// Something the spec needs is not written yet.
    Missing,
}

/// One difference, in a sentence.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub weight: Weight,
    pub text: String,
}

fn conflict(out: &mut Vec<Finding>, text: String) {
    out.push(Finding {
        weight: Weight::Conflict,
        text,
    });
}

fn missing(out: &mut Vec<Finding>, text: &str) {
    out.push(Finding {
        weight: Weight::Missing,
        text: text.to_owned(),
    });
}

/// Whether a spec entry names a device tag (starts with `-`, `=` or `+`).
fn is_tag(entry: &str) -> bool {
    entry.trim().starts_with(['-', '=', '+'])
}

fn norm(tag: &str) -> String {
    tag.trim().to_ascii_lowercase()
}

/// Tags bound in the blocks of `role`.
fn bound_tags(f: &SafetyFunction, role: Role) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for b in f.blocks.iter().filter(|b| b.role == role) {
        for p in b.channel1.iter().chain(&b.channel2) {
            if let Some(t) = p.device.as_deref().filter(|t| !t.trim().is_empty()) {
                let t = norm(t);
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// Findings of the specification against the design. `None` when the
/// function has no specification (nothing is judged then).
pub fn findings(project: &Project, f: &SafetyFunction, rating: &Rating) -> Option<Vec<Finding>> {
    let spec = f.spec.as_ref()?;
    let mut out = Vec::new();

    // Completeness: what a reader of the sheet needs.
    if spec.hazard.trim().is_empty() {
        missing(&mut out, "the hazard is not written");
    }
    if spec.trigger.trim().is_empty() {
        missing(&mut out, "the trigger is not written");
    }
    if spec.inputs.iter().all(|s| s.trim().is_empty()) {
        missing(&mut out, "no input is listed");
    }
    if spec.outputs.iter().all(|s| s.trim().is_empty()) {
        missing(&mut out, "no output is listed");
    }
    if spec.reaction.trim().is_empty() {
        missing(&mut out, "the reaction is not written");
    }
    if spec.fault_reaction.trim().is_empty() {
        missing(
            &mut out,
            "the reaction to a fault in the function itself is not written",
        );
    }
    if spec.modes.is_empty() {
        missing(&mut out, "no operating mode is chosen");
    }
    let level_given = if f.sil_route() {
        spec.required_sil.is_some()
    } else {
        spec.pl().is_some()
    };
    if !level_given {
        missing(
            &mut out,
            if f.sil_route() {
                "the required SIL is not stated"
            } else {
                "the required PL is not stated"
            },
        );
    }
    let stops = f.kind != "other" || f.stop_category.is_some() || spec.stop_category.is_some();
    if stops && spec.stop_category.is_none() {
        missing(&mut out, "the stop category is not stated");
    }
    if stops && spec.reset.trim().is_empty() {
        missing(&mut out, "the reset is not stated");
    }
    for m in &spec.modes {
        if !MODES.contains(&m.as_str()) {
            conflict(
                &mut out,
                format!("mode \"{m}\" is not one of {}", MODES.join(", ")),
            );
        }
    }
    if let Some(n) = spec.stop_category.filter(|n| *n > 2) {
        conflict(
            &mut out,
            format!("stop category {n} does not exist, use 0, 1 or 2"),
        );
    }
    if !spec.required_pl.trim().is_empty() && spec.pl().is_none() {
        conflict(
            &mut out,
            format!("required PL \"{}\" is not a to e", spec.required_pl),
        );
    }
    if spec.required_sil.is_some_and(|n| !(1..=3).contains(&n)) {
        conflict(&mut out, "required SIL is not 1 to 3".to_owned());
    }
    for (what, v) in [
        ("response time", spec.response_ms),
        ("time to standstill", spec.stop_time_s),
        ("proof test interval", spec.test_interval_months),
        ("mission time", spec.mission_years),
    ] {
        if v.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            conflict(&mut out, format!("{what} must be a positive number"));
        }
    }

    // Spec against the design.
    if let (Some(a), Some(b)) = (spec.stop_category, f.stop_category)
        && a != b
    {
        conflict(
            &mut out,
            format!("the spec says stop category {a}, the function is set to {b}"),
        );
    }
    if spec.stop_category == Some(2) && f.kind == "estop" {
        conflict(
            &mut out,
            "the spec has an emergency stop working as category 2".to_owned(),
        );
    }
    if let (Some(d), Some(t)) = (f.stop_delay_s, spec.stop_time_s)
        && f.stop_category == Some(1)
        && d > t
    {
        conflict(
            &mut out,
            format!("the stop delay {d} s is longer than the {t} s allowed to standstill"),
        );
    }
    if !spec.reset.trim().is_empty() && spec.reset != f.reset {
        conflict(
            &mut out,
            format!(
                "the spec says {} reset, the function is set to {}",
                spec.reset, f.reset
            ),
        );
    }
    if f.restart_on_reset && !spec.restart_on_reset {
        conflict(
            &mut out,
            "the design restarts the machine on reset, the spec does not allow it".to_owned(),
        );
    }
    if f.kind != "other" && spec.restart_on_reset {
        conflict(
            &mut out,
            "a stop function must not restart the machine by itself on reset".to_owned(),
        );
    }
    // Level: the spec value is what the design has to reach.
    if f.sil_route() {
        if let (Some(want), Some(total)) = (
            spec.required_sil.and_then(Sil::from_number),
            &rating.sil_total,
        ) && total.sil < want
        {
            conflict(
                &mut out,
                format!(
                    "the design achieves {} but the spec requires {want}",
                    total.sil
                ),
            );
        }
        if let Some(want) = spec.required_sil.and_then(Sil::from_number)
            && want < rating.required_sil
        {
            conflict(
                &mut out,
                format!(
                    "the spec requires {want}, lower than the {} the risk graph of the function gives",
                    rating.required_sil
                ),
            );
        }
    } else {
        if let (Some(want), Some(total)) = (spec.pl(), &rating.total)
            && total.pl < want
        {
            conflict(
                &mut out,
                format!(
                    "the design achieves {} but the spec requires {want}",
                    total.pl
                ),
            );
        }
        if let Some(want) = spec.pl()
            && want < rating.required
        {
            conflict(
                &mut out,
                format!(
                    "the spec requires {want}, lower than the {} the risk graph of the function gives",
                    rating.required
                ),
            );
        }
    }
    // Response time: the parts add up to what the spec allows.
    if let Some(budget) = spec.response_ms.filter(|v| v.is_finite() && *v > 0.0) {
        let sum = crate::safety_response::sum(project, f);
        match sum.total_ms {
            Some(t) if t > budget => conflict(
                &mut out,
                format!("the parts add up to {t:.0} ms, over the {budget:.0} ms the spec allows"),
            ),
            Some(_) => {}
            None => missing(
                &mut out,
                &format!(
                    "the response time cannot be summed: {} part(s) have no response time",
                    sum.missing.len()
                ),
            ),
        }
    }
    // Inputs and outputs: named devices against the bound blocks.
    for (list, role, what) in [
        (&spec.inputs, Role::Sensor, "input"),
        (&spec.outputs, Role::Actuator, "output"),
    ] {
        let bound = bound_tags(f, role);
        let named: Vec<String> = list.iter().filter(|e| is_tag(e)).map(|e| norm(e)).collect();
        for e in list.iter().filter(|e| is_tag(e)) {
            if find_device(project, e.trim()).is_none() {
                conflict(
                    &mut out,
                    format!("{what} {} is not a device in the project", e.trim()),
                );
            } else if !bound.contains(&norm(e)) {
                conflict(
                    &mut out,
                    format!(
                        "{what} {} is in the spec but not in a {} block of the function",
                        e.trim(),
                        role.label().to_lowercase()
                    ),
                );
            }
        }
        // Only compare the other way once the spec names devices at all.
        if !named.is_empty() {
            for t in bound.iter().filter(|t| !named.contains(t)) {
                conflict(
                    &mut out,
                    format!(
                        "{t} is bound in a {} block but not listed as {what} in the spec",
                        role.label().to_lowercase()
                    ),
                );
            }
        }
    }
    Some(out)
}

/// The spec as plain text lines for the report and "Copy as text".
pub fn lines(spec: &Spec) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    let mut put = |k: &str, val: String| {
        if !val.trim().is_empty() {
            v.push((k.to_owned(), val));
        }
    };
    put("Hazard", spec.hazard.clone());
    put("Trigger", spec.trigger.clone());
    put("Inputs", spec.inputs.join(", "));
    put("Outputs", spec.outputs.join(", "));
    put("Reaction", spec.reaction.clone());
    put("Reaction to a fault", spec.fault_reaction.clone());
    put(
        "Required level",
        match (spec.pl(), spec.required_sil) {
            (Some(p), Some(s)) => format!("{p}, SIL {s}"),
            (Some(p), None) => p.to_string(),
            (None, Some(s)) => format!("SIL {s}"),
            _ => String::new(),
        },
    );
    put(
        "Stop category",
        spec.stop_category
            .map(|c| c.to_string())
            .unwrap_or_default(),
    );
    put(
        "Response time",
        spec.response_ms
            .map(|m| format!("{m} ms"))
            .unwrap_or_default(),
    );
    put(
        "Time to standstill",
        spec.stop_time_s
            .map(|s| format!("{s} s"))
            .unwrap_or_default(),
    );
    put("Reset", {
        if spec.reset.is_empty() {
            String::new()
        } else {
            format!(
                "{}{}",
                spec.reset,
                if spec.restart_on_reset {
                    ", restarts"
                } else {
                    ", no restart"
                }
            )
        }
    });
    put("Modes", spec.modes.join(", "));
    put("Priority", spec.priority.clone());
    put(
        "Proof test interval",
        spec.test_interval_months
            .map(|m| format!("{m} months"))
            .unwrap_or_default(),
    );
    put(
        "Mission time",
        spec.mission_years
            .map(|y| format!("{y} years"))
            .unwrap_or_default(),
    );
    v
}
