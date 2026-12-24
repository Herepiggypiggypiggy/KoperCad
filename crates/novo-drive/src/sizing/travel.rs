//! Travel resistance and drive sizing for a wheeled machine on rails (bridge, trolley, gantry),
//! adhesion and swing limits, and rail skew.
//!
//! Physics only. The rolling friction arm, bearing friction and flange factor are inputs: they
//! are model values, not exact. All speeds in m/s, forces in N, torques in N m.

use crate::GRAVITY;
use crate::error::{self, InputError};

/// Mechanical data of one travelling machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelMachine {
    /// Total moving mass including the load, in kg.
    pub mass_kg: f64,
    pub wheel_diameter_m: f64,
    /// Axle (bearing journal) diameter in m.
    pub axle_diameter_m: f64,
    /// Rolling friction lever arm `f` of wheel on rail in m (a fraction of a millimetre for steel).
    pub rolling_arm_m: f64,
    /// Friction coefficient of the wheel bearings (about 0.001 for rolling bearings).
    pub bearing_mu: f64,
    /// Extra resistance of flanges and misalignment, 1.0 or more.
    pub flange_factor: f64,
    /// Share of the weight on driven wheels, in `(0, 1]`.
    pub driven_fraction: f64,
    /// Rotating inertia of motors and gearboxes reflected to the wheel shaft, in kg m2.
    pub rotating_inertia_at_wheel_kg_m2: f64,
    /// Gearbox ratio motor shaft to wheel shaft (`i`).
    pub gear_ratio: f64,
    /// Drivetrain efficiency, in `(0, 1]`.
    pub efficiency: f64,
}

impl TravelMachine {
    fn validate(&self) -> Result<(), InputError> {
        error::positive("mass_kg", self.mass_kg)?;
        error::positive("wheel_diameter_m", self.wheel_diameter_m)?;
        error::positive("axle_diameter_m", self.axle_diameter_m)?;
        error::non_negative("rolling_arm_m", self.rolling_arm_m)?;
        error::non_negative("bearing_mu", self.bearing_mu)?;
        error::positive("flange_factor", self.flange_factor)?;
        error::fraction("driven_fraction", self.driven_fraction)?;
        error::non_negative(
            "rotating_inertia_at_wheel_kg_m2",
            self.rotating_inertia_at_wheel_kg_m2,
        )?;
        error::positive("gear_ratio", self.gear_ratio)?;
        error::fraction("efficiency", self.efficiency)?;
        Ok(())
    }

    fn wheel_radius_m(&self) -> f64 {
        self.wheel_diameter_m / 2.0
    }

    /// Mass plus the wheel-shaft inertia as translating mass: `m + J / r^2`.
    pub fn equivalent_mass_kg(&self) -> f64 {
        self.mass_kg + self.rotating_inertia_at_wheel_kg_m2 / self.wheel_radius_m().powi(2)
    }

    /// Rolling resistance `m g (2 f + mu d) / D * c` on level rails.
    pub fn rolling_resistance_n(&self) -> Result<f64, InputError> {
        self.validate()?;
        Ok(self.mass_kg
            * GRAVITY
            * (2.0 * self.rolling_arm_m + self.bearing_mu * self.axle_diameter_m)
            / self.wheel_diameter_m
            * self.flange_factor)
    }
}

/// Operating case to size for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelCase {
    pub speed_m_s: f64,
    /// Time to reach the speed from standstill, in s.
    pub accel_time_s: f64,
    /// Rail slope as rise over run (0.003 = 3 mm per m); positive is uphill in the driving direction.
    pub slope: f64,
    /// Wind or other external force against the motion, in N (may be 0).
    pub wind_n: f64,
}

/// Sizing result. `peak` figures are at the end of the acceleration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelSizing {
    pub rolling_n: f64,
    pub slope_n: f64,
    pub acceleration_n: f64,
    /// Force at the wheels for steady speed.
    pub steady_force_n: f64,
    /// Force at the wheels while accelerating.
    pub peak_force_n: f64,
    pub acceleration_m_s2: f64,
    /// Mechanical power at the motor shafts for steady speed in W.
    pub steady_power_w: f64,
    pub peak_power_w: f64,
    /// Total motor shaft torque summed over all driven motors.
    pub steady_motor_torque_nm: f64,
    pub peak_motor_torque_nm: f64,
}

/// Size the drive for a case: `P = F v / eta`, `T = F (D/2) / (i eta)`.
pub fn size_travel(m: &TravelMachine, c: &TravelCase) -> Result<TravelSizing, InputError> {
    m.validate()?;
    error::positive("speed_m_s", c.speed_m_s)?;
    error::positive("accel_time_s", c.accel_time_s)?;
    error::finite("slope", c.slope)?;
    error::non_negative("wind_n", c.wind_n)?;
    let rolling = m.rolling_resistance_n()?;
    let sin_theta = c.slope / (1.0 + c.slope * c.slope).sqrt();
    let slope_n = m.mass_kg * GRAVITY * sin_theta;
    let a = c.speed_m_s / c.accel_time_s;
    let acc_n = m.equivalent_mass_kg() * a;
    let steady = (rolling + slope_n + c.wind_n).max(0.0);
    let peak = (rolling + slope_n + c.wind_n + acc_n).max(0.0);
    let torque = |f: f64| f * m.wheel_radius_m() / (m.gear_ratio * m.efficiency);
    Ok(TravelSizing {
        rolling_n: rolling,
        slope_n,
        acceleration_n: acc_n,
        steady_force_n: steady,
        peak_force_n: peak,
        acceleration_m_s2: a,
        steady_power_w: steady * c.speed_m_s / m.efficiency,
        peak_power_w: peak * c.speed_m_s / m.efficiency,
        steady_motor_torque_nm: torque(steady),
        peak_motor_torque_nm: torque(peak),
    })
}

/// Largest acceleration the driven wheels can transmit without slipping:
/// `a = (mu_ad f m g - R) / m_eq`, where `resistance_n` is the total resistance.
/// Returns 0 when adhesion does not even cover the resistance.
pub fn max_acceleration_adhesion(
    m: &TravelMachine,
    adhesion_mu: f64,
    resistance_n: f64,
) -> Result<f64, InputError> {
    m.validate()?;
    error::positive("adhesion_mu", adhesion_mu)?;
    error::non_negative("resistance_n", resistance_n)?;
    let traction = adhesion_mu * m.driven_fraction * m.mass_kg * GRAVITY;
    Ok(((traction - resistance_n) / m.equivalent_mass_kg()).max(0.0))
}

/// Acceleration that keeps the quasi-static swing angle of a hanging load below `max_angle_rad`:
/// `a = g tan(angle)`. A first limit; the load also swings dynamically.
pub fn max_acceleration_for_swing(max_angle_rad: f64) -> Result<f64, InputError> {
    error::positive("max_angle_rad", max_angle_rad)?;
    if max_angle_rad >= std::f64::consts::FRAC_PI_2 {
        return Err(InputError::OutOfRange {
            field: "max_angle_rad",
            value: max_angle_rad,
            min: 0.0,
            max: std::f64::consts::FRAC_PI_2,
        });
    }
    Ok(GRAVITY * max_angle_rad.tan())
}

/// Speed difference between the two rails when the drives slip differently: `v (s_a - s_b)`.
pub fn rail_speed_difference_m_s(
    speed_m_s: f64,
    slip_a: f64,
    slip_b: f64,
) -> Result<f64, InputError> {
    error::positive("speed_m_s", speed_m_s)?;
    error::finite("slip_a", slip_a)?;
    error::finite("slip_b", slip_b)?;
    Ok(speed_m_s * (slip_a - slip_b).abs())
}

/// Time until a steady speed difference has moved one rail ahead by `clearance_m`
/// (the play of the guide rollers or flanges). `None` when there is no difference.
pub fn skew_time_to_clearance_s(
    clearance_m: f64,
    speed_difference_m_s: f64,
) -> Result<Option<f64>, InputError> {
    error::positive("clearance_m", clearance_m)?;
    error::non_negative("speed_difference_m_s", speed_difference_m_s)?;
    Ok((speed_difference_m_s > 0.0).then_some(clearance_m / speed_difference_m_s))
}

/// Skew angle (rad) of a bridge of `span_m` when one rail is `offset_m` ahead: `atan(offset / span)`.
pub fn skew_angle_rad(offset_m: f64, span_m: f64) -> Result<f64, InputError> {
    error::non_negative("offset_m", offset_m)?;
    error::positive("span_m", span_m)?;
    Ok((offset_m / span_m).atan())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
    }

    fn bridge() -> TravelMachine {
        TravelMachine {
            mass_kg: 20_000.0,
            wheel_diameter_m: 0.4,
            axle_diameter_m: 0.08,
            rolling_arm_m: 0.0005,
            bearing_mu: 0.001,
            flange_factor: 1.5,
            driven_fraction: 0.5,
            rotating_inertia_at_wheel_kg_m2: 0.0,
            gear_ratio: 25.0,
            efficiency: 0.9,
        }
    }

    #[test]
    fn rolling_resistance_hand_calculation() {
        // m g (2*0.0005 + 0.001*0.08)/0.4 * 1.5 = 20000*9.80665*0.00108/0.4*1.5
        let r = bridge().rolling_resistance_n().unwrap();
        close(r, 20_000.0 * GRAVITY * 0.00108 / 0.4 * 1.5, 1e-12);
        close(r, 794.34, 1e-4);
    }

    #[test]
    fn size_level_travel_hand_calculation() {
        let c = TravelCase {
            speed_m_s: 0.5,
            accel_time_s: 5.0,
            slope: 0.0,
            wind_n: 0.0,
        };
        let s = size_travel(&bridge(), &c).unwrap();
        close(s.acceleration_m_s2, 0.1, 1e-12);
        close(s.acceleration_n, 2000.0, 1e-12);
        close(s.peak_force_n, 794.34 + 2000.0, 1e-4);
        // steady power 794.34*0.5/0.9
        close(s.steady_power_w, 794.34 * 0.5 / 0.9, 1e-4);
        // peak motor torque: F*(0.2)/(25*0.9)
        close(s.peak_motor_torque_nm, (794.34 + 2000.0) * 0.2 / 22.5, 1e-4);
    }

    #[test]
    fn slope_and_wind_add_and_inertia_counts() {
        let mut m = bridge();
        m.rotating_inertia_at_wheel_kg_m2 = 4.0; // 4/0.04 = 100 kg
        close(m.equivalent_mass_kg(), 20_100.0, 1e-12);
        let c = TravelCase {
            speed_m_s: 1.0,
            accel_time_s: 10.0,
            slope: 0.003,
            wind_n: 300.0,
        };
        let s = size_travel(&m, &c).unwrap();
        let sin = 0.003 / (1.0f64 + 0.003 * 0.003).sqrt();
        close(s.slope_n, 20_000.0 * GRAVITY * sin, 1e-12);
        close(s.acceleration_n, 20_100.0 * 0.1, 1e-12);
        close(
            s.steady_force_n,
            m.rolling_resistance_n().unwrap() + s.slope_n + 300.0,
            1e-12,
        );
    }

    #[test]
    fn downhill_steady_force_never_negative() {
        let c = TravelCase {
            speed_m_s: 1.0,
            accel_time_s: 5.0,
            slope: -0.5,
            wind_n: 0.0,
        };
        assert_eq!(size_travel(&bridge(), &c).unwrap().steady_force_n, 0.0);
    }

    #[test]
    fn adhesion_limit_hand_calculation() {
        // mu 0.15, half driven: traction 0.075*20000*g = 14710 N; resistance 794.34 -> a = 0.6958
        let a = max_acceleration_adhesion(&bridge(), 0.15, 794.34).unwrap();
        close(a, (0.075 * 20_000.0 * GRAVITY - 794.34) / 20_000.0, 1e-9);
        assert_eq!(
            max_acceleration_adhesion(&bridge(), 0.001, 794.34).unwrap(),
            0.0
        );
    }

    #[test]
    fn swing_limit_is_g_tan() {
        // 1 degree
        let a = max_acceleration_for_swing(1.0f64.to_radians()).unwrap();
        close(a, 0.171_18, 1e-4);
        assert!(max_acceleration_for_swing(1.6).is_err());
    }

    #[test]
    fn skew_numbers() {
        let dv = rail_speed_difference_m_s(1.0, 0.04, 0.03).unwrap();
        close(dv, 0.01, 1e-12);
        let t = skew_time_to_clearance_s(0.02, dv).unwrap().unwrap();
        close(t, 2.0, 1e-12);
        assert_eq!(skew_time_to_clearance_s(0.02, 0.0).unwrap(), None);
        close(skew_angle_rad(0.02, 20.0).unwrap(), 0.001, 1e-6);
    }

    #[test]
    fn invalid_machine_is_rejected() {
        let mut m = bridge();
        m.efficiency = 1.2;
        assert!(m.rolling_resistance_n().is_err());
        let mut m = bridge();
        m.wheel_diameter_m = 0.0;
        assert!(m.rolling_resistance_n().is_err());
    }
}
