//! Lifts and turntables: the two units that move an item between belt levels or belt directions.
//!
//! Both are cycled machines, so the sizing is a motion profile, not a belt force. A lift raises a
//! carriage with the item through a height with a trapezoid speed profile; a turntable turns a disc
//! with the item through an angle with a trapezoid angular speed profile. For each the model gives
//! the cycle time, the highest rate, the peak and the average motor power, and says in plain words
//! when the item does not fit the unit.
//!
//! Masses, accelerations and efficiencies are planning values (estimate).
//!
//! ```text
//! lift      F = (m_carriage + m_item - m_counter) * (g + a)          at the start
//!           P_peak = F * v / eta
//! turntable T = J * alpha  (J = 1/2 m_disc r^2 + m_item d^2 + J_item)  at the start
//!           P_peak = T * omega / eta
//! ```

use super::belt::{G, MOTORS};

/// Efficiency of the lift or turntable drive train (planning value).
pub const EFFICIENCY: f64 = 0.80;

/// A trapezoid (or, for short moves, triangle) motion profile over `distance` with a speed limit
/// and an acceleration. Returns (total time s, time at constant speed s, peak speed reached).
pub fn profile(distance: f64, v_max: f64, accel: f64) -> Result<(f64, f64, f64), String> {
    for (what, v) in [
        ("distance", distance),
        ("speed", v_max),
        ("acceleration", accel),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("the {what} must be above 0"));
        }
    }
    let ramp = v_max * v_max / accel; // distance to accelerate and decelerate
    if distance >= ramp {
        let cruise = (distance - ramp) / v_max;
        Ok((2.0 * v_max / accel + cruise, cruise, v_max))
    } else {
        let peak = (distance * accel).sqrt();
        Ok((2.0 * peak / accel, 0.0, peak))
    }
}

/// A lift.
#[derive(Debug, Clone, PartialEq)]
pub struct Lift {
    pub height_m: f64,
    pub speed_m_s: f64,
    pub accel_m_s2: f64,
    pub carriage_kg: f64,
    pub counterweight_kg: f64,
    /// Time to push the item on and off the carriage at both ends together, s.
    pub transfer_s: f64,
}

/// A turntable.
#[derive(Debug, Clone, PartialEq)]
pub struct Turntable {
    pub disc_diameter_m: f64,
    pub disc_kg: f64,
    pub angle_deg: f64,
    /// Highest turning speed, rad/s.
    pub omega_rad_s: f64,
    pub alpha_rad_s2: f64,
    pub transfer_s: f64,
}

/// The item moved.
#[derive(Debug, Clone, PartialEq)]
pub struct Load {
    pub mass_kg: f64,
    pub length_mm: f64,
    pub width_mm: f64,
}

/// The result of a sizing.
#[derive(Debug, Clone, PartialEq)]
pub struct Sizing {
    /// Time of the move itself, s.
    pub move_s: f64,
    /// Whole cycle with the transfer at both ends, s (a lift also needs to come back: twice the
    /// move for a lift with one item per trip).
    pub cycle_s: f64,
    pub cycles_per_min: f64,
    pub peak_kw: f64,
    pub average_kw: f64,
    /// The smallest catalogue motor at least as large as the peak power over 1.8 (a motor may
    /// carry that multiple for a second), kW.
    pub motor_kw: f64,
    pub notes: Vec<String>,
}

fn motor_for(peak_kw: f64) -> Result<f64, String> {
    let need = peak_kw / 1.8;
    MOTORS
        .iter()
        .map(|(k, _)| *k)
        .find(|k| *k >= need)
        .ok_or_else(|| format!("the peak of {peak_kw:.1} kW is above the largest planning motor"))
}

impl Lift {
    /// Size the lift for this load. One trip up with the item, one trip back empty.
    pub fn size(&self, load: &Load) -> Result<Sizing, String> {
        if self.counterweight_kg < 0.0 || self.carriage_kg <= 0.0 || load.mass_kg <= 0.0 {
            return Err("the masses must be above 0 (the counterweight may be 0)".into());
        }
        let (t, cruise, peak) = profile(self.height_m, self.speed_m_s, self.accel_m_s2)?;
        let net_up = self.carriage_kg + load.mass_kg - self.counterweight_kg;
        let net_down = self.carriage_kg - self.counterweight_kg;
        // power is taken at the end of the acceleration, at peak speed; a net negative force
        // (a heavy counterweight) is braking and counts by its size
        let f_up = (net_up * (G + self.accel_m_s2)).abs();
        let peak_kw = f_up * peak / 1000.0 / EFFICIENCY;
        // energy of one cycle: potential energy up (item and net carriage) plus the kinetic
        // energy of the speed up and down, over the efficiency; the way down gives back what the
        // net weight holds, which the drive does not return to the line, so only the up trip counts
        let e_up = (net_up.max(0.0) * G * self.height_m
            + 0.5 * (self.carriage_kg + load.mass_kg) * peak * peak)
            / EFFICIENCY;
        let e_down = (-net_down.min(0.0) * G * self.height_m
            + 0.5 * self.carriage_kg * peak * peak)
            / EFFICIENCY;
        let cycle_s = 2.0 * t + self.transfer_s;
        let average_kw = (e_up + e_down) / cycle_s / 1000.0;
        let mut notes = Vec::new();
        if cruise == 0.0 {
            notes.push(format!(
                "the lift never reaches its speed of {:.2} m/s over {:.2} m; it peaks at {:.2} m/s",
                self.speed_m_s, self.height_m, peak
            ));
        }
        if self.counterweight_kg > 0.0 {
            let balance = self.counterweight_kg / (self.carriage_kg + load.mass_kg);
            notes.push(format!(
                "the counterweight carries {:.0} % of the loaded carriage",
                balance * 100.0
            ));
        }
        Ok(Sizing {
            move_s: t,
            cycle_s,
            cycles_per_min: 60.0 / cycle_s,
            peak_kw,
            average_kw,
            motor_kw: motor_for(peak_kw)?,
            notes,
        })
    }
}

impl Turntable {
    /// Size the turntable. The item stands with its centre `offset_m` from the axis.
    pub fn size(&self, load: &Load, offset_m: f64) -> Result<Sizing, String> {
        if self.disc_kg <= 0.0 || load.mass_kg <= 0.0 || self.disc_diameter_m <= 0.0 {
            return Err("the disc and the item must have a mass and a size".into());
        }
        let r = self.disc_diameter_m / 2.0;
        let mut notes = Vec::new();
        // the corner of the item farthest from the axis
        let half_l = load.length_mm / 2000.0;
        let half_w = load.width_mm / 2000.0;
        let reach = ((offset_m.abs() + half_l).powi(2) + half_w.powi(2)).sqrt();
        if reach > r {
            return Err(format!(
                "the item reaches {reach:.2} m from the axis, beyond the disc radius of {r:.2} m"
            ));
        }
        let j_item = load.mass_kg * (load.length_mm.powi(2) + load.width_mm.powi(2)) / 12.0e6;
        let j = 0.5 * self.disc_kg * r * r + load.mass_kg * offset_m * offset_m + j_item;
        let angle = self.angle_deg.to_radians();
        let (t, _, peak) = profile(angle, self.omega_rad_s, self.alpha_rad_s2)?;
        let torque = j * self.alpha_rad_s2;
        let peak_kw = torque * peak / 1000.0 / EFFICIENCY;
        // the kinetic energy of the turn is brought up and brought down again
        let e = 2.0 * 0.5 * j * peak * peak / EFFICIENCY;
        let cycle_s = 2.0 * t + self.transfer_s;
        if (peak - self.omega_rad_s).abs() > 1e-9 {
            notes.push(format!(
                "the disc turns {:.0} degrees too short to reach {:.2} rad/s; it peaks at {:.2} rad/s",
                self.angle_deg, self.omega_rad_s, peak
            ));
        }
        notes.push(format!(
            "inertia {j:.2} kg m2, start torque {torque:.1} N m"
        ));
        Ok(Sizing {
            move_s: t,
            cycle_s,
            cycles_per_min: 60.0 / cycle_s,
            peak_kw,
            average_kw: e * 2.0 / cycle_s / 1000.0,
            motor_kw: motor_for(peak_kw)?,
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lift() -> Lift {
        Lift {
            height_m: 2.0,
            speed_m_s: 0.5,
            accel_m_s2: 1.0,
            carriage_kg: 40.0,
            counterweight_kg: 0.0,
            transfer_s: 4.0,
        }
    }

    fn load() -> Load {
        Load {
            mass_kg: 25.0,
            length_mm: 600.0,
            width_mm: 400.0,
        }
    }

    fn table() -> Turntable {
        Turntable {
            disc_diameter_m: 1.2,
            disc_kg: 30.0,
            angle_deg: 90.0,
            omega_rad_s: 2.0,
            alpha_rad_s2: 4.0,
            transfer_s: 3.0,
        }
    }

    #[test]
    fn a_trapezoid_move_is_ramps_plus_cruise() {
        // ramps together cover v^2/a = 0.25 m (0.5 s each); 1.75 m cruise = 3.5 s; total 4.5 s
        let (t, cruise, peak) = profile(2.0, 0.5, 1.0).unwrap();
        assert!((t - 4.5).abs() < 1e-9 && (cruise - 3.5).abs() < 1e-9 && peak == 0.5);
    }

    #[test]
    fn a_short_move_is_a_triangle_that_never_reaches_speed() {
        // 0.1 m at 1 m/s2: peak sqrt(0.1) = 0.316 m/s, time 2 * 0.316
        let (t, cruise, peak) = profile(0.1, 2.0, 1.0).unwrap();
        assert_eq!(cruise, 0.0);
        assert!((peak - 0.1f64.sqrt()).abs() < 1e-9);
        assert!((t - 2.0 * 0.1f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn the_profile_refuses_nonsense() {
        assert!(profile(0.0, 1.0, 1.0).is_err());
        assert!(profile(1.0, f64::NAN, 1.0).is_err());
    }

    #[test]
    fn the_lift_cycle_is_up_and_down_plus_the_transfer() {
        let s = lift().size(&load()).unwrap();
        assert!((s.move_s - 4.5).abs() < 1e-9);
        assert!((s.cycle_s - 13.0).abs() < 1e-9);
        assert!((s.cycles_per_min - 60.0 / 13.0).abs() < 1e-9);
    }

    #[test]
    fn the_lift_peak_power_is_force_times_speed_over_efficiency() {
        let s = lift().size(&load()).unwrap();
        // (40 + 25) * (9.81 + 1) * 0.5 / 0.8 = 439.2 W
        assert!((s.peak_kw - 0.4392).abs() < 0.001, "{}", s.peak_kw);
        assert!(s.motor_kw >= s.peak_kw / 1.8);
    }

    #[test]
    fn a_counterweight_cuts_the_average_power() {
        let plain = lift().size(&load()).unwrap();
        let mut balanced = lift();
        balanced.counterweight_kg = 52.0;
        let b = balanced.size(&load()).unwrap();
        assert!(b.average_kw < plain.average_kw / 2.0);
        assert!(b.notes.iter().any(|n| n.contains("counterweight")));
    }

    #[test]
    fn a_turntable_cycle_and_inertia_follow_from_the_disc_and_the_item() {
        let s = table().size(&load(), 0.0).unwrap();
        // 90 degrees = 1.5708 rad; ramp 2^2/4 = 1 rad each: trapezoid with cruise 0.5708 / 2 s
        let expect_t = 2.0 * 2.0 / 4.0 + (std::f64::consts::FRAC_PI_2 - 1.0) / 2.0;
        assert!((s.move_s - expect_t).abs() < 1e-9, "{}", s.move_s);
        assert!((s.cycle_s - (2.0 * expect_t + 3.0)).abs() < 1e-9);
        // J = 0.5 * 30 * 0.36 + 25 * (0.6^2 + 0.4^2) / 12 = 5.4 + 1.0833
        assert!(
            s.notes.iter().any(|n| n.contains("inertia 6.48")),
            "{:?}",
            s.notes
        );
    }

    #[test]
    fn an_item_that_overhangs_the_disc_is_refused_in_words() {
        let big = Load {
            mass_kg: 20.0,
            length_mm: 1200.0,
            width_mm: 800.0,
        };
        let e = table().size(&big, 0.0).unwrap_err();
        assert!(e.contains("beyond the disc radius"), "{e}");
    }

    #[test]
    fn an_off_centre_item_needs_more_torque() {
        let centred = table().size(&load(), 0.0).unwrap();
        let off = table().size(&load(), 0.15).unwrap();
        assert!(off.peak_kw > centred.peak_kw);
    }

    #[test]
    fn a_huge_peak_is_refused() {
        let mut l = lift();
        l.carriage_kg = 5000.0;
        l.speed_m_s = 2.0;
        assert!(l.size(&load()).is_err());
    }
}
