//! Stop time of a crane hoist taken from the drive simulation (`novo-drive`
//! closed-loop winch) instead of the simple run-down model: run the hoist,
//! drop the safe-stop function, and read the time and the hook travel until
//! it stands still.
//!
//! A model of a generic 30 kW closed-loop hoist (400 V, 1480 rpm, drum 0.2 m,
//! ratio 31.5); only the load, speed and brake are the user's. It is not a
//! measurement of the real machine.

use novo_drive::brake::{SpringBrake, Switching};
use novo_drive::closed_loop::{ClInputs, ClosedLoopConfig, ClosedLoopWinch, PreTorque};
use novo_drive::drive::MotorNameplate;
use novo_drive::mechanics::Hoist;

const DT: f64 = 0.001;
const DRUM_R: f64 = 0.2;
const RATIO: f64 = 31.5;
const ETA: f64 = 0.9;
const ROTOR_J: f64 = 0.5;
const RUN_UP_S: f64 = 5.0;
const MAX_STOP_S: f64 = 20.0;

/// What the hoist does when the stop comes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HoistRun {
    pub mass_kg: f64,
    pub speed_rpm: f64,
    pub lowering: bool,
    pub brake_nm: f64,
    pub brake_delay_s: f64,
    /// STO (torque off at once) or the drive's fast stop (SS1).
    pub sto: bool,
}

/// Result of the run.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Measured {
    pub stop_s: f64,
    pub travel_mm: f64,
    pub runaway: bool,
}

fn motor() -> MotorNameplate {
    MotorNameplate {
        voltage_v: 400.0,
        current_a: 56.0,
        frequency_hz: 50.0,
        rpm: 1480.0,
        power_kw: 30.0,
        power_factor: 0.85,
    }
}

/// Run the hoist at speed, then the stop. `None` for unusable numbers or a
/// load the drive cannot hold at all.
pub(super) fn measure(r: &HoistRun) -> Option<Measured> {
    let nums = [r.mass_kg, r.speed_rpm, r.brake_nm, r.brake_delay_s];
    if nums.iter().any(|v| !v.is_finite())
        || r.mass_kg < 1.0
        || r.speed_rpm <= 0.0
        || r.speed_rpm > 1400.0
        || r.brake_nm < 0.0
        || r.brake_delay_s < 0.0
    {
        return None;
    }
    let hoist = Hoist::new(r.mass_kg, DRUM_R, RATIO, 1, ETA).ok()?;
    let mut cfg = ClosedLoopConfig::generic_hoist(motor());
    cfg.pre_torque = PreTorque::Fixed(hoist.static_torque_nm());
    cfg.brake_close_wait_s = 0.5;
    let brake = SpringBrake::new(
        r.brake_nm,
        0.15,
        r.brake_delay_s,
        r.brake_delay_s,
        0.0,
        Switching::DcSide,
    )
    .ok()?;
    let mut w = ClosedLoopWinch::new(cfg, hoist, brake, ROTOR_J).ok()?;
    let reference = if r.lowering {
        -r.speed_rpm
    } else {
        r.speed_rpm
    };
    let run = ClInputs {
        run: true,
        speed_ref_rpm: reference,
        ..ClInputs::default()
    };
    let mut last = None;
    for _ in 0..(RUN_UP_S / DT) as usize {
        last = Some(w.step(&run, DT));
    }
    let at_stop = last?;
    let rpm0 = at_stop.shaft_rpm.abs();
    // The hoist must be moving, or there is nothing to stop.
    if rpm0 < 0.5 * r.speed_rpm {
        return None;
    }
    let mut stop_in = run;
    if r.sto {
        stop_in.sto = (false, false);
    } else {
        stop_in.run = false;
        stop_in.fast_stop = true;
    }
    let mut stopped = None;
    let mut peak = rpm0;
    let mut height = at_stop.hook_height_m;
    for i in 0..(MAX_STOP_S / DT) as usize {
        let s = w.step(&stop_in, DT);
        peak = peak.max(s.shaft_rpm.abs());
        height = s.hook_height_m;
        if s.shaft_rpm.abs() < 0.5 {
            stopped = Some((i + 1) as f64 * DT);
            break;
        }
    }
    let travel_mm = (height - at_stop.hook_height_m).abs() * 1000.0;
    Some(match stopped {
        Some(stop_s) => Measured {
            stop_s,
            travel_mm,
            runaway: peak > 1.5 * rpm0,
        },
        None => Measured {
            stop_s: MAX_STOP_S,
            travel_mm,
            runaway: true,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> HoistRun {
        HoistRun {
            mass_kg: 2500.0,
            speed_rpm: 600.0,
            lowering: false,
            brake_nm: 400.0,
            brake_delay_s: 0.2,
            sto: true,
        }
    }

    #[test]
    fn a_braked_hoist_stops_within_a_second_or_two() {
        let m = measure(&base()).unwrap();
        assert!(m.stop_s > 0.0 && m.stop_s < 3.0, "{m:?}");
        assert!(!m.runaway, "{m:?}");
        assert!(m.travel_mm > 0.0);
    }

    #[test]
    fn a_later_brake_means_a_longer_stop_and_more_travel() {
        let slow = measure(&HoistRun {
            brake_delay_s: 0.5,
            ..base()
        })
        .unwrap();
        let fast = measure(&base()).unwrap();
        assert!(slow.stop_s > fast.stop_s, "{slow:?} {fast:?}");
        assert!(slow.travel_mm > fast.travel_mm);
    }

    #[test]
    fn a_weak_brake_on_a_lowering_load_does_not_hold() {
        let m = measure(&HoistRun {
            lowering: true,
            brake_nm: 20.0,
            ..base()
        })
        .unwrap();
        assert!(m.runaway, "{m:?}");
    }

    #[test]
    fn bad_numbers_give_none() {
        assert!(
            measure(&HoistRun {
                mass_kg: 0.0,
                ..base()
            })
            .is_none()
        );
        assert!(
            measure(&HoistRun {
                speed_rpm: 5000.0,
                ..base()
            })
            .is_none()
        );
    }
}
