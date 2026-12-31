//! Cooling water: pumps lift the warm water of a basin over a cooling tower and it runs back cooler.
//! The temperature of the basin works the temperature switches of the station.
//!
//! The basin is one mixed body of water that takes up the heat of the machines. The tower brings the
//! water a share of the way down to the wet bulb temperature of the air, the lowest it can reach;
//! that share falls when more water runs over the same packing, with the usual power law for the
//! characteristic of a tower (`NTU ~ flow^-0.6`). The heat balance of each step is solved exactly.
//! Estimates, not modelled: the air side with its moisture, the rise in the pipes, and the run-up of
//! the motors.

use serde::{Deserialize, Serialize};

use super::hydraulics::{Fluid, PumpCurve, System, planning_power_share, shaft_power_kw};
use super::pump_run::{PumpRun, Unit, share};
use super::pump_set;

/// The project property that holds a [`CoolingSpec`] as TOML.
pub const COOLING_KEY: &str = "process.cooling";
/// The device property that says what a switch watches ([`Watch::key`]).
pub const WATCH_KEY: &str = "process.cooling_watch";

/// Heat capacity of water, kJ/(kg K), and the heat a kilogram takes along when it evaporates, kJ.
const CP: f64 = 4.18;
const EVAPORATION_KJ_KG: f64 = 2430.0;
/// How the characteristic of a packing falls with the water over it (textbook exponent, planning).
const PACKING_EXPONENT: f64 = -0.6;
/// What is left of a tower whose fan stands still: natural draught (planning).
const WITHOUT_FAN: f64 = 0.1;
/// A temperature switch goes back this far below its set point, K (planning).
pub const SWITCH_DIFFERENTIAL_K: f64 = 0.3;
/// The dry-run float opens when the basin holds less than this share of its water.
pub const DRY_SHARE: f64 = 0.3;
/// The make-up valve brings in at most this many times the evaporation at the design load.
const MAKE_UP: f64 = 4.0;
/// Longest step of the integration, seconds.
pub const MAX_STEP_S: f64 = 1.0;
/// A tower cannot come closer to the wet bulb than this share of the way (planning limit).
pub const MOST_EFFECTIVE: f64 = 0.8;

/// What a switch of the station watches. The temperatures are "the case" at or above their set point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Watch {
    /// Enough water in the basin.
    Basin,
    Start,
    Stop,
    /// Where the lag pump joins and the alarm comes.
    High,
}

impl Watch {
    pub const ALL: [Watch; 4] = [Watch::Basin, Watch::Start, Watch::Stop, Watch::High];

    pub fn key(self) -> &'static str {
        match self {
            Watch::Basin => "basin",
            Watch::Start => "start",
            Watch::Stop => "stop",
            Watch::High => "high",
        }
    }

    pub fn parse(key: &str) -> Option<Watch> {
        Watch::ALL.into_iter().find(|w| w.key() == key)
    }
}

/// The basin, the tower and the pipe, as the project keeps them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoolingSpec {
    /// Heat of the machines the station is sized for, kW.
    pub load_kw: f64,
    pub basin_m3: f64,
    pub stop_c: f64,
    pub start_c: f64,
    pub high_c: f64,
    /// Wet bulb temperature of the air on the design day.
    pub wet_bulb_c: f64,
    /// Share of the way to the wet bulb that the tower brings the design flow.
    pub tower_share: f64,
    /// Flow over the tower with all duty pumps.
    pub design_flow_m3h: f64,
    /// Starts per hour the pumps were sized for.
    pub starts_per_hour: f64,
    /// Design flow and head of one pump: the planning curve goes through this point.
    pub pump_flow_m3h: f64,
    pub pump_head_m: f64,
    pub efficiency: f64,
    /// Height of the spray pipe of the tower above the water of the basin.
    pub static_head_m: f64,
    pub pipe_length_m: f64,
    pub pipe_diameter_mm: f64,
    pub pipe_roughness_mm: f64,
    pub pipe_minor_k: f64,
    /// Points of the maker's curve, flow in m3/h and head in m. Empty: the planning curve.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curve: Vec<(f64, f64)>,
}

/// How far a flow cools down when it carries this heat away, K.
pub fn cooling_range_k(load_kw: f64, flow_m3h: f64, temp_c: f64) -> f64 {
    load_kw * 3600.0 / (flow_m3h * Fluid::Water.density(temp_c) * CP)
}

/// Share of the way to the wet bulb a tower must bring the design flow so that it carries the load
/// away halfway between the set points; the error says in plain words why no tower does.
pub fn tower_share(
    load_kw: f64,
    flow_m3h: f64,
    (stop_c, start_c): (f64, f64),
    wet_bulb_c: f64,
) -> Result<f64, String> {
    let middle = 0.5 * (stop_c + start_c);
    let range = cooling_range_k(load_kw, flow_m3h, middle);
    let share = range / (middle - wet_bulb_c);
    if stop_c <= wet_bulb_c + 1.0 {
        return Err(format!(
            "a cooling tower cannot bring water below the wet bulb temperature of the air \
             ({wet_bulb_c:.1} °C): stop the pumps at least 1 K above it"
        ));
    }
    if share > MOST_EFFECTIVE {
        return Err(format!(
            "{load_kw:.0} kW in {flow_m3h:.1} m3/h is {range:.1} K of cooling, too much for the \
             {:.1} K between the water and the wet bulb: use more water or warmer set points",
            middle - wet_bulb_c
        ));
    }
    Ok(share)
}

/// Water the basin needs so that a pump that carries `pump_load_kw` away starts no more than this
/// often: at half that load it cools as long as it warms up, the worst case. Formula on the inputs.
pub fn basin_m3(pump_load_kw: f64, band_k: f64, starts_per_hour: f64, temp_c: f64) -> f64 {
    pump_load_kw * (3600.0 / starts_per_hour) / (4.0 * CP * band_k * Fluid::Water.density(temp_c))
}

impl CoolingSpec {
    /// Reads and checks the property; the error is one plain sentence.
    pub fn parse(text: &str) -> Result<CoolingSpec, String> {
        let spec: CoolingSpec = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        let positive = [
            spec.load_kw,
            spec.basin_m3,
            spec.design_flow_m3h,
            spec.starts_per_hour,
            spec.pump_flow_m3h,
            spec.pump_head_m,
            spec.pipe_diameter_mm,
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
            || !(0.01..=0.95).contains(&spec.tower_share)
        {
            return Err("a size, flow or heat of the cooling station is out of range".into());
        }
        if !(spec.wet_bulb_c.is_finite()
            && spec.stop_c < spec.start_c
            && spec.start_c < spec.high_c
            && spec.stop_c > 0.0
            && spec.high_c < 95.0)
        {
            return Err(
                "the temperatures must rise from the stop over the start to the high alarm".into(),
            );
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
        Fluid::Water.density(self.start_c)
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

    /// The pipe to the tower. `dirt`: share of the strainer that is clogged (0 to 1).
    pub fn system(&self, dirt: f64) -> System {
        let open = (1.0 - dirt.clamp(0.0, 0.98)).powi(2);
        System {
            static_head_m: self.static_head_m,
            length_m: self.pipe_length_m,
            diameter_mm: self.pipe_diameter_mm,
            roughness_mm: self.pipe_roughness_mm,
            // A clean strainer is among the fittings; a clogged one leaves less room.
            minor_k: self.pipe_minor_k + STRAINER_K * (1.0 / open - 1.0),
            temp_c: self.start_c,
            fluid: Fluid::Water,
        }
    }

    /// Share of the way to the wet bulb that the tower brings this much water.
    pub fn share_at(&self, flow_m3h: f64, fan: bool) -> f64 {
        if flow_m3h <= 0.0 {
            return 0.0;
        }
        let design = -(1.0 - self.tower_share).ln();
        let ntu = design
            * (flow_m3h / self.design_flow_m3h).powf(PACKING_EXPONENT)
            * if fan { 1.0 } else { WITHOUT_FAN };
        1.0 - (-ntu).exp()
    }
}

/// Resistance of a clean strainer basket, in velocity heads (planning).
const STRAINER_K: f64 = 2.0;

/// The station in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Cooling {
    pub spec: CoolingSpec,
    /// The basin's water and its temperature.
    pub water_m3: f64,
    pub temp_c: f64,
    /// Heat that comes in now, kW, and the wet bulb temperature outside.
    pub load_kw: f64,
    pub wet_bulb_c: f64,
    pub time_s: f64,
    pub pumps: Vec<PumpRun>,
    pub head_m: f64,
    /// Heat the tower carries away now, kW, and the water that leaves it.
    pub cooled_kw: f64,
    pub back_c: f64,
    pub evaporated_m3: f64,
    pub fan: bool,
    pub make_up: bool,
    /// Share of the strainer that is clogged.
    pub dirt: f64,
    /// A switch that hangs: it says its case is there or not, whatever the water does.
    pub stuck: [Option<bool>; 4],
    held: [bool; 4],
}

impl Cooling {
    /// A full basin at the temperature where the pumps stop, at half the design load: the pumps go on
    /// and off as often as they ever will.
    pub fn new(spec: CoolingSpec, pumps: usize) -> Cooling {
        let mut c = Cooling {
            water_m3: spec.basin_m3,
            temp_c: spec.stop_c,
            load_kw: 0.5 * spec.load_kw,
            wet_bulb_c: spec.wet_bulb_c,
            time_s: 0.0,
            pumps: vec![PumpRun::default(); pumps],
            head_m: 0.0,
            cooled_kw: 0.0,
            back_c: spec.stop_c,
            evaporated_m3: 0.0,
            fan: true,
            make_up: true,
            dirt: 0.0,
            stuck: [None; 4],
            held: [false; 4],
            spec,
        };
        c.settle_switches();
        c
    }

    /// The same station from the start, with what the person set.
    pub fn at_rest(&self) -> Cooling {
        let mut c = Cooling {
            load_kw: self.load_kw,
            wet_bulb_c: self.wet_bulb_c,
            fan: self.fan,
            make_up: self.make_up,
            dirt: self.dirt,
            stuck: self.stuck,
            pumps: self.pumps.iter().map(PumpRun::at_rest).collect(),
            ..Cooling::new(self.spec.clone(), self.pumps.len())
        };
        c.settle_switches();
        c
    }

    /// Whether a switch says that what it watches is the case.
    pub fn holds(&self, watch: Watch) -> bool {
        self.stuck[watch as usize].unwrap_or(self.held[watch as usize])
    }

    pub fn filled(&self) -> f64 {
        self.water_m3 / self.spec.basin_m3
    }

    fn settle_switches(&mut self) {
        self.held[Watch::Basin as usize] = self.filled() > DRY_SHARE;
        for (watch, set) in [
            (Watch::Start, self.spec.start_c),
            (Watch::Stop, self.spec.stop_c),
            (Watch::High, self.spec.high_c),
        ] {
            let held = &mut self.held[watch as usize];
            let back = if *held { SWITCH_DIFFERENTIAL_K } else { 0.0 };
            *held = self.temp_c >= set - back;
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
            self.settle_switches();
        }
    }

    fn small_step(&mut self, dt_s: f64) {
        // The pumps draw through the foot of the basin: below a tenth they get air.
        let wet = self.filled() > 0.1;
        let (each, head) = match self.spec.curve() {
            PumpCurve::Quadratic { h0, k } => {
                let units: Vec<Unit> = self.pumps.iter().map(|p| p.unit(h0, k, wet)).collect();
                // The riser runs empty through an open check valve within seconds.
                share(&units, &self.spec.system(self.dirt), false)
            }
            PumpCurve::Points(_) => (vec![0.0; self.pumps.len()], 0.0),
        };
        self.head_m = head;
        let flow = each.iter().sum::<f64>().max(0.0);
        let rho = self.spec.density();
        // Heat capacities: of the water over the tower in kW/K, of the basin in kJ/K.
        let stream = self.spec.share_at(flow, self.fan) * flow / 3600.0 * rho * CP;
        let basin = (self.water_m3 * rho * CP).max(1e-6);
        let was = self.temp_c;
        if stream > 0.0 {
            // Towards the temperature where the tower carries the load away, with the time constant
            // of the basin. Water already below the wet bulb takes heat up.
            let end = self.wet_bulb_c + self.load_kw / stream;
            // The water boils at 100 C here too: a weak tower cannot hold it any hotter.
            self.temp_c = (end + (was - end) * (-stream * dt_s / basin).exp()).min(100.0);
        } else {
            // The basin warms up with no pump running, but the water boils at 100 C.
            self.temp_c = (self.temp_c + self.load_kw * dt_s / basin).min(100.0);
        }
        // What the tower took follows from the balance, so no heat is lost.
        self.cooled_kw = if dt_s > 0.0 {
            self.load_kw - (self.temp_c - was) * basin / dt_s
        } else {
            0.0
        };
        self.back_c = if flow > 0.0 {
            self.temp_c - self.cooled_kw / (flow / 3600.0 * rho * CP)
        } else {
            self.temp_c
        };
        // All of the heat leaves as vapour: the most water it can cost.
        let vapour = self.cooled_kw.max(0.0) * dt_s / EVAPORATION_KJ_KG / rho;
        self.evaporated_m3 += vapour;
        self.water_m3 = (self.water_m3 - vapour).max(0.0);
        if self.make_up {
            let most = MAKE_UP * self.spec.load_kw * dt_s / EVAPORATION_KJ_KG / rho;
            self.water_m3 += (self.spec.basin_m3 - self.water_m3).clamp(0.0, most);
        }
        let design_kw = self.spec.shaft_kw(self.spec.pump_flow_m3h, 1.0);
        for (pump, q) in self.pumps.iter_mut().zip(each) {
            pump.record(q, dt_s, wet, self.temp_c, design_kw, |q, speed| {
                self.spec.shaft_kw(q, speed)
            });
        }
        self.time_s += dt_s;
    }

    /// Water over the tower now.
    pub fn flow_m3h(&self) -> f64 {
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

    /// 300 kW with a 4 K range between 26 and 30 degrees, wet bulb 21.
    fn spec() -> CoolingSpec {
        CoolingSpec {
            load_kw: 300.0,
            basin_m3: basin_m3(300.0, 4.0, 6.0, 28.0),
            stop_c: 26.0,
            start_c: 30.0,
            high_c: 32.0,
            wet_bulb_c: 21.0,
            tower_share: tower_share(300.0, 60.0, (26.0, 30.0), 21.0).unwrap(),
            design_flow_m3h: 60.0,
            starts_per_hour: 6.0,
            pump_flow_m3h: 60.0,
            pump_head_m: 8.5,
            efficiency: 0.7,
            static_head_m: 7.0,
            pipe_length_m: 40.0,
            pipe_diameter_mm: 125.0,
            pipe_roughness_mm: 0.046,
            pipe_minor_k: 10.0,
            curve: Vec::new(),
        }
    }

    /// Runs one pump between the switches, as the drawn control does.
    fn run(c: &mut Cooling, seconds: usize) {
        let mut on = c.pumps[0].speed > 0.0;
        for _ in 0..seconds {
            on = c.holds(Watch::Basin) && c.holds(Watch::Stop) && (on || c.holds(Watch::Start));
            c.step(1.0, &[if on { 1.0 } else { 0.0 }]);
        }
    }

    #[test]
    fn the_range_is_the_heat_over_the_water() {
        // 300 kW in 60 m3/h: 16.6 kg/s of 4.18 kJ/(kg K) cools by 4.3 K.
        let k = cooling_range_k(300.0, 60.0, 28.0);
        assert!((k - 4.32).abs() < 0.02, "{k}");
    }

    #[test]
    fn without_a_pump_the_basin_warms_as_a_kettle_does() {
        let mut c = Cooling::new(spec(), 1);
        c.load_kw = 300.0;
        for _ in 0..600 {
            c.step(1.0, &[0.0]);
        }
        let expected = 26.0 + 300.0 * 600.0 / (c.spec.basin_m3 * c.spec.density() * CP);
        assert!((c.temp_c - expected).abs() < 1e-9);
        assert!(c.cooled_kw.abs() < 1e-6);
    }

    /// The design point: the tower carries the design load away halfway between the set points.
    #[test]
    fn at_the_design_load_the_temperature_settles_between_the_set_points() {
        let mut c = Cooling::new(spec(), 1);
        c.load_kw = 300.0;
        for _ in 0..40_000 {
            c.step(1.0, &[1.0]);
        }
        assert!((c.flow_m3h() / 60.0 - 1.0).abs() < 0.1, "{}", c.flow_m3h());
        assert!((c.temp_c - 28.0).abs() < 0.5, "{}", c.temp_c);
        assert!((c.cooled_kw - 300.0).abs() < 1.0);
        // The water comes back warmer than the wet bulb, never below it.
        assert!(c.back_c > 21.0 && c.back_c < c.temp_c, "{}", c.back_c);
    }

    #[test]
    fn the_sized_basin_keeps_the_starts_down() {
        let mut c = Cooling::new(spec(), 1);
        run(&mut c, 4 * 3600);
        let starts = c.starts_last_hour();
        assert!((3..=8).contains(&starts), "{starts}");
        assert!(c.temp_c > 25.0 && c.temp_c < 30.5, "{}", c.temp_c);
    }

    #[test]
    fn heat_in_is_heat_out_and_heat_kept() {
        let mut c = Cooling::new(spec(), 1);
        c.make_up = false;
        let (start, water) = (c.temp_c, c.water_m3);
        let mut out = 0.0;
        for s in 0..900 {
            c.step(1.0, &[if s % 300 < 150 { 1.0 } else { 0.0 }]);
            out += c.cooled_kw;
        }
        let kept = (c.temp_c - start) * water * c.spec.density() * CP;
        let came = c.load_kw * 900.0;
        assert!(
            (came - out - kept).abs() / came < 0.01,
            "{came} {out} {kept}"
        );
        assert!((water - c.water_m3 - c.evaporated_m3).abs() < 1e-9);
    }

    #[test]
    fn a_warm_day_a_standing_fan_and_a_clogged_strainer_each_let_it_run_hot() {
        let settled = |change: fn(&mut Cooling)| {
            let mut c = Cooling::new(spec(), 1);
            c.load_kw = 300.0;
            change(&mut c);
            for _ in 0..20_000 {
                c.step(1.0, &[1.0]);
            }
            c.temp_c
        };
        let sound = settled(|_| ());
        assert!(settled(|c| c.wet_bulb_c = 26.0) > sound + 4.0);
        assert!(settled(|c| c.fan = false) > sound + 10.0);
        assert!(settled(|c| c.dirt = 0.9) > sound + 1.0);
    }

    #[test]
    fn the_water_never_gets_hotter_than_it_boils_with_a_standing_fan_and_a_clogged_strainer() {
        for load in [300.0, 450.0] {
            let mut c = Cooling::new(spec(), 1);
            c.load_kw = load;
            c.fan = false;
            c.dirt = 0.95;
            for _ in 0..40_000 {
                c.step(1.0, &[1.0]);
                assert!(c.temp_c <= 100.0 + 1e-9, "{load} kW: {} C", c.temp_c);
            }
        }
    }

    #[test]
    fn without_make_up_water_the_basin_runs_low_and_the_float_says_so() {
        let mut c = Cooling::new(spec(), 1);
        c.make_up = false;
        c.load_kw = 300.0;
        let mut hours = 0;
        while c.holds(Watch::Basin) {
            run(&mut c, 3600);
            hours += 1;
            assert!(hours < 200);
        }
        // 300 kW evaporate 0.45 m3 in an hour at most.
        let rate = c.evaporated_m3 / hours as f64;
        assert!(rate > 0.3 && rate < 0.46, "{rate}");
        run(&mut c, 60);
        assert_eq!(c.pumps[0].speed, 0.0);
    }

    #[test]
    fn a_tower_cannot_do_what_the_air_does_not_allow() {
        let too_cold = tower_share(300.0, 60.0, (20.0, 24.0), 21.0).unwrap_err();
        assert!(too_cold.contains("wet bulb"), "{too_cold}");
        let too_little = tower_share(300.0, 20.0, (26.0, 30.0), 21.0).unwrap_err();
        assert!(too_little.contains("more water"), "{too_little}");
    }

    #[test]
    fn the_property_comes_back_as_it_was() {
        let s = spec();
        assert_eq!(CoolingSpec::parse(&s.to_toml()).unwrap(), s);
        let upside_down = CoolingSpec {
            stop_c: 31.0,
            ..spec()
        };
        assert!(CoolingSpec::parse(&upside_down.to_toml()).is_err());
    }
}
