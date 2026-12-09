//! Risk estimation for the hazard register (ISO 12100 style risk assessment).
//!
//! A hazard is estimated on four scales: how severe the harm, how often or
//! how long people are exposed, how likely the hazardous event is to happen
//! and how well it can be avoided. The sum of the last three is a class; the
//! class against the severity gives the risk level and the integrity a
//! control measure has to reach (a SIL, or "other measures" when no safety
//! function is required). The same four answers also give the risk graph of
//! ISO 13849-1 (required PL).
//!
//! **Estimate, not a verdict.** The scales and the table follow the common
//! method of IEC 62061 Annex A in the author's own words and must be
//! confirmed in a licensed edition. A risk assessment is a judgement by a
//! competent person; the numbers only support it.

use std::fmt;

use crate::pl::{Frequency, PerformanceLevel, Probability, Severity, required_pl};
use crate::sil::Sil;

/// Printed wherever an estimate is shown.
pub const RISK_DISCLAIMER: &str = "Estimate only. The scales and the table follow the common method of IEC 62061 Annex A in own words; confirm them in a licensed edition. A risk assessment is a judgement by a competent person, not a calculation.";

/// The four answers for one hazard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    /// Severity of the harm, 1 (reversible, first aid) to 4 (death or
    /// permanent loss of eyes or arms).
    pub severity: u8,
    /// Exposure, 1 (less than once a year) to 5 (more than once an hour).
    pub exposure: u8,
    /// Probability of the hazardous event, 1 (negligible) to 5 (very high).
    pub occurrence: u8,
    /// Possibility of avoiding the harm: 1 (likely), 3 (possible), 5
    /// (impossible).
    pub avoidance: u8,
}

/// What the estimate asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Requirement {
    /// Risk is already low; nothing more is needed.
    Nothing,
    /// Reduce by other measures; a safety function is not required.
    OtherMeasures,
    /// A safety function of at least this integrity (1 to 3).
    Sil(u8),
}

/// Risk level shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RiskLevel {
    Negligible,
    Low,
    Medium,
    High,
    VeryHigh,
}

impl RiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Negligible => "Negligible",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::VeryHigh => "Very high",
        }
    }

    /// Risk that is acceptable without further reduction.
    pub fn acceptable(self) -> bool {
        self <= Self::Low
    }
}

impl fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl Requirement {
    pub fn level(self) -> RiskLevel {
        match self {
            Self::Nothing => RiskLevel::Negligible,
            Self::OtherMeasures => RiskLevel::Low,
            Self::Sil(1) => RiskLevel::Medium,
            Self::Sil(2) => RiskLevel::High,
            Self::Sil(_) => RiskLevel::VeryHigh,
        }
    }

    /// The required SIL; 0 when no safety function is asked for.
    pub fn sil_number(self) -> u8 {
        match self {
            Self::Sil(n) => n,
            _ => 0,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Nothing => "none".into(),
            Self::OtherMeasures => "other measures".into(),
            Self::Sil(n) => format!("SIL {n}"),
        }
    }
}

/// Rows are severity 1 to 4; columns are the class bands 3-4, 5-7, 8-10,
/// 11-13 and 14-15.
const TABLE: [[Requirement; 5]; 4] = {
    use Requirement::{Nothing as N, OtherMeasures as O, Sil};
    [
        [N, N, O, Sil(1), Sil(2)],
        [N, O, Sil(1), Sil(2), Sil(3)],
        [O, Sil(1), Sil(2), Sil(3), Sil(3)],
        [Sil(2), Sil(2), Sil(3), Sil(3), Sil(3)],
    ]
};

impl Estimate {
    /// An estimate with every scale at its lowest value.
    pub const LOWEST: Estimate = Estimate {
        severity: 1,
        exposure: 1,
        occurrence: 1,
        avoidance: 1,
    };

    /// Whether every answer is on its scale.
    pub fn valid(&self) -> bool {
        (1..=4).contains(&self.severity)
            && (1..=5).contains(&self.exposure)
            && (1..=5).contains(&self.occurrence)
            && matches!(self.avoidance, 1 | 3 | 5)
    }

    /// Sum of exposure, occurrence and avoidance, 3 to 15 for a valid estimate.
    pub fn class(&self) -> u8 {
        self.exposure + self.occurrence + self.avoidance
    }

    /// What the estimate asks for. Answers off their scale are clamped.
    pub fn requirement(&self) -> Requirement {
        let row = usize::from(self.severity.clamp(1, 4)) - 1;
        let class =
            (self.exposure.clamp(1, 5) + self.occurrence.clamp(1, 5) + self.avoidance.clamp(1, 5))
                .clamp(3, 15);
        let col = match class {
            3..=4 => 0,
            5..=7 => 1,
            8..=10 => 2,
            11..=13 => 3,
            _ => 4,
        };
        TABLE[row][col]
    }

    pub fn level(&self) -> RiskLevel {
        self.requirement().level()
    }

    /// The required SIL as a [`Sil`] (`None` when no safety function is
    /// required).
    pub fn required_sil(&self) -> Sil {
        Sil::from_number(self.requirement().sil_number()).unwrap_or(Sil::None)
    }

    /// The risk graph of ISO 13849-1 filled from the same answers: serious
    /// harm is severity 3 or 4, frequent exposure is 4 or 5, and avoidance is
    /// scarcely possible only when it is impossible. The probability of the
    /// hazardous event is not part of that graph.
    pub fn graph(&self) -> (Severity, Frequency, Probability) {
        (
            if self.severity >= 3 {
                Severity::S2
            } else {
                Severity::S1
            },
            if self.exposure >= 4 {
                Frequency::F2
            } else {
                Frequency::F1
            },
            if self.avoidance >= 5 {
                Probability::P2
            } else {
                Probability::P1
            },
        )
    }

    pub fn required_pl(&self) -> PerformanceLevel {
        let (s, f, p) = self.graph();
        required_pl(s, f, p)
    }
}

/// Label of a severity answer.
pub fn severity_label(n: u8) -> &'static str {
    match n {
        1 => "Minor, reversible",
        2 => "Significant, reversible",
        3 => "Serious, irreversible",
        _ => "Death or permanent loss",
    }
}

/// Label of an exposure answer.
pub fn exposure_label(n: u8) -> &'static str {
    match n {
        1 => "Less than yearly",
        2 => "Yearly to monthly",
        3 => "Monthly to daily",
        4 => "Daily to hourly",
        _ => "More than hourly",
    }
}

/// Label of an occurrence answer.
pub fn occurrence_label(n: u8) -> &'static str {
    match n {
        1 => "Negligible",
        2 => "Rare",
        3 => "Possible",
        4 => "Likely",
        _ => "Very likely",
    }
}

/// Label of an avoidance answer.
pub fn avoidance_label(n: u8) -> &'static str {
    match n {
        1 => "Likely",
        3 => "Possible",
        _ => "Impossible",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(s: u8, f: u8, w: u8, a: u8) -> Estimate {
        Estimate {
            severity: s,
            exposure: f,
            occurrence: w,
            avoidance: a,
        }
    }

    #[test]
    fn corners_of_the_table() {
        assert_eq!(e(1, 1, 1, 1).requirement(), Requirement::Nothing);
        assert_eq!(e(4, 5, 5, 5).requirement(), Requirement::Sil(3));
        assert_eq!(e(4, 1, 1, 1).requirement(), Requirement::Sil(2));
        assert_eq!(e(1, 5, 5, 5).requirement(), Requirement::Sil(2));
    }

    #[test]
    fn requirement_never_falls_as_any_answer_rises() {
        for s in 1..=4 {
            for f in 1..=5 {
                for w in 1..=5 {
                    for a in [1, 3, 5] {
                        let r = e(s, f, w, a).requirement();
                        if s < 4 {
                            assert!(e(s + 1, f, w, a).requirement() >= r);
                        }
                        if f < 5 {
                            assert!(e(s, f + 1, w, a).requirement() >= r);
                        }
                        if w < 5 {
                            assert!(e(s, f, w + 1, a).requirement() >= r);
                        }
                        if a < 5 {
                            assert!(e(s, f, w, a + 2).requirement() >= r);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn class_bands_are_on_the_edges() {
        // Severity 3 starts at other measures in the lowest band and moves
        // up one level per band.
        assert_eq!(e(3, 1, 1, 1).requirement(), Requirement::OtherMeasures);
        assert_eq!(e(3, 1, 1, 3).requirement(), Requirement::Sil(1));
        assert_eq!(e(3, 4, 4, 3).requirement(), Requirement::Sil(3));
    }

    #[test]
    fn graph_maps_the_same_answers() {
        let g = e(4, 5, 3, 5);
        assert_eq!(g.required_pl(), PerformanceLevel::E);
        assert_eq!(e(2, 1, 5, 1).required_pl(), PerformanceLevel::A);
        assert_eq!(e(3, 1, 1, 1).required_pl(), PerformanceLevel::C);
    }

    #[test]
    fn levels_follow_the_requirement() {
        assert!(e(1, 1, 1, 1).level().acceptable());
        assert!(!e(4, 5, 5, 5).level().acceptable());
        assert_eq!(e(4, 5, 5, 5).level(), RiskLevel::VeryHigh);
    }

    #[test]
    fn validity() {
        assert!(e(4, 5, 5, 5).valid());
        assert!(!e(0, 1, 1, 1).valid());
        assert!(!e(1, 1, 1, 2).valid());
        // Off-scale answers do not panic.
        let _ = e(9, 9, 9, 9).requirement();
    }
}
