//! Actuators: pneumatic cylinder, valve with position feedback, motor with run-up.

/// How the cylinder's valve is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CylinderDrive {
    /// Spring return: extends while the single solenoid is on, returns when it is off.
    SingleActing,
    /// 5/2 valve with two solenoids: moves on the extend or retract signal, holds when neither
    /// (or both) are on.
    DoubleActing,
}

/// Pneumatic cylinder with a fixed travel time each way and two end switches.
///
/// Position is `0.0` (retracted) to `1.0` (extended); speed is constant, so the position after
/// `t` seconds of driving is `t / travel_time`. The back switch is on within 2 % of the retracted
/// end, the front switch within 2 % of the extended end.
#[derive(Clone, Debug)]
pub struct Cylinder {
    pub drive: CylinderDrive,
    pub extend_time_s: f64,
    pub retract_time_s: f64,
    pos: f64,
}

const END_BAND: f64 = 0.02;

impl Cylinder {
    pub fn new(drive: CylinderDrive, extend_time_s: f64, retract_time_s: f64) -> Self {
        Self {
            drive,
            extend_time_s,
            retract_time_s,
            pos: 0.0,
        }
    }

    pub fn position(&self) -> f64 {
        self.pos
    }

    pub fn back_switch(&self) -> bool {
        self.pos <= END_BAND
    }

    pub fn front_switch(&self) -> bool {
        self.pos >= 1.0 - END_BAND
    }

    pub fn reset(&mut self) {
        self.pos = 0.0;
    }

    /// A step in which the rod cannot go past `stop` (a weak drive that stalls part-way).
    pub fn step_to_stop(&mut self, dt_s: f64, extend: bool, retract: bool, stop: f64) {
        self.step(dt_s, extend, retract);
        self.pos = self.pos.min(stop);
    }

    /// `extend` is the extend solenoid, `retract` the second solenoid (ignored when single acting).
    pub fn step(&mut self, dt_s: f64, extend: bool, retract: bool) {
        let direction = match self.drive {
            CylinderDrive::SingleActing => {
                if extend {
                    1
                } else {
                    -1
                }
            }
            CylinderDrive::DoubleActing => match (extend, retract) {
                (true, false) => 1,
                (false, true) => -1,
                _ => 0,
            },
        };
        match direction {
            1 => self.pos = (self.pos + dt_s / self.extend_time_s).min(1.0),
            -1 => self.pos = (self.pos - dt_s / self.retract_time_s).max(0.0),
            _ => {}
        }
    }
}

/// Motorised valve (or damper): travels `open_time_s` from closed to open, `close_time_s` back.
/// Feedback: closed and open end switches; both off in between.
#[derive(Clone, Debug)]
pub struct Valve {
    pub open_time_s: f64,
    pub close_time_s: f64,
    pos: f64,
}

impl Valve {
    pub fn new(open_time_s: f64, close_time_s: f64) -> Self {
        Self {
            open_time_s,
            close_time_s,
            pos: 0.0,
        }
    }

    /// A solenoid valve: practically instant (50 ms each way).
    pub fn solenoid() -> Self {
        Self::new(0.05, 0.05)
    }

    pub fn opening(&self) -> f64 {
        self.pos
    }

    pub fn is_open(&self) -> bool {
        self.pos >= 1.0 - END_BAND
    }

    pub fn is_closed(&self) -> bool {
        self.pos <= END_BAND
    }

    pub fn reset(&mut self) {
        self.pos = 0.0;
    }

    pub fn step(&mut self, dt_s: f64, open_command: bool) {
        if open_command {
            self.pos = (self.pos + dt_s / self.open_time_s).min(1.0);
        } else {
            self.pos = (self.pos - dt_s / self.close_time_s).max(0.0);
        }
    }
}

/// A motor with a linear run-up and run-down, speed as a fraction of rated (`0..=1`).
/// A drive's ramp times map straight onto `run_up_s` and `run_down_s`; a direct-on-line motor
/// uses short ones (mechanical inertia only).
#[derive(Clone, Debug)]
pub struct Motor {
    pub run_up_s: f64,
    pub run_down_s: f64,
    speed: f64,
}

impl Motor {
    pub fn new(run_up_s: f64, run_down_s: f64) -> Self {
        Self {
            run_up_s,
            run_down_s,
            speed: 0.0,
        }
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn is_running(&self) -> bool {
        self.speed > 0.0
    }

    pub fn reset(&mut self) {
        self.speed = 0.0;
    }

    pub fn step(&mut self, dt_s: f64, run: bool) {
        if run {
            self.speed = (self.speed + dt_s / self.run_up_s).min(1.0);
        } else {
            self.speed = (self.speed - dt_s / self.run_down_s).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cylinder_is_half_out_after_half_the_travel_time() {
        let mut c = Cylinder::new(CylinderDrive::DoubleActing, 0.5, 0.4);
        assert!(c.back_switch() && !c.front_switch());
        for _ in 0..25 {
            c.step(0.01, true, false);
        }
        assert!((c.position() - 0.5).abs() < 1e-9);
        assert!(
            !c.back_switch() && !c.front_switch(),
            "both switches off mid-stroke"
        );
    }

    #[test]
    fn cylinder_reaches_the_front_switch_in_the_travel_time_and_stops() {
        let mut c = Cylinder::new(CylinderDrive::DoubleActing, 0.5, 0.4);
        for _ in 0..100 {
            c.step(0.01, true, false);
        }
        assert_eq!(c.position(), 1.0);
        assert!(c.front_switch());
        // Return takes its own time: 0.4 s.
        for _ in 0..40 {
            c.step(0.01, false, true);
        }
        assert!(c.back_switch(), "{}", c.position());
    }

    #[test]
    fn double_acting_holds_when_no_solenoid_is_on_and_when_both_are() {
        let mut c = Cylinder::new(CylinderDrive::DoubleActing, 1.0, 1.0);
        for _ in 0..30 {
            c.step(0.01, true, false);
        }
        let held = c.position();
        c.step(1.0, false, false);
        c.step(1.0, true, true);
        assert_eq!(c.position(), held);
    }

    #[test]
    fn single_acting_springs_back_when_the_solenoid_drops() {
        let mut c = Cylinder::new(CylinderDrive::SingleActing, 0.2, 0.3);
        for _ in 0..20 {
            c.step(0.01, true, false);
        }
        assert!(c.front_switch());
        for _ in 0..30 {
            c.step(0.01, false, false);
        }
        assert!(c.back_switch());
    }

    #[test]
    fn valve_reports_open_and_closed_only_at_the_ends() {
        let mut v = Valve::new(10.0, 5.0);
        assert!(v.is_closed() && !v.is_open());
        v.step(5.0, true);
        assert!(!v.is_closed() && !v.is_open());
        assert!((v.opening() - 0.5).abs() < 1e-9);
        v.step(5.0, true);
        assert!(v.is_open());
        v.step(2.5, false); // 2.5 / 5 s closing = half
        assert!((v.opening() - 0.5).abs() < 1e-9);
    }

    #[test]
    fn motor_runs_up_linearly_and_coasts_down() {
        let mut m = Motor::new(4.0, 8.0);
        m.step(1.0, true);
        assert!((m.speed() - 0.25).abs() < 1e-9);
        m.step(10.0, true);
        assert_eq!(m.speed(), 1.0);
        m.step(4.0, false);
        assert!((m.speed() - 0.5).abs() < 1e-9);
        assert!(m.is_running());
        m.step(4.0, false);
        assert!(!m.is_running());
    }
}
