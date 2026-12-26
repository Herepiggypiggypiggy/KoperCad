//! Subsystem model: category, MTTFd, DC, CCF, PFHd and combination.

use crate::components::{Component, channel_mttfd};
use crate::pl::PerformanceLevel;

pub const HOURS_PER_YEAR: f64 = 8760.0;
/// Proof test / mission time T_M in hours (20 years, ISO 13849-1).
pub(crate) const MISSION_H: f64 = 175_200.0;
/// Mean repair/diagnostic reaction time used in the model (hours).
const MTTR_H: f64 = 8.0;
/// Common cause factor with a passed CCF score.
const BETA: f64 = 0.02;
/// Common cause factor when the CCF score is below 65 (not allowed for cat 2 to 4).
const BETA_FAILED: f64 = 0.1;
/// Required CCF score for categories 2, 3 and 4.
pub const CCF_REQUIRED: u32 = 65;
/// MTTFd per channel is capped at 100 years (categories B to 3).
const MTTFD_CAP: f64 = 100.0;
/// Category 4 may use up to 2500 years per channel: ISO 13849-1:2023 (confirm in a licensed copy;
/// no clause number verified, the research notes only cite IFA guidance).
const MTTFD_CAP_CAT4: f64 = 2500.0;
/// Calibration of the two-channel closed form to the published worked examples of
/// IFA Report 2/2017 (examples 17, 21 and 22): the plain
/// common-cause form is about 1.27 times too small, the previous form was about
/// 1.5 times too large at low diagnostic coverage.
const UNDETECTED_K: f64 = 1.27;

/// Designated architecture category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    B,
    C1,
    C2,
    C3,
    C4,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Self::B => "B",
            Self::C1 => "1",
            Self::C2 => "2",
            Self::C3 => "3",
            Self::C4 => "4",
        }
    }

    /// Highest PL the category can support.
    pub fn max_pl(self) -> PerformanceLevel {
        match self {
            Self::B => PerformanceLevel::B,
            Self::C1 => PerformanceLevel::C,
            Self::C2 => PerformanceLevel::D,
            // Table 6 of ISO 13849-1:2016 has no PL e for category 3, only for 4.
            Self::C3 => PerformanceLevel::D,
            Self::C4 => PerformanceLevel::E,
        }
    }
}

/// MTTFd level of a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mttfd {
    Low,
    Medium,
    High,
}

impl Mttfd {
    pub fn from_years(y: f64) -> Option<Self> {
        if y < 3.0 {
            None
        } else if y < 10.0 {
            Some(Self::Low)
        } else if y < 30.0 {
            Some(Self::Medium)
        } else {
            Some(Self::High)
        }
    }
}

/// Average diagnostic coverage level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dc {
    None,
    Low,
    Medium,
    High,
}

impl Dc {
    pub fn from_percent(p: f64) -> Self {
        if p >= 99.0 {
            Self::High
        } else if p >= 90.0 {
            Self::Medium
        } else if p >= 60.0 {
            Self::Low
        } else {
            Self::None
        }
    }
}

/// Table 6 of ISO 13849-1:2016: the PL a category reaches for a DCavg band and an MTTFd band.
///
/// `None` is an empty cell of the table (no PL can be claimed there). The table has no column
/// for MTTFd high in category B, none for DCavg high in categories 2 and 3, and none for DCavg none in categories 2 to 4 (those
/// need at least low); a higher DCavg than the last column uses that last column, never a better
/// row than the table gives. Category 4 only exists with DCavg high.
pub fn table6_pl(category: Category, dc: Dc, mttfd: Mttfd) -> Option<PerformanceLevel> {
    use PerformanceLevel::{A, B, C, D, E};
    let col = match mttfd {
        Mttfd::Low => 0,
        Mttfd::Medium => 1,
        Mttfd::High => 2,
    };
    let row: [Option<PerformanceLevel>; 3] = match (category, dc) {
        // Category B is for low to medium MTTFd: a better part uses the last column.
        (Category::B, Dc::None) => [Some(A), Some(B), Some(B)],
        (Category::C1, Dc::None) => [None, None, Some(C)],
        (Category::C2, Dc::Low) => [Some(A), Some(B), Some(C)],
        (Category::C2, Dc::Medium | Dc::High) => [Some(B), Some(C), Some(D)],
        (Category::C3, Dc::Low) => [Some(B), Some(C), Some(D)],
        (Category::C3, Dc::Medium | Dc::High) => [Some(C), Some(D), Some(D)],
        (Category::C4, Dc::High) => [None, None, Some(E)],
        _ => [None, None, None],
    };
    row[col]
}

/// Table K.1 of ISO 13849-1:2016 (Annex K): PFHd in 1/h for the values this build holds, which
/// are the 47 and 100 year rows of the table. DCavg low is 60 %, medium 90 %, high 99 %.
/// (category, DCavg percent, MTTFd years, PFHd).
const TABLE_K1: &[(Category, f64, f64, f64)] = &[
    (Category::C1, 0.0, 47.0, 2.43e-6),
    (Category::C2, 60.0, 47.0, 1.24e-6),
    (Category::C2, 90.0, 47.0, 6.49e-7),
    (Category::C3, 60.0, 47.0, 3.35e-7),
    (Category::C3, 90.0, 47.0, 1.34e-7),
    (Category::C4, 99.0, 47.0, 5.76e-8),
    (Category::C1, 0.0, 100.0, 1.14e-6),
    (Category::C2, 60.0, 100.0, 5.28e-7),
    (Category::C2, 90.0, 100.0, 2.29e-7),
    (Category::C3, 60.0, 100.0, 1.01e-7),
    (Category::C3, 90.0, 100.0, 4.29e-8),
    (Category::C4, 99.0, 100.0, 2.47e-8),
];

/// PFHd from Table K.1 when the inputs are exactly a cell this build holds (the norm's own
/// DCavg of 60, 90 or 99 percent and 47 or 100 years of MTTFd); otherwise `None`.
pub fn table_k1_pfhd(category: Category, dc_percent: f64, mttfd_years: f64) -> Option<f64> {
    TABLE_K1
        .iter()
        .find(|(c, dc, years, _)| {
            *c == category && (dc - dc_percent).abs() < 0.05 && (years - mttfd_years).abs() < 0.05
        })
        .map(|(_, _, _, pfhd)| *pfhd)
}

/// A finding about a subsystem (shown as a Problem by the UI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
}

/// One safety subsystem (sensor, logic or actuator part of a function).
#[derive(Debug, Clone, PartialEq)]
pub struct Subsystem {
    pub name: String,
    pub category: Category,
    /// Parts of channel 1.
    pub channel1: Vec<Component>,
    /// Parts of channel 2 (cat 3, 4 and the test channel of cat 2); empty means identical to channel 1.
    pub channel2: Vec<Component>,
    /// DCavg in percent (fold per-part values with [`dc_avg`]).
    pub dc_avg_percent: f64,
    /// CCF score out of 100 (65 needed for categories 2 to 4).
    pub ccf_score: u32,
}

/// Weighted DCavg in percent from `(mttfd_years, dc_percent)` of each part.
pub fn dc_avg(parts: &[(f64, f64)]) -> f64 {
    let denom: f64 = parts.iter().map(|(m, _)| 1.0 / m).sum();
    if denom <= 0.0 {
        return 0.0;
    }
    parts.iter().map(|(m, dc)| dc / m).sum::<f64>() / denom
}

/// Result of a subsystem calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct SubsystemResult {
    pub mttfd_years: f64,
    pub mttfd_level: Option<Mttfd>,
    pub dc: Dc,
    pub pfhd: f64,
    /// True when `pfhd` is the value of Table K.1 of ISO 13849-1, false when it is the closed-form
    /// estimate (the table is only held for the 47 and 100 year rows).
    pub pfhd_from_table: bool,
    /// PL from PFHd alone.
    pub pl_from_pfhd: PerformanceLevel,
    /// PL after applying the category limit and requirement checks.
    pub pl: PerformanceLevel,
    pub problems: Vec<Problem>,
}

impl Subsystem {
    pub fn calculate(&self) -> SubsystemResult {
        let mut problems = Vec::new();
        let m1 = channel_mttfd(&self.channel1);
        let m2 = if self.channel2.is_empty() {
            m1
        } else {
            channel_mttfd(&self.channel2)
        };
        // Symmetrisation for two unequal channels (ISO 13849-1 annex D.2).
        // Each channel is capped first, then the two are symmetrised (IFA Report
        // 2/2017 examples 17 and 18 give 68.9 and 70 years, not 100).
        let cap = if self.category == Category::C4 {
            MTTFD_CAP_CAT4
        } else {
            MTTFD_CAP
        };
        let (m1, m2) = (m1.min(cap), m2.min(cap));
        let m = match self.category {
            Category::C3 | Category::C4 => {
                if (m1 - m2).abs() < f64::EPSILON {
                    m1
                } else {
                    2.0 / 3.0 * (m1 + m2 - 1.0 / (1.0 / m1 + 1.0 / m2))
                }
            }
            _ => m1,
        };
        let level = Mttfd::from_years(m);
        // Categories B and 1 take no credit for diagnostics (ISO 13849-1 6.2.3 and 6.2.4, Table 6
        // has only the DCavg "none" row for them): whatever DCavg is typed there is left out.
        let dc_avg = if matches!(self.category, Category::B | Category::C1) {
            0.0
        } else {
            self.dc_avg_percent
        };
        let dc = Dc::from_percent(dc_avg);
        if level.is_none() {
            problems.push(Problem {
                message: format!("MTTFd {m:.1} years is below 3 years: not allowed"),
            });
        }
        let ccf_ok = self.ccf_score >= CCF_REQUIRED;
        let needs_ccf = matches!(self.category, Category::C2 | Category::C3 | Category::C4);
        if needs_ccf && !ccf_ok {
            problems.push(Problem {
                message: format!(
                    "CCF score {} is below the required {CCF_REQUIRED}",
                    self.ccf_score
                ),
            });
        }
        match self.category {
            Category::C2 if dc < Dc::Low => problems.push(Problem {
                message: "category 2 needs DCavg of at least low (60 percent)".into(),
            }),
            Category::C3 if dc < Dc::Low => problems.push(Problem {
                message: "category 3 needs DCavg of at least low (60 percent)".into(),
            }),
            Category::C4 if dc < Dc::High => problems.push(Problem {
                message: "category 4 needs DCavg high (99 percent)".into(),
            }),
            _ => {}
        }
        if self.category == Category::C1 && level != Some(Mttfd::High) {
            problems.push(Problem {
                message: "category 1 needs high MTTFd (30 years or more)".into(),
            });
        }

        // At most one dangerous failure per hour: an MTTFd of 0 would
        // otherwise print a rate of 1e7 per hour (hardware test LSC-11).
        let table_pfhd = if ccf_ok || !needs_ccf {
            table_k1_pfhd(self.category, dc_avg, m)
        } else {
            None
        };
        let pfhd = table_pfhd
            .unwrap_or_else(|| {
                pfhd_model(self.category, m, (dc_avg / 100.0).clamp(0.0, 0.999), ccf_ok)
            })
            .min(1.0);
        let pl_from_pfhd = PerformanceLevel::from_pfhd(pfhd);
        let mut pl = pl_from_pfhd.min(self.category.max_pl());
        // Table 6 governs: the PL never exceeds the cell for the category, DCavg and MTTFd bands.
        if let Some(level) = level {
            match table6_pl(self.category, dc, level) {
                Some(cell) => pl = pl.min(cell),
                None if problems.is_empty() => problems.push(Problem {
                    message: format!(
                        "ISO 13849-1 Table 6 has no PL for category {} with DCavg {} and {} MTTFd",
                        self.category.label(),
                        dc_label(dc),
                        mttfd_label(level)
                    ),
                }),
                None => {}
            }
        }
        if !problems.is_empty() {
            pl = PerformanceLevel::None;
        }
        SubsystemResult {
            mttfd_years: m,
            mttfd_level: level,
            dc,
            pfhd,
            pfhd_from_table: table_pfhd.is_some(),
            pl_from_pfhd,
            pl,
            problems,
        }
    }
}

fn dc_label(dc: Dc) -> &'static str {
    match dc {
        Dc::None => "none",
        Dc::Low => "low",
        Dc::Medium => "medium",
        Dc::High => "high",
    }
}

fn mttfd_label(m: Mttfd) -> &'static str {
    match m {
        Mttfd::Low => "low",
        Mttfd::Medium => "medium",
        Mttfd::High => "high",
    }
}

/// Closed-form PFHd estimate in 1/h.
///
/// B and 1: single channel, `1/(MTTFd * 8760)`. Categories 3 and 4: two channels
/// with diagnostics and common cause; categories 2: single channel with test
/// channel, undetected fraction of the dangerous failure rate.
fn pfhd_model(cat: Category, mttfd_years: f64, dc: f64, ccf_ok: bool) -> f64 {
    let lambda_d = 1.0 / (mttfd_years * HOURS_PER_YEAR);
    match cat {
        Category::B | Category::C1 => lambda_d,
        Category::C2 => lambda_d * (1.0 - dc),
        Category::C3 | Category::C4 => {
            let beta = if ccf_ok { BETA } else { BETA_FAILED };
            // Mean time a channel stays dangerous before it is noticed or repaired.
            let t_ce = (1.0 - dc) * (MISSION_H / 2.0 + MTTR_H) + dc * MTTR_H;
            UNDETECTED_K * (1.0 - beta).powi(2) * lambda_d * lambda_d * t_ce + beta * lambda_d
        }
    }
}

/// Combined result of several subsystems.
#[derive(Debug, Clone, PartialEq)]
pub struct Combined {
    pub pfhd: f64,
    pub pl: PerformanceLevel,
}

/// Series combination: PFHd values add; the lowest subsystem PL still limits the result
/// (ISO 13849-1 section 6.3).
pub fn combine_series(parts: &[SubsystemResult]) -> Combined {
    let pfhd: f64 = parts.iter().map(|p| p.pfhd).sum();
    let mut pl = PerformanceLevel::from_pfhd(pfhd);
    if let Some(min) = parts.iter().map(|p| p.pl).min() {
        pl = pl.min(min);
    }
    Combined { pfhd, pl }
}

/// Parallel (redundant, independent) combination of two subsystems with a common
/// cause fraction `beta`. This goes beyond the standard's simplified method and is a
/// modelling estimate: `PFH = beta * min + 2 * a * b * T/2` style terms are reduced to
/// the dominant `beta * min(PFH) + PFH1 * PFH2 * T_M / 2`.
pub fn combine_parallel(a: &SubsystemResult, b: &SubsystemResult, beta: f64) -> Combined {
    let min = a.pfhd.min(b.pfhd);
    let pfhd = beta * min + (1.0 - beta) * a.pfhd * b.pfhd * MISSION_H / 2.0;
    let mut pl = PerformanceLevel::from_pfhd(pfhd);
    pl = pl.min(PerformanceLevel::E);
    Combined { pfhd, pl }
}
