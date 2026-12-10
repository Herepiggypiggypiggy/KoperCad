//! Safe distance of a protective device from the hazard (the ISO 13855 idea,
//! in our own words): a person approaching at walking pace must not reach the
//! hazard before the machine has stopped.
//!
//! `S = K * T + C` with the approach speed K, the total stop time T (sensor +
//! logic + output + machine run-down) and an intrusion allowance C that
//! depends on the detection capability of the device.
//!
//! The coefficients are the commonly quoted planning values, kept as named
//! constants. They must be confirmed in a licensed ISO 13855 edition before a
//! result is relied on ([`NEEDS_LICENSED_EDITION`]).

/// Constants and C formulas below are planning values to confirm in a licensed edition.
pub const NEEDS_LICENSED_EDITION: bool = true;

/// Approach speed for a walking person, mm/s.
pub const K_WALK_MM_S: f64 = 2000.0;
/// Approach speed used when the resulting distance is large, mm/s.
pub const K_SLOW_MM_S: f64 = 1600.0;
/// Distance above which the slower approach speed may be used, mm.
pub const SLOW_THRESHOLD_MM: f64 = 500.0;
/// Smallest distance ever reported, mm.
pub const MIN_DISTANCE_MM: f64 = 100.0;
/// Intrusion allowance for a curtain with a coarse detection capability, mm.
pub const C_COARSE_MM: f64 = 850.0;

/// How the protective device detects an approach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Detection {
    /// Light curtain or similar, perpendicular approach, with its detection
    /// capability (smallest object it sees) in mm.
    Curtain { capability_mm: f64 },
    /// Interlocked guard or trip device: the hazard may be reached as soon as
    /// the guard opens (no intrusion allowance).
    Guard,
}

/// Times that add up to the total stop time, all in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResponseTimes {
    /// Sensor response (device data).
    pub sensor_s: f64,
    /// Logic response (safety relay or safety PLC).
    pub logic_s: f64,
    /// Output response (contactor or drive STO), up to the start of the stop.
    pub output_s: f64,
    /// Machine run-down from the start of the stop to standstill, from the
    /// drive simulation or a measurement.
    pub machine_stop_s: f64,
    /// Extra margin on the machine stop time for brake wear (0.2 = 20 %).
    pub wear_margin: f64,
}

impl ResponseTimes {
    pub fn total_s(&self) -> f64 {
        self.sensor_s
            + self.logic_s
            + self.output_s
            + self.machine_stop_s * (1.0 + self.wear_margin)
    }
}

/// Result of [`safe_distance`].
#[derive(Debug, Clone, PartialEq)]
pub struct SafeDistance {
    pub total_time_s: f64,
    pub approach_speed_mm_s: f64,
    pub allowance_mm: f64,
    /// Minimum distance from the protective device to the hazard, mm.
    pub distance_mm: f64,
    /// One line showing the calculation.
    pub formula: String,
    pub warnings: Vec<String>,
}

/// Minimum safe distance. Returns `None` for inputs that are not finite or negative.
pub fn safe_distance(times: &ResponseTimes, detection: Detection) -> Option<SafeDistance> {
    let parts = [
        times.sensor_s,
        times.logic_s,
        times.output_s,
        times.machine_stop_s,
        times.wear_margin,
    ];
    if parts.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return None;
    }
    let t = times.total_s();
    let mut warnings = Vec::new();
    let c = match detection {
        Detection::Curtain { capability_mm } => {
            if !capability_mm.is_finite() || capability_mm <= 0.0 {
                return None;
            }
            if capability_mm <= 40.0 {
                (8.0 * (capability_mm - 14.0)).max(0.0)
            } else {
                warnings.push(format!(
                    "detection capability {capability_mm:.0} mm is coarse: a reach-over allowance of {C_COARSE_MM:.0} mm is used"
                ));
                C_COARSE_MM
            }
        }
        Detection::Guard => 0.0,
    };
    let mut k = K_WALK_MM_S;
    let mut s = k * t + c;
    if s > SLOW_THRESHOLD_MM {
        let slow = K_SLOW_MM_S * t + c;
        if slow >= SLOW_THRESHOLD_MM {
            k = K_SLOW_MM_S;
            s = slow;
        } else {
            s = SLOW_THRESHOLD_MM;
        }
    }
    if s < MIN_DISTANCE_MM {
        s = MIN_DISTANCE_MM;
        warnings.push(format!(
            "raised to the smallest distance of {MIN_DISTANCE_MM:.0} mm"
        ));
    }
    if times.machine_stop_s > 10.0 * (times.sensor_s + times.logic_s + times.output_s).max(0.01) {
        warnings.push(
            "the run-down dominates: a guard lock or a faster brake shortens the distance more than a faster sensor".to_owned(),
        );
    }
    Some(SafeDistance {
        total_time_s: t,
        approach_speed_mm_s: k,
        allowance_mm: c,
        distance_mm: s,
        formula: format!("S = {k:.0} mm/s x {t:.3} s + {c:.0} mm = {s:.0} mm"),
        warnings,
    })
}

/// Whether the installed distance is enough.
pub fn distance_margin_mm(required: &SafeDistance, installed_mm: f64) -> f64 {
    installed_mm - required.distance_mm
}

/// Stop time and travel from a speed trace `(time s, speed)` that starts at
/// the stop command. The stop time is the first time the speed is at or below
/// `threshold`; the travel is the integral of the speed up to then (trapezoid),
/// in the unit of the speed times seconds. `None` if the trace never settles.
pub fn stop_from_trace(trace: &[(f64, f64)], threshold: f64) -> Option<(f64, f64)> {
    let mut travel = 0.0;
    let mut prev: Option<(f64, f64)> = None;
    for &(t, v) in trace {
        let v = v.abs();
        if let Some((pt, pv)) = prev {
            travel += 0.5 * (pv + v) * (t - pt);
        }
        if v <= threshold {
            return Some((t, travel));
        }
        prev = Some((t, v));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(machine: f64) -> ResponseTimes {
        ResponseTimes {
            sensor_s: 0.02,
            logic_s: 0.02,
            output_s: 0.06,
            machine_stop_s: machine,
            wear_margin: 0.0,
        }
    }

    #[test]
    fn hand_calculation_for_a_fine_curtain() {
        // T = 0.1 + 0.4 = 0.5 s; 2000 x 0.5 = 1000 > 500, so 1600 x 0.5 = 800; C = 0 for 14 mm.
        let r = safe_distance(
            &times(0.4),
            Detection::Curtain {
                capability_mm: 14.0,
            },
        )
        .unwrap();
        assert!((r.total_time_s - 0.5).abs() < 1e-9);
        assert!((r.distance_mm - 800.0).abs() < 1e-6, "{r:?}");
    }

    #[test]
    fn large_distances_use_the_slower_approach_speed() {
        let r = safe_distance(&times(1.4), Detection::Guard).unwrap();
        assert_eq!(r.approach_speed_mm_s, K_SLOW_MM_S);
        assert!((r.distance_mm - 1.5 * 1600.0).abs() < 1e-6);
    }

    #[test]
    fn coarse_curtains_add_the_reach_allowance() {
        let r = safe_distance(
            &times(0.1),
            Detection::Curtain {
                capability_mm: 90.0,
            },
        )
        .unwrap();
        assert_eq!(r.allowance_mm, C_COARSE_MM);
        assert!((r.distance_mm - 1170.0).abs() < 1e-6);
        assert!(!r.warnings.is_empty());
    }

    #[test]
    fn a_slower_stop_needs_more_distance_and_wear_margin_counts() {
        let a = safe_distance(&times(0.3), Detection::Guard)
            .unwrap()
            .distance_mm;
        let b = safe_distance(&times(0.6), Detection::Guard)
            .unwrap()
            .distance_mm;
        assert!(b > a);
        let mut w = times(0.6);
        w.wear_margin = 0.2;
        assert!(safe_distance(&w, Detection::Guard).unwrap().distance_mm > b);
    }

    #[test]
    fn bad_inputs_give_none() {
        let mut t = times(0.3);
        t.sensor_s = f64::NAN;
        assert!(safe_distance(&t, Detection::Guard).is_none());
        assert!(safe_distance(&times(0.3), Detection::Curtain { capability_mm: 0.0 }).is_none());
    }

    #[test]
    fn stop_time_and_travel_from_a_linear_run_down() {
        let trace: Vec<(f64, f64)> = (0..=100)
            .map(|i| (i as f64 * 0.01, 10.0 - 10.0 * i as f64 * 0.01))
            .collect();
        let (t, d) = stop_from_trace(&trace, 0.0).unwrap();
        assert!((t - 1.0).abs() < 1e-9);
        assert!((d - 5.0).abs() < 1e-6);
        assert!(stop_from_trace(&[(0.0, 5.0), (1.0, 4.0)], 0.1).is_none());
    }
}
