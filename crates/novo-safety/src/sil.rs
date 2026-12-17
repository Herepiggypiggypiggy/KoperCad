//! IEC 62061 route: safety integrity level (SIL) from PFH, architecture and
//! safe failure fraction.
//!
//! **Estimate, not a certification.** The subsystem formulas are the
//! closed-form ones for the four basic architectures (A: 1oo1, B: 1oo2,
//! C: 1oo1D, D: 1oo2D), valid while lambda times the test interval is much
//! below one. The formulas (6.7.8.2.x), the CCF score to beta steps (Annex F),
//! the SFF and fault tolerance table (6.7.6.2) and the PFH bands were checked
//! against IEC 62061:2005 on 2026-12-07 by reading the project's licensed
//! copy; the PL to SIL map is ISO 13849-1:2016 Table 3 (for information).
//! The edition is from 2005; a later edition may differ. No norm text is
//! reproduced here.

use std::fmt;

use crate::pl::PerformanceLevel;

/// Safety integrity level reachable by IEC 62061 (SIL 1 to 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sil {
    /// Worse than SIL 1.
    None,
    Sil1,
    Sil2,
    Sil3,
}

impl Sil {
    /// SIL from PFH in 1/h, high demand or continuous mode bands.
    /// Anything below 1e-8 is capped at SIL 3 (the scope of IEC 62061).
    pub fn from_pfh(pfh: f64) -> Self {
        if pfh < 1e-7 {
            Self::Sil3
        } else if pfh < 1e-6 {
            Self::Sil2
        } else if pfh < 1e-5 {
            Self::Sil1
        } else {
            Self::None
        }
    }

    /// 0 for none, otherwise 1 to 3.
    pub fn number(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Sil1 => 1,
            Self::Sil2 => 2,
            Self::Sil3 => 3,
        }
    }

    pub fn from_number(n: u8) -> Option<Self> {
        match n {
            0 => Some(Self::None),
            1 => Some(Self::Sil1),
            2 => Some(Self::Sil2),
            3 => Some(Self::Sil3),
            _ => None,
        }
    }

    /// Highest SIL a subsystem may claim for its architecture constraint:
    /// safe failure fraction in percent against hardware fault tolerance
    /// (one table in IEC 62061:2005, 6.7.6.2; SFF below 60 % with fault
    /// tolerance 0 is not allowed, an exception exists in 6.7.7).
    pub fn claim_limit(sff_percent: f64, hft: u8) -> Self {
        let band = if sff_percent < 60.0 {
            0
        } else if sff_percent < 90.0 {
            1
        } else if sff_percent < 99.0 {
            2
        } else {
            3
        };
        let hft = hft.min(2) as usize;
        const TABLE: [[Sil; 3]; 4] = [
            [Sil::None, Sil::Sil1, Sil::Sil2],
            [Sil::Sil1, Sil::Sil2, Sil::Sil3],
            [Sil::Sil2, Sil::Sil3, Sil::Sil3],
            [Sil::Sil3, Sil::Sil3, Sil::Sil3],
        ];
        TABLE[band][hft]
    }

    /// SIL that corresponds to a performance level (rough mapping of the
    /// two routes, to confirm in the licensed ISO 13849-1).
    pub fn from_pl(pl: PerformanceLevel) -> Self {
        match pl {
            PerformanceLevel::None | PerformanceLevel::A => Self::None,
            PerformanceLevel::B | PerformanceLevel::C => Self::Sil1,
            PerformanceLevel::D => Self::Sil2,
            PerformanceLevel::E => Self::Sil3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "below SIL 1",
            Self::Sil1 => "SIL 1",
            Self::Sil2 => "SIL 2",
            Self::Sil3 => "SIL 3",
        }
    }
}

impl fmt::Display for Sil {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Basic subsystem architectures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    /// 1oo1, no diagnostics.
    A,
    /// 1oo2, no diagnostics.
    B,
    /// 1oo1 with diagnostic function that triggers a fault reaction.
    C,
    /// 1oo2 with diagnostics.
    D,
}

impl Arch {
    /// Hardware fault tolerance of the architecture.
    pub fn hft(self) -> u8 {
        match self {
            Self::A | Self::C => 0,
            Self::B | Self::D => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::A => "A (1oo1)",
            Self::B => "B (1oo2)",
            Self::C => "C (1oo1D)",
            Self::D => "D (1oo2D)",
        }
    }
}

/// Common cause factor beta from a CCF score out of 100: 10, 5, 2 or 1 percent.
pub fn beta_from_score(score: u32) -> f64 {
    match score {
        0..=34 => 0.10,
        35..=64 => 0.05,
        65..=84 => 0.02,
        _ => 0.01,
    }
}

/// Dangerous failure rate per hour from B10d and operations per hour:
/// `lambda_D = 0.1 * C / B10d`. IEC 62061:2005 (6.7.8.2.1) gives this form
/// with B10 for the total rate; using B10d for the dangerous rate directly
/// is the ISO 13849 habit and a deliberate choice here.
pub fn lambda_d_from_b10d(b10d: f64, ops_per_hour: f64) -> f64 {
    if b10d <= 0.0 {
        return f64::INFINITY;
    }
    0.1 * ops_per_hour / b10d
}

/// Dangerous failure rate per hour from MTTFd in years, assuming the usual
/// `lambda_D = 1 / MTTFd`.
pub fn lambda_d_from_mttfd(mttfd_years: f64) -> f64 {
    if mttfd_years <= 0.0 {
        return f64::INFINITY;
    }
    1.0 / (mttfd_years * crate::HOURS_PER_YEAR)
}

/// A subsystem of an IEC 62061 safety function.
#[derive(Debug, Clone, PartialEq)]
pub struct SilSubsystem {
    pub name: String,
    pub arch: Arch,
    /// Dangerous failure rate per hour of channel 1.
    pub lambda_d1: f64,
    /// Channel 2 rate; equal to channel 1 when `None`.
    pub lambda_d2: Option<f64>,
    /// Diagnostic coverage per channel, 0 to 1.
    pub dc1: f64,
    pub dc2: f64,
    /// CCF score out of 100.
    pub ccf_score: u32,
    /// Proof test interval T1 in hours (lifetime if there is none).
    pub t1_h: f64,
    /// Diagnostic test interval T2 in hours.
    pub t2_h: f64,
    /// Safe failure fraction in percent when the maker states it; otherwise
    /// derived from the diagnostic coverage assuming half of all failures
    /// are dangerous.
    pub sff_percent: Option<f64>,
}

/// Result of [`SilSubsystem::calculate`].
#[derive(Debug, Clone, PartialEq)]
pub struct SilResult {
    pub pfh: f64,
    pub beta: f64,
    pub sff_percent: f64,
    /// True when `sff_percent` was derived from the diagnostic coverage (50 % + 50 % x DC) because
    /// none was stated. That is an assumption of this program: IEC 62061 (6.7.7) asks for an analysis.
    pub sff_assumed: bool,
    pub hft: u8,
    /// SIL from PFH alone.
    pub sil_from_pfh: Sil,
    /// Claim limit from SFF and HFT.
    pub claim_limit: Sil,
    /// The lower of the two.
    pub sil: Sil,
    pub problems: Vec<String>,
}

impl SilSubsystem {
    /// A basic 1oo1 subsystem with one failure rate.
    pub fn basic(name: impl Into<String>, lambda_d: f64) -> Self {
        Self {
            name: name.into(),
            arch: Arch::A,
            lambda_d1: lambda_d,
            lambda_d2: None,
            dc1: 0.0,
            dc2: 0.0,
            ccf_score: 65,
            t1_h: crate::subsystem::MISSION_H,
            t2_h: 1.0,
            sff_percent: None,
        }
    }

    pub fn calculate(&self) -> SilResult {
        let mut problems = Vec::new();
        let l1 = self.lambda_d1;
        let l2 = self.lambda_d2.unwrap_or(l1);
        let beta = beta_from_score(self.ccf_score);
        let (dc1, dc2) = (self.dc1.clamp(0.0, 0.999), self.dc2.clamp(0.0, 0.999));
        if !(l1.is_finite() && l2.is_finite() && l1 >= 0.0 && l2 >= 0.0) {
            problems.push("a failure rate is not a finite number".to_owned());
        }
        if self.t1_h <= 0.0 || self.t2_h <= 0.0 {
            problems.push("the proof or diagnostic test interval is not positive".to_owned());
        }
        if self.t2_h > self.t1_h {
            problems.push("the diagnostic test interval is longer than the proof test".to_owned());
        }
        let pfh = match self.arch {
            Arch::A => l1,
            Arch::B => (1.0 - beta).powi(2) * l1 * l2 * self.t1_h + beta * (l1 + l2) / 2.0,
            Arch::C => l1 * (1.0 - dc1),
            Arch::D => {
                (1.0 - beta).powi(2)
                    * (l1 * l2 * (dc1 + dc2) * self.t2_h / 2.0
                        + l1 * l2 * (2.0 - dc1 - dc2) * self.t1_h / 2.0)
                    + beta * (l1 + l2) / 2.0
            }
        };
        let dc_mean = (dc1 + dc2) / 2.0;
        let sff = self.sff_percent.unwrap_or(50.0 + 50.0 * dc_mean);
        let hft = self.arch.hft();
        let limit = Sil::claim_limit(sff, hft);
        let from_pfh = Sil::from_pfh(pfh);
        let mut sil = from_pfh.min(limit);
        if !problems.is_empty() {
            sil = Sil::None;
        }
        SilResult {
            pfh,
            beta,
            sff_percent: sff,
            sff_assumed: self.sff_percent.is_none(),
            hft,
            sil_from_pfh: from_pfh,
            claim_limit: limit,
            sil,
            problems,
        }
    }
}

/// Result of the series combination of subsystems.
#[derive(Debug, Clone, PartialEq)]
pub struct SilCombined {
    pub pfh: f64,
    pub sil: Sil,
}

/// Series combination: PFH adds, and no subsystem claim limit is exceeded.
pub fn combine_sil_series(parts: &[SilResult]) -> SilCombined {
    let pfh: f64 = parts.iter().map(|p| p.pfh).sum();
    let mut sil = Sil::from_pfh(pfh);
    if let Some(min) = parts.iter().map(|p| p.sil).min() {
        sil = sil.min(min);
    }
    SilCombined { pfh, sil }
}
