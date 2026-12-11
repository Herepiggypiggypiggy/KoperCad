//! Rope force, rope and drum sizing, dynamic hoist factor and bridge wheel loads.
//!
//! Physics: statics of the reeving and of a simply supported girder. Coefficients that a
//! standard defines (rope safety factor, drum ratio `h`, dynamic factor terms) are inputs; the
//! `unverified_*` constructors give typical values tagged [`TableStatus::Unverified`].

use super::TableStatus;
use crate::GRAVITY;
use crate::error::{self, InputError};

/// Efficiency of a pulley block with `falls` parts and sheave efficiency `sheave_eff`
/// (each sheave loses the same fraction), counting the rope that leaves the block to the drum:
/// `eta = (1 - e^n) / (n (1 - e))`. For `e = 1` the result is 1. Exact for the stated model.
pub fn block_efficiency(falls: u32, sheave_eff: f64) -> Result<f64, InputError> {
    if falls == 0 {
        return Err(InputError::NotPositive {
            field: "falls",
            value: 0.0,
        });
    }
    error::fraction("sheave_eff", sheave_eff)?;
    if sheave_eff >= 1.0 {
        return Ok(1.0);
    }
    let n = f64::from(falls);
    Ok((1.0 - sheave_eff.powi(falls as i32)) / (n * (1.0 - sheave_eff)))
}

/// Rope pull on the drum side in newtons for a hook load: `W / (n eta)`.
pub fn rope_pull_n(
    hook_mass_kg: f64,
    falls: u32,
    sheave_eff: f64,
    lead_sheaves: u32,
) -> Result<f64, InputError> {
    error::positive("hook_mass_kg", hook_mass_kg)?;
    let eta = block_efficiency(falls, sheave_eff)? * sheave_eff.powi(lead_sheaves as i32);
    Ok(hook_mass_kg * GRAVITY / (f64::from(falls) * eta))
}

/// Rope selection inputs. Both factors come from the standard and are tagged by `status`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RopeRules {
    /// Minimum ratio of rope breaking force to rope pull (`Zp`).
    pub safety_factor: f64,
    /// Minimum ratio of drum or sheave pitch diameter to rope diameter (`h`).
    pub drum_ratio: f64,
    /// Rope breaking force factor `K`: `F_break = K d^2 Rr` with `d` in mm and `Rr` in MPa.
    pub breaking_factor_k: f64,
    pub status: TableStatus,
}

impl RopeRules {
    /// Typical values for a mid group, unverified: replace per mechanism class.
    pub fn unverified_default() -> Self {
        Self {
            safety_factor: 5.0,
            drum_ratio: 18.0,
            breaking_factor_k: 0.356,
            status: TableStatus::Unverified,
        }
    }
}

/// Result of a rope selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RopeSelection {
    pub pull_n: f64,
    pub min_breaking_force_n: f64,
    pub min_rope_diameter_mm: f64,
    pub min_drum_diameter_mm: f64,
    pub status: TableStatus,
}

/// Minimum rope diameter and drum diameter for a pull and a rope grade `rr_mpa` (nominal
/// tensile grade, for example 1770).
pub fn select_rope(
    pull_n: f64,
    rr_mpa: f64,
    rules: &RopeRules,
) -> Result<RopeSelection, InputError> {
    error::positive("pull_n", pull_n)?;
    error::positive("rr_mpa", rr_mpa)?;
    error::positive("safety_factor", rules.safety_factor)?;
    error::positive("drum_ratio", rules.drum_ratio)?;
    error::positive("breaking_factor_k", rules.breaking_factor_k)?;
    let f_min = pull_n * rules.safety_factor;
    let d = (f_min / (rules.breaking_factor_k * rr_mpa)).sqrt();
    Ok(RopeSelection {
        pull_n,
        min_breaking_force_n: f_min,
        min_rope_diameter_mm: d,
        min_drum_diameter_mm: d * rules.drum_ratio,
        status: rules.status,
    })
}

/// Dynamic hoist factor `phi2 = phi2_min + beta2 * v_hoist` (lifting a load from the ground).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicFactor {
    pub phi2_min: f64,
    /// In s/m.
    pub beta2: f64,
    pub status: TableStatus,
}

impl DynamicFactor {
    /// A mid hoisting class, unverified.
    pub fn unverified_default() -> Self {
        Self {
            phi2_min: 1.1,
            beta2: 0.34,
            status: TableStatus::Unverified,
        }
    }

    pub fn factor(&self, hoist_speed_m_s: f64) -> Result<f64, InputError> {
        error::non_negative("hoist_speed_m_s", hoist_speed_m_s)?;
        error::positive("phi2_min", self.phi2_min)?;
        error::non_negative("beta2", self.beta2)?;
        Ok(self.phi2_min + self.beta2 * hoist_speed_m_s)
    }
}

/// Bridge geometry and masses for wheel load calculation (single or double girder, symmetric).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BridgeLoads {
    /// Rail centre to rail centre in metres.
    pub span_m: f64,
    /// Whole bridge dead weight (girders, end carriages, drives) in kg, centred.
    pub bridge_mass_kg: f64,
    /// Trolley mass in kg.
    pub trolley_mass_kg: f64,
    /// Smallest distance of the trolley centre to a rail (hook approach) in metres.
    pub approach_m: f64,
    /// Wheels per end carriage that share the rail reaction equally.
    pub wheels_per_rail: u32,
}

/// Reactions at both rails in newtons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailReactions {
    pub near_n: f64,
    pub far_n: f64,
}

/// Rail reactions for the trolley at distance `x_m` from the near rail and a hook load
/// `hook_n` (already multiplied by any dynamic factor):
/// `R_near = Gb/2 + (Gt + Q)(L - x)/L`, `R_far = Gb/2 + (Gt + Q) x / L`. Exact statics.
pub fn rail_reactions(b: &BridgeLoads, x_m: f64, hook_n: f64) -> Result<RailReactions, InputError> {
    error::positive("span_m", b.span_m)?;
    error::non_negative("bridge_mass_kg", b.bridge_mass_kg)?;
    error::non_negative("trolley_mass_kg", b.trolley_mass_kg)?;
    error::non_negative("hook_n", hook_n)?;
    if !(0.0..=b.span_m).contains(&x_m) {
        return Err(InputError::OutOfRange {
            field: "x_m",
            value: x_m,
            min: 0.0,
            max: b.span_m,
        });
    }
    let gb = b.bridge_mass_kg * GRAVITY;
    let moving = b.trolley_mass_kg * GRAVITY + hook_n;
    Ok(RailReactions {
        near_n: gb / 2.0 + moving * (b.span_m - x_m) / b.span_m,
        far_n: gb / 2.0 + moving * x_m / b.span_m,
    })
}

/// Largest and smallest wheel load over the trolley travel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelLoadRange {
    /// Loaded hook at the approach limit, per wheel.
    pub max_wheel_n: f64,
    /// Empty hook at the far side of the same rail, per wheel (the lightest wheel).
    pub min_wheel_n: f64,
}

/// Wheel loads for a rated hook load `hook_kg` (hook block included) with dynamic factor
/// `phi2`. The maximum is the loaded trolley at the approach limit; the minimum is the empty
/// trolley at the opposite approach limit, which matters for traction and skew.
pub fn wheel_load_range(
    b: &BridgeLoads,
    hook_kg: f64,
    phi2: f64,
) -> Result<WheelLoadRange, InputError> {
    error::positive("hook_kg", hook_kg)?;
    error::positive("phi2", phi2)?;
    if b.wheels_per_rail == 0 {
        return Err(InputError::NotPositive {
            field: "wheels_per_rail",
            value: 0.0,
        });
    }
    error::non_negative("approach_m", b.approach_m)?;
    if 2.0 * b.approach_m > b.span_m {
        return Err(InputError::Inconsistent {
            what: "hook approach is larger than half the span",
        });
    }
    let n = f64::from(b.wheels_per_rail);
    let loaded = rail_reactions(b, b.approach_m, hook_kg * GRAVITY * phi2)?;
    let empty = rail_reactions(b, b.span_m - b.approach_m, 0.0)?;
    Ok(WheelLoadRange {
        max_wheel_n: loaded.near_n.max(loaded.far_n) / n,
        min_wheel_n: empty.near_n.min(empty.far_n) / n,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn block_efficiency_hand_values() {
        assert_eq!(block_efficiency(1, 0.98).unwrap(), 1.0);
        // n=2, e=0.98: (1-0.9604)/(2*0.02) = 0.99
        close(block_efficiency(2, 0.98).unwrap(), 0.99, 1e-12);
        // n=4, e=0.98: (1-0.92236816)/(4*0.02) = 0.970398
        close(block_efficiency(4, 0.98).unwrap(), 0.970_398, 1e-6);
        assert_eq!(block_efficiency(6, 1.0).unwrap(), 1.0);
        assert!(block_efficiency(0, 0.98).is_err());
    }

    #[test]
    fn rope_pull_five_tonne_four_falls() {
        // 5000 kg, 4 falls, e=0.98, no lead sheave: 5000*9.80665/(4*0.970398)
        let p = rope_pull_n(5000.0, 4, 0.98, 0).unwrap();
        close(p, 5000.0 * 9.80665 / (4.0 * 0.970_398), 1e-9);
        // one lead sheave costs another 2 %
        let p1 = rope_pull_n(5000.0, 4, 0.98, 1).unwrap();
        close(p1 / p, 1.0 / 0.98, 1e-9);
    }

    #[test]
    fn rope_selection_hand_calculation() {
        // pull 12.6 kN, Zp 5 -> 63 kN; d = sqrt(63000/(0.356*1770)) = 9.999 mm; drum 18*d.
        let r = select_rope(12_600.0, 1770.0, &RopeRules::unverified_default()).unwrap();
        close(r.min_breaking_force_n, 63_000.0, 1e-12);
        close(r.min_rope_diameter_mm, 9.999, 1e-3);
        close(r.min_drum_diameter_mm, 18.0 * r.min_rope_diameter_mm, 1e-12);
        assert_eq!(r.status, TableStatus::Unverified);
    }

    #[test]
    fn dynamic_factor_linear_in_speed() {
        let d = DynamicFactor::unverified_default();
        close(d.factor(0.0).unwrap(), 1.1, 1e-12);
        close(d.factor(0.2).unwrap(), 1.1 + 0.34 * 0.2, 1e-12);
        assert!(d.factor(-1.0).is_err());
    }

    fn bridge() -> BridgeLoads {
        BridgeLoads {
            span_m: 10.0,
            bridge_mass_kg: 2000.0,
            trolley_mass_kg: 500.0,
            approach_m: 1.0,
            wheels_per_rail: 2,
        }
    }

    #[test]
    fn reactions_sum_to_total_weight_and_follow_the_lever() {
        let b = bridge();
        let q = 5000.0 * GRAVITY;
        let r = rail_reactions(&b, 2.5, q).unwrap();
        let total = (2000.0 + 500.0) * GRAVITY + q;
        close(r.near_n + r.far_n, total, 1e-12);
        // far rail: 1000 g + (500 g + 5000 g) * 0.25
        close(r.far_n, 1000.0 * GRAVITY + 5500.0 * GRAVITY * 0.25, 1e-12);
        let mid = rail_reactions(&b, 5.0, q).unwrap();
        close(mid.near_n, mid.far_n, 1e-12);
        assert!(rail_reactions(&b, 10.1, q).is_err());
    }

    #[test]
    fn wheel_range_hand_calculation() {
        // loaded at 1 m, phi2 = 1.2: hook 5000*1.2 = 6000 kg-equivalent.
        // near rail: 1000 + (500+6000)*0.9 = 6850 kg-equivalent, per wheel /2 -> 3425 g.
        let w = wheel_load_range(&bridge(), 5000.0, 1.2).unwrap();
        close(w.max_wheel_n, 3425.0 * GRAVITY, 1e-12);
        // empty trolley at 9 m: lightest rail = 1000 + 500*0.1 = 1050, per wheel 525 g.
        close(w.min_wheel_n, 525.0 * GRAVITY, 1e-12);
    }

    #[test]
    fn wheel_range_rejects_impossible_geometry() {
        let mut b = bridge();
        b.approach_m = 6.0;
        assert!(wheel_load_range(&b, 5000.0, 1.0).is_err());
        b = bridge();
        b.wheels_per_rail = 0;
        assert!(wheel_load_range(&b, 5000.0, 1.0).is_err());
    }
}
