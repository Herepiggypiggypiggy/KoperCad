//! A booster set: pumps that keep the pressure in a water net with a membrane vessel, between the
//! set points of its pressure switches.
//!
//! The air in the vessel follows Boyle's law at constant temperature, so a set volume of water leaves
//! it between the cut-out and the cut-in pressure. The pumps deliver what their curve gives against
//! the pressure behind the pipe ([`share`]), and the taps take more at a higher pressure
//! (they are openings: flow with the square root of the pressure). Each step is solved for the
//! pressure at its end, so a vessel that lost its air cannot make the step unstable. Pumps on
//! frequency drives can hold a set pressure ([`BoosterSpec::setpoint_bar`]): each drive reads the
//! pressure and turns its pump faster or slower, and when next to no water is used it fills the vessel
//! and lets the cut-out switch stop it (what drive makers call sleep with boost). Not modelled:
//! run-up of the motors, water hammer, and the net's own hills and lengths.

use serde::{Deserialize, Serialize};

use super::hydraulics::{Fluid, PumpCurve, System, planning_power_share, shaft_power_kw};
use super::pump_run::{PumpRun, Unit, share};
use super::{G, pump_set, pump_set::MIN_SPEED};

/// The project property that holds a [`BoosterSpec`] as TOML.
pub const BOOSTER_KEY: &str = "process.booster";
/// The device property that says what a pressure switch watches ([`Watch::key`]).
pub const WATCH_KEY: &str = "process.booster_watch";

/// Absolute pressure of the air outside, bar.
pub const ATMOSPHERE_BAR: f64 = 1.013;
/// A pressure switch goes back this far below its set point, bar (planning).
pub const SWITCH_DIFFERENTIAL_BAR: f64 = 0.1;
/// Longest step of the integration, seconds.
pub const MAX_STEP_S: f64 = 1.0;
/// The pressure control of a drive: share of full speed per bar, per bar and second, and the fastest
/// change in a second (planning values for a vessel sized for pumps that start and stop).
const GAIN: f64 = 0.4;
const RESET: f64 = 0.03;
const RAMP: f64 = 0.1;
/// A pump that gives less than this share of its design flow for this long is not needed.
const IDLE_SHARE: f64 = 0.1;
const IDLE_S: f64 = 10.0;
/// Water that the pipes and a vessel without air still give by their own stretch, as a share of the
/// vessel (planning).
const STRETCH: f64 = 0.004;

/// What a pressure switch of the set watches: each is "the case" at or above its pressure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Watch {
    /// Water at the inlet of the pumps.
    Inlet,
    CutIn,
    CutOut,
    /// Where the lag pump joins.
    Lag,
}

impl Watch {
    pub const ALL: [Watch; 4] = [Watch::Inlet, Watch::CutIn, Watch::CutOut, Watch::Lag];

    pub fn key(self) -> &'static str {
        match self {
            Watch::Inlet => "inlet",
            Watch::CutIn => "cut_in",
            Watch::CutOut => "cut_out",
            Watch::Lag => "lag",
        }
    }

    pub fn parse(key: &str) -> Option<Watch> {
        Watch::ALL.into_iter().find(|w| w.key() == key)
    }
}

/// The set, its vessel and its pipe, as the project keeps them. Pressures are gauge, in bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoosterSpec {
    pub cut_in_bar: f64,
    pub cut_out_bar: f64,
    pub lag_bar: f64,
    /// The pressure the drives hold; `None` for pumps that only start and stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setpoint_bar: Option<f64>,
    /// Total volume of the membrane vessel and the pressure of its air without water.
    pub vessel_m3: f64,
    pub precharge_bar: f64,
    /// Starts per hour the pumps were sized for.
    pub starts_per_hour: f64,
    /// Water level above the pumps at the inlet, m.
    pub inlet_level_m: f64,
    /// Design flow and head of one pump: the planning curve goes through this point.
    pub pump_flow_m3h: f64,
    pub pump_head_m: f64,
    pub efficiency: f64,
    pub pipe_length_m: f64,
    pub pipe_diameter_mm: f64,
    pub pipe_roughness_mm: f64,
    pub pipe_minor_k: f64,
    pub temp_c: f64,
    /// Points of the maker's curve, flow in m3/h and head in m. Empty: the planning curve.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<(f64, f64)>,
    /// Maker and type of the pump whose points these are, when it came from the parts library.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pump: String,
}

impl BoosterSpec {
    /// Reads and checks the property; the error is one plain sentence.
    pub fn parse(text: &str) -> Result<BoosterSpec, String> {
        let spec: BoosterSpec = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        let positive = [
            spec.vessel_m3,
            spec.starts_per_hour,
            spec.pump_flow_m3h,
            spec.pump_head_m,
            spec.pipe_diameter_mm,
            spec.lag_bar,
        ];
        let not_negative = [
            spec.pipe_length_m,
            spec.pipe_roughness_mm,
            spec.pipe_minor_k,
            spec.precharge_bar,
        ];
        if !positive.iter().all(|v| v.is_finite() && *v > 0.0)
            || !not_negative.iter().all(|v| v.is_finite() && *v >= 0.0)
            || !(0.05..=0.95).contains(&spec.efficiency)
            || !spec.temp_c.is_finite()
            || !spec.inlet_level_m.is_finite()
        {
            return Err("a size, flow or head of the booster set is out of range".into());
        }
        if !(spec.lag_bar <= spec.cut_in_bar
            && spec.cut_in_bar < spec.cut_out_bar
            && spec.precharge_bar < spec.cut_out_bar
            && spec.cut_out_bar <= 40.0)
        {
            return Err(
                "the pressures must rise from the lag pump over cut-in to cut-out, and the vessel's \
                 air must be below cut-out"
                    .into(),
            );
        }
        if spec
            .setpoint_bar
            .is_some_and(|bar| !(bar > spec.cut_in_bar && bar < spec.cut_out_bar))
        {
            return Err("the drives must hold a pressure between cut-in and cut-out".into());
        }
        if !spec.curve.is_empty() {
            pump_set::fit(&spec.curve)?;
        }
        Ok(spec)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("plain numbers")
    }

    pub fn curve(&self) -> PumpCurve {
        pump_set::fit(&self.curve).map_or_else(
            |_| PumpCurve::planning(self.pump_flow_m3h, self.pump_head_m),
            |(curve, _)| curve,
        )
    }

    fn density(&self) -> f64 {
        Fluid::Water.density(self.temp_c)
    }

    /// Power one pump takes at the shaft at flow `q` and this share of full speed (planning).
    pub fn shaft_kw(&self, q: f64, speed: f64) -> f64 {
        let design = shaft_power_kw(
            self.pump_flow_m3h,
            self.pump_head_m,
            self.efficiency,
            self.density(),
        );
        let x = q / (self.pump_flow_m3h * speed.max(1e-6));
        design * planning_power_share(x) * speed.powi(3)
    }

    /// The pipe as the pumps see it with `bar` in the net.
    pub fn system_at(&self, bar: f64) -> System {
        System {
            static_head_m: (bar * 1e5 / (self.density() * G) - self.inlet_level_m).max(0.0),
            length_m: self.pipe_length_m,
            diameter_mm: self.pipe_diameter_mm,
            roughness_mm: self.pipe_roughness_mm,
            minor_k: self.pipe_minor_k,
            temp_c: self.temp_c,
            fluid: Fluid::Water,
        }
    }

    /// Water that leaves the vessel between two gauge pressures, m3 (Boyle).
    pub fn drawdown_m3(&self, from_bar: f64, to_bar: f64) -> f64 {
        let water = |bar: f64| {
            let share = (self.precharge_bar + ATMOSPHERE_BAR) / (bar + ATMOSPHERE_BAR);
            self.vessel_m3 * (1.0 - share).max(0.0)
        };
        water(from_bar) - water(to_bar)
    }
}

/// The set in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Booster {
    pub spec: BoosterSpec,
    /// Water in the net above what it holds without pressure, m3.
    stored_m3: f64,
    pub pressure_bar: f64,
    /// What the taps would take at the cut-in pressure, m3/h.
    pub demand_m3h: f64,
    pub taken_m3h: f64,
    pub time_s: f64,
    pub pumps: Vec<PumpRun>,
    /// Head the running pumps share, m.
    pub head_m: f64,
    pub delivered_m3: f64,
    /// Time the net was below the lag pump's pressure while water was wanted, s.
    pub short_s: f64,
    pub inlet_water: bool,
    /// The membrane tore or the air leaked: the vessel holds no air.
    pub air_lost: bool,
    /// A switch that hangs: it says its pressure is there or not, whatever the water does.
    pub stuck: [Option<bool>; 4],
    held: [bool; 4],
    /// Share of full speed the drives give their pumps now.
    pub drive_speed: f64,
    /// Bar below the set pressure at the last step.
    missing_bar: f64,
    idle_s: f64,
    /// The drives fill the vessel to stop.
    pub filling: bool,
}

impl Booster {
    /// Full of water, without pressure and without demand.
    pub fn new(spec: BoosterSpec, pumps: usize) -> Booster {
        let mut b = Booster {
            stored_m3: 0.0,
            pressure_bar: 0.0,
            // Half a pump: it goes on and off, as often as it ever will.
            demand_m3h: super::duty::worst_case_inflow(spec.pump_flow_m3h),
            taken_m3h: 0.0,
            time_s: 0.0,
            pumps: vec![PumpRun::default(); pumps],
            head_m: 0.0,
            delivered_m3: 0.0,
            short_s: 0.0,
            inlet_water: true,
            air_lost: false,
            stuck: [None; 4],
            held: [false; 4],
            drive_speed: MIN_SPEED,
            missing_bar: 0.0,
            idle_s: 0.0,
            filling: false,
            spec,
        };
        b.settle_switches();
        b
    }

    /// The same set from the start, with what the person set.
    pub fn at_rest(&self) -> Booster {
        let mut b = Booster::new(self.spec.clone(), self.pumps.len());
        b.demand_m3h = self.demand_m3h;
        b.inlet_water = self.inlet_water;
        b.air_lost = self.air_lost;
        b.stuck = self.stuck;
        b.pumps = self.pumps.iter().map(PumpRun::at_rest).collect();
        b.settle_switches();
        b
    }

    /// Whether a switch says that what it watches is the case.
    pub fn holds(&self, watch: Watch) -> bool {
        self.stuck[watch as usize].unwrap_or(self.held[watch as usize])
    }

    /// Pressure in the net with `stored` m3 of water in it. Below the air pressure of the vessel only
    /// the stretch of the pipes gives.
    fn bar_with(&self, stored: f64) -> f64 {
        let s = &self.spec;
        let stretch = STRETCH * s.vessel_m3;
        // Per bar of the cut-out pressure, so a net without air is stiff but not infinitely so.
        let stiff = |m3: f64| m3 / stretch * s.cut_out_bar;
        if self.air_lost {
            return stiff(stored).max(0.0);
        }
        let before_air = stretch * s.precharge_bar / s.cut_out_bar;
        if stored <= before_air {
            return stiff(stored).max(0.0);
        }
        let water = (stored - before_air).min(0.98 * s.vessel_m3);
        (s.precharge_bar + ATMOSPHERE_BAR) * s.vessel_m3 / (s.vessel_m3 - water) - ATMOSPHERE_BAR
    }

    /// Share of the vessel that is water (0 to 1).
    pub fn vessel_filled(&self) -> f64 {
        if self.air_lost {
            1.0
        } else {
            (self.spec.drawdown_m3(self.pressure_bar, 0.0) / self.spec.vessel_m3).clamp(0.0, 1.0)
        }
    }

    fn settle_switches(&mut self) {
        self.held[Watch::Inlet as usize] = self.inlet_water;
        for (watch, set) in [
            (Watch::CutIn, self.spec.cut_in_bar),
            (Watch::CutOut, self.spec.cut_out_bar),
            (Watch::Lag, self.spec.lag_bar),
        ] {
            let held = &mut self.held[watch as usize];
            *held = self.pressure_bar
                >= if *held {
                    set - SWITCH_DIFFERENTIAL_BAR
                } else {
                    set
                };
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
            self.regulate(dt_s / steps as f64);
            self.small_step(dt_s / steps as f64);
            self.settle_switches();
        }
    }

    /// The drives turn the pumps that run at the speed that holds the set pressure.
    fn regulate(&mut self, dt_s: f64) {
        let Some(set) = self.spec.setpoint_bar else {
            return;
        };
        let missing = set - self.pressure_bar;
        if !self.pumps.iter().any(|p| p.speed > 0.0) {
            (self.drive_speed, self.missing_bar) = (MIN_SPEED, missing);
            (self.idle_s, self.filling) = (0.0, false);
            return;
        }
        // Below the pressure of its air the vessel gives no slack to control on: full speed until then.
        let wanted = if self.filling || self.pressure_bar < self.spec.lag_bar {
            1.0
        } else {
            self.drive_speed + GAIN * (missing - self.missing_bar) + RESET * missing * dt_s
        };
        self.missing_bar = missing;
        let ramp = RAMP * dt_s;
        self.drive_speed = wanted
            .clamp(self.drive_speed - ramp, self.drive_speed + ramp)
            .clamp(MIN_SPEED, 1.0);
        let needed = self.inflow_m3h() > IDLE_SHARE * self.spec.pump_flow_m3h || missing > 0.1;
        self.idle_s = if needed { 0.0 } else { self.idle_s + dt_s };
        self.filling |= self.idle_s > IDLE_S;
        for pump in self.pumps.iter_mut().filter(|p| p.speed > 0.0) {
            pump.speed = self.drive_speed;
        }
    }

    /// What the pumps give and the head they share, with `bar` in the net.
    fn delivery(&self, bar: f64) -> (Vec<f64>, f64) {
        let PumpCurve::Quadratic { h0, k } = self.spec.curve() else {
            return (vec![0.0; self.pumps.len()], 0.0);
        };
        let units: Vec<Unit> = self
            .pumps
            .iter()
            .map(|p| p.unit(h0, k, self.inlet_water))
            .collect();
        // The net stands under pressure, so there is always water to run back.
        share(&units, &self.spec.system_at(bar), true)
    }

    fn draw_m3h(&self, bar: f64) -> f64 {
        self.demand_m3h.max(0.0) * (bar.max(0.0) / self.spec.cut_in_bar).sqrt()
    }

    fn small_step(&mut self, dt_s: f64) {
        let hours = dt_s / 3600.0;
        // The water at the end of the step is where it adds up: what comes in falls and what is taken
        // rises with the pressure, so there is one such point.
        let was = self.stored_m3;
        let excess = |stored: f64| {
            let bar = self.bar_with(stored);
            let gain = self.delivery(bar).0.iter().sum::<f64>() - self.draw_m3h(bar);
            was + gain * hours - stored
        };
        let most: f64 = self.delivery(0.0).0.iter().sum::<f64>() * hours;
        let (mut lo, mut hi) = (0.0, was + most + 1e-9);
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            if excess(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.stored_m3 = 0.5 * (lo + hi);
        self.pressure_bar = self.bar_with(self.stored_m3);
        let (each, head) = self.delivery(self.pressure_bar);
        self.head_m = head;
        let given = each.iter().sum::<f64>() * hours;
        // What is taken follows from the balance, so no water is lost to the bisection.
        self.taken_m3h = ((was + given - self.stored_m3) / hours.max(1e-12)).max(0.0);
        self.delivered_m3 += self.taken_m3h * hours;
        if self.demand_m3h > 0.0 && self.pressure_bar < self.spec.lag_bar {
            self.short_s += dt_s;
        }
        let design_kw = self.spec.shaft_kw(self.spec.pump_flow_m3h, 1.0);
        for (pump, q) in self.pumps.iter_mut().zip(each) {
            pump.record(
                q,
                dt_s,
                self.inlet_water,
                self.spec.temp_c,
                design_kw,
                |q, speed| self.spec.shaft_kw(q, speed),
            );
        }
        self.time_s += dt_s;
    }

    pub fn inflow_m3h(&self) -> f64 {
        self.pumps.iter().map(|p| p.flow_m3h).sum()
    }

    /// Starts of all pumps together in the last hour of process time.
    pub fn starts_last_hour(&self) -> usize {
        self.pumps
            .iter()
            .flat_map(|p| &p.starts)
            .filter(|t| **t > self.time_s - 3600.0)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pumping::{duty::wet_well_volume_m3, pump_run::Trouble};

    /// Three bar to four and a half, one pump of 12 m3/h, a vessel for ten starts an hour.
    fn spec() -> BoosterSpec {
        let mut s = BoosterSpec {
            cut_in_bar: 3.0,
            cut_out_bar: 4.5,
            lag_bar: 2.8,
            setpoint_bar: None,
            vessel_m3: 1.0,
            precharge_bar: 2.8,
            starts_per_hour: 10.0,
            inlet_level_m: 0.5,
            pump_flow_m3h: 12.0,
            pump_head_m: 46.5,
            efficiency: 0.65,
            pipe_length_m: 60.0,
            pipe_diameter_mm: 80.0,
            pipe_roughness_mm: 0.046,
            pipe_minor_k: 8.0,
            temp_c: 10.0,
            curve: Vec::new(),
            pump: String::new(),
        };
        s.vessel_m3 = wet_well_volume_m3(12.0, 10.0).0 / s.drawdown_m3(4.5, 3.0);
        s
    }

    /// Runs one pump between the switches, as the drawn control does.
    fn run(b: &mut Booster, seconds: usize) {
        let mut on = b.pumps[0].speed > 0.0;
        for _ in 0..seconds {
            if !b.holds(Watch::CutIn) {
                on = true;
            }
            if b.holds(Watch::CutOut) {
                on = false;
            }
            b.step(1.0, &[if on { 1.0 } else { 0.0 }]);
        }
    }

    #[test]
    fn drawdown_follows_boyle() {
        let s = spec();
        // (2.8+1.013)/(3+1.013) - (2.8+1.013)/(4.5+1.013) = 0.2585 of the vessel.
        assert!((s.drawdown_m3(4.5, 3.0) / s.vessel_m3 - 0.2585).abs() < 0.0005);
    }

    #[test]
    fn the_set_keeps_the_pressure_between_its_set_points() {
        let mut b = Booster::new(spec(), 1);
        run(&mut b, 600);
        let (mut low, mut high) = (f64::MAX, 0.0f64);
        for _ in 0..3600 {
            run(&mut b, 1);
            low = low.min(b.pressure_bar);
            high = high.max(b.pressure_bar);
        }
        assert!((2.7..3.0).contains(&low), "{low}");
        assert!((4.4..4.7).contains(&high), "{high}");
        assert_eq!(b.short_s, b.short_s.min(120.0), "only while it filled");
    }

    /// The vessel was sized for ten starts an hour at the worst demand; the switches' own differential
    /// and the changing pump flow keep it near that.
    #[test]
    fn the_sized_vessel_keeps_the_starts_down_and_one_without_air_does_not() {
        let mut b = Booster::new(spec(), 1);
        run(&mut b, 2 * 3600);
        let starts = b.starts_last_hour();
        assert!((6..=12).contains(&starts), "{starts}");
        let mut lost = Booster::new(spec(), 1);
        lost.air_lost = true;
        run(&mut lost, 2 * 3600);
        assert!(
            lost.starts_last_hour() > 20 * starts,
            "{}",
            lost.starts_last_hour()
        );
    }

    /// Pumps on drives hold their pressure without starting and stopping, and use less for the same water.
    #[test]
    fn drives_hold_the_pressure_and_sleep_when_nobody_uses_water() {
        let held = BoosterSpec {
            setpoint_bar: Some(3.6),
            ..spec()
        };
        assert_eq!(BoosterSpec::parse(&held.to_toml()).unwrap(), held);
        let mut b = Booster::new(held, 1);
        run(&mut b, 1200);
        b.demand_m3h = 5.0;
        run(&mut b, 1200);
        for _ in 0..3600 {
            run(&mut b, 1);
            assert!((b.pressure_bar - 3.6).abs() < 0.05, "{}", b.pressure_bar);
        }
        assert_eq!(b.starts_last_hour(), 0);
        assert!(
            b.drive_speed > 0.7 && b.drive_speed < 0.98,
            "{}",
            b.drive_speed
        );
        // A tap opens: it comes back to the set pressure.
        b.demand_m3h = 9.0;
        let mut low = f64::MAX;
        for _ in 0..600 {
            run(&mut b, 1);
            low = low.min(b.pressure_bar);
        }
        assert!(low > 3.2 && (b.pressure_bar - 3.6).abs() < 0.05, "{low}");
        // Nobody uses water: it fills the vessel and stops, and does not start again.
        b.demand_m3h = 0.0;
        run(&mut b, 600);
        assert_eq!(b.pumps[0].speed, 0.0);
        assert!(b.pressure_bar > 4.3, "{}", b.pressure_bar);

        let per_m3 = |setpoint_bar| {
            let mut b = Booster::new(
                BoosterSpec {
                    setpoint_bar,
                    ..spec()
                },
                1,
            );
            b.demand_m3h = 8.0;
            run(&mut b, 4 * 3600);
            b.pumps[0].shaft_kwh / b.delivered_m3
        };
        let (on_drives, on_and_off) = (per_m3(Some(3.6)), per_m3(None));
        assert!(on_drives < on_and_off, "{on_drives} {on_and_off}");
    }

    #[test]
    fn no_water_is_made_or_lost() {
        let mut b = Booster::new(spec(), 1);
        let mut given = 0.0;
        for s in 0..3000 {
            b.step(1.0, &[if s % 200 < 120 { 1.0 } else { 0.0 }]);
            given += b.inflow_m3h() / 3600.0;
        }
        assert!((given - b.delivered_m3 - b.stored_m3).abs() < 1e-6);
    }

    #[test]
    fn a_dry_inlet_gives_nothing_and_counts_the_dry_running() {
        let mut b = Booster::new(spec(), 1);
        b.inlet_water = false;
        b.step(30.0, &[1.0]);
        assert!(b.pressure_bar < 1e-6);
        assert!((b.pumps[0].dry_s - 30.0).abs() < 1e-9);
        assert!(!b.holds(Watch::Inlet));
    }

    #[test]
    fn the_property_survives_the_round_trip_and_refuses_nonsense() {
        let s = spec();
        assert_eq!(BoosterSpec::parse(&s.to_toml()).unwrap(), s);
        for wrong in [
            BoosterSpec {
                cut_out_bar: 2.0,
                ..s.clone()
            },
            BoosterSpec {
                vessel_m3: 0.0,
                ..s.clone()
            },
            BoosterSpec {
                curve: vec![(0.0, 10.0)],
                ..s.clone()
            },
        ] {
            assert!(BoosterSpec::parse(&wrong.to_toml()).is_err());
        }
        for w in Watch::ALL {
            assert_eq!(Watch::parse(w.key()), Some(w));
        }
    }

    #[test]
    fn an_open_check_valve_empties_the_net_through_the_standing_pump() {
        let mut b = Booster::new(spec(), 2);
        b.demand_m3h = 0.0;
        run(&mut b, 1800);
        let starts = b.pumps[0].starts.len();
        run(&mut b, 1800);
        assert_eq!(b.pumps[0].starts.len(), starts, "nobody takes water");
        b.pumps[1].trouble = Trouble::LeakyValve;
        run(&mut b, 1800);
        assert!(b.pumps[0].starts.len() > starts + 3);
        assert!(b.pumps[1].flow_m3h < 0.0 && b.taken_m3h < 1e-6);
    }

    #[test]
    fn a_hanging_cut_out_switch_lets_the_pump_run_on_at_its_shut_off_head() {
        let mut b = Booster::new(spec(), 1);
        b.demand_m3h = 0.0;
        b.stuck[Watch::CutOut as usize] = Some(false);
        run(&mut b, 3600);
        assert!(b.pumps[0].speed > 0.0 && b.pumps[0].flow_m3h < 0.5);
        assert!(b.pressure_bar > 5.0, "{}", b.pressure_bar);
    }
}
