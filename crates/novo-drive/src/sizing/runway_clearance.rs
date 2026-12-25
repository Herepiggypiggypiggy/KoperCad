//! Clearance at the end of a runway or a lift (crane kit): does the travel stop in front of the
//! buffer, after the limit switch has acted?
//!
//! Plain kinematics. The limit switch sits a set distance before the end stop. When it opens, the
//! drive reacts after a delay at constant speed, then the brake or the drive decelerates at a
//! constant rate. The distance used up is `v * delay + v^2 / (2 a)`. What remains of the distance
//! between the limit switch and the end stop is the margin. The report names what is assumed:
//! constant speed during the delay, constant deceleration, and no creep from a worn brake. A
//! calculation aid, never a design approval.

use crate::error::{self, InputError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearanceInputs {
    /// Speed when the limit switch acts, in m/s.
    pub speed_m_s: f64,
    /// Time from the switch opening to the brake or drive acting, in seconds.
    pub delay_s: f64,
    /// Deceleration once it acts, in m/s2.
    pub deceleration_m_s2: f64,
    /// Distance from the limit switch trip point to the end stop, in metres.
    pub limit_to_stop_m: f64,
    /// Stroke of the buffer that may still be used, in metres (0: the buffer is not counted).
    pub buffer_stroke_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearanceCheck {
    pub reaction_m: f64,
    pub braking_m: f64,
    pub stopping_m: f64,
    /// Distance left in front of the end stop; negative when the stop is reached.
    pub margin_m: f64,
    /// The travel stops before the end stop.
    pub clear: bool,
    /// The travel stops before the end stop or inside the usable buffer stroke.
    pub within_buffer: bool,
}

pub fn check_clearance(i: &ClearanceInputs) -> Result<ClearanceCheck, InputError> {
    error::positive("speed_m_s", i.speed_m_s)?;
    error::non_negative("delay_s", i.delay_s)?;
    error::positive("deceleration_m_s2", i.deceleration_m_s2)?;
    error::non_negative("limit_to_stop_m", i.limit_to_stop_m)?;
    error::non_negative("buffer_stroke_m", i.buffer_stroke_m)?;
    let reaction_m = i.speed_m_s * i.delay_s;
    let braking_m = i.speed_m_s * i.speed_m_s / (2.0 * i.deceleration_m_s2);
    let stopping_m = reaction_m + braking_m;
    let margin_m = i.limit_to_stop_m - stopping_m;
    Ok(ClearanceCheck {
        reaction_m,
        braking_m,
        stopping_m,
        margin_m,
        clear: margin_m >= 0.0,
        within_buffer: margin_m + i.buffer_stroke_m >= 0.0,
    })
}

impl ClearanceCheck {
    pub fn report(&self, i: &ClearanceInputs) -> String {
        let mut out = String::from(
            "Runway end clearance (estimate, a calculation aid; not a design approval)\n",
        );
        out.push_str(&format!(
            "Reaction distance: {:.3} m ({:.2} m/s over {:.2} s, constant speed)\n",
            self.reaction_m, i.speed_m_s, i.delay_s
        ));
        out.push_str(&format!(
            "Braking distance: {:.3} m (constant deceleration {:.2} m/s2)\n",
            self.braking_m, i.deceleration_m_s2
        ));
        out.push_str(&format!(
            "Stopping distance: {:.3} m of {:.3} m between the limit switch and the end stop\n",
            self.stopping_m, i.limit_to_stop_m
        ));
        out.push_str(&format!("Margin: {:.3} m\n", self.margin_m));
        if i.buffer_stroke_m <= 0.0 {
            out.push_str("Buffer: not counted, no stroke given\n");
        }
        out.push_str(&format!(
            "Verdict: {}\n",
            if self.clear {
                "stops in front of the end stop"
            } else if self.within_buffer {
                "reaches the end stop and uses the buffer stroke"
            } else {
                "runs into the end stop beyond the buffer stroke"
            }
        ));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> ClearanceInputs {
        ClearanceInputs {
            speed_m_s: 0.5,
            delay_s: 0.2,
            deceleration_m_s2: 0.5,
            limit_to_stop_m: 1.0,
            buffer_stroke_m: 0.0,
        }
    }

    #[test]
    fn the_stopping_distance_matches_the_hand_calculation() {
        // 0.5 x 0.2 = 0.1 m reaction, 0.25 / 1.0 = 0.25 m braking.
        let c = check_clearance(&base()).unwrap();
        assert!((c.reaction_m - 0.1).abs() < 1e-12);
        assert!((c.braking_m - 0.25).abs() < 1e-12);
        assert!((c.margin_m - 0.65).abs() < 1e-12);
        assert!(c.clear && c.within_buffer);
    }

    #[test]
    fn a_short_run_uses_the_buffer_and_a_shorter_one_runs_past_it() {
        let mut i = base();
        i.limit_to_stop_m = 0.3;
        i.buffer_stroke_m = 0.1;
        let c = check_clearance(&i).unwrap();
        assert!(!c.clear && c.within_buffer);
        assert!(c.report(&i).contains("uses the buffer stroke"));
        i.limit_to_stop_m = 0.1;
        let c = check_clearance(&i).unwrap();
        assert!(!c.within_buffer);
        assert!(c.report(&i).contains("beyond the buffer stroke"));
    }

    #[test]
    fn a_missing_buffer_is_said_and_bad_inputs_are_refused() {
        assert!(base().buffer_stroke_m == 0.0);
        let c = check_clearance(&base()).unwrap();
        assert!(c.report(&base()).contains("Buffer: not counted"));
        let mut i = base();
        i.deceleration_m_s2 = 0.0;
        assert!(check_clearance(&i).is_err());
    }
}
