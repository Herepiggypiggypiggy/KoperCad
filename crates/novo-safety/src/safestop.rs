//! Drive safe-stop functions (the IEC 61800-5-2 idea, in our own words):
//! STO removes the torque, SS1 brakes under control and then removes the
//! torque, SLS keeps the speed under a limit. A small run-down model gives
//! the stop time and travel that feed the safe distance.
//!
//! The model is one rotating mass with Coulomb friction, a load torque
//! (gravity on a hoist) and an optional spring brake. It is a planning
//! estimate; replace the stop time with a measurement or with a run of the
//! drive simulation when there is one.

/// A safe-stop function of the drive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SafeStop {
    /// Safe torque off: no torque from the drive at once (stop category 0).
    Sto,
    /// Safe stop 1: the drive brakes along a ramp, torque goes off at
    /// standstill or when the time runs out (stop category 1).
    Ss1 { ramp_s: f64, max_time_s: f64 },
}

/// Mechanics and brake of the axis, at the motor shaft.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    /// Moment of inertia of motor and load, kg m^2.
    pub inertia_kg_m2: f64,
    /// Speed at the stop command, rad/s (positive).
    pub speed_rad_s: f64,
    /// Coulomb friction torque, Nm.
    pub friction_nm: f64,
    /// Load torque that pushes in the direction of travel, Nm. Positive for a
    /// lowering hoist, negative for a raising one, zero on the flat.
    pub assist_nm: f64,
    /// Spring brake holding torque, Nm (0: no brake).
    pub brake_nm: f64,
    /// Time from the stop command until the brake torque is there, seconds.
    pub brake_delay_s: f64,
    /// Largest braking torque of the drive in SS1, Nm.
    pub drive_brake_nm: f64,
    /// Travel per radian of the shaft, mm (hook, belt, tool).
    pub mm_per_rad: f64,
}

/// What a stop does.
#[derive(Debug, Clone, PartialEq)]
pub struct StopRun {
    /// Time to standstill (speed 0), seconds; `None` if it never stops.
    pub stop_time_s: Option<f64>,
    /// Travel until standstill (or until the end of the run), mm.
    pub travel_mm: f64,
    /// The load moves the axis again once the torque is off.
    pub runaway: bool,
    /// `(time s, speed rad/s)` samples every 10 ms.
    pub trace: Vec<(f64, f64)>,
    pub findings: Vec<String>,
}

const DT: f64 = 0.001;
const END_S: f64 = 60.0;

/// Simulate a safe stop of `axis`. Returns `None` for unusable inputs.
pub fn simulate(axis: &Axis, function: SafeStop) -> Option<StopRun> {
    let a = axis;
    let numbers = [
        a.inertia_kg_m2,
        a.speed_rad_s,
        a.friction_nm,
        a.assist_nm,
        a.brake_nm,
        a.brake_delay_s,
        a.drive_brake_nm,
        a.mm_per_rad,
    ];
    if numbers.iter().any(|v| !v.is_finite())
        || a.inertia_kg_m2 <= 0.0
        || a.speed_rad_s < 0.0
        || a.friction_nm < 0.0
        || a.brake_nm < 0.0
        || a.brake_delay_s < 0.0
        || a.drive_brake_nm < 0.0
    {
        return None;
    }
    let (ramp_s, max_s) = match function {
        SafeStop::Sto => (1.0, 0.0),
        SafeStop::Ss1 { ramp_s, max_time_s } => {
            if !(ramp_s.is_finite() && max_time_s.is_finite()) || ramp_s <= 0.0 || max_time_s <= 0.0
            {
                return None;
            }
            (ramp_s, max_time_s)
        }
    };
    let mut findings = Vec::new();
    let w0 = a.speed_rad_s;
    let mut w = w0;
    let mut t = 0.0;
    let mut travel_rad = 0.0;
    let mut trace = vec![(0.0, w)];
    let mut next_sample = 0.01;
    let mut torque_off = matches!(function, SafeStop::Sto);
    let mut stopped = None;
    let mut runaway = false;
    while t < END_S {
        // The spring brake applies once the torque is off (STO: at once) and
        // its delay has passed.
        let brake_now = torque_off && t >= a.brake_delay_s;
        let brake = if brake_now { a.brake_nm } else { 0.0 };
        if !torque_off && t >= max_s {
            torque_off = true;
            if w > 1e-3 {
                findings.push(
                    "the SS1 time ran out before standstill: the torque went off while the axis still moved"
                        .to_owned(),
                );
            }
        }
        let drive = if torque_off {
            0.0
        } else {
            (a.inertia_kg_m2 * w0 / ramp_s + a.assist_nm - a.friction_nm)
                .clamp(0.0, a.drive_brake_nm)
        };
        w += (a.assist_nm - a.friction_nm - brake - drive) / a.inertia_kg_m2 * DT;
        t += DT;
        if w <= 0.0 {
            stopped = Some(t);
            trace.push((t, 0.0));
            // Does the load win against what holds the axis?
            let hold = a.friction_nm
                + if torque_off {
                    a.brake_nm
                } else {
                    a.drive_brake_nm
                };
            runaway = a.assist_nm.abs() > hold;
            break;
        }
        travel_rad += w * DT;
        if t >= next_sample {
            trace.push((t, w));
            next_sample += 0.01;
        }
    }
    if stopped.is_none() {
        findings.push("the axis did not stop within a minute".to_owned());
        runaway = true;
    }
    if runaway {
        findings.push(
            "the load moves the axis once the torque is off: a holding brake is needed that applies when the torque goes off"
                .to_owned(),
        );
    }
    if matches!(function, SafeStop::Sto)
        && a.speed_rad_s > 0.0
        && a.brake_nm <= 0.0
        && stopped.is_none_or(|s| s > 5.0)
    {
        findings.push("STO alone lets the axis coast a long time: use SS1 or a brake".to_owned());
    }
    Some(StopRun {
        stop_time_s: stopped,
        travel_mm: travel_rad * a.mm_per_rad,
        runaway,
        trace,
        findings,
    })
}

/// What the wiring and the drive data of the safe-stop function say.
#[derive(Debug, Clone, PartialEq)]
pub struct DriveSafetyFacts {
    /// Two separate channels reach the STO inputs.
    pub two_channels: bool,
    /// The drive's STO feedback (status) goes back to the safety logic.
    pub feedback_wired: bool,
    /// Response time of STO from the data sheet, ms (None: not stated).
    pub sto_response_ms: Option<f64>,
    /// The torque is only removed by a plain enable input, not by STO.
    pub enable_only: bool,
    /// Stop category the function claims (0, 1 or 2).
    pub claims_category: u8,
    /// Hoist or other axis with a load that moves when torque is off.
    pub gravity_load: bool,
    /// A holding brake exists and is switched by the safety function too.
    pub brake_on_safety: bool,
    /// Required PL at least d.
    pub high_integrity: bool,
    /// Safely limited speed (SLS) used in setup mode, if any.
    pub sls_limit: Option<f64>,
    /// Speed of the machine in setup mode, same unit.
    pub setup_speed: Option<f64>,
}

/// Plain findings about the safe-stop wiring and data.
pub fn check_safe_stop(f: &DriveSafetyFacts) -> Vec<String> {
    let mut out = Vec::new();
    if f.enable_only {
        out.push("a plain drive enable is not a safe torque off: use the STO inputs".to_owned());
    }
    if f.high_integrity && !f.two_channels {
        out.push("this integrity needs both STO channels wired separately".to_owned());
    }
    if f.high_integrity && !f.feedback_wired {
        out.push("wire the STO feedback to the safety logic so a stuck channel is seen".to_owned());
    }
    if f.sto_response_ms.is_none() {
        out.push(
            "the STO response time is not stated: take it from the drive data sheet".to_owned(),
        );
    }
    if f.gravity_load && !f.brake_on_safety && f.claims_category <= 1 {
        out.push(
            "a load that moves when the torque is off needs the holding brake on the safety function too"
                .to_owned(),
        );
    }
    match (f.sls_limit, f.setup_speed) {
        (Some(limit), Some(speed)) if speed > limit => out.push(format!(
            "the setup speed {speed:.2} is above the safely limited speed {limit:.2}"
        )),
        (None, Some(_)) => {
            out.push("setup mode runs the axis but no safely limited speed is set".to_owned())
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis() -> Axis {
        Axis {
            inertia_kg_m2: 0.05,
            speed_rad_s: 100.0,
            friction_nm: 0.5,
            assist_nm: 0.0,
            brake_nm: 0.0,
            brake_delay_s: 0.0,
            drive_brake_nm: 20.0,
            mm_per_rad: 10.0,
        }
    }

    #[test]
    fn coasting_matches_the_hand_formula() {
        // t = J w / Tf = 0.05 * 100 / 0.5 = 10 s; travel = w t / 2 = 500 rad.
        let r = simulate(&axis(), SafeStop::Sto).unwrap();
        let t = r.stop_time_s.unwrap();
        assert!((t - 10.0).abs() < 0.02, "{t}");
        assert!((r.travel_mm - 5000.0).abs() < 20.0, "{}", r.travel_mm);
        assert!(r.findings.iter().any(|f| f.contains("coast")));
    }

    #[test]
    fn a_brake_shortens_the_stop() {
        let braked = Axis {
            brake_nm: 5.0,
            brake_delay_s: 0.1,
            ..axis()
        };
        let t = simulate(&braked, SafeStop::Sto)
            .unwrap()
            .stop_time_s
            .unwrap();
        assert!(t > 0.8 && t < 1.3, "{t}");
    }

    #[test]
    fn ss1_follows_its_ramp() {
        let r = simulate(
            &axis(),
            SafeStop::Ss1 {
                ramp_s: 2.0,
                max_time_s: 5.0,
            },
        )
        .unwrap();
        let t = r.stop_time_s.unwrap();
        assert!((t - 2.0).abs() < 0.1, "{t}");
        assert!(!r.runaway);
    }

    #[test]
    fn a_ramp_faster_than_the_drive_can_brake_takes_longer() {
        let weak = Axis {
            drive_brake_nm: 2.0,
            ..axis()
        };
        let r = simulate(
            &weak,
            SafeStop::Ss1 {
                ramp_s: 0.5,
                max_time_s: 20.0,
            },
        )
        .unwrap();
        assert!(r.stop_time_s.unwrap() > 1.5);
    }

    #[test]
    fn a_falling_load_without_brake_runs_away() {
        let hoist = Axis {
            speed_rad_s: 10.0,
            assist_nm: -8.0,
            ..axis()
        };
        let r = simulate(&hoist, SafeStop::Sto).unwrap();
        assert!(r.runaway, "{r:?}");
        assert!(r.findings.iter().any(|f| f.contains("holding brake")));
        let braked = Axis {
            brake_nm: 20.0,
            ..hoist
        };
        let ok = simulate(&braked, SafeStop::Sto).unwrap();
        assert!(!ok.runaway);
        assert!(ok.stop_time_s.unwrap() < 1.0);
    }

    #[test]
    fn bad_inputs_give_none() {
        assert!(
            simulate(
                &Axis {
                    inertia_kg_m2: 0.0,
                    ..axis()
                },
                SafeStop::Sto
            )
            .is_none()
        );
        assert!(
            simulate(
                &axis(),
                SafeStop::Ss1 {
                    ramp_s: 0.0,
                    max_time_s: 1.0
                }
            )
            .is_none()
        );
    }

    #[test]
    fn wiring_findings() {
        let f = DriveSafetyFacts {
            two_channels: false,
            feedback_wired: false,
            sto_response_ms: None,
            enable_only: true,
            claims_category: 0,
            gravity_load: true,
            brake_on_safety: false,
            high_integrity: true,
            sls_limit: Some(0.25),
            setup_speed: Some(0.5),
        };
        assert_eq!(check_safe_stop(&f).len(), 6);
    }
}
