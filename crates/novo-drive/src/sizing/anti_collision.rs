//! Distance between two cranes on one runway (crane kit): does the anti-collision sensor trip far
//! enough away for both cranes to stop before they touch?
//!
//! Plain kinematics, like the runway end clearance. Both cranes may be moving toward each other
//! when the sensor trips, each with its own speed, reaction delay and deceleration. The distance
//! each uses up is `v * delay + v^2 / (2 a)`; the margin is what remains of the sensor distance
//! after both. A crane that is parked counts with speed 0. A calculation aid, never a design
//! approval.

use super::runway_clearance::{ClearanceInputs, check_clearance};
use crate::error::{self, InputError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CraneApproach {
    pub speed_m_s: f64,
    pub delay_s: f64,
    pub deceleration_m_s2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AntiCollisionCheck {
    pub stopping_a_m: f64,
    pub stopping_b_m: f64,
    pub margin_m: f64,
    pub clear: bool,
}

/// `sensor_distance_m` is the gap between the two cranes at the moment the sensor trips.
pub fn check_anti_collision(
    a: &CraneApproach,
    b: &CraneApproach,
    sensor_distance_m: f64,
) -> Result<AntiCollisionCheck, InputError> {
    error::non_negative("sensor_distance_m", sensor_distance_m)?;
    let stop = |c: &CraneApproach| -> Result<f64, InputError> {
        if c.speed_m_s == 0.0 {
            error::positive("deceleration_m_s2", c.deceleration_m_s2)?;
            return Ok(0.0);
        }
        Ok(check_clearance(&ClearanceInputs {
            speed_m_s: c.speed_m_s,
            delay_s: c.delay_s,
            deceleration_m_s2: c.deceleration_m_s2,
            limit_to_stop_m: 0.0,
            buffer_stroke_m: 0.0,
        })?
        .stopping_m)
    };
    let (stopping_a_m, stopping_b_m) = (stop(a)?, stop(b)?);
    let margin_m = sensor_distance_m - stopping_a_m - stopping_b_m;
    Ok(AntiCollisionCheck {
        stopping_a_m,
        stopping_b_m,
        margin_m,
        clear: margin_m >= 0.0,
    })
}

impl AntiCollisionCheck {
    pub fn report(&self, sensor_distance_m: f64) -> String {
        format!(
            "Anti-collision distance (estimate, a calculation aid; not a design approval)\n\
Crane 1 stops in {:.3} m, crane 2 stops in {:.3} m (constant deceleration after the delay)\n\
Sensor distance: {sensor_distance_m:.3} m, margin: {:.3} m\n\
Verdict: {}\n",
            self.stopping_a_m,
            self.stopping_b_m,
            self.margin_m,
            if self.clear {
                "both cranes stop before they touch"
            } else {
                "the cranes touch before both have stopped"
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crane(v: f64) -> CraneApproach {
        CraneApproach {
            speed_m_s: v,
            delay_s: 0.2,
            deceleration_m_s2: 0.5,
        }
    }

    #[test]
    fn two_cranes_add_their_stopping_distances() {
        // 0.5 m/s: 0.1 + 0.25 = 0.35 m each.
        let c = check_anti_collision(&crane(0.5), &crane(0.5), 1.0).unwrap();
        assert!((c.stopping_a_m - 0.35).abs() < 1e-12);
        assert!((c.margin_m - 0.3).abs() < 1e-12);
        assert!(c.clear && c.report(1.0).contains("before they touch"));
    }

    #[test]
    fn a_parked_crane_counts_as_zero_and_a_short_gap_fails() {
        let c = check_anti_collision(&crane(0.5), &crane(0.0), 0.3).unwrap();
        assert_eq!(c.stopping_b_m, 0.0);
        assert!(!c.clear);
        assert!(c.report(0.3).contains("touch before both"));
    }

    #[test]
    fn bad_inputs_are_refused() {
        assert!(check_anti_collision(&crane(0.5), &crane(0.5), -1.0).is_err());
        let mut b = crane(0.5);
        b.deceleration_m_s2 = 0.0;
        assert!(check_anti_collision(&crane(0.5), &b, 1.0).is_err());
    }
}
