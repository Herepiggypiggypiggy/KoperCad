//! Brake heat over a working cycle (crane kit): how much energy the brake turns into heat per
//! stop and per hour, and what that does to the brake body.
//!
//! Physics only: the kinetic energy of the load and of the rotating parts at the brake shaft,
//! plus, when the load is lowered, the potential energy given up over the stopping distance.
//! The brake mass heating per stop uses the specific heat of steel (a textbook value). The
//! continuous heat rating of the brake comes from the person (maker data sheet); with none given the
//! report says that the rating was not judged. A calculation aid, never a design approval.

use crate::GRAVITY;
use crate::error::{self, InputError};

/// Specific heat of steel in J/(kg K), a textbook value used for the brake body.
pub const STEEL_SPECIFIC_HEAT: f64 = 480.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrakeCycleInputs {
    /// Load on the hook plus hook block, in kg.
    pub load_kg: f64,
    /// Speed of the load when the brake acts, in m/s.
    pub speed_m_s: f64,
    /// Inertia of motor, coupling and brake disc on the brake shaft, in kg m2.
    pub rotor_inertia_kg_m2: f64,
    /// Speed of the brake shaft, in rpm.
    pub shaft_rpm: f64,
    /// Distance the load moves while the brake acts, in metres (from the stopping check).
    pub stop_distance_m: f64,
    /// Share of the stops that happen while lowering, 0..1.
    pub lowering_share: f64,
    /// Brakings per hour that are real stops (not holds at standstill).
    pub stops_per_hour: f64,
    /// Mass of the brake body that takes the heat, in kg (0: not given).
    pub brake_mass_kg: f64,
    /// Continuous heat the brake may give off, in watts (0: not given).
    pub rating_w: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrakeCycleCheck {
    pub energy_per_stop_j: f64,
    pub power_average_w: f64,
    /// Temperature rise of the brake body for one stop, `None` with no mass given.
    pub rise_per_stop_k: Option<f64>,
    /// Average power over the rating, `None` with no rating given.
    pub load_of_rating: Option<f64>,
    pub ok: bool,
}

impl BrakeCycleCheck {
    pub fn report(&self, i: &BrakeCycleInputs) -> String {
        let mut out = String::from(
            "Brake heat over a working cycle (estimate, a calculation aid; not a design approval)\n",
        );
        out.push_str(&format!(
            "Energy per stop: {:.0} J ({:.0} stops per hour, estimate)\n",
            self.energy_per_stop_j, i.stops_per_hour
        ));
        out.push_str(&format!(
            "Average heat: {:.0} W (estimate)\n",
            self.power_average_w
        ));
        match self.rise_per_stop_k {
            Some(k) => out.push_str(&format!(
                "Brake body rise per stop: {k:.1} K (steel, no cooling, estimate)\n"
            )),
            None => out.push_str("Brake body rise: not judged, no brake mass given\n"),
        }
        match self.load_of_rating {
            Some(r) => out.push_str(&format!(
                "Share of the continuous heat rating: {:.0} % of {:.0} W\n",
                r * 100.0,
                i.rating_w
            )),
            None => out.push_str("Heat rating: not judged, no rating given\n"),
        }
        out.push_str(&format!(
            "Verdict: {}\n",
            if self.load_of_rating.is_none() {
                "not judged, no heat rating was given"
            } else if self.ok {
                "the average heat stays within the rating"
            } else {
                "the average heat is above the rating"
            }
        ));
        out
    }
}

pub fn check_brake_cycle(i: &BrakeCycleInputs) -> Result<BrakeCycleCheck, InputError> {
    error::positive("load_kg", i.load_kg)?;
    error::positive("speed_m_s", i.speed_m_s)?;
    error::non_negative("rotor_inertia_kg_m2", i.rotor_inertia_kg_m2)?;
    error::non_negative("shaft_rpm", i.shaft_rpm)?;
    error::non_negative("stop_distance_m", i.stop_distance_m)?;
    if !(0.0..=1.0).contains(&i.lowering_share) {
        return Err(InputError::OutOfRange {
            field: "lowering_share",
            value: i.lowering_share,
            min: 0.0,
            max: 1.0,
        });
    }
    error::non_negative("stops_per_hour", i.stops_per_hour)?;
    error::non_negative("brake_mass_kg", i.brake_mass_kg)?;
    error::non_negative("rating_w", i.rating_w)?;
    let kinetic = 0.5 * i.load_kg * i.speed_m_s * i.speed_m_s;
    let omega = i.shaft_rpm * std::f64::consts::TAU / 60.0;
    let rotating = 0.5 * i.rotor_inertia_kg_m2 * omega * omega;
    let potential = i.lowering_share * i.load_kg * GRAVITY * i.stop_distance_m;
    let energy_per_stop_j = kinetic + rotating + potential;
    let power_average_w = energy_per_stop_j * i.stops_per_hour / 3600.0;
    let rise_per_stop_k = (i.brake_mass_kg > 0.0)
        .then_some(energy_per_stop_j / (i.brake_mass_kg * STEEL_SPECIFIC_HEAT));
    let load_of_rating = (i.rating_w > 0.0).then_some(power_average_w / i.rating_w);
    Ok(BrakeCycleCheck {
        energy_per_stop_j,
        power_average_w,
        rise_per_stop_k,
        load_of_rating,
        ok: load_of_rating.is_none_or(|r| r <= 1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> BrakeCycleInputs {
        BrakeCycleInputs {
            load_kg: 1000.0,
            speed_m_s: 0.2,
            rotor_inertia_kg_m2: 0.0,
            shaft_rpm: 0.0,
            stop_distance_m: 0.0,
            lowering_share: 0.0,
            stops_per_hour: 3600.0,
            brake_mass_kg: 0.0,
            rating_w: 0.0,
        }
    }

    #[test]
    fn without_a_rating_the_verdict_says_not_judged() {
        let i = base();
        let text = check_brake_cycle(&i).unwrap().report(&i);
        assert!(
            text.contains("Verdict: not judged, no heat rating was given"),
            "{text}"
        );
        assert!(!text.contains("within the rating"), "{text}");
        let rated = BrakeCycleInputs {
            rating_w: 500.0,
            ..base()
        };
        let text = check_brake_cycle(&rated).unwrap().report(&rated);
        assert!(
            text.contains("Verdict: the average heat stays within the rating"),
            "{text}"
        );
    }

    #[test]
    fn kinetic_energy_alone_matches_the_hand_calculation() {
        // 0.5 x 1000 x 0.2^2 = 20 J a stop; 3600 stops an hour is 20 W.
        let c = check_brake_cycle(&base()).unwrap();
        assert!((c.energy_per_stop_j - 20.0).abs() < 1e-9);
        assert!((c.power_average_w - 20.0).abs() < 1e-9);
        assert!(c.ok && c.rise_per_stop_k.is_none() && c.load_of_rating.is_none());
    }

    #[test]
    fn lowering_adds_the_potential_energy_over_the_stopping_distance() {
        let mut i = base();
        i.lowering_share = 1.0;
        i.stop_distance_m = 0.05;
        let c = check_brake_cycle(&i).unwrap();
        assert!((c.energy_per_stop_j - (20.0 + 1000.0 * GRAVITY * 0.05)).abs() < 1e-6);
    }

    #[test]
    fn the_rotating_parts_and_the_brake_mass_count() {
        let mut i = base();
        i.rotor_inertia_kg_m2 = 0.02;
        i.shaft_rpm = 1500.0;
        i.brake_mass_kg = 2.0;
        let c = check_brake_cycle(&i).unwrap();
        let w = 1500.0 * std::f64::consts::TAU / 60.0;
        assert!((c.energy_per_stop_j - (20.0 + 0.01 * w * w)).abs() < 1e-6);
        assert!((c.rise_per_stop_k.unwrap() - c.energy_per_stop_j / 960.0).abs() < 1e-9);
    }

    #[test]
    fn an_average_heat_over_the_rating_fails_and_the_report_says_so() {
        let mut i = base();
        i.rating_w = 10.0;
        let c = check_brake_cycle(&i).unwrap();
        assert!(!c.ok);
        assert!(c.report(&i).contains("above the rating"));
        assert!(
            check_brake_cycle(&BrakeCycleInputs {
                load_kg: 0.0,
                ..base()
            })
            .is_err()
        );
    }
}
