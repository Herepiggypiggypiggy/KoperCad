//! Duty class (utilization class, load spectrum, group A1..A8) and mechanism class (M1..M8).
//!
//! Method: the load spectrum factor is `km = sum(w_i * (P_i / P_max)^3)` with weights `w_i`
//! normalised to 1 (cycles for the structure, running time for the mechanism). The spectrum
//! class Q1..Q4 comes from `km`, the utilization class U0..U9 (or T0..T9) from the total
//! number of cycles (or running hours), and a matrix gives the group. The limits and the matrix
//! are [`ClassTables`], tagged [`TableStatus::Unverified`] in the default set.

use super::TableStatus;
use crate::error::{self, InputError};

/// One level of the load collective: how often it occurs and the load as a fraction of the maximum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumStep {
    /// Relative weight (cycles or time); only ratios count.
    pub weight: f64,
    /// Load at this level divided by the maximum load, in `(0, 1]`.
    pub load_fraction: f64,
}

/// Load spectrum factor `km = sum(w_i x_i^3) / sum(w_i)`. Exact arithmetic.
pub fn load_spectrum_factor(steps: &[SpectrumStep]) -> Result<f64, InputError> {
    if steps.is_empty() {
        return Err(InputError::Inconsistent {
            what: "load spectrum has no steps",
        });
    }
    let mut total = 0.0;
    let mut acc = 0.0;
    for s in steps {
        error::non_negative("weight", s.weight)?;
        error::fraction("load_fraction", s.load_fraction)?;
        total += s.weight;
        acc += s.weight * s.load_fraction.powi(3);
    }
    if total <= 0.0 {
        return Err(InputError::NotPositive {
            field: "weight_sum",
            value: total,
        });
    }
    Ok(acc / total)
}

/// Upper limits, group matrix and their provenance. Replace the data once the standard is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassTables {
    pub status: TableStatus,
    /// Upper `km` bound of Q1, Q2, Q3 (Q4 takes the rest up to 1).
    pub spectrum_limits: [f64; 3],
    /// Upper bound of total cycles for U0..U8 (U9 takes the rest).
    pub cycle_limits: [f64; 9],
    /// Upper bound of total running hours for T0..T8 (T9 takes the rest).
    pub hour_limits: [f64; 9],
    /// Group number 1..8 by spectrum class row Q1..Q4 and utilization column 0..9.
    pub group_matrix: [[u8; 10]; 4],
}

impl Default for ClassTables {
    fn default() -> Self {
        Self::unverified_default()
    }
}

impl ClassTables {
    /// The built-in set. Unverified: see the module notes.
    pub fn unverified_default() -> Self {
        Self {
            status: TableStatus::Unverified,
            spectrum_limits: [0.125, 0.25, 0.5],
            cycle_limits: [
                16_000.0,
                32_000.0,
                63_000.0,
                125_000.0,
                250_000.0,
                500_000.0,
                1_000_000.0,
                2_000_000.0,
                4_000_000.0,
            ],
            hour_limits: [
                200.0, 400.0, 800.0, 1_600.0, 3_200.0, 6_300.0, 12_500.0, 25_000.0, 50_000.0,
            ],
            group_matrix: [
                [1, 1, 1, 2, 3, 4, 5, 6, 7, 8],
                [1, 1, 2, 3, 4, 5, 6, 7, 8, 8],
                [1, 2, 3, 4, 5, 6, 7, 8, 8, 8],
                [2, 3, 4, 5, 6, 7, 8, 8, 8, 8],
            ],
        }
    }

    /// Spectrum class number 1..=4 for a load spectrum factor.
    pub fn spectrum_class(&self, km: f64) -> Result<u8, InputError> {
        error::finite("km", km)?;
        if !(0.0..=1.0).contains(&km) {
            return Err(InputError::OutOfRange {
                field: "km",
                value: km,
                min: 0.0,
                max: 1.0,
            });
        }
        Ok(self
            .spectrum_limits
            .iter()
            .position(|&l| km <= l)
            .map_or(4, |i| i as u8 + 1))
    }

    fn bucket(limits: &[f64; 9], value: f64) -> u8 {
        limits
            .iter()
            .position(|&l| value <= l)
            .map_or(9, |i| i as u8)
    }

    /// Utilization class number 0..=9 for the total number of cycles.
    pub fn utilization_class(&self, total_cycles: f64) -> Result<u8, InputError> {
        error::non_negative("total_cycles", total_cycles)?;
        Ok(Self::bucket(&self.cycle_limits, total_cycles))
    }

    /// Running-time class number 0..=9 for the total hours under load.
    pub fn time_class(&self, total_hours: f64) -> Result<u8, InputError> {
        error::non_negative("total_hours", total_hours)?;
        Ok(Self::bucket(&self.hour_limits, total_hours))
    }

    fn group(&self, q: u8, u: u8) -> u8 {
        self.group_matrix[usize::from(q) - 1][usize::from(u)]
    }

    /// Group of the structure (A1..A8) from the cycle collective and total cycles.
    pub fn crane_group(
        &self,
        steps: &[SpectrumStep],
        total_cycles: f64,
    ) -> Result<DutyClass, InputError> {
        let km = load_spectrum_factor(steps)?;
        let q = self.spectrum_class(km)?;
        let u = self.utilization_class(total_cycles)?;
        Ok(DutyClass {
            spectrum_factor: km,
            spectrum_class: q,
            usage_class: u,
            group: self.group(q, u),
            status: self.status,
        })
    }

    /// Mechanism class (M1..M8) from the time collective and total running hours.
    pub fn mechanism_group(
        &self,
        steps: &[SpectrumStep],
        total_hours: f64,
    ) -> Result<DutyClass, InputError> {
        let km = load_spectrum_factor(steps)?;
        let q = self.spectrum_class(km)?;
        let t = self.time_class(total_hours)?;
        Ok(DutyClass {
            spectrum_factor: km,
            spectrum_class: q,
            usage_class: t,
            group: self.group(q, t),
            status: self.status,
        })
    }
}

/// Result of a classification. `group` is 1..=8 (A1..A8 for a structure, M1..M8 for a mechanism).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DutyClass {
    pub spectrum_factor: f64,
    /// 1..=4.
    pub spectrum_class: u8,
    /// U (cycles) or T (hours) class, 0..=9.
    pub usage_class: u8,
    pub group: u8,
    /// Copied from the tables; show "unverified" in the UI while it is `Unverified`.
    pub status: TableStatus,
}

/// Total cycles over the service life: `per_hour * hours_per_day * days_per_year * years`.
pub fn lifetime_total(
    per_hour: f64,
    hours_per_day: f64,
    days_per_year: f64,
    years: f64,
) -> Result<f64, InputError> {
    error::non_negative("per_hour", per_hour)?;
    error::non_negative("hours_per_day", hours_per_day)?;
    error::non_negative("days_per_year", days_per_year)?;
    error::non_negative("years", years)?;
    Ok(per_hour * hours_per_day * days_per_year * years)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(weight: f64, load_fraction: f64) -> SpectrumStep {
        SpectrumStep {
            weight,
            load_fraction,
        }
    }

    #[test]
    fn spectrum_factor_hand_calculation() {
        // 0.5*1 + 0.5*0.125 = 0.5625
        let km = load_spectrum_factor(&[s(1.0, 1.0), s(1.0, 0.5)]).unwrap();
        assert!((km - 0.5625).abs() < 1e-12);
        // weights are only ratios: 2 and 3 of 5, 0.2*... = 0.2*1 + 0.3*0.125? use 2,3 at 1 and 0.5
        let km = load_spectrum_factor(&[s(2.0, 1.0), s(3.0, 0.5)]).unwrap();
        assert!((km - (2.0 + 3.0 * 0.125) / 5.0).abs() < 1e-12);
        // full load always: km = 1 (Q4)
        assert_eq!(load_spectrum_factor(&[s(7.0, 1.0)]).unwrap(), 1.0);
    }

    #[test]
    fn spectrum_class_boundaries() {
        let t = ClassTables::default();
        assert_eq!(t.spectrum_class(0.125).unwrap(), 1);
        assert_eq!(t.spectrum_class(0.1251).unwrap(), 2);
        assert_eq!(t.spectrum_class(0.2453125).unwrap(), 2);
        assert_eq!(t.spectrum_class(0.5).unwrap(), 3);
        assert_eq!(t.spectrum_class(0.5625).unwrap(), 4);
        assert!(t.spectrum_class(1.1).is_err());
    }

    #[test]
    fn usage_classes_double_per_step() {
        let t = ClassTables::default();
        assert_eq!(t.utilization_class(0.0).unwrap(), 0);
        assert_eq!(t.utilization_class(16_000.0).unwrap(), 0);
        assert_eq!(t.utilization_class(16_001.0).unwrap(), 1);
        assert_eq!(t.utilization_class(200_000.0).unwrap(), 4);
        assert_eq!(t.utilization_class(4_000_001.0).unwrap(), 9);
        assert_eq!(t.time_class(10_000.0).unwrap(), 6);
    }

    #[test]
    fn worked_crane_example() {
        // Workshop crane: 20 lifts/h, 8 h/day, 250 days, 20 years = 800 000 cycles -> U6.
        let cycles = lifetime_total(20.0, 8.0, 250.0, 20.0).unwrap();
        assert_eq!(cycles, 800_000.0);
        // 20 % of lifts at full load, 30 % at half, 50 % at quarter: km = 0.2453125 -> Q2.
        let spec = [s(0.2, 1.0), s(0.3, 0.5), s(0.5, 0.25)];
        let d = ClassTables::default().crane_group(&spec, cycles).unwrap();
        assert_eq!(d.spectrum_class, 2);
        assert_eq!(d.usage_class, 6);
        assert_eq!(d.group, 6);
        assert_eq!(d.status, TableStatus::Unverified);
    }

    #[test]
    fn mechanism_class_uses_hours() {
        // 2 starts/h would not matter here: hours under load 3000, km 1 -> Q4, T4 -> M6.
        let m = ClassTables::default()
            .mechanism_group(&[s(1.0, 1.0)], 3_000.0)
            .unwrap();
        assert_eq!((m.spectrum_class, m.usage_class, m.group), (4, 4, 6));
    }

    #[test]
    fn replaced_tables_change_the_answer_and_status() {
        let mut t = ClassTables::default();
        t.group_matrix[3][4] = 3;
        t.status = TableStatus::Verified;
        let d = t.crane_group(&[s(1.0, 1.0)], 200_000.0).unwrap();
        assert_eq!(d.group, 3);
        assert_eq!(d.status, TableStatus::Verified);
    }

    #[test]
    fn bad_input_is_an_error() {
        assert!(load_spectrum_factor(&[]).is_err());
        assert!(load_spectrum_factor(&[s(1.0, 0.0)]).is_err());
        assert!(load_spectrum_factor(&[s(0.0, 1.0)]).is_err());
        assert!(load_spectrum_factor(&[s(-1.0, 1.0)]).is_err());
        assert!(ClassTables::default().utilization_class(f64::NAN).is_err());
    }
}
