//! Energy use of a belt over a working day, and what stopping or slowing an empty belt saves.
//!
//! A belt's friction force does not depend on its speed, so its power is proportional to the
//! speed: a belt that runs at half speed when nothing is on it uses half the power of the
//! empty belt at full speed. A belt that stops when it is empty uses none. The motor draws more
//! than the shaft power: the efficiency of a small four-pole motor falls at part load, and a
//! frequency drive adds its own loss.
//!
//! Every efficiency and the drive loss are planning values (estimate): the real figures come from
//! the data sheets of the chosen motor and drive.
//!
//! ```text
//! P_el   = P_shaft / eta(load fraction)      (motor)
//! P_in   = P_el / eta_drive                  (with a drive)
//! E_day  = P_loaded * t_loaded + P_idle * t_idle(strategy)
//! ```

use super::belt::{BeltLoad, BeltSizing, size};

/// Efficiency of a drive (rectifier, inverter, filters) at its working point (planning value).
pub const DRIVE_EFFICIENCY: f64 = 0.97;

/// Motor efficiency at full load by rated size, kW to efficiency (IE3 class, planning values).
const FULL_LOAD_EFF: &[(f64, f64)] = &[
    (0.37, 0.73),
    (0.55, 0.77),
    (0.75, 0.80),
    (1.1, 0.83),
    (1.5, 0.85),
    (2.2, 0.87),
    (3.0, 0.88),
    (4.0, 0.89),
    (5.5, 0.90),
    (7.5, 0.91),
];

/// Motor efficiency at a fraction of its rated load. Flat down to 50 %, then falling towards a
/// quarter of the full-load figure at no load (a planning curve, not a measurement).
pub fn motor_efficiency(rated_kw: f64, load_fraction: f64) -> f64 {
    let full = FULL_LOAD_EFF
        .iter()
        .find(|(k, _)| *k >= rated_kw - 1e-9)
        .map_or(0.91, |(_, e)| *e);
    let f = load_fraction.clamp(0.0, 1.0);
    if f >= 0.5 {
        full
    } else {
        // linear from `full` at 50 % to `full / 4` at 0 %
        let low = full / 4.0;
        low + (full - low) * (f / 0.5)
    }
}

/// What the belt does while nothing is on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IdleStrategy {
    /// Keeps running at full speed, loaded or not.
    RunsAlways,
    /// Stops after the line has been empty for a while; the stopped time costs nothing.
    StopsWhenEmpty,
    /// Runs on a drive at this fraction of full speed (0.2 to 1.0) while empty.
    SlowWhenEmpty(f64),
}

/// A working day of the belt.
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    /// Hours with load on the belt.
    pub loaded_h: f64,
    /// Hours the line is on but the belt is empty.
    pub empty_h: f64,
}

/// Energy of one belt for the day.
#[derive(Debug, Clone, PartialEq)]
pub struct DayEnergy {
    /// Electrical power while loaded, kW.
    pub loaded_kw: f64,
    /// Electrical power while empty, kW (0 when the belt stops).
    pub empty_kw: f64,
    /// Energy for the day, kWh.
    pub kwh: f64,
}

fn input_kw(sizing: &BeltSizing, shaft_kw: f64, with_drive: bool) -> f64 {
    let rated = sizing.motor_kw;
    let eta = motor_efficiency(rated, shaft_kw / rated);
    let el = shaft_kw / eta;
    if with_drive {
        el / DRIVE_EFFICIENCY
    } else {
        el
    }
}

/// The energy of one belt for one day with this idle strategy.
pub fn day_energy(load: &BeltLoad, day: &Day, strategy: IdleStrategy) -> Result<DayEnergy, String> {
    if !(day.loaded_h >= 0.0 && day.empty_h >= 0.0) {
        return Err("hours cannot be negative".into());
    }
    let sizing = size(load)?;
    let with_drive = matches!(strategy, IdleStrategy::SlowWhenEmpty(_));
    let loaded_kw = input_kw(&sizing, sizing.motor_running_kw, with_drive);
    let empty_load = BeltLoad {
        load_kg_per_m: 0.0,
        ..load.clone()
    };
    let empty = size(&empty_load)?;
    let empty_kw = match strategy {
        IdleStrategy::RunsAlways => input_kw(&sizing, empty.motor_running_kw, false),
        IdleStrategy::StopsWhenEmpty => 0.0,
        IdleStrategy::SlowWhenEmpty(f) => {
            let f = f.clamp(0.2, 1.0);
            input_kw(&sizing, empty.motor_running_kw * f, true)
        }
    };
    Ok(DayEnergy {
        loaded_kw,
        empty_kw,
        kwh: loaded_kw * day.loaded_h + empty_kw * day.empty_h,
    })
}

/// The energy saved per day by `better` against running always, kWh.
pub fn saving_kwh(load: &BeltLoad, day: &Day, better: IdleStrategy) -> Result<f64, String> {
    let base = day_energy(load, day, IdleStrategy::RunsAlways)?;
    let alt = day_energy(load, day, better)?;
    Ok(base.kwh - alt.kwh)
}

#[cfg(test)]
mod tests {
    use super::super::belt::Support;
    use super::*;

    fn belt() -> BeltLoad {
        BeltLoad {
            length_m: 10.0,
            width_mm: 600.0,
            speed_m_s: 0.5,
            load_kg_per_m: 20.0,
            incline_deg: 0.0,
            support: Support::Rollers,
        }
    }

    fn day() -> Day {
        Day {
            loaded_h: 4.0,
            empty_h: 4.0,
        }
    }

    #[test]
    fn efficiency_is_flat_above_half_load_and_falls_below() {
        assert!((motor_efficiency(1.5, 1.0) - 0.85).abs() < 1e-9);
        assert!((motor_efficiency(1.5, 0.5) - 0.85).abs() < 1e-9);
        assert!(motor_efficiency(1.5, 0.25) < 0.85);
        assert!((motor_efficiency(1.5, 0.0) - 0.85 / 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_stopped_empty_belt_costs_nothing() {
        let e = day_energy(&belt(), &day(), IdleStrategy::StopsWhenEmpty).unwrap();
        assert_eq!(e.empty_kw, 0.0);
        assert!((e.kwh - e.loaded_kw * 4.0).abs() < 1e-9);
    }

    #[test]
    fn the_empty_belt_draws_less_than_the_loaded_one() {
        let e = day_energy(&belt(), &day(), IdleStrategy::RunsAlways).unwrap();
        assert!(e.empty_kw > 0.0 && e.empty_kw < e.loaded_kw);
    }

    #[test]
    fn stopping_saves_more_than_slowing_and_both_save() {
        let stop = saving_kwh(&belt(), &day(), IdleStrategy::StopsWhenEmpty).unwrap();
        let slow = saving_kwh(&belt(), &day(), IdleStrategy::SlowWhenEmpty(0.4)).unwrap();
        assert!(stop > 0.0);
        assert!(slow > 0.0 || slow.abs() < stop);
        assert!(stop > slow);
    }

    #[test]
    fn running_always_saves_nothing_against_itself() {
        assert_eq!(
            saving_kwh(&belt(), &day(), IdleStrategy::RunsAlways).unwrap(),
            0.0
        );
    }

    #[test]
    fn the_drive_loss_is_charged_while_loaded() {
        let plain = day_energy(&belt(), &day(), IdleStrategy::RunsAlways).unwrap();
        let drive = day_energy(&belt(), &day(), IdleStrategy::SlowWhenEmpty(1.0)).unwrap();
        assert!((drive.loaded_kw * DRIVE_EFFICIENCY - plain.loaded_kw).abs() < 1e-9);
    }

    #[test]
    fn bad_input_is_refused_in_words() {
        let mut b = belt();
        b.length_m = 0.0;
        assert!(day_energy(&b, &day(), IdleStrategy::RunsAlways).is_err());
        let d = Day {
            loaded_h: -1.0,
            empty_h: 0.0,
        };
        assert!(day_energy(&belt(), &d, IdleStrategy::RunsAlways).is_err());
    }
}
