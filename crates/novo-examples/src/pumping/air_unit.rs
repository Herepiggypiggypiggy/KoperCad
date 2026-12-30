//! An air handling unit in time: dampers that travel, fans that run up, a filter that clogs and a
//! heater that warms the air, so the switches and thermostats of the drawing follow the air.
//!
//! Flow: the planning fan curve `p = pd (1.25 n^2 - 0.25 q^2)` through the design point against the
//! duct, filter and damper losses, all quadratic in the flow. Heat: [`super::air`] for the heat
//! recovery, a water coil as a heat exchanger with constant `UA` against water of one temperature,
//! an electric element as one heat store. Dry air. Not modelled: the building (the extract
//! temperature is given), frost on the heat recovery, humidity, the heat of the fans, duct losses.

use serde::{Deserialize, Serialize};

use super::air;

/// The project property that holds an [`AirSpec`] as TOML.
pub const AIR_KEY: &str = "process.air";
/// The device property that says what a switch of the unit watches ([`Watch::key`]).
pub const WATCH_KEY: &str = "process.air_watch";
/// The device property that says what a motor, actuator, valve or heater moves ([`Drive::key`]).
pub const DRIVE_KEY: &str = "process.air_drive";

/// Longest step of the integration, s.
pub const MAX_STEP_S: f64 = 0.5;
/// Stages an electric heater can have.
pub const MAX_STAGES: usize = 3;

// Planning values, the same for every unit.
/// A spring closes a damper in this time, s.
const SPRING_S: f64 = 20.0;
/// Time constant of a fan running up or down, s.
const FAN_S: f64 = 4.0;
/// Share of the duct loss an open damper takes: small, so a damper throttles late.
const DAMPER_AUTHORITY: f64 = 0.05;
/// A damper leaks no air when closed and gives no contact below this share.
const DAMPER_OPEN: f64 = 0.95;
/// The airflow switch closes above this share of the design flow and opens below the next.
const FLOW_ON: f64 = 0.6;
const FLOW_OFF: f64 = 0.5;
/// The heating valve runs this long, s.
const VALVE_S: f64 = 30.0;
/// Time constant of the water coil, s.
const COIL_S: f64 = 30.0;
/// The coil is laid out this much above the computed heat.
const COIL_RESERVE: f64 = 1.2;
/// Time constant of an electric element at the design flow, s.
const ELEMENT_S: f64 = 20.0;
/// Heat the element passes to the air: its temperature falls this share of the way to the air's.
const ELEMENT_SHARE: f64 = 0.5;
/// The element loses heat as if this share of the design air flowed when the air stands still.
const STILL_AIR: f64 = 0.03;
/// Time constant of a thermostat's sensor, s.
const SENSOR_S: f64 = 10.0;
/// A thermostat closes again this far below its set point, K.
const THERMOSTAT_K: f64 = 1.0;
/// The set points of electric stages lie this far apart, K.
const STAGE_K: f64 = 1.5;
/// Temperature of the room the unit stands in: a unit at rest settles to it, C.
const PLANT_ROOM_C: f64 = 15.0;
/// Time constant of a unit at rest settling to the plant room, s.
const REST_S: f64 = 1800.0;

/// What a switch or thermostat of the unit watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Watch {
    FireDamperOpen,
    /// Held while the air after the heater is above the frost limit.
    NoFrost,
    OutdoorDamperOpen,
    ExhaustDamperOpen,
    Airflow,
    SupplyFilter,
    ExtractFilter,
    /// Held while the supply air is above its set point.
    SupplyWarm,
    /// Held while the heater is too hot, until its reset.
    Overheat,
    Stage1,
    Stage2,
    Stage3,
}

impl Watch {
    pub const ALL: [Watch; 12] = [
        Watch::FireDamperOpen,
        Watch::NoFrost,
        Watch::OutdoorDamperOpen,
        Watch::ExhaustDamperOpen,
        Watch::Airflow,
        Watch::SupplyFilter,
        Watch::ExtractFilter,
        Watch::SupplyWarm,
        Watch::Overheat,
        Watch::Stage1,
        Watch::Stage2,
        Watch::Stage3,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Watch::FireDamperOpen => "fire_damper_open",
            Watch::NoFrost => "no_frost",
            Watch::OutdoorDamperOpen => "outdoor_damper_open",
            Watch::ExhaustDamperOpen => "exhaust_damper_open",
            Watch::Airflow => "airflow",
            Watch::SupplyFilter => "supply_filter_dirty",
            Watch::ExtractFilter => "extract_filter_dirty",
            Watch::SupplyWarm => "supply_warm",
            Watch::Overheat => "overheat",
            Watch::Stage1 => "stage_1_warm",
            Watch::Stage2 => "stage_2_warm",
            Watch::Stage3 => "stage_3_warm",
        }
    }

    pub fn parse(key: &str) -> Option<Watch> {
        Watch::ALL.into_iter().find(|w| w.key() == key)
    }

    /// The thermostat of electric stage `i` (from 0).
    pub fn stage(i: usize) -> Watch {
        [Watch::Stage1, Watch::Stage2, Watch::Stage3][i.min(2)]
    }
}

/// What the drawing's motors, actuators, valves and heaters move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Drive {
    SupplyFan,
    ExtractFan,
    OutdoorDamper,
    ExhaustDamper,
    HeatingValve,
    Stage1,
    Stage2,
    Stage3,
}

impl Drive {
    pub const ALL: [Drive; 8] = [
        Drive::SupplyFan,
        Drive::ExtractFan,
        Drive::OutdoorDamper,
        Drive::ExhaustDamper,
        Drive::HeatingValve,
        Drive::Stage1,
        Drive::Stage2,
        Drive::Stage3,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Drive::SupplyFan => "supply_fan",
            Drive::ExtractFan => "extract_fan",
            Drive::OutdoorDamper => "outdoor_damper",
            Drive::ExhaustDamper => "exhaust_damper",
            Drive::HeatingValve => "heating_valve",
            Drive::Stage1 => "stage_1",
            Drive::Stage2 => "stage_2",
            Drive::Stage3 => "stage_3",
        }
    }

    pub fn parse(key: &str) -> Option<Drive> {
        Drive::ALL.into_iter().find(|d| d.key() == key)
    }

    pub fn stage(i: usize) -> Drive {
        [Drive::Stage1, Drive::Stage2, Drive::Stage3][i.min(2)]
    }
}

/// The unit as the project keeps it. Temperatures in C, pressures in Pa at the design flow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirSpec {
    /// Supply air at the design point, m3/h.
    pub flow_m3h: f64,
    /// Extract over supply flow; 0 without an extract fan.
    pub extract_share: f64,
    /// Ducts and unit without the filter.
    pub duct_pa: f64,
    pub filter_clean_pa: f64,
    /// Filter loss at which the filter is changed: the fans are sized for it.
    pub filter_final_pa: f64,
    pub fan_efficiency: f64,
    pub recovery: f64,
    /// The winter design temperature the heater is sized for.
    pub outdoor_c: f64,
    pub supply_c: f64,
    pub extract_c: f64,
    /// Heat of the water coil at the design point, kW; 0 without one.
    pub coil_kw: f64,
    /// Mean temperature of the heating water.
    pub water_c: f64,
    /// Electric stages of `stage_kw` each; 0 without an electric heater.
    pub stages: usize,
    pub stage_kw: f64,
    pub frost_c: f64,
    pub overheat_c: f64,
    /// Time a damper takes to open, s.
    pub damper_s: f64,
}

impl AirSpec {
    /// Reads and checks the property; the error is one plain sentence.
    pub fn parse(text: &str) -> Result<AirSpec, String> {
        let s: AirSpec = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        let above_zero = [s.flow_m3h, s.duct_pa, s.filter_final_pa, s.damper_s];
        let not_negative = [s.extract_share, s.filter_clean_pa, s.coil_kw, s.stage_kw];
        let temperatures = [
            s.outdoor_c,
            s.supply_c,
            s.extract_c,
            s.water_c,
            s.frost_c,
            s.overheat_c,
        ];
        if !above_zero.iter().all(|v| v.is_finite() && *v > 0.0)
            || !not_negative.iter().all(|v| v.is_finite() && *v >= 0.0)
            || !temperatures.iter().all(|v| (-60.0..=300.0).contains(v))
            || s.filter_clean_pa > s.filter_final_pa
            || !(0.05..=0.95).contains(&s.fan_efficiency)
            || !(0.0..=0.95).contains(&s.recovery)
            || s.stages > MAX_STAGES
        {
            return Err("a flow, pressure, temperature or size of the unit is out of range".into());
        }
        if s.coil_kw > 0.0 && s.water_c <= s.supply_c {
            return Err("the heating water must be warmer than the supply air".into());
        }
        Ok(s)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("plain numbers")
    }

    /// Heat the design flow takes per kelvin, kW/K.
    fn flow_kw_k(&self) -> f64 {
        air::heating_kw(self.flow_m3h, self.supply_c - 1.0, self.supply_c)
    }

    /// `UA` of the water coil over the heat flow of the design air, so that the open valve gives
    /// the coil's heat with its reserve at the winter design temperature.
    fn coil_ntu(&self) -> f64 {
        let inlet = air::after_recovery_c(self.outdoor_c, self.extract_c, self.recovery);
        let rise = COIL_RESERVE * self.coil_kw / self.flow_kw_k();
        let share = (rise / (self.water_c - inlet).max(1.0)).clamp(0.0, 0.95);
        -(1.0 - share).ln()
    }

    /// The thermostat set point of electric stage `i`: the first stage goes off last.
    pub fn stage_set_c(&self, i: usize) -> f64 {
        self.supply_c + 0.5 * THERMOSTAT_K - STAGE_K * i as f64
    }
}

/// What the drawing drives this moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Driven {
    /// Share of full speed of the supply and the extract fan.
    pub fans: [f64; 2],
    /// The outdoor and the exhaust damper actuator have voltage.
    pub dampers: [bool; 2],
    pub valve: bool,
    pub stages: [bool; MAX_STAGES],
}

/// The unit in time.
#[derive(Debug, Clone, PartialEq)]
pub struct AirUnit {
    pub spec: AirSpec,
    // What the person sets.
    pub outdoor_c: f64,
    /// 0 is a clean filter, 1 the loss it is changed at.
    pub filter_dirt: f64,
    /// Whether the heating plant delivers hot water.
    pub hot_water: bool,
    pub fire_damper_open: bool,
    // State.
    pub time_s: f64,
    /// Outdoor and exhaust damper, 0 closed to 1 open.
    pub dampers: [f64; 2],
    pub fans: [f64; 2],
    pub valve: f64,
    /// Supply and extract flow over their design flows.
    pub flow: [f64; 2],
    /// After the heat recovery.
    pub inlet_c: f64,
    /// After the heater.
    pub supply_c: f64,
    /// The electric element.
    pub element_c: f64,
    /// Heat the heater gives the air now, kW.
    pub heat_kw: f64,
    pub heat_kwh: f64,
    pub fan_kwh: f64,
    coil_c: f64,
    sensor_c: f64,
    held: [bool; Watch::ALL.len()],
}

/// One step of a first-order lag.
fn lag(value: &mut f64, to: f64, time_constant_s: f64, dt_s: f64) {
    *value = to + (*value - to) * (-dt_s / time_constant_s).exp();
}

impl AirUnit {
    /// A unit at rest at the temperature of the plant room, at its winter design temperature.
    pub fn new(spec: AirSpec) -> AirUnit {
        let mut unit = AirUnit {
            outdoor_c: spec.outdoor_c,
            filter_dirt: 0.3,
            hot_water: true,
            fire_damper_open: true,
            time_s: 0.0,
            dampers: [0.0; 2],
            fans: [0.0; 2],
            valve: 0.0,
            flow: [0.0; 2],
            inlet_c: PLANT_ROOM_C,
            supply_c: PLANT_ROOM_C,
            element_c: PLANT_ROOM_C,
            heat_kw: 0.0,
            heat_kwh: 0.0,
            fan_kwh: 0.0,
            coil_c: PLANT_ROOM_C,
            sensor_c: PLANT_ROOM_C,
            held: [false; Watch::ALL.len()],
            spec,
        };
        unit.settle_switches();
        unit
    }

    /// The unit at rest again, with the weather and what else the person set kept.
    pub fn at_rest(&self) -> AirUnit {
        let mut unit = AirUnit {
            outdoor_c: self.outdoor_c,
            filter_dirt: self.filter_dirt,
            hot_water: self.hot_water,
            fire_damper_open: self.fire_damper_open,
            ..AirUnit::new(self.spec.clone())
        };
        unit.settle_switches();
        unit
    }

    /// Whether what this switch watches is the case now.
    pub fn holds(&self, watch: Watch) -> bool {
        self.held[watch as usize]
    }

    /// The person resets the overheat limiter by hand; it only stays reset once the heater is cool.
    pub fn reset_overheat(&mut self) {
        self.held[Watch::Overheat as usize] = self.element_c >= self.spec.overheat_c;
    }

    /// The loss over a filter now, Pa (supply or extract side).
    pub fn filter_pa(&self, side: usize) -> f64 {
        self.filter_design_pa() * self.flow[side].powi(2)
    }

    fn filter_design_pa(&self) -> f64 {
        let s = &self.spec;
        s.filter_clean_pa + (s.filter_final_pa - s.filter_clean_pa) * self.filter_dirt.max(0.0)
    }

    /// Pressure a fan makes now, Pa.
    pub fn fan_pa(&self, side: usize) -> f64 {
        let design = self.spec.duct_pa + self.spec.filter_final_pa;
        design * (1.25 * self.fans[side].powi(2) - 0.25 * self.flow[side].powi(2)).max(0.0)
    }

    /// Where the fan meets the ducts, over the design flow.
    fn flow_at(&self, speed: f64, damper: f64) -> f64 {
        if speed <= 0.01 || damper <= 0.01 || !self.fire_damper_open {
            return 0.0;
        }
        let s = &self.spec;
        let design = s.duct_pa + s.filter_final_pa;
        let throttle = 1.0 + DAMPER_AUTHORITY * (damper.powi(-2) - 1.0);
        let loss = (s.duct_pa * throttle + self.filter_design_pa()) / design;
        speed * (1.25 / (0.25 + loss)).sqrt()
    }

    /// Lets `dt_s` seconds pass with the drawing driving these.
    pub fn step(&mut self, dt_s: f64, driven: &Driven) {
        if !(dt_s.is_finite() && dt_s >= 0.0) {
            return;
        }
        let steps = (dt_s / MAX_STEP_S).ceil().max(1.0) as usize;
        for _ in 0..steps {
            self.small_step(dt_s / steps as f64, driven);
            self.settle_switches();
        }
    }

    fn small_step(&mut self, dt: f64, driven: &Driven) {
        let s = &self.spec;
        let travel = |at: &mut f64, open: bool, opens_s: f64, closes_s: f64| {
            let by = if open { dt / opens_s } else { -dt / closes_s };
            *at = (*at + by).clamp(0.0, 1.0);
        };
        for (at, open) in self.dampers.iter_mut().zip(driven.dampers) {
            travel(at, open, s.damper_s, SPRING_S);
        }
        travel(&mut self.valve, driven.valve, VALVE_S, VALVE_S);
        for (at, to) in self.fans.iter_mut().zip(driven.fans) {
            lag(at, to.clamp(0.0, 1.2), FAN_S, dt);
        }
        let extract = s.extract_share > 0.0;
        self.flow = [
            self.flow_at(self.fans[0], self.dampers[0]),
            if extract {
                self.flow_at(self.fans[1], self.dampers[1])
            } else {
                0.0
            },
        ];

        let s = &self.spec;
        let q = self.flow[0];
        // The heat recovery gives what the extract air carries: with less of it, less.
        let balance = if q > 0.0 {
            (self.flow[1] * s.extract_share / q).min(1.0)
        } else {
            0.0
        };
        let kw_k = s.flow_kw_k() * q;
        if q > 0.01 {
            self.inlet_c = air::after_recovery_c(self.outdoor_c, s.extract_c, s.recovery * balance);
        } else {
            lag(&mut self.inlet_c, PLANT_ROOM_C, REST_S, dt);
        }

        // Water coil: it follows the water while the valve is open, else the air.
        if s.coil_kw > 0.0 {
            let water = if self.hot_water {
                s.water_c
            } else {
                // The plant is off: the water stands at the room's temperature.
                PLANT_ROOM_C
            };
            let share = 1.0 - (-s.coil_ntu() / q.max(0.05)).exp();
            let full = self.inlet_c + share * (water - self.inlet_c);
            let open = self.inlet_c + self.valve * (full - self.inlet_c);
            lag(&mut self.coil_c, open, COIL_S, dt);
        }
        // Electric element: one heat store that the air cools.
        let on = driven.stages[..s.stages].iter().filter(|x| **x).count() as f64;
        if s.stages > 0 {
            let store_kj_k = ELEMENT_S * ELEMENT_SHARE * s.flow_kw_k();
            let gives_kw_k = ELEMENT_SHARE * s.flow_kw_k() * q.max(STILL_AIR);
            let still = self.inlet_c + on * s.stage_kw / gives_kw_k;
            lag(&mut self.element_c, still, store_kj_k / gives_kw_k, dt);
        }

        let after = if s.coil_kw > 0.0 {
            self.coil_c
        } else if s.stages > 0 {
            self.inlet_c + ELEMENT_SHARE * (self.element_c - self.inlet_c)
        } else {
            self.inlet_c
        };
        self.supply_c = after;
        lag(&mut self.sensor_c, after, SENSOR_S, dt);
        self.heat_kw = (kw_k * (after - self.inlet_c)).max(0.0);
        self.heat_kwh += self.heat_kw * dt / 3600.0;
        for side in 0..2 {
            let share = [1.0, s.extract_share][side];
            self.fan_kwh += air::fan_shaft_kw(
                self.flow[side] * share * s.flow_m3h,
                self.fan_pa(side),
                s.fan_efficiency,
            ) * dt
                / 3600.0;
        }
        self.time_s += dt;
    }

    fn settle_switches(&mut self) {
        let s = &self.spec;
        for w in Watch::ALL {
            let was = self.held[w as usize];
            // A thermostat's sensor is above its set point; it falls back a little below.
            let warmer = |set: f64| self.sensor_c >= if was { set - THERMOSTAT_K } else { set };
            let dirty = |side: usize| {
                let set = 0.9 * s.filter_final_pa;
                self.filter_pa(side) >= if was { 0.9 * set } else { set }
            };
            let now = match w {
                Watch::FireDamperOpen => self.fire_damper_open,
                Watch::NoFrost => {
                    // It lets go at the limit and holds again a little above it.
                    self.sensor_c
                        >= if was {
                            s.frost_c
                        } else {
                            s.frost_c + THERMOSTAT_K
                        }
                }
                Watch::OutdoorDamperOpen => self.dampers[0] >= DAMPER_OPEN,
                Watch::ExhaustDamperOpen => self.dampers[1] >= DAMPER_OPEN,
                Watch::Airflow => self.flow[0] >= if was { FLOW_OFF } else { FLOW_ON },
                Watch::SupplyFilter => dirty(0),
                Watch::ExtractFilter => dirty(1),
                Watch::SupplyWarm => warmer(s.supply_c + 0.5 * THERMOSTAT_K),
                Watch::Overheat => was || self.element_c >= s.overheat_c,
                Watch::Stage1 => warmer(s.stage_set_c(0)),
                Watch::Stage2 => warmer(s.stage_set_c(1)),
                Watch::Stage3 => warmer(s.stage_set_c(2)),
            };
            self.held[w as usize] = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> AirSpec {
        AirSpec {
            flow_m3h: 3000.0,
            extract_share: 1.0,
            duct_pa: 450.0,
            filter_clean_pa: 70.0,
            filter_final_pa: 200.0,
            fan_efficiency: 0.55,
            recovery: 0.7,
            outdoor_c: -10.0,
            supply_c: 20.0,
            extract_c: 21.0,
            coil_kw: 8.4,
            water_c: 50.0,
            stages: 0,
            stage_kw: 0.0,
            frost_c: 5.0,
            overheat_c: 90.0,
            damper_s: 60.0,
        }
    }

    fn electric() -> AirSpec {
        AirSpec {
            coil_kw: 0.0,
            stages: 2,
            stage_kw: 4.5,
            ..spec()
        }
    }

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} is not {b}");
    }

    const RUN: Driven = Driven {
        fans: [1.0; 2],
        dampers: [true; 2],
        valve: false,
        stages: [false; 3],
    };

    #[test]
    fn the_property_reads_back_and_refuses_nonsense() {
        let s = spec();
        assert_eq!(AirSpec::parse(&s.to_toml()), Ok(s.clone()));
        let cold = AirSpec {
            water_c: 15.0,
            ..s.clone()
        };
        assert!(
            AirSpec::parse(&cold.to_toml())
                .unwrap_err()
                .contains("warmer")
        );
        let none = AirSpec { flow_m3h: 0.0, ..s };
        assert!(AirSpec::parse(&none.to_toml()).is_err());
        for w in Watch::ALL {
            assert_eq!(Watch::parse(w.key()), Some(w));
        }
        for d in Drive::ALL {
            assert_eq!(Drive::parse(d.key()), Some(d));
        }
    }

    #[test]
    fn a_dirty_filter_gives_the_design_flow_and_a_clean_one_more() {
        let mut u = AirUnit::new(spec());
        u.filter_dirt = 1.0;
        u.step(200.0, &RUN);
        near(u.flow[0], 1.0, 1e-3);
        near(u.fan_pa(0), 650.0, 1.0);
        near(u.filter_pa(0), 200.0, 1.0);
        assert!(u.holds(Watch::SupplyFilter) && u.holds(Watch::ExtractFilter));
        // Clean: loss 520 of 650 Pa, so q = sqrt(1.25 / (0.25 + 0.8)) = 1.091.
        u.filter_dirt = 0.0;
        u.step(1.0, &RUN);
        near(u.flow[0], 1.0911, 1e-3);
        assert!(!u.holds(Watch::SupplyFilter));
        // Fan laws: at half speed half the flow and a quarter of the pressure.
        let (q, p) = (u.flow[0], u.fan_pa(0));
        let half = Driven {
            fans: [0.5; 2],
            ..RUN
        };
        u.step(100.0, &half);
        near(u.flow[0], q / 2.0, 1e-3);
        near(u.fan_pa(0), p / 4.0, 0.5);
    }

    #[test]
    fn the_dampers_travel_and_the_spring_is_faster() {
        let mut u = AirUnit::new(spec());
        u.step(30.0, &RUN);
        near(u.dampers[0], 0.5, 1e-6);
        assert!(!u.holds(Watch::OutdoorDamperOpen));
        u.step(28.0, &RUN);
        assert!(u.holds(Watch::OutdoorDamperOpen) && u.holds(Watch::ExhaustDamperOpen));
        u.step(20.0, &Driven::default());
        assert_eq!(u.dampers, [0.0; 2]);
        assert_eq!(u.flow, [0.0; 2]);
    }

    #[test]
    fn the_open_coil_gives_its_heat_with_the_reserve_at_the_design_point() {
        let mut u = AirUnit::new(spec());
        u.filter_dirt = 1.0;
        let open = Driven { valve: true, ..RUN };
        u.step(900.0, &open);
        // Recovery: -10 + 0.7 x 31 = 11.7 C.
        near(u.inlet_c, 11.7, 1e-6);
        near(u.heat_kw, 1.2 * 8.4, 0.02);
        // Heat and temperature agree: 10.08 kW / (0.8333 m3/s x 1.204 x 1.006) = 9.99 K.
        near(u.supply_c, 11.7 + 9.99, 0.02);
        assert!(u.holds(Watch::SupplyWarm));
    }

    /// Without hot water the air after the coil is as cold as the inlet: with the extract fan off
    /// that is the outdoor air, and the frost thermostat lets go.
    #[test]
    fn no_hot_water_and_no_recovery_is_frost() {
        let mut u = AirUnit::new(spec());
        u.hot_water = false;
        u.step(600.0, &RUN);
        assert!(u.holds(Watch::NoFrost), "the recovery alone keeps 11.7 C");
        let no_extract = Driven {
            fans: [1.0, 0.0],
            valve: true,
            ..RUN
        };
        u.step(600.0, &no_extract);
        near(u.inlet_c, -10.0, 1e-6);
        assert!(!u.holds(Watch::NoFrost));
    }

    #[test]
    fn an_electric_heater_warms_by_its_power() {
        let mut u = AirUnit::new(electric());
        u.filter_dirt = 1.0;
        let on = Driven {
            stages: [true, true, false],
            ..RUN
        };
        u.step(900.0, &on);
        near(u.heat_kw, 9.0, 0.01);
        assert!(!u.holds(Watch::Overheat));
        near(u.supply_c, 11.7 + u.heat_kw / 1.0093, 0.05);
    }

    #[test]
    fn a_heater_without_air_trips_its_limiter_until_the_reset() {
        let mut u = AirUnit::new(electric());
        let no_air = Driven {
            stages: [true, true, false],
            ..Driven::default()
        };
        u.step(120.0, &no_air);
        assert!(u.element_c > 90.0 && u.holds(Watch::Overheat));
        u.reset_overheat();
        assert!(u.holds(Watch::Overheat), "still hot");
        u.step(300.0, &RUN);
        assert!(u.holds(Watch::Overheat), "stays out until the reset");
        u.reset_overheat();
        assert!(!u.holds(Watch::Overheat));
    }

    #[test]
    fn the_steps_do_not_change_the_result() {
        let open = Driven { valve: true, ..RUN };
        let (mut a, mut b) = (AirUnit::new(spec()), AirUnit::new(spec()));
        a.step(240.0, &open);
        for _ in 0..2400 {
            b.step(0.1, &open);
        }
        near(a.supply_c, b.supply_c, 0.1);
        near(a.heat_kwh, b.heat_kwh, 0.01);
    }
}
