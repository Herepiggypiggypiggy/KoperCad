//! A pit, wet well or tank that pumps empty: the level follows from what runs in and what the pumps
//! deliver against the pipe at that level.
//!
//! `dh/dt = (Qin - Qout) / A`, stepped with a fixed step of at most [`MAX_STEP_S`]. `Qout` is where
//! the running pumps together meet the system curve ([`share`]): the same curve and pipe formulas the
//! configurator sizes with, with the static head growing as the level drops. Pumps can be worn,
//! blocked, jammed or without a working check valve ([`Trouble`]) and floats can hang. Not modelled:
//! water hammer, run-up of the motors, waves, the volume the pumps displace, and the lower head while
//! a pipe that ran empty fills again.

use serde::{Deserialize, Serialize};

pub use super::pump_run::{PumpRun, Trouble, flows};
use super::pump_run::{Unit, share};
use super::{
    hydraulics::{Fluid, PumpCurve, System, planning_power_share, shaft_power_kw},
    water,
};

/// Longest step of the integration, seconds. At one second even the fastest pit the configurator
/// makes (4 starts and stops in a few minutes) moves by millimetres.
pub const MAX_STEP_S: f64 = 1.0;
/// A float lets go this far below the level that lifts it, m (it swings on its cable; estimate).
pub const FLOAT_DIFFERENTIAL_M: f64 = 0.04;

/// The project property that holds a [`PitSpec`] as TOML.
pub const PIT_KEY: &str = "process.pit";
/// The device property that says which of the pit's levels a float hangs at ([`Float::key`]).
pub const FLOAT_KEY: &str = "process.float";
/// The device property of a motor that drives a pump: `pit` in a pit, `booster` in a booster set.
pub const PUMP_KEY: &str = "process.pump";

/// The device property of a sensor inside a pump: what it watches and in which one ([`PumpWatch`]).
pub const PUMP_WATCH_KEY: &str = "process.pump_watch";

/// A sensor inside a submersible pump, by the number of the pump from 1 in the order of their tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PumpWatch {
    /// The thermostat in the winding.
    Hot(usize),
    /// The leak sensor in the oil chamber behind the shaft seal.
    Leak(usize),
}

impl PumpWatch {
    /// `hot:1`, `leak:2`.
    pub fn key(self) -> String {
        match self {
            PumpWatch::Hot(n) => format!("hot:{n}"),
            PumpWatch::Leak(n) => format!("leak:{n}"),
        }
    }

    pub fn parse(key: &str) -> Option<PumpWatch> {
        let (what, n) = key.split_once(':')?;
        let n = n.parse().ok().filter(|n| *n > 0)?;
        match what {
            "hot" => Some(PumpWatch::Hot(n)),
            "leak" => Some(PumpWatch::Leak(n)),
            _ => None,
        }
    }

    /// Whether the sensor reports what it watches; not for a pump that is not there.
    pub fn reports(self, pumps: &[PumpRun]) -> bool {
        match self {
            PumpWatch::Hot(n) => pumps.get(n - 1).is_some_and(|p| p.hot),
            PumpWatch::Leak(n) => pumps.get(n - 1).is_some_and(PumpRun::leaks),
        }
    }
}

/// The four floats of a pump pit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Float {
    /// Lowest: the pumps run dry below it.
    Dry,
    Stop,
    Start,
    High,
}

impl Float {
    pub const ALL: [Float; 4] = [Float::Dry, Float::Stop, Float::Start, Float::High];

    pub fn key(self) -> &'static str {
        match self {
            Float::Dry => "dry",
            Float::Stop => "stop",
            Float::Start => "start",
            Float::High => "high",
        }
    }

    pub fn parse(key: &str) -> Option<Float> {
        Float::ALL.into_iter().find(|f| f.key() == key)
    }
}

/// The pit, its pipe and one pump, as the project keeps them. Levels in m above the pit floor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PitSpec {
    /// Water surface, m2.
    pub area_m2: f64,
    pub height_m: f64,
    /// Below this level the pumps draw air.
    pub inlet_m: f64,
    pub dry_m: f64,
    pub stop_m: f64,
    pub start_m: f64,
    pub high_m: f64,
    /// Design flow and head of one pump: the planning curve goes through this point.
    pub pump_flow_m3h: f64,
    pub pump_head_m: f64,
    /// Pump efficiency (0 to 1) at the design point.
    pub efficiency: f64,
    /// Static head with the water at the stop level, m.
    pub static_head_m: f64,
    pub pipe_length_m: f64,
    pub pipe_diameter_mm: f64,
    pub pipe_roughness_mm: f64,
    pub pipe_minor_k: f64,
    pub temp_c: f64,
    /// Seed oil instead of water.
    #[serde(default)]
    pub seed_oil: bool,
    /// Points of the maker's curve, flow in m3/h and head in m. Empty: the planning curve.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<(f64, f64)>,
}

impl PitSpec {
    /// Reads and checks the property; the error is one plain sentence.
    pub fn parse(text: &str) -> Result<PitSpec, String> {
        let spec: PitSpec = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        let positive = [
            spec.area_m2,
            spec.pump_flow_m3h,
            spec.pump_head_m,
            spec.pipe_diameter_mm,
            spec.inlet_m,
        ];
        let not_negative = [
            spec.static_head_m,
            spec.pipe_length_m,
            spec.pipe_roughness_mm,
            spec.pipe_minor_k,
        ];
        if !positive.iter().all(|v| v.is_finite() && *v > 0.0)
            || !not_negative.iter().all(|v| v.is_finite() && *v >= 0.0)
            || !(0.05..=0.95).contains(&spec.efficiency)
            || !spec.temp_c.is_finite()
        {
            return Err("a size, flow or head of the pit is out of range".into());
        }
        let levels = [
            spec.inlet_m,
            spec.dry_m,
            spec.stop_m,
            spec.start_m,
            spec.high_m,
            spec.height_m,
        ];
        if !levels
            .windows(2)
            .all(|w| w[0] <= w[1] && w[1].is_finite() && w[1] <= 100.0)
        {
            return Err(
                "the levels must rise from the pump inlet over dry run, stop, start and high to the top"
                    .into(),
            );
        }
        if !spec.curve.is_empty() {
            super::pump_set::fit(&spec.curve)?;
        }
        Ok(spec)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("plain numbers")
    }

    pub fn level_of(&self, float: Float) -> f64 {
        match float {
            Float::Dry => self.dry_m,
            Float::Stop => self.stop_m,
            Float::Start => self.start_m,
            Float::High => self.high_m,
        }
    }

    /// Power one pump takes at the shaft at flow `q` and this share of full speed (planning).
    pub fn shaft_kw(&self, q: f64, speed: f64) -> f64 {
        let density = self.fluid().density(self.temp_c);
        let s = speed.max(1e-6);
        // With a data sheet curve the head is the curve's, not the planning duty head: the power
        // follows the head the pump really delivers at this flow (affinity laws for the speed).
        let sheet = (!self.curve.is_empty())
            .then(|| self.curve())
            .filter(|c| c.head(self.pump_flow_m3h).is_some());
        let duty_head = sheet
            .as_ref()
            .and_then(|c| c.head(self.pump_flow_m3h))
            .unwrap_or(self.pump_head_m);
        let design = shaft_power_kw(self.pump_flow_m3h, duty_head, self.efficiency, density);
        let x = q / (self.pump_flow_m3h * s);
        let planned = design * planning_power_share(x) * speed.powi(3);
        match sheet.and_then(|c| c.head(q / s)) {
            Some(h) => {
                let hydraulic = shaft_power_kw(q, h * s * s, self.efficiency, density);
                hydraulic.max(0.5 * design * speed.powi(3))
            }
            None => planned,
        }
    }

    /// The pipe as the pumps see it with the water at `level_m`.
    pub fn system_at(&self, level_m: f64) -> System {
        System {
            static_head_m: (self.static_head_m + self.stop_m - level_m).max(0.0),
            length_m: self.pipe_length_m,
            diameter_mm: self.pipe_diameter_mm,
            roughness_mm: self.pipe_roughness_mm,
            minor_k: self.pipe_minor_k,
            temp_c: self.temp_c,
            fluid: self.fluid(),
        }
    }

    /// Water in the full discharge pipe, m3.
    pub fn pipe_m3(&self) -> f64 {
        std::f64::consts::PI / 4.0 * (self.pipe_diameter_mm / 1000.0).powi(2) * self.pipe_length_m
    }

    pub fn fluid(&self) -> Fluid {
        if self.seed_oil {
            Fluid::SeedOil
        } else {
            Fluid::Water
        }
    }

    pub fn curve(&self) -> PumpCurve {
        super::pump_set::fit(&self.curve).map_or_else(
            |_| PumpCurve::planning(self.pump_flow_m3h, self.pump_head_m),
            |(curve, _)| curve,
        )
    }
}

/// The pit in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Pit {
    pub spec: PitSpec,
    pub level_m: f64,
    pub inflow_m3h: f64,
    pub time_s: f64,
    pub pumps: Vec<PumpRun>,
    /// Head the running pumps share, m.
    pub head_m: f64,
    /// Water the pumps took out, less what ran back.
    pub pumped_m3: f64,
    pub overflow_m3: f64,
    /// Water in the discharge pipe, m3. It is full until a check valve lets it run back.
    pub pipe_m3: f64,
    /// Water that ran back out of the pipe into the pit, m3.
    pub returned_m3: f64,
    /// A float that hangs: held up or down whatever the water does, by [`Float`].
    pub stuck: [Option<bool>; 4],
    floats: [bool; 4],
}

impl Pit {
    pub fn new(spec: PitSpec, pumps: usize) -> Pit {
        let level_m = spec.inlet_m;
        let mut pit = Pit {
            level_m,
            // The inflow that makes a pump start most often: something happens right away.
            inflow_m3h: super::duty::worst_case_inflow(spec.pump_flow_m3h),
            time_s: 0.0,
            pumps: vec![PumpRun::default(); pumps],
            head_m: 0.0,
            pumped_m3: 0.0,
            overflow_m3: 0.0,
            pipe_m3: spec.pipe_m3(),
            returned_m3: 0.0,
            stuck: [None; 4],
            floats: [false; 4],
            spec,
        };
        pit.settle_floats();
        pit
    }

    /// The same pit from the start, with what the person set and what is broken.
    pub fn at_rest(&self) -> Pit {
        let mut pit = Pit::new(self.spec.clone(), self.pumps.len());
        pit.inflow_m3h = self.inflow_m3h;
        pit.stuck = self.stuck;
        pit.pumps = self.pumps.iter().map(PumpRun::at_rest).collect();
        pit
    }

    /// Whether this float is up: because the water holds it, or because it hangs there.
    pub fn is_up(&self, float: Float) -> bool {
        self.stuck[float as usize].unwrap_or(self.floats[float as usize])
    }

    fn settle_floats(&mut self) {
        for f in Float::ALL {
            let at = self.spec.level_of(f);
            let up = &mut self.floats[f as usize];
            *up = self.level_m >= if *up { at - FLOAT_DIFFERENTIAL_M } else { at };
        }
    }

    /// Lets `dt_s` seconds pass with each pump at this share of full speed.
    pub fn step(&mut self, dt_s: f64, speeds: &[f64]) {
        if !(dt_s.is_finite() && dt_s >= 0.0) {
            return;
        }
        for (i, pump) in self.pumps.iter_mut().enumerate() {
            pump.drive(speeds.get(i).copied().unwrap_or(0.0), self.time_s);
        }
        let steps = (dt_s / MAX_STEP_S).ceil().max(1.0) as usize;
        for _ in 0..steps {
            self.small_step(dt_s / steps as f64);
        }
        self.settle_floats();
    }

    fn small_step(&mut self, dt_s: f64) {
        let hours = dt_s / 3600.0;
        let PumpCurve::Quadratic { h0, k } = self.spec.curve() else {
            return;
        };
        let wet = self.level_m > self.spec.inlet_m;
        let units: Vec<Unit> = self.pumps.iter().map(|p| p.unit(h0, k, wet)).collect();
        let (mut each, head) = share(
            &units,
            &self.spec.system_at(self.level_m),
            self.pipe_m3 > 0.0,
        );
        let inflow = self.inflow_m3h.max(0.0) * hours;
        // The pumps cannot take more than stands above their inlet, and no more runs back than the
        // pipe holds.
        let above = ((self.level_m - self.spec.inlet_m) * self.spec.area_m2 + inflow).max(0.0);
        let wanted = each.iter().sum::<f64>() * hours;
        let out = wanted.clamp(-self.pipe_m3, above);
        if out != wanted {
            each.iter_mut().for_each(|q| *q *= out / wanted);
        }
        self.level_m += (inflow - out) / self.spec.area_m2;
        self.pipe_m3 = (self.pipe_m3 + out).min(self.spec.pipe_m3());
        self.returned_m3 += (-out).max(0.0);
        self.pumped_m3 += out;
        self.head_m = head;
        if self.level_m > self.spec.height_m {
            self.overflow_m3 += (self.level_m - self.spec.height_m) * self.spec.area_m2;
            self.level_m = self.spec.height_m;
        }
        let design_kw = self.spec.shaft_kw(self.spec.pump_flow_m3h, 1.0);
        for (pump, q) in self.pumps.iter_mut().zip(each) {
            pump.record(q, dt_s, wet, self.spec.temp_c, design_kw, |q, speed| {
                self.spec.shaft_kw(q, speed)
            });
        }
        self.time_s += dt_s;
    }

    /// Total flow the pumps deliver now, m3/h.
    pub fn outflow_m3h(&self) -> f64 {
        self.pumps.iter().map(|p| p.flow_m3h).sum()
    }

    /// Starts of a pump in the last hour of process time.
    pub fn starts_last_hour(&self, pump: usize) -> usize {
        self.pumps.get(pump).map_or(0, |p| {
            p.starts
                .iter()
                .filter(|t| **t > self.time_s - 3600.0)
                .count()
        })
    }

    /// The level the pressure at the pump inlet stands for, kPa (gauge).
    pub fn inlet_pressure_kpa(&self) -> f64 {
        let density = match self.spec.fluid() {
            Fluid::Water => water::density(self.spec.temp_c),
            oil => oil.density(self.spec.temp_c),
        };
        density * super::G * (self.level_m - self.spec.inlet_m).max(0.0) / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pumping::{duty, hydraulics::duty_point};

    fn spec() -> PitSpec {
        PitSpec {
            area_m2: 0.9,
            height_m: 2.3,
            inlet_m: 0.2,
            dry_m: 0.3,
            stop_m: 0.5,
            start_m: 1.5,
            high_m: 1.8,
            pump_flow_m3h: 36.0,
            pump_head_m: 15.0,
            efficiency: 0.65,
            static_head_m: 12.0,
            pipe_length_m: 120.0,
            pipe_diameter_mm: 100.0,
            pipe_roughness_mm: 0.046,
            pipe_minor_k: 8.0,
            temp_c: 15.0,
            seed_oil: false,
            curve: Vec::new(),
        }
    }

    #[test]
    fn a_pit_without_pumps_fills_by_inflow_over_surface() {
        let mut pit = Pit::new(spec(), 1);
        pit.inflow_m3h = 9.0;
        pit.step(120.0, &[0.0]);
        // 9 m3/h for 2 minutes is 0.3 m3 on 0.9 m2: a third of a metre.
        assert!((pit.level_m - (0.2 + 1.0 / 3.0)).abs() < 1e-9);
        assert!(pit.is_up(Float::Dry) && pit.is_up(Float::Stop) && !pit.is_up(Float::Start));
    }

    #[test]
    fn one_pump_delivers_the_duty_point_and_two_deliver_less_than_twice() {
        let s = spec();
        let sys = s.system_at(s.stop_m);
        let PumpCurve::Quadratic { h0, k } = s.curve() else {
            unreachable!()
        };
        let (one, head) = flows(h0, k, &[1.0], &sys);
        let (q, h) = duty_point(&s.curve(), &sys).unwrap();
        assert!((one[0] - q).abs() < 1e-6 && (head - h).abs() < 1e-6);
        let (two, _) = flows(h0, k, &[1.0, 1.0], &sys);
        assert!((two[0] - two[1]).abs() < 1e-9);
        let both = two[0] + two[1];
        assert!(both > q && both < 2.0 * q, "{both} against {q}");
        // Half speed gives a quarter of the head: under the static head, so nothing flows.
        assert_eq!(flows(h0, k, &[0.5], &sys).0, vec![0.0]);
        // A slow pump beside a fast one is shut by its check valve.
        let (uneven, _) = flows(h0, k, &[1.0, 0.5], &sys);
        assert!(uneven[1] == 0.0 && (uneven[0] - q).abs() < 1e-6);
    }

    #[test]
    fn no_water_is_made_or_lost() {
        let mut pit = Pit::new(spec(), 2);
        pit.inflow_m3h = 60.0;
        let before = pit.level_m;
        for i in 0..5000 {
            pit.step(1.0, &[f64::from(u8::from(i % 700 > 300)), 0.0]);
        }
        let stored = (pit.level_m - before) * pit.spec.area_m2;
        let came = 60.0 * 5000.0 / 3600.0;
        assert!((came - stored - pit.pumped_m3 - pit.overflow_m3).abs() < 1e-6);
        assert!(pit.overflow_m3 > 0.0, "the pump stood still long enough");
    }

    /// The float control of the drawn station, in short: on at the start float, off at the stop
    /// float. The starts per hour agree with the formula the pit was sized with.
    #[test]
    fn the_starts_per_hour_are_those_of_the_sizing_formula() {
        let mut pit = Pit::new(spec(), 1);
        pit.inflow_m3h = 18.0;
        let (mut on, mut flow, mut n) = (false, 0.0, 0.0);
        for _ in 0..4 * 3600 {
            on = pit.is_up(Float::Start) || (on && pit.is_up(Float::Stop));
            pit.step(1.0, &[f64::from(u8::from(on))]);
            if on {
                flow += pit.outflow_m3h();
                n += 1.0;
            }
        }
        // Between the levels where the floats switch, with the mean pump flow of the run.
        let volume = (1.5 - (0.5 - FLOAT_DIFFERENTIAL_M)) * 0.9;
        let formula = duty::starts_per_hour(18.0, flow / n, volume).unwrap();
        let counted = pit.starts_last_hour(0) as f64;
        assert!(
            (counted - formula).abs() <= 1.0,
            "{counted} against {formula}"
        );
    }

    #[test]
    fn a_pump_without_water_delivers_nothing_and_the_dry_time_counts() {
        let mut pit = Pit::new(spec(), 1);
        pit.inflow_m3h = 0.0;
        pit.step(30.0, &[1.0]);
        assert_eq!(pit.outflow_m3h(), 0.0);
        assert!((pit.pumps[0].dry_s - 30.0).abs() < 1e-9);
        assert_eq!(pit.level_m, pit.spec.inlet_m);
        assert_eq!(pit.pumps[0].shaft_kwh, 0.0);
    }

    #[test]
    fn shaft_energy_follows_the_power_line_through_the_design_point() {
        let mut pit = Pit::new(spec(), 1);
        // As much runs in as the pump takes, so level, flow and head stand still.
        pit.level_m = 1.0;
        let PumpCurve::Quadratic { h0, k } = pit.spec.curve() else {
            unreachable!()
        };
        let (q, _) = flows(h0, k, &[1.0], &pit.spec.system_at(1.0));
        pit.inflow_m3h = q[0];
        pit.step(3600.0, &[1.0]);
        // At the design point the lifted water over the efficiency; half of that without flow.
        let (q_design, h_design) = (pit.spec.pump_flow_m3h, pit.spec.pump_head_m);
        let design = water::density(15.0) * 9.80665 * q_design * h_design / 3.6e6 / 0.65;
        let by_hand = design * (0.5 + 0.5 * q[0] / q_design);
        assert!((pit.pumps[0].shaft_kwh - by_hand).abs() < 1e-3 * by_hand);
    }

    #[test]
    fn the_property_reads_back_and_refuses_levels_out_of_order() {
        let s = spec();
        assert_eq!(PitSpec::parse(&s.to_toml()).unwrap(), s);
        let mut wrong = spec();
        wrong.stop_m = 1.6;
        assert!(PitSpec::parse(&wrong.to_toml()).is_err());
        let mut wrong = spec();
        wrong.area_m2 = 0.0;
        assert!(PitSpec::parse(&wrong.to_toml()).is_err());
    }

    /// Runs the pit with one float pair as a drawn control does: on at start, off at stop.
    fn run(pit: &mut Pit, pump: usize, seconds: usize) {
        for _ in 0..seconds {
            let on =
                pit.is_up(Float::Stop) && (pit.is_up(Float::Start) || pit.pumps[pump].speed > 0.0);
            let mut speeds = vec![0.0; pit.pumps.len()];
            speeds[pump] = if on { 1.0 } else { 0.0 };
            pit.step(1.0, &speeds);
        }
    }

    #[test]
    fn an_open_check_valve_costs_starts_and_loses_no_water() {
        let mut sound = Pit::new(spec(), 2);
        run(&mut sound, 0, 7200);
        let mut leaky = Pit::new(spec(), 2);
        leaky.pumps[1].trouble = Trouble::LeakyValve;
        run(&mut leaky, 0, 7200);
        // The pipe holds 0.94 m3, about as much as the pit between its floats.
        assert!((leaky.spec.pipe_m3() - 0.942).abs() < 1e-3);
        assert!(leaky.returned_m3 > 1.0, "{}", leaky.returned_m3);
        assert!(leaky.pumps[0].shaft_kwh > 1.3 * sound.pumps[0].shaft_kwh);
        let stored = (leaky.level_m - 0.2) * leaky.spec.area_m2;
        let came = leaky.inflow_m3h * 2.0;
        assert!((came - stored - leaky.pumped_m3).abs() < 1e-6);
        assert!(leaky.pipe_m3 >= 0.0 && leaky.pipe_m3 <= leaky.spec.pipe_m3());
    }

    #[test]
    fn a_blocked_pump_lets_the_water_come_to_the_high_float() {
        let mut pit = Pit::new(spec(), 1);
        pit.pumps[0].trouble = Trouble::Blocked;
        run(&mut pit, 0, 3600);
        assert!(pit.is_up(Float::High) && pit.pumps[0].hours > 0.5);
        // It takes about half the power of its design point.
        let kw = pit.pumps[0].shaft_kwh / pit.pumps[0].hours;
        assert!(
            (kw / pit.spec.shaft_kw(36.0, 1.0) - 0.55).abs() < 0.06,
            "{kw}"
        );
    }

    #[test]
    fn a_hanging_stop_float_runs_the_pump_dry_and_a_start_keeps_what_is_broken() {
        let mut pit = Pit::new(spec(), 1);
        pit.stuck[Float::Stop as usize] = Some(true);
        pit.level_m = 1.6;
        pit.inflow_m3h = 0.0;
        run(&mut pit, 0, 1200);
        assert!(!pit.is_up(Float::Dry) && pit.pumps[0].dry_s > 0.0);
        pit.pumps[0].trouble = Trouble::Worn;
        let again = pit.at_rest();
        assert_eq!(
            again.pumps[0],
            PumpRun {
                trouble: Trouble::Worn,
                ..PumpRun::default()
            }
        );
        assert!(again.is_up(Float::Stop) && !again.is_up(Float::Start));
    }
    #[test]
    fn with_a_data_sheet_curve_the_power_follows_the_curve_head_not_the_planning_head() {
        let mut s = spec();
        s.curve = vec![(0.0, 35.0), (60.0, 28.0)];
        let q = 50.0;
        let kw = s.shaft_kw(q, 1.0);
        // Hydraulic power at the curve's own head, divided by the efficiency: never below it.
        let h = s.curve().head(q).unwrap();
        let rho = s.fluid().density(s.temp_c);
        let hydraulic = rho * 9.80665 * (q / 3600.0) * h / 1000.0;
        assert!(
            kw >= hydraulic,
            "{kw} kW below the hydraulic {hydraulic} kW"
        );
        assert!(
            (kw - hydraulic / s.efficiency).abs() < 0.05 * kw,
            "{kw} vs {}",
            hydraulic / s.efficiency
        );
    }
}
