//! Brake sizing and stopping distance for hoists and travel drives.
//!
//! A holding brake is checked against the static load torque (no help from friction). Hoist stopping
//! uses the shaft torque balance with the drivetrain efficiency applied to the weight as in
//! `mechanics` (`m g k / eta` raising, `m g k eta` lowering). Stopping
//! uses a constant braking torque; the brake apply delay is a stretch at constant speed, which
//! assumes the drive keeps the speed until the brake bites. Both are models, stated here.

use super::TableStatus;
use crate::GRAVITY;
use crate::error::{self, InputError};

/// Holding-brake check for a hoist.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoistBrakeCheck {
    /// Torque of the weight on the brake shaft, `m g k`.
    pub static_torque_nm: f64,
    /// Smallest rated brake torque, `psi * static`.
    pub required_nm: f64,
    /// Rated over static torque.
    pub margin: f64,
    pub ok: bool,
    /// Tag of the required factor.
    pub status: TableStatus,
}

/// Required holding factor `psi` of brake torque over load torque, typically 1.5 to 2.5 by
/// mechanism class. 1.5 here is unverified.
pub const UNVERIFIED_HOLDING_FACTOR: f64 = 1.5;

/// Check a brake: `metres_per_rad` is hook travel per radian of the brake shaft
/// (`Hoist::metres_per_rad`).
pub fn hoist_brake_check(
    hook_mass_kg: f64,
    metres_per_rad: f64,
    rated_torque_nm: f64,
    holding_factor: f64,
    status: TableStatus,
) -> Result<HoistBrakeCheck, InputError> {
    error::positive("hook_mass_kg", hook_mass_kg)?;
    error::positive("metres_per_rad", metres_per_rad)?;
    error::positive("rated_torque_nm", rated_torque_nm)?;
    error::positive("holding_factor", holding_factor)?;
    let stat = hook_mass_kg * GRAVITY * metres_per_rad;
    Ok(HoistBrakeCheck {
        static_torque_nm: stat,
        required_nm: holding_factor * stat,
        margin: rated_torque_nm / stat,
        ok: rated_torque_nm >= holding_factor * stat,
        status,
    })
}

/// Direction of the load when the brake is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoistDirection {
    Raising,
    Lowering,
}

/// Result of a stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    pub deceleration_m_s2: f64,
    pub time_s: f64,
    /// Distance travelled during the apply delay plus the braking distance.
    pub distance_m: f64,
}

/// Stopping a hoist from `speed_m_s`. `brake_torque_nm` is the brake shaft torque,
/// `motor_inertia_kg_m2` everything rotating on that shaft. Shaft balance: `T_brake + m g k / eta`
/// raising, `T_brake - m g k eta` lowering, over `J + m k^2`. Errors when the brake cannot stop a lowering load.
#[allow(clippy::too_many_arguments)]
pub fn hoist_stop(
    hook_mass_kg: f64,
    metres_per_rad: f64,
    efficiency: f64,
    brake_torque_nm: f64,
    motor_inertia_kg_m2: f64,
    speed_m_s: f64,
    delay_s: f64,
    direction: HoistDirection,
) -> Result<Stop, InputError> {
    error::positive("hook_mass_kg", hook_mass_kg)?;
    error::positive("metres_per_rad", metres_per_rad)?;
    error::fraction("efficiency", efficiency)?;
    error::positive("brake_torque_nm", brake_torque_nm)?;
    error::non_negative("motor_inertia_kg_m2", motor_inertia_kg_m2)?;
    error::positive("speed_m_s", speed_m_s)?;
    error::non_negative("delay_s", delay_s)?;
    // Shaft domain, same convention as `mechanics`: the brake sits on the motor shaft, the weight
    // reaches it as `m g k / eta` when raising and `m g k eta` when lowering (losses always cost).
    let weight_torque = hook_mass_kg * GRAVITY * metres_per_rad;
    let net_torque = match direction {
        HoistDirection::Raising => brake_torque_nm + weight_torque / efficiency,
        HoistDirection::Lowering => brake_torque_nm - weight_torque * efficiency,
    };
    if net_torque <= 0.0 {
        return Err(InputError::Inconsistent {
            what: "brake torque does not hold the load, it cannot stop it",
        });
    }
    // Hook mass reflected to the shaft is `m k^2`; shaft deceleration times `k` is hook deceleration.
    let j_eq = motor_inertia_kg_m2 + hook_mass_kg * metres_per_rad.powi(2);
    Ok(stop(net_torque / j_eq * metres_per_rad, speed_m_s, delay_s))
}

fn stop(a: f64, v: f64, delay_s: f64) -> Stop {
    let t = v / a;
    Stop {
        deceleration_m_s2: a,
        time_s: delay_s + t,
        distance_m: v * delay_s + v * v / (2.0 * a),
    }
}

/// Result of stopping a travelling machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelStop {
    pub stop: Stop,
    /// The wheels would slip: the deceleration is the adhesion limit, not the brake torque.
    pub adhesion_limited: bool,
}

/// Inputs for a travel stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TravelBrake {
    pub mass_kg: f64,
    /// Equivalent translating mass including rotating inertia (`TravelMachine::equivalent_mass_kg`).
    pub equivalent_mass_kg: f64,
    pub wheel_diameter_m: f64,
    /// Gear ratio from the brake shaft to the wheel (1 when the brake sits on the wheel shaft).
    pub gear_ratio: f64,
    pub efficiency: f64,
    pub brake_torque_nm: f64,
    /// Share of the weight on braked wheels.
    pub braked_fraction: f64,
    pub adhesion_mu: f64,
    /// Resistance that helps stopping (rolling, uphill slope), in N.
    pub assist_n: f64,
    pub speed_m_s: f64,
    pub delay_s: f64,
}

/// Stopping distance of a travelling machine, limited by adhesion.
pub fn travel_stop(b: &TravelBrake) -> Result<TravelStop, InputError> {
    error::positive("mass_kg", b.mass_kg)?;
    error::positive("equivalent_mass_kg", b.equivalent_mass_kg)?;
    error::positive("wheel_diameter_m", b.wheel_diameter_m)?;
    error::positive("gear_ratio", b.gear_ratio)?;
    error::fraction("efficiency", b.efficiency)?;
    error::positive("brake_torque_nm", b.brake_torque_nm)?;
    error::fraction("braked_fraction", b.braked_fraction)?;
    error::positive("adhesion_mu", b.adhesion_mu)?;
    error::non_negative("assist_n", b.assist_n)?;
    error::positive("speed_m_s", b.speed_m_s)?;
    error::non_negative("delay_s", b.delay_s)?;
    let f_brake = b.brake_torque_nm * b.gear_ratio * b.efficiency / (b.wheel_diameter_m / 2.0);
    let f_grip = b.adhesion_mu * b.braked_fraction * b.mass_kg * GRAVITY;
    let limited = f_brake > f_grip;
    let f = f_brake.min(f_grip) + b.assist_n;
    Ok(TravelStop {
        stop: stop(f / b.equivalent_mass_kg, b.speed_m_s, b.delay_s),
        adhesion_limited: limited,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn brake_check_hand_calculation() {
        // 5000 kg, k = 0.015 m/rad: static 5000*9.80665*0.015 = 735.5 Nm; need 1.5x = 1103.2
        let k = 0.015;
        let ok = hoist_brake_check(5000.0, k, 1200.0, 1.5, TableStatus::Unverified).unwrap();
        close(ok.static_torque_nm, 735.499, 1e-5);
        close(ok.required_nm, 1103.249, 1e-5);
        close(ok.margin, 1200.0 / 735.499, 1e-5);
        assert!(ok.ok);
        let low = hoist_brake_check(5000.0, k, 1000.0, 1.5, TableStatus::Unverified).unwrap();
        assert!(!low.ok);
    }

    #[test]
    fn lowering_stop_hand_calculation() {
        // k=0.015, eta 0.9, T=1200; weight torque 735.5; net = 1200 - 735.5*0.9 = 537.95 Nm;
        // J_eq = 5000*k^2 = 1.125 kg m2; a = net/J_eq*k = 7.172 m/s2
        let s = hoist_stop(
            5000.0,
            0.015,
            0.9,
            1200.0,
            0.0,
            0.5,
            0.1,
            HoistDirection::Lowering,
        )
        .unwrap();
        let net = 1200.0 - 5000.0 * GRAVITY * 0.015 * 0.9;
        let a = net / (5000.0 * 0.015f64.powi(2)) * 0.015;
        close(a, 7.172, 1e-3);
        close(s.deceleration_m_s2, a, 1e-12);
        close(s.distance_m, 0.5 * 0.1 + 0.25 / (2.0 * a), 1e-12);
        close(s.time_s, 0.1 + 0.5 / a, 1e-12);
    }

    #[test]
    fn raising_stops_faster_than_lowering() {
        let up = hoist_stop(
            5000.0,
            0.015,
            0.9,
            1200.0,
            0.0,
            0.5,
            0.0,
            HoistDirection::Raising,
        )
        .unwrap();
        let down = hoist_stop(
            5000.0,
            0.015,
            0.9,
            1200.0,
            0.0,
            0.5,
            0.0,
            HoistDirection::Lowering,
        )
        .unwrap();
        assert!(up.distance_m < down.distance_m);
    }

    #[test]
    fn rotor_inertia_lengthens_stop() {
        let a = hoist_stop(
            5000.0,
            0.015,
            0.9,
            1200.0,
            0.0,
            0.5,
            0.0,
            HoistDirection::Lowering,
        )
        .unwrap();
        // J = 0.5 kg m2 -> 0.5/0.015^2 = 2222 kg extra
        let b = hoist_stop(
            5000.0,
            0.015,
            0.9,
            1200.0,
            0.5,
            0.5,
            0.0,
            HoistDirection::Lowering,
        )
        .unwrap();
        close(
            b.deceleration_m_s2,
            a.deceleration_m_s2 * 5000.0 / (5000.0 + 0.5 / 0.015f64.powi(2)),
            1e-12,
        );
    }

    #[test]
    fn weak_brake_cannot_stop_a_lowering_load() {
        assert!(
            hoist_stop(
                5000.0,
                0.015,
                0.9,
                500.0,
                0.0,
                0.5,
                0.0,
                HoistDirection::Lowering
            )
            .is_err()
        );
    }

    fn crane() -> TravelBrake {
        TravelBrake {
            mass_kg: 20_000.0,
            equivalent_mass_kg: 20_000.0,
            wheel_diameter_m: 0.4,
            gear_ratio: 25.0,
            efficiency: 0.9,
            brake_torque_nm: 20.0,
            braked_fraction: 0.5,
            adhesion_mu: 0.15,
            assist_n: 794.34,
            speed_m_s: 1.0,
            delay_s: 0.2,
        }
    }

    #[test]
    fn travel_stop_hand_calculation() {
        // F_brake = 20*25*0.9/0.2 = 2250 N (grip 14710 N, not limited); + 794.34 -> 3044.34 N
        let r = travel_stop(&crane()).unwrap();
        assert!(!r.adhesion_limited);
        let a = 3044.34 / 20_000.0;
        close(r.stop.deceleration_m_s2, a, 1e-9);
        close(r.stop.distance_m, 0.2 + 1.0 / (2.0 * a), 1e-9);
    }

    #[test]
    fn strong_brake_is_adhesion_limited() {
        let mut b = crane();
        b.brake_torque_nm = 200.0; // 22500 N > grip 14709.98 N
        let r = travel_stop(&b).unwrap();
        assert!(r.adhesion_limited);
        close(
            r.stop.deceleration_m_s2,
            (0.15 * 0.5 * 20_000.0 * GRAVITY + 794.34) / 20_000.0,
            1e-9,
        );
    }
}
