//! Functional safety engine: ISO 13849-1 performance level (PL) calculation,
//! the IEC 62061 SIL route and stop category checks.
//!
//! **Calculation aid, not a certification.** Results follow the simplified
//! method of ISO 13849-1 (MTTFd, DCavg, CCF, category) but the PFHd of
//! categories 2, 3 and 4 comes from a closed-form model, not from the
//! standard's Table K.1 (Markov models); the two-channel form is calibrated to
//! IFA Report 2/2017 examples 17, 21 and 22. It is validated against the anchor
//! values listed in `tests/`, not against the full table. Check safety
//! functions that matter with SISTEMA or the standard itself, and have them
//! assessed by a competent person.

mod components;
pub mod distance;
pub mod interlock;
mod pl;
mod risk;
pub mod safestop;
mod sil;
mod stop;
mod subsystem;

pub use components::{
    Component, MISSION_YEARS, cat2_max_test_interval_hours, channel_mttfd, mttfd_from_b10d,
    operations_per_year, replace_after_years, wear_out_years,
};
pub use pl::{Frequency, PerformanceLevel, Probability, Severity, required_pl};
pub use risk::{
    Estimate, RISK_DISCLAIMER, Requirement, RiskLevel, avoidance_label, exposure_label,
    occurrence_label, severity_label,
};
pub use sil::{
    Arch, Sil, SilCombined, SilResult, SilSubsystem, beta_from_score, combine_sil_series,
    lambda_d_from_b10d, lambda_d_from_mttfd,
};
pub use stop::{Kind, Reset, StopCategory, StopFacts, stop_findings};
pub use subsystem::{
    Category, Combined, Dc, HOURS_PER_YEAR, Mttfd, Problem, Subsystem, SubsystemResult,
    combine_parallel, combine_series, dc_avg, table_k1_pfhd, table6_pl,
};

/// Disclaimer to show wherever a result is displayed.
pub const DISCLAIMER: &str = "Calculation aid only, not a certification. PFHd for categories 2 to 4 is a closed-form estimate, not ISO 13849-1 Table K.1, except where the inputs are a Table K.1 row held here (47 or 100 years, DCavg 60, 90 or 99 percent).";

/// Disclaimer for results of the IEC 62061 route.
pub const SIL_DISCLAIMER: &str = "Calculation aid only, not a certification. PFH and SIL are estimates from closed-form formulas and tables to be confirmed in a licensed IEC 62061; this is not SISTEMA.";
