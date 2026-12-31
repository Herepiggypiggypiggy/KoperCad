//! A pneumatic axis with real forces: supply pressure times piston area, friction, a moving
//! mass, gravity on a vertical axis, and a flow-limited top speed set by the throttles.
//!
//! The older [`super::actuator::Cylinder`] moves at a fixed speed; this one answers the questions
//! a technician asks of a pneumatic drive: does it lift this load at this pressure, how fast does
//! it go with the throttles as set, what happens when the supply drops.

/// Standard gravity, m/s^2.
pub const G: f64 = 9.81;

/// Where the axis points: a horizontal axis feels no gravity, a vertical one is loaded by the
/// weight of what it carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    /// Extending moves the load down (gravity helps), retracting lifts it.
    VerticalDown,
}

/// The valve state of a 5/3 closed-centre valve: both exhausted ports closed locks the piston.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    Extend,
    Retract,
    /// Neither solenoid (or both): the piston is held where it is.
    Hold,
}

impl Drive {
    pub fn from_solenoids(extend: bool, retract: bool) -> Self {
        match (extend, retract) {
            (true, false) => Drive::Extend,
            (false, true) => Drive::Retract,
            _ => Drive::Hold,
        }
    }
}

/// Parameters of one axis.
#[derive(Clone, Copy, Debug)]
pub struct AxisSpec {
    /// Piston diameter, m.
    pub bore_m: f64,
    /// Stroke, m.
    pub stroke_m: f64,
    /// Fraction of the pressure force that reaches the rod (seals, back pressure); 0.9 typical.
    pub efficiency: f64,
    /// Sliding friction, N.
    pub friction_n: f64,
    /// Moving mass without the payload, kg.
    pub mass_kg: f64,
    /// Top speed the throttles allow, m/s.
    pub v_max_ms: f64,
    /// Largest acceleration the air supply and the end cushions allow, m/s^2 (a real cylinder
    /// is limited by the valve flow long before it is limited by force on a light load).
    pub a_max_ms2: f64,
    pub orientation: Orientation,
}

impl AxisSpec {
    pub fn area_m2(&self) -> f64 {
        std::f64::consts::PI * self.bore_m * self.bore_m / 4.0
    }

    /// Force at the rod with this gauge supply pressure, N.
    pub fn force_n(&self, supply_bar: f64) -> f64 {
        supply_bar * 1e5 * self.area_m2() * self.efficiency
    }
}

/// One axis in motion.
#[derive(Clone, Debug)]
pub struct Axis {
    pub spec: AxisSpec,
    /// Gauge pressure at the valve, bar. A fault lowers it.
    pub supply_bar: f64,
    /// Extra mass carried right now, kg.
    pub payload_kg: f64,
    pos_m: f64,
    vel_ms: f64,
}

const END_BAND_M: f64 = 0.003;

impl Axis {
    pub fn new(spec: AxisSpec, supply_bar: f64) -> Self {
        Self {
            spec,
            supply_bar,
            payload_kg: 0.0,
            pos_m: 0.0,
            vel_ms: 0.0,
        }
    }

    pub fn position_m(&self) -> f64 {
        self.pos_m
    }

    /// 0.0 retracted .. 1.0 extended.
    pub fn fraction(&self) -> f64 {
        self.pos_m / self.spec.stroke_m
    }

    pub fn velocity_ms(&self) -> f64 {
        self.vel_ms
    }

    pub fn back_switch(&self) -> bool {
        self.pos_m <= END_BAND_M
    }

    pub fn front_switch(&self) -> bool {
        self.pos_m >= self.spec.stroke_m - END_BAND_M
    }

    pub fn reset(&mut self) {
        self.pos_m = 0.0;
        self.vel_ms = 0.0;
    }

    /// Acceleration (m/s^2, positive = extending) for the present drive, before the speed limit.
    pub fn acceleration(&self, drive: Drive) -> f64 {
        let mass = self.spec.mass_kg + self.payload_kg;
        let push = self.spec.force_n(self.supply_bar);
        let weight = match self.spec.orientation {
            Orientation::Horizontal => 0.0,
            Orientation::VerticalDown => mass * G,
        };
        let friction = self.spec.friction_n;
        match drive {
            Drive::Extend => (push + weight - friction) / mass,
            Drive::Retract => (-push + weight + friction) / mass,
            Drive::Hold => 0.0,
        }
    }

    /// Advance by `dt_s` (internally sliced to 1 ms so a 10 ms scan is still accurate).
    pub fn step(&mut self, dt_s: f64, drive: Drive) {
        let slices = ((dt_s / 0.001).ceil() as usize).max(1);
        let h = dt_s / slices as f64;
        for _ in 0..slices {
            self.slice(h, drive);
        }
    }

    fn slice(&mut self, h: f64, drive: Drive) {
        match drive {
            Drive::Hold => {
                // Closed-centre valve: the trapped air stops the piston.
                self.vel_ms = 0.0;
            }
            Drive::Extend | Drive::Retract => {
                let sign = if drive == Drive::Extend { 1.0 } else { -1.0 };
                let a = self
                    .acceleration(drive)
                    .clamp(-self.spec.a_max_ms2, self.spec.a_max_ms2);
                // The load must be moved by the pressure: if friction wins while at rest, it stays.
                let mass = self.spec.mass_kg + self.payload_kg;
                let weight = match self.spec.orientation {
                    Orientation::Horizontal => 0.0,
                    Orientation::VerticalDown => mass * G,
                };
                let push = self.spec.force_n(self.supply_bar);
                let net = push + sign * weight;
                if self.vel_ms == 0.0 && net <= self.spec.friction_n {
                    return;
                }
                self.vel_ms += a * h;
                // A drive cannot run backwards against itself: clamp to its own direction.
                if sign * self.vel_ms < 0.0 {
                    self.vel_ms = 0.0;
                }
                self.vel_ms = self.vel_ms.clamp(-self.spec.v_max_ms, self.spec.v_max_ms);
                // End cushioning: the speed falls so that the piston can stop within the
                // distance left at the largest acceleration the cushion allows.
                let left = if sign > 0.0 {
                    self.spec.stroke_m - self.pos_m
                } else {
                    self.pos_m
                };
                let cushioned = (2.0 * self.spec.a_max_ms2 * left.max(0.0)).sqrt().max(0.02);
                if self.vel_ms.abs() > cushioned {
                    self.vel_ms = sign * cushioned;
                }
            }
        }
        self.pos_m += self.vel_ms * h;
        if self.pos_m >= self.spec.stroke_m {
            self.pos_m = self.spec.stroke_m;
            self.vel_ms = 0.0;
        } else if self.pos_m <= 0.0 {
            self.pos_m = 0.0;
            self.vel_ms = 0.0;
        }
    }
}

/// A vacuum gripper: ejector, cups and a vacuum switch.
#[derive(Clone, Debug)]
pub struct Gripper {
    /// Vacuum at the cups, bar gauge (negative), 0 = atmosphere.
    vacuum_bar: f64,
    /// Number of cups and the cup diameter, m.
    pub cups: u32,
    pub cup_dia_m: f64,
    /// Vacuum the ejector reaches on a sealed part, bar gauge.
    pub ejector_bar: f64,
    /// Fault: leak at the cups; the vacuum only reaches this fraction of the ejector's.
    pub leak_fraction: f64,
    /// Vacuum switch threshold, bar gauge (the switch is on below this).
    pub switch_bar: f64,
    tau_build_s: f64,
    tau_vent_s: f64,
}

impl Gripper {
    pub fn new() -> Self {
        Self {
            vacuum_bar: 0.0,
            cups: 2,
            cup_dia_m: 0.020,
            ejector_bar: -0.6,
            leak_fraction: 1.0,
            switch_bar: -0.4,
            tau_build_s: 0.12,
            tau_vent_s: 0.08,
        }
    }

    pub fn vacuum_bar(&self) -> f64 {
        self.vacuum_bar
    }

    pub fn switch_on(&self) -> bool {
        self.vacuum_bar <= self.switch_bar
    }

    /// Holding force on a sealed part, N.
    pub fn force_n(&self) -> f64 {
        let area = self.cups as f64 * std::f64::consts::PI * self.cup_dia_m * self.cup_dia_m / 4.0;
        (-self.vacuum_bar).max(0.0) * 1e5 * area
    }

    /// Whether a part of `mass_kg` stays on the cups while accelerating at `accel_ms2`
    /// (twice the load as a safety margin, the usual rule for vacuum handling).
    pub fn holds(&self, mass_kg: f64, accel_ms2: f64) -> bool {
        self.force_n() >= 2.0 * mass_kg * (G + accel_ms2.max(0.0))
    }

    /// `ejector_on`: the valve is open. `sealed`: the cups sit on a part.
    pub fn step(&mut self, dt_s: f64, ejector_on: bool, sealed: bool) {
        let (target, tau) = if ejector_on {
            if sealed {
                (self.ejector_bar * self.leak_fraction, self.tau_build_s)
            } else {
                // Open cups in free air only pull a trace of vacuum.
                (self.ejector_bar * 0.05, self.tau_build_s)
            }
        } else {
            (0.0, self.tau_vent_s)
        };
        self.vacuum_bar += (target - self.vacuum_bar) * (1.0 - (-dt_s / tau).exp());
    }

    pub fn reset(&mut self) {
        self.vacuum_bar = 0.0;
    }
}

impl Default for Gripper {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn horizontal() -> AxisSpec {
        AxisSpec {
            bore_m: 0.025,
            stroke_m: 0.4,
            efficiency: 0.9,
            friction_n: 15.0,
            mass_kg: 20.0,
            v_max_ms: 0.5,
            a_max_ms2: 10.0,
            orientation: Orientation::Horizontal,
        }
    }

    #[test]
    fn force_is_pressure_times_area() {
        // 25 mm bore: A = pi * 0.025^2 / 4 = 4.909e-4 m2; at 6 bar and 0.9: 6e5 * A * 0.9.
        let f = horizontal().force_n(6.0);
        assert!((f - 265.07).abs() < 0.1, "{f}");
    }

    #[test]
    fn stroke_time_is_run_up_plus_cruise() {
        // The force would give (265.07 - 15) / 20 = 12.5 m/s2, the supply limits it to 10: the
        // run-up to 0.5 m/s takes 0.05 s over 0.0125 m and the cushion brings it down over the
        // last 0.0125 m in 0.05 s; the 0.375 m in between at 0.5 m/s take 0.75 s: 0.85 s in all.
        let mut axis = Axis::new(horizontal(), 6.0);
        let mut t = 0.0;
        while !axis.front_switch() && t < 5.0 {
            axis.step(0.01, Drive::Extend);
            t += 0.01;
        }
        assert!((t - 0.85_f64).abs() < 0.04, "{t}");
    }

    #[test]
    fn closed_centre_valve_holds_the_piston() {
        let mut axis = Axis::new(horizontal(), 6.0);
        axis.step(0.3, Drive::Extend);
        let at = axis.position_m();
        axis.step(1.0, Drive::Hold);
        assert_eq!(axis.position_m(), at);
    }

    #[test]
    fn lift_fails_when_the_pressure_is_too_low() {
        // A 20 mm vertical axis carrying 6 kg: weight 58.9 N. At 6 bar: F = 6e5 * 3.142e-4 * 0.9
        // = 169.6 N, enough with 15 N friction (net 95 N up). At 2 bar: 56.5 N, less than
        // weight plus friction (73.9 N): it cannot lift.
        let spec = AxisSpec {
            bore_m: 0.020,
            stroke_m: 0.15,
            efficiency: 0.9,
            friction_n: 15.0,
            mass_kg: 6.0,
            v_max_ms: 0.4,
            a_max_ms2: 10.0,
            orientation: Orientation::VerticalDown,
        };
        let mut good = Axis::new(spec, 6.0);
        good.pos_m = spec.stroke_m;
        good.step(2.0, Drive::Retract);
        assert!(good.back_switch());
        let mut weak = Axis::new(spec, 2.0);
        weak.pos_m = spec.stroke_m;
        weak.step(2.0, Drive::Retract);
        assert!(!weak.back_switch(), "{}", weak.position_m());
        // Gravity runs it down again on its own pressure.
        weak.step(2.0, Drive::Extend);
        assert!(weak.front_switch());
    }

    #[test]
    fn vacuum_builds_to_the_ejector_level_and_holds_a_part() {
        // Two 20 mm cups: A = 2 * 3.142e-4 = 6.283e-4 m2; at -0.6 bar: 6e4 * A = 37.7 N.
        // A 0.5 kg part needs 2 * 0.5 * (9.81 + 12) = 21.8 N while accelerating at 12 m/s2.
        let mut g = Gripper::new();
        for _ in 0..200 {
            g.step(0.01, true, true);
        }
        assert!((g.vacuum_bar() + 0.6_f64).abs() < 0.01);
        assert!((g.force_n() - 37.7).abs() < 0.5, "{}", g.force_n());
        assert!(g.switch_on());
        assert!(g.holds(0.5, 12.0));
        assert!(!g.holds(1.0, 12.0));
    }

    #[test]
    fn a_leak_keeps_the_vacuum_switch_off() {
        let mut g = Gripper::new();
        g.leak_fraction = 0.2; // -0.12 bar
        for _ in 0..200 {
            g.step(0.01, true, true);
        }
        assert!(!g.switch_on());
        assert!(!g.holds(0.5, 0.0));
    }

    #[test]
    fn open_cups_in_air_do_not_make_vacuum() {
        let mut g = Gripper::new();
        for _ in 0..200 {
            g.step(0.01, true, false);
        }
        assert!(!g.switch_on());
    }
}
