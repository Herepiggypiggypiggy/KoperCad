//! The built-in protective devices against the short-circuit current at
//! their place (IEC 60947-2 clause 4.3 and Annex A, IEC 61439-1 10.6 and
//! 9.3.4).
//!
//! Icu is the ultimate breaking capacity and is already checked, with
//! back-up protection, by the protection chain analysis
//! (`protection::coordination`); its verdict is carried here as a row
//! status. This module adds what that analysis leaves open:
//!
//! * **Ics**, the service breaking capacity: above it the device breaks the
//!   fault but may need replacing.
//! * **Icm**, the making capacity, against the peak of the current.
//! * **Icw** of a device with a delayed release (utilisation category B):
//!   above it the delay cannot be relied on.
//! * **The Ics/Icu ratio** entered: ratings come in fixed ratios of Icu, an
//!   entry off the ratio is a typing error or a different standard.
//! * The utilisation category not stated.

use crate::Severity;
use crate::protection::feeder::Origin;
use crate::protection::model::{self, ProjectDevice, Study};
use novo_core::Project;

use super::short_circuit::peak_factor;

/// Which rule a finding is from; the key is stable (waivers use it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    Icu,
    Ics,
    IcsRatio,
    Icm,
    Icw,
    Category,
    Disconnection,
}

impl Rule {
    pub fn key(self) -> &'static str {
        match self {
            Rule::Icu => "assembly.breaker_icu",
            Rule::Ics => "assembly.breaker_ics",
            Rule::IcsRatio => "assembly.breaker_ics_ratio",
            Rule::Icm => "assembly.breaker_icm",
            Rule::Icw => "assembly.breaker_icw",
            Rule::Category => "assembly.breaker_category",
            Rule::Disconnection => "assembly.breaker_disconnection",
        }
    }
}

/// The ratios of Ics to Icu a device is rated with (percent).
pub const ICS_RATIOS: [f64; 4] = [25.0, 50.0, 75.0, 100.0];

/// Smallest short-time withstand of a category B device, kA (IEC 60947-2
/// Table 3, own reading, check against the owned edition).
pub fn min_icw_ka(rated_a: f64) -> f64 {
    if rated_a > 2500.0 {
        30.0
    } else {
        (12.0 * rated_a / 1000.0).max(5.0)
    }
}

/// One device and the values to weigh.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub tag: String,
    /// Rated current, A.
    pub rated_a: f64,
    /// kA; `None` when not entered.
    pub icu_ka: Option<f64>,
    pub ics_ka: Option<f64>,
    pub icm_ka: Option<f64>,
    pub icw_ka: Option<f64>,
    /// `A` or `B`; `None` when not entered.
    pub category: Option<String>,
    /// Whether the device has a delayed (short-time) release.
    pub delayed: bool,
    /// Prospective current at the device, kA.
    pub ik_ka: Option<f64>,
    /// `true` when `ik_ka` is the value at the supply used for every device
    /// (the greatest in the system, so a safe side value).
    pub ik_at_supply: bool,
    /// Smallest prospective current at the device, kA (phase to phase,
    /// weakest source, hot conductors), when calculated.
    pub ik_min_ka: Option<f64>,
    /// Smallest single-phase earth-fault current at the device, kA, when the
    /// protective conductors on the way are known.
    pub ik_earth_min_ka: Option<f64>,
    /// Part of `ik_ka` fed back by motors behind the device, kA.
    pub motor_ka: Option<f64>,
    /// Slowest time the device takes to clear an earth fault at its own
    /// terminals, s (from its trip band; infinite when it may not trip).
    pub clear_s: Option<f64>,
    /// Longest disconnection time allowed there (IEC 60364-4-41), s.
    pub clear_limit_s: Option<f64>,
    /// How the value was found: `typed`, `supply`, `calculated` or empty.
    pub ik_how: String,
    /// Pairs of devices on the way without cable data.
    pub ik_gaps: Vec<String>,
    /// Whether this is a breaker (Ics, Icm, categories apply), not a fuse.
    pub breaker: bool,
    /// Carried verdict of the Icu check with back-up protection.
    pub icu_ok: Option<bool>,
}

/// One finding.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    pub severity: Severity,
    pub tag: String,
    pub message: String,
}

/// Checks the rows.
pub fn check(rows: &[Row]) -> Vec<Finding> {
    let mut out = Vec::new();
    for r in rows {
        let mut add = |rule, severity, message: String| {
            out.push(Finding {
                rule,
                severity,
                tag: r.tag.clone(),
                message,
            })
        };
        let where_ = if r.ik_at_supply {
            "the prospective current at the supply"
        } else if r.ik_how == "calculated" {
            "the prospective current at the device (estimate, from the supply and the cable)"
        } else {
            "the prospective current at the device"
        };
        let ik = r.ik_ka.filter(|k| *k > 0.0);
        if r.breaker {
            if let (Some(ics), Some(icu)) = (r.ics_ka, r.icu_ka) {
                if ics > icu {
                    add(
                        Rule::IcsRatio,
                        Severity::Error,
                        format!(
                            "Ics {} kA is above Icu {} kA",
                            super::num(ics),
                            super::num(icu)
                        ),
                    );
                } else if r.category.as_deref() == Some("B") && ics / icu * 100.0 < 49.0 {
                    add(
                        Rule::IcsRatio,
                        Severity::Warning,
                        format!(
                            "Ics is {} % of Icu, category B starts at 50 %",
                            super::num(ics / icu * 100.0)
                        ),
                    );
                } else if !ICS_RATIOS
                    .iter()
                    .any(|p| (ics / icu * 100.0 - p).abs() < 1.0)
                {
                    add(
                        Rule::IcsRatio,
                        Severity::Info,
                        format!(
                            "Ics is {} % of Icu, ratings come in 25, 50, 75 or 100 %: check the entry",
                            super::num(ics / icu * 100.0)
                        ),
                    );
                }
            }
            if let (Some(ik), Some(ics)) = (ik, r.ics_ka)
                && ik > ics
                && r.icu_ka.is_none_or(|icu| ik <= icu)
            {
                add(
                    Rule::Ics,
                    Severity::Warning,
                    format!(
                        "{where_} is {} kA, above the service breaking capacity Ics {} kA: it breaks the fault but may need replacing afterwards",
                        super::num(ik),
                        super::num(ics)
                    ),
                );
            }
            if ik.is_some() && r.ics_ka.is_none() && r.icu_ka.is_some() {
                add(
                    Rule::Ics,
                    Severity::Info,
                    "Ics not entered, the service capacity is not checked".into(),
                );
            }
            if let (Some(ik), Some(icm)) = (ik, r.icm_ka) {
                let peak = ik * peak_factor(ik).1;
                if peak > icm {
                    add(
                        Rule::Icm,
                        Severity::Error,
                        format!(
                            "the peak of {} kA ({} kA times {}) is above the making capacity Icm {} kA",
                            super::num(peak),
                            super::num(ik),
                            super::num(peak_factor(ik).1),
                            super::num(icm)
                        ),
                    );
                }
            }
            if r.delayed {
                match (ik, r.icw_ka) {
                    (Some(ik), Some(icw)) if ik > icw => add(
                        Rule::Icw,
                        Severity::Error,
                        format!(
                            "{where_} is {} kA, above the short-time withstand Icw {} kA: the delay cannot be relied on",
                            super::num(ik),
                            super::num(icw)
                        ),
                    ),
                    (Some(_), Some(icw)) if icw < min_icw_ka(r.rated_a) => add(
                        Rule::Icw,
                        Severity::Warning,
                        format!(
                            "Icw {} kA is below the {} kA a category B device needs (the greater of 12 times In and 5 kA, 30 kA above 2500 A)",
                            super::num(icw),
                            super::num(min_icw_ka(r.rated_a))
                        ),
                    ),
                    (Some(_), None) => add(
                        Rule::Icw,
                        Severity::Warning,
                        "the release has a delay but Icw is not entered".into(),
                    ),
                    _ => {}
                }
                if r.category.as_deref() == Some("A") {
                    add(
                        Rule::Category,
                        Severity::Warning,
                        "category A has no short-time withstand rating, yet the release is delayed"
                            .into(),
                    );
                }
            } else if r.category.is_none() && r.rated_a > 63.0 {
                add(
                    Rule::Category,
                    Severity::Info,
                    "utilisation category not entered (A: no delay, B: with short-time withstand)"
                        .into(),
                );
            }
        }
        if let (Some(t), Some(limit)) = (r.clear_s, r.clear_limit_s)
            && t > limit
        {
            add(
                Rule::Disconnection,
                Severity::Warning,
                if t.is_finite() {
                    format!(
                        "an earth fault at the device's own terminals is cleared within {} s, above the {} s allowed (TN system assumed, estimate from the trip band); a fault further out is slower",
                        super::num(t),
                        super::num(limit)
                    )
                } else {
                    format!(
                        "the device is not certain to clear an earth fault at its own terminals within the {} s allowed (TN system assumed, estimate from the trip band)",
                        super::num(limit)
                    )
                },
            );
        }
        if let (Some(false), Some(ik), Some(icu)) = (r.icu_ok, ik, r.icu_ka) {
            add(
                Rule::Icu,
                Severity::Error,
                format!(
                    "{where_} is {} kA, above Icu {} kA and back-up protection is not proven",
                    super::num(ik),
                    super::num(icu)
                ),
            );
        }
    }
    out
}

fn num_prop(project: &Project, d: &ProjectDevice, key: &str) -> Option<f64> {
    model::lookup(project, d.id, |p| model::number(p, key)).filter(|v| *v > 0.0)
}

fn text_prop(project: &Project, d: &ProjectDevice, key: &str) -> Option<String> {
    model::lookup(project, d.id, |p| model::text(p, key))
}

/// The rows of the project's protective devices: Icu from the study, the
/// other ratings from the device or its part (`ics_ka`, `icm_ka`, `icw_ka`,
/// `utilisation_category`, `ik_ka` for the current at the device, else the
/// supply value).
pub fn rows(
    project: &Project,
    study: &Study,
    icu_ok: &dyn Fn(&ProjectDevice) -> Option<bool>,
) -> Vec<Row> {
    let points = study.points();
    study
        .devices
        .iter()
        .zip(points)
        .enumerate()
        .map(|(i, (d, pt))| {
            let timed = pt
                .earth_min_ka
                .and_then(|k| study.disconnection(i, k * 1000.0));
            let breaker = matches!(
                d.kind,
                model::DeviceType::Mcb | model::DeviceType::MotorBreaker
            );
            let icw = num_prop(project, d, "icw_ka");
            Row {
                tag: d.tag.clone(),
                rated_a: d.device.rated_a(),
                icu_ka: d
                    .device
                    .icu_a
                    .is_finite()
                    .then_some(d.device.icu_a / 1000.0),
                ics_ka: num_prop(project, d, "ics_ka"),
                icm_ka: num_prop(project, d, "icm_ka"),
                icw_ka: icw,
                category: text_prop(project, d, "utilisation_category")
                    .map(|t| t.trim().to_ascii_uppercase()),
                delayed: icw.is_some()
                    || text_prop(project, d, "utilisation_category")
                        .is_some_and(|t| t.trim().eq_ignore_ascii_case("B")),
                ik_ka: pt.max_ka,
                ik_at_supply: pt.at_supply(),
                ik_min_ka: pt.min_ka,
                ik_earth_min_ka: pt.earth_min_ka,
                motor_ka: pt.motor_ka,
                clear_s: timed.map(|t| t.slowest_s),
                clear_limit_s: timed.map(|t| t.limit_s),
                ik_how: match &pt.origin {
                    Origin::Typed => "typed",
                    Origin::Supply => "supply",
                    Origin::Calculated { .. } => "calculated",
                    Origin::Unknown => "",
                }
                .to_string(),
                ik_gaps: match pt.origin {
                    Origin::Calculated { gaps, .. } => gaps,
                    _ => Vec::new(),
                },
                breaker,
                icu_ok: icu_ok(d),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Row {
        Row {
            tag: "-Q1".into(),
            rated_a: 16.0,
            icu_ka: Some(10.0),
            ik_ka: Some(8.0),
            breaker: true,
            ..Row::default()
        }
    }

    fn rules(rows: &[Row]) -> Vec<(Rule, Severity)> {
        check(rows)
            .into_iter()
            .map(|f| (f.rule, f.severity))
            .collect()
    }

    #[test]
    fn ics_below_current_warns_but_icu_covers() {
        let mut r = row();
        r.ics_ka = Some(5.0);
        assert_eq!(rules(&[r.clone()]), vec![(Rule::Ics, Severity::Warning)]);
        r.ics_ka = Some(10.0);
        assert!(rules(&[r]).is_empty());
    }

    #[test]
    fn ics_ratio_and_above_icu() {
        let mut r = row();
        r.ik_ka = Some(2.0);
        r.ics_ka = Some(6.0);
        assert_eq!(rules(&[r.clone()]), vec![(Rule::IcsRatio, Severity::Info)]);
        r.ics_ka = Some(7.5);
        assert!(rules(&[r.clone()]).is_empty());
        r.ics_ka = Some(12.0);
        assert!(rules(&[r]).contains(&(Rule::IcsRatio, Severity::Error)));
    }

    #[test]
    fn making_capacity_against_peak() {
        let mut r = row();
        r.ics_ka = Some(10.0);
        r.ik_ka = Some(8.0); // n = 1.7, peak 13.6
        r.icm_ka = Some(13.0);
        assert_eq!(rules(&[r.clone()]), vec![(Rule::Icm, Severity::Error)]);
        r.icm_ka = Some(14.0);
        assert!(rules(&[r]).is_empty());
    }

    #[test]
    fn delayed_release_needs_icw() {
        let mut r = row();
        r.ics_ka = Some(10.0);
        r.delayed = true;
        r.rated_a = 250.0;
        assert_eq!(rules(&[r.clone()]), vec![(Rule::Icw, Severity::Warning)]);
        r.icw_ka = Some(5.0);
        assert_eq!(rules(&[r.clone()]), vec![(Rule::Icw, Severity::Error)]);
        r.icw_ka = Some(10.0);
        assert!(rules(&[r.clone()]).is_empty());
        r.category = Some("A".into());
        assert_eq!(rules(&[r]), vec![(Rule::Category, Severity::Warning)]);
    }

    #[test]
    fn category_b_minimums() {
        assert_eq!(min_icw_ka(100.0), 5.0);
        assert!((min_icw_ka(630.0) - 7.56).abs() < 1e-9);
        assert_eq!(min_icw_ka(3200.0), 30.0);
        let mut r = row();
        r.rated_a = 630.0;
        r.icu_ka = Some(50.0);
        r.ik_ka = Some(6.0);
        r.ics_ka = Some(50.0);
        r.delayed = true;
        r.category = Some("B".into());
        r.icw_ka = Some(7.0);
        assert_eq!(rules(&[r.clone()]), vec![(Rule::Icw, Severity::Warning)]);
        r.icw_ka = Some(8.0);
        assert!(rules(&[r.clone()]).is_empty());
        r.ics_ka = Some(20.0);
        assert_eq!(rules(&[r]), vec![(Rule::IcsRatio, Severity::Warning)]);
    }

    #[test]
    fn fuse_gets_no_breaker_rules() {
        let mut r = row();
        r.breaker = false;
        r.ik_ka = Some(50.0);
        r.icu_ka = Some(100.0);
        r.ics_ka = Some(1.0);
        assert!(rules(&[r]).is_empty());
    }

    #[test]
    fn carried_icu_verdict() {
        let mut r = row();
        r.ics_ka = Some(10.0);
        r.ik_ka = Some(12.0);
        r.icu_ok = Some(false);
        assert!(rules(&[r]).contains(&(Rule::Icu, Severity::Error)));
    }
}
