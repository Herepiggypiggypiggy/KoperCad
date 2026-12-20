//! Generic motor load (and pump): a contactor-fed three-phase motor with a start transient.
//!
//! Estimate, labelled as such: the start current falls linearly from `start_ratio` times the
//! rated current to the rated current over `start_s` while the speed rises linearly to 1.
//! Rated current follows from `I = P / (sqrt(3) * U * cos(phi) * eta)`.

use super::Standin;
use super::signals::{Dir, PortMap, Signals, key, map};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MotorParams {
    /// Shaft power in kW.
    pub rated_kw: f64,
    pub voltage_v: f64,
    pub cos_phi: f64,
    pub efficiency: f64,
    /// Locked-rotor current over rated current at the moment of closing.
    pub start_ratio: f64,
    /// Time to reach full speed, seconds.
    pub start_s: f64,
    /// Command to contactor closed, seconds.
    pub contactor_delay_s: f64,
    /// Pump flow at full speed in m³/h; 0 for a motor that is not a pump.
    pub flow_rated_m3h: f64,
}

impl Default for MotorParams {
    fn default() -> Self {
        Self {
            rated_kw: 2.2,
            voltage_v: 400.0,
            cos_phi: 0.82,
            efficiency: 0.85,
            start_ratio: 6.0,
            start_s: 1.0,
            contactor_delay_s: 0.08,
            flow_rated_m3h: 0.0,
        }
    }
}

impl MotorParams {
    /// Rated line current in amperes.
    pub fn rated_current_a(&self) -> f64 {
        self.rated_kw * 1000.0 / (3f64.sqrt() * self.voltage_v * self.cos_phi * self.efficiency)
    }
}

/// Signals: in `run_cmd`, `reset`, `trip_cmd` (fault injection: protection trips);
/// out `run_fb`, `fault`, `current_a`, `power_kw` (electrical input), `speed_pu`, `flow_out`.
#[derive(Debug, Clone)]
pub struct MotorLoad {
    name: String,
    p: MotorParams,
    closing_s: f64,
    closed: bool,
    since_closed_s: f64,
    fault: bool,
}

impl MotorLoad {
    pub fn new(name: &str, p: MotorParams) -> Self {
        Self {
            name: name.to_string(),
            p,
            closing_s: 0.0,
            closed: false,
            since_closed_s: 0.0,
            fault: false,
        }
    }

    pub fn params(&self) -> &MotorParams {
        &self.p
    }
}

impl Standin for MotorLoad {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> &'static str {
        "motor-load"
    }

    fn port_map(&self) -> Vec<PortMap> {
        let mut v = vec![
            map("supply", "current_a", Dir::Out),
            map("run_cmd", "run_cmd", Dir::In),
            map("reset", "reset", Dir::In),
            map("run_fb", "run_fb", Dir::Out),
            map("fault", "fault", Dir::Out),
        ];
        if self.p.flow_rated_m3h > 0.0 {
            v.push(map("discharge", "flow_out", Dir::Out));
        }
        v
    }

    fn step(&mut self, dt_s: f64, sig: &mut Signals) {
        let n = &self.name;
        let run = sig.get_bool(&key(n, "run_cmd"));
        if sig.get_bool(&key(n, "trip_cmd")) {
            self.fault = true;
        }
        // A fault holds until the command is gone and a reset arrives.
        if self.fault && !run && sig.get_bool(&key(n, "reset")) {
            self.fault = false;
        }
        let want = run && !self.fault;
        if want {
            if !self.closed {
                self.closing_s += dt_s;
                if self.closing_s >= self.p.contactor_delay_s {
                    self.closed = true;
                    self.since_closed_s = 0.0;
                }
            }
        } else {
            self.closed = false;
            self.closing_s = 0.0;
        }
        let (speed, current) = if self.closed {
            self.since_closed_s += dt_s;
            let f = (self.since_closed_s / self.p.start_s).clamp(0.0, 1.0);
            let i_n = self.p.rated_current_a();
            (
                f,
                i_n * (self.p.start_ratio + (1.0 - self.p.start_ratio) * f),
            )
        } else {
            (0.0, 0.0)
        };
        let power_kw = if self.closed {
            3f64.sqrt() * self.p.voltage_v * current * self.p.cos_phi / 1000.0
        } else {
            0.0
        };
        sig.set_bool(&key(n, "run_fb"), self.closed);
        sig.set_bool(&key(n, "fault"), self.fault);
        sig.set(&key(n, "current_a"), current);
        sig.set(&key(n, "power_kw"), power_kw);
        sig.set(&key(n, "speed_pu"), speed);
        sig.set(&key(n, "flow_out"), speed * self.p.flow_rated_m3h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_for(m: &mut MotorLoad, sig: &mut Signals, secs: f64, dt: f64) {
        for _ in 0..(secs / dt).round() as usize {
            m.step(dt, sig);
        }
    }

    #[test]
    fn rated_current_matches_the_hand_calculation() {
        // 2.2 kW, 400 V, cos phi 0.82, eta 0.85: 2200 / (1.7320508 * 400 * 0.82 * 0.85) = 4.556 A
        let i = MotorParams::default().rated_current_a();
        assert!((i - 4.556).abs() < 0.005, "{i}");
    }

    #[test]
    fn contactor_closes_after_its_delay_and_the_start_current_decays() {
        let mut m = MotorLoad::new("M1", MotorParams::default());
        let mut s = Signals::new();
        s.set_bool("M1.run_cmd", true);
        run_for(&mut m, &mut s, 0.05, 0.01);
        assert!(!s.get_bool("M1.run_fb"), "before the 80 ms delay");
        run_for(&mut m, &mut s, 0.05, 0.01);
        assert!(s.get_bool("M1.run_fb"), "after the delay");
        let i_n = MotorParams::default().rated_current_a();
        assert!(s.get("M1.current_a") > 5.0 * i_n);
        run_for(&mut m, &mut s, 1.1, 0.01);
        assert!((s.get("M1.current_a") - i_n).abs() < 1e-9);
        assert_eq!(s.get("M1.speed_pu"), 1.0);
    }

    #[test]
    fn a_fault_latches_until_the_command_is_off_and_reset_arrives() {
        let mut m = MotorLoad::new("M1", MotorParams::default());
        let mut s = Signals::new();
        s.set_bool("M1.run_cmd", true);
        run_for(&mut m, &mut s, 0.3, 0.01);
        s.set_bool("M1.trip_cmd", true);
        run_for(&mut m, &mut s, 0.02, 0.01);
        s.set_bool("M1.trip_cmd", false);
        assert!(s.get_bool("M1.fault"));
        assert!(!s.get_bool("M1.run_fb"));
        s.set_bool("M1.reset", true);
        run_for(&mut m, &mut s, 0.02, 0.01);
        assert!(
            s.get_bool("M1.fault"),
            "reset with the command still on does nothing"
        );
        s.set_bool("M1.run_cmd", false);
        run_for(&mut m, &mut s, 0.02, 0.01);
        assert!(!s.get_bool("M1.fault"));
    }

    #[test]
    fn a_pump_delivers_its_rated_flow_at_full_speed() {
        let mut m = MotorLoad::new(
            "P1",
            MotorParams {
                flow_rated_m3h: 20.0,
                ..MotorParams::default()
            },
        );
        let mut s = Signals::new();
        s.set_bool("P1.run_cmd", true);
        run_for(&mut m, &mut s, 2.0, 0.01);
        assert!((s.get("P1.flow_out") - 20.0).abs() < 1e-9);
    }
}
