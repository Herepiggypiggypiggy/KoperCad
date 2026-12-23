//! Picking the motor for a pump.

use super::Basis;

/// Standard IEC motor ratings in kW from 0.37 to 132.
pub const MOTOR_KW: &[f64] = &[
    0.37, 0.55, 0.75, 1.1, 1.5, 2.2, 3.0, 4.0, 5.5, 7.5, 11.0, 15.0, 18.5, 22.0, 30.0, 37.0, 45.0,
    55.0, 75.0, 90.0, 110.0, 132.0,
];

/// The reserve a pump motor is given above the shaft power at the duty point, as a fraction: 20 %
/// up to 7.5 kW, 15 % up to 40 kW, 10 % above (the common pump-industry planning rule). Estimate.
pub fn motor_margin(shaft_kw: f64) -> f64 {
    if shaft_kw <= 7.5 {
        0.20
    } else if shaft_kw <= 40.0 {
        0.15
    } else {
        0.10
    }
}

/// Result of the motor pick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorPick {
    pub shaft_kw: f64,
    pub margin: f64,
    pub required_kw: f64,
    /// The smallest standard rating at or above the required power; `None` past 132 kW.
    pub motor_kw: Option<f64>,
    pub basis: Basis,
}

/// The smallest standard motor for a shaft power with the planning margin.
pub fn pick_motor(shaft_kw: f64) -> MotorPick {
    let margin = motor_margin(shaft_kw);
    let required = shaft_kw * (1.0 + margin);
    MotorPick {
        shaft_kw,
        margin,
        required_kw: required,
        motor_kw: MOTOR_KW.iter().copied().find(|&p| p + 1e-9 >= required),
        basis: Basis::Estimate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_example_3_27_kw_gets_a_4_kw_motor() {
        // 3.27 kW shaft, 20 % margin: 3.92 kW needed, next standard size 4 kW.
        let p = pick_motor(3.27);
        assert!((p.required_kw - 3.924).abs() < 1e-9);
        assert_eq!(p.motor_kw, Some(4.0));
    }

    #[test]
    fn margin_steps_with_power() {
        assert_eq!(motor_margin(7.5), 0.20);
        assert_eq!(motor_margin(7.6), 0.15);
        assert_eq!(motor_margin(40.0), 0.15);
        assert_eq!(motor_margin(41.0), 0.10);
    }

    #[test]
    fn exact_size_is_kept_and_too_big_is_none() {
        assert_eq!(pick_motor(2.2 / 1.2).motor_kw, Some(2.2));
        assert_eq!(pick_motor(200.0).motor_kw, None);
    }
}
