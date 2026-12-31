//! Flexible supply of a travelling crane part: a festoon or a cable reel, with its length and
//! voltage drop (crane kit, cable reels and festoon systems).
//!
//! What is worked out is plain geometry and Ohm's law: how much cable the run needs for a travel
//! (plus a loop reserve that is our own planning allowance), the drop at the running current and
//! at the starting current, and the next standard section that keeps both within the limits.
//! What is NOT judged: the permitted current of a flexible cable on a reel (layers, bundling and
//! heating depend on tables from standards we do not hold) and the bending radius of the cable
//! type. The report says so. Calculation aid only, never a design approval.

use super::drive_design::{RuleSet, drop_percent};
use crate::error::{self, InputError};

/// How the cable is led along the travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    /// Cable loops hanging from trolleys along a rail.
    Festoon,
    /// A reel at the moving part that winds the cable up and pays it out.
    Reel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CableRunInputs {
    pub carrier: Carrier,
    /// Travel along which the cable follows, in metres.
    pub travel_m: f64,
    /// Fixed cable from the feeding point to the start of the travel, in metres.
    pub fixed_m: f64,
    /// Running current of everything that hangs on the run, in amperes.
    pub current_a: f64,
    /// Starting current of the biggest motor on the run, in amperes (0: not given).
    pub starting_a: f64,
    /// Section the cable has now, in mm2 (0: let the check pick one).
    pub section_mm2: f64,
}

/// Planning allowances of the run, each one ours and each one to replace for a real design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CableRunAssumptions {
    /// Festoon: cable length per metre of travel (loops hang between the trolleys).
    pub festoon_length_per_travel: f64,
    /// Festoon and reel: reserve at both ends, in metres.
    pub reserve_m: f64,
    /// Reel: dead turns that always stay on the drum, in metres of cable.
    pub reel_dead_turns_m: f64,
    /// Power factor while starting.
    pub start_power_factor: f64,
    /// Largest drop allowed while starting, in percent.
    pub start_drop_limit_percent: f64,
}

impl Default for CableRunAssumptions {
    fn default() -> Self {
        Self {
            festoon_length_per_travel: 1.15,
            reserve_m: 2.0,
            reel_dead_turns_m: 5.0,
            start_power_factor: 0.4,
            start_drop_limit_percent: 10.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CableRunCheck {
    /// Cable the run needs in total, in metres.
    pub length_m: f64,
    /// Section judged, in mm2.
    pub section_mm2: f64,
    /// The section was picked by the check (none given, or the one given was too thin).
    pub section_changed: bool,
    pub drop_running_percent: f64,
    /// `None` when no starting current was given.
    pub drop_starting_percent: Option<f64>,
    /// A section of the ladder keeps the limits; false when even the largest does not.
    pub fits: bool,
}

impl CableRunCheck {
    pub fn report(&self, i: &CableRunInputs, rules: &RuleSet) -> String {
        let mut out = String::from(
            "Cable reel and festoon check (estimate, a calculation aid; not a design approval)\n",
        );
        out.push_str(&format!(
            "Carrier: {}\n",
            match i.carrier {
                Carrier::Festoon => "festoon",
                Carrier::Reel => "cable reel",
            }
        ));
        out.push_str(&format!(
            "Cable length: {:.1} m (estimate, our allowance for loops and reserve)\n",
            self.length_m
        ));
        out.push_str(&format!(
            "Section: {} mm2 ({})\n",
            self.section_mm2,
            if self.section_changed {
                "picked by the check"
            } else {
                "as given"
            }
        ));
        out.push_str(&format!(
            "Drop at {:.1} A running: {:.2} % (limit {} %, estimate)\n",
            i.current_a, self.drop_running_percent, rules.drop_limit_percent
        ));
        match self.drop_starting_percent {
            Some(p) => out.push_str(&format!(
                "Drop at {:.1} A starting: {p:.2} % (estimate)\n",
                i.starting_a
            )),
            None => out.push_str("Drop while starting: not judged, no starting current given\n"),
        }
        out.push_str(
            "Not judged: permitted current of the cable on a reel or in loops, bending radius, cable type\n",
        );
        out.push_str(&format!(
            "Verdict: {}\n",
            if self.fits {
                "the drop stays within the limits"
            } else {
                "no standard section keeps the drop within the limits"
            }
        ));
        out
    }
}

/// Runs the check with the given rules and allowances.
pub fn check_cable_run(
    i: &CableRunInputs,
    rules: &RuleSet,
    a: &CableRunAssumptions,
) -> Result<CableRunCheck, InputError> {
    error::positive("travel_m", i.travel_m)?;
    error::positive("current_a", i.current_a)?;
    error::non_negative("fixed_m", i.fixed_m)?;
    error::non_negative("starting_a", i.starting_a)?;
    error::non_negative("section_mm2", i.section_mm2)?;
    let moving = match i.carrier {
        Carrier::Festoon => i.travel_m * a.festoon_length_per_travel + a.reserve_m,
        // The reel pays out the whole travel; the dead turns stay on the drum.
        Carrier::Reel => i.travel_m + a.reserve_m + a.reel_dead_turns_m,
    };
    let length_m = i.fixed_m + moving;
    // The drop follows the cable out to the far end of the travel: fixed part plus the travel.
    let drop_length = i.fixed_m
        + match i.carrier {
            Carrier::Festoon => i.travel_m * a.festoon_length_per_travel,
            Carrier::Reel => i.travel_m,
        };
    let start_rules = RuleSet {
        drop_power_factor: a.start_power_factor,
        ..rules.clone()
    };
    let within = |mm2: f64| {
        let run = drop_percent(i.current_a, drop_length, mm2, rules) <= rules.drop_limit_percent;
        let start = i.starting_a <= 0.0
            || drop_percent(i.starting_a, drop_length, mm2, &start_rules)
                <= a.start_drop_limit_percent;
        run && start
    };
    let given = i.section_mm2 > 0.0;
    let (section_mm2, fits) = match rules
        .section_ladder_mm2
        .iter()
        .copied()
        .find(|s| *s >= i.section_mm2 && within(*s))
    {
        Some(s) => (s, true),
        // Nothing fits: keep what the user typed, else show the largest standard section.
        None if given => (i.section_mm2, false),
        None => (
            rules
                .section_ladder_mm2
                .last()
                .copied()
                .unwrap_or(i.section_mm2),
            false,
        ),
    };
    Ok(CableRunCheck {
        length_m,
        section_mm2,
        section_changed: !given || (section_mm2 - i.section_mm2).abs() > f64::EPSILON,
        drop_running_percent: drop_percent(i.current_a, drop_length, section_mm2, rules),
        drop_starting_percent: (i.starting_a > 0.0)
            .then(|| drop_percent(i.starting_a, drop_length, section_mm2, &start_rules)),
        fits,
    })
}

/// [`check_cable_run`] with the default rules and allowances.
pub fn check_cable_run_default(i: &CableRunInputs) -> Result<CableRunCheck, InputError> {
    check_cable_run(i, &RuleSet::default(), &CableRunAssumptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(carrier: Carrier, travel: f64, a: f64, start: f64, mm2: f64) -> CableRunInputs {
        CableRunInputs {
            carrier,
            travel_m: travel,
            fixed_m: 0.0,
            current_a: a,
            starting_a: start,
            section_mm2: mm2,
        }
    }

    #[test]
    fn a_festoon_needs_more_cable_than_the_travel_and_a_reel_keeps_dead_turns() {
        let f = check_cable_run_default(&run(Carrier::Festoon, 40.0, 10.0, 0.0, 2.5)).unwrap();
        assert!((f.length_m - (40.0 * 1.15 + 2.0)).abs() < 1e-9);
        let r = check_cable_run_default(&run(Carrier::Reel, 40.0, 10.0, 0.0, 2.5)).unwrap();
        assert!((r.length_m - 47.0).abs() < 1e-9);
    }

    #[test]
    fn a_thin_cable_on_a_long_travel_is_replaced_by_the_next_section_that_fits() {
        // 20 A over 100 m: on 2.5 mm2 sqrt3 x 20 x 100 x (1/48/2.5) x 0.8 / 400 -> well over 2.5 %.
        let c = check_cable_run_default(&run(Carrier::Reel, 100.0, 20.0, 0.0, 2.5)).unwrap();
        assert!(c.fits && c.section_changed && c.section_mm2 > 2.5);
        assert!(c.drop_running_percent <= 2.5, "{c:?}");
    }

    #[test]
    fn a_section_that_fits_stays_as_given() {
        let c = check_cable_run_default(&run(Carrier::Festoon, 10.0, 5.0, 0.0, 4.0)).unwrap();
        assert!(c.fits && !c.section_changed);
        assert_eq!(c.section_mm2, 4.0);
    }

    #[test]
    fn the_starting_current_can_ask_for_more_than_the_running_one() {
        let run_only = check_cable_run_default(&run(Carrier::Reel, 60.0, 8.0, 0.0, 1.5)).unwrap();
        let with_start =
            check_cable_run_default(&run(Carrier::Reel, 60.0, 8.0, 80.0, 1.5)).unwrap();
        assert!(with_start.section_mm2 >= run_only.section_mm2);
        assert!(with_start.drop_starting_percent.unwrap() <= 10.0);
    }

    #[test]
    fn sections_above_70_are_on_the_ladder_and_the_typed_one_is_kept() {
        let c = check_cable_run_default(&run(Carrier::Reel, 120.0, 400.0, 0.0, 120.0)).unwrap();
        assert!(c.section_mm2 >= 120.0, "{}", c.section_mm2);
        let c = check_cable_run_default(&run(Carrier::Reel, 120.0, 20000.0, 0.0, 120.0)).unwrap();
        assert!(!c.fits);
        assert_eq!(c.section_mm2, 120.0);
        assert!(!c.section_changed);
    }

    #[test]
    fn no_section_fits_a_huge_current_and_the_report_says_so() {
        let i = run(Carrier::Reel, 900.0, 400.0, 0.0, 0.0);
        let c = check_cable_run_default(&i).unwrap();
        assert!(!c.fits);
        assert!(
            c.report(&i, &RuleSet::default())
                .contains("no standard section")
        );
        assert!(c.report(&i, &RuleSet::default()).contains("Not judged"));
    }

    #[test]
    fn bad_inputs_are_named() {
        assert!(check_cable_run_default(&run(Carrier::Reel, 0.0, 5.0, 0.0, 2.5)).is_err());
        assert!(check_cable_run_default(&run(Carrier::Reel, 5.0, f64::NAN, 0.0, 2.5)).is_err());
    }
}
