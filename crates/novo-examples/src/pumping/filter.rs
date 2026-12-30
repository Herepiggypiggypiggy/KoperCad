//! A pressure sand filter in time: the bed collects dirt and its pressure drop rises, a backwash
//! lifts the bed and carries the dirt out, a tank feeds the dosing pumps and a UV lamp warms up. So
//! the switches of the drawn plant follow the water.
//!
//! The clean bed is Kozeny and Carman's equation for laminar flow. The flow that lifts the bed is Wen
//! and Yu's correlation for the grains and the water's temperature. Estimates: the bed holds its
//! dirt evenly and the pressure drop rises in proportion to it, a lifted bed gives its dirt off
//! exponentially, one that is not lifted much slower. Not modelled: what passes the filter, water
//! chemistry, the UV dose, sand lost in the backwash, the pipes.

use serde::{Deserialize, Serialize};

use super::water;

/// The project property that holds a [`FilterSpec`] as TOML.
pub const FILTER_KEY: &str = "process.filter";
/// The device property that says what a switch of the plant watches ([`Watch::key`]).
pub const WATCH_KEY: &str = "process.filter_watch";
/// The device property that says what a valve, motor or lamp does ([`Drive::key`]).
pub const DRIVE_KEY: &str = "process.filter_drive";

/// Longest step of the integration, s.
pub const MAX_STEP_S: f64 = 1.0;

// Planning values, the same for every filter.
const GRAVITY: f64 = 9.81;
/// Void share of a sand bed at rest.
const POROSITY: f64 = 0.42;
/// Density of quartz sand, kg/m3.
const SAND_KG_M3: f64 = 2650.0;
/// A valve runs this long, s.
const VALVE_S: f64 = 5.0;
/// A lifted bed is down to 37 % of its dirt after this time, s.
const LIFTED_S: f64 = 40.0;
/// The same for a bed that the water does not lift, s.
const RESTING_S: f64 = 1200.0;
/// The UV lamp reports ready after this time, s.
const LAMP_S: f64 = 45.0;
/// The tank float lets go below this share of the tank and closes above the next.
const TANK_LOW: f64 = 0.1;
const TANK_OK: f64 = 0.15;
/// The pressure drop switch opens below this share of its set point.
const SWITCH_BACK: f64 = 0.9;

/// What a switch of the plant watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Watch {
    RawPressure,
    FilterDirty,
    UvReady,
    TankLevel,
}

impl Watch {
    pub const ALL: [Watch; 4] = [
        Watch::RawPressure,
        Watch::FilterDirty,
        Watch::UvReady,
        Watch::TankLevel,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Watch::RawPressure => "raw_pressure",
            Watch::FilterDirty => "filter_dirty",
            Watch::UvReady => "uv_ready",
            Watch::TankLevel => "tank_level",
        }
    }

    pub fn parse(key: &str) -> Option<Watch> {
        Watch::ALL.into_iter().find(|w| w.key() == key)
    }
}

/// What the drawing's valves, motors and lamp do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Drive {
    RawValve,
    WashValve,
    RinseValve,
    WashPump,
    Dosing1,
    Dosing2,
    UvLamp,
}

impl Drive {
    pub const ALL: [Drive; 7] = [
        Drive::RawValve,
        Drive::WashValve,
        Drive::RinseValve,
        Drive::WashPump,
        Drive::Dosing1,
        Drive::Dosing2,
        Drive::UvLamp,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Drive::RawValve => "raw_valve",
            Drive::WashValve => "wash_valve",
            Drive::RinseValve => "rinse_valve",
            Drive::WashPump => "wash_pump",
            Drive::Dosing1 => "dosing_1",
            Drive::Dosing2 => "dosing_2",
            Drive::UvLamp => "uv_lamp",
        }
    }

    pub fn parse(key: &str) -> Option<Drive> {
        Drive::ALL.into_iter().find(|d| d.key() == key)
    }
}

/// The plant as the project keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilterSpec {
    pub flow_m3h: f64,
    pub area_m2: f64,
    pub bed_m: f64,
    pub grain_mm: f64,
    /// Pressure drop at which the switch asks for a backwash, kPa.
    pub dirty_kpa: f64,
    /// Dirt per m2 of filter that gives that pressure drop at the design flow, kg.
    pub capacity_kg_m2: f64,
    pub backwash_m3h: f64,
    /// Delivery of each dosing pump, l/h, and the strength of its solution, g/l.
    pub dosing_lph: Vec<f64>,
    pub solution_g_l: Vec<f64>,
    pub tank_l: f64,
    pub uv: bool,
}

impl FilterSpec {
    /// Reads and checks the property; the error is one plain sentence.
    pub fn parse(text: &str) -> Result<FilterSpec, String> {
        let s: FilterSpec = toml::from_str(text).map_err(|e| e.message().to_owned())?;
        let sizes = [
            s.flow_m3h,
            s.area_m2,
            s.bed_m,
            s.grain_mm,
            s.dirty_kpa,
            s.capacity_kg_m2,
            s.backwash_m3h,
            s.tank_l,
        ];
        if !sizes
            .iter()
            .chain(&s.dosing_lph)
            .chain(&s.solution_g_l)
            .all(|v| v.is_finite() && *v > 0.0)
            || s.dosing_lph.len() > 2
            || s.dosing_lph.len() != s.solution_g_l.len()
        {
            return Err("a size or flow of the filter is out of range".into());
        }
        if s.clean_kpa(s.flow_m3h, 10.0) >= SWITCH_BACK * s.dirty_kpa {
            return Err("the clean filter already has the pressure drop of a dirty one".into());
        }
        Ok(s)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("plain numbers")
    }

    /// Pressure drop of the clean bed, kPa (Kozeny and Carman, spheres).
    pub fn clean_kpa(&self, flow_m3h: f64, temp_c: f64) -> f64 {
        let speed = flow_m3h / 3600.0 / self.area_m2;
        let viscosity = water::kinematic_viscosity(temp_c) * water::density(temp_c);
        let grain = self.grain_mm / 1000.0;
        180.0 * viscosity * (1.0 - POROSITY).powi(2) / POROSITY.powi(3) / grain.powi(2)
            * speed
            * self.bed_m
            / 1000.0
    }

    /// Upward flow at which the bed lifts, m3/h ([`lifting_mh`]).
    pub fn lifting_m3h(&self, temp_c: f64) -> f64 {
        lifting_mh(self.grain_mm, temp_c) * self.area_m2
    }
}

/// Upward rate at which a bed of sand of this grain lifts, m/h (Wen and Yu).
pub fn lifting_mh(grain_mm: f64, temp_c: f64) -> f64 {
    let (nu, rho) = (water::kinematic_viscosity(temp_c), water::density(temp_c));
    let grain = grain_mm / 1000.0;
    let archimedes = GRAVITY * grain.powi(3) * (SAND_KG_M3 / rho - 1.0) / nu.powi(2);
    let reynolds = (33.7f64.powi(2) + 0.0408 * archimedes).sqrt() - 33.7;
    reynolds * nu / grain * 3600.0
}

/// What the drawing drives this moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Driven {
    /// Raw water, backwash and rinse valve have voltage.
    pub valves: [bool; 3],
    /// Share of full speed.
    pub wash_pump: f64,
    pub dosing: [f64; 2],
    pub lamp: bool,
}

/// The plant in time.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub spec: FilterSpec,
    // What the person sets.
    pub raw_water: bool,
    /// Dirt in the raw water, mg/l.
    pub raw_mg_l: f64,
    pub temp_c: f64,
    /// Share of the backwash flow that arrives (a throttled valve, a worn pump).
    pub wash_share: f64,
    pub lamp_ok: bool,
    /// Solution in the dosing tank, l.
    pub tank_l: f64,
    /// Dirt in the bed, kg.
    pub dirt_kg: f64,
    // State.
    pub time_s: f64,
    /// Raw water, backwash and rinse valve, 0 closed to 1 open.
    pub valves: [f64; 3],
    pub flow_m3h: f64,
    pub wash_m3h: f64,
    /// Of `flow_m3h`, whether it goes to the drain.
    pub rinsing: bool,
    pub drop_kpa: f64,
    pub dosing_lph: [f64; 2],
    pub lamp_s: f64,
    pub treated_m3: f64,
    pub drain_m3: f64,
    pub backwashes: usize,
    /// Time the wash pump ran against a closed valve, s.
    pub blocked_s: f64,
    held: [bool; Watch::ALL.len()],
}

impl Filter {
    /// A plant at rest with a half used bed and half a tank.
    pub fn new(spec: FilterSpec) -> Filter {
        let mut f = Filter {
            raw_water: true,
            raw_mg_l: 30.0,
            temp_c: 10.0,
            wash_share: 1.0,
            lamp_ok: true,
            tank_l: 0.5 * spec.tank_l,
            dirt_kg: 0.5 * spec.capacity_kg_m2 * spec.area_m2,
            time_s: 0.0,
            valves: [0.0; 3],
            flow_m3h: 0.0,
            wash_m3h: 0.0,
            rinsing: false,
            drop_kpa: 0.0,
            dosing_lph: [0.0; 2],
            lamp_s: 0.0,
            treated_m3: 0.0,
            drain_m3: 0.0,
            backwashes: 0,
            blocked_s: 0.0,
            held: [false; Watch::ALL.len()],
            spec,
        };
        f.settle_switches();
        f
    }

    /// The plant at rest again, with what the person set kept.
    pub fn at_rest(&self) -> Filter {
        let mut f = Filter {
            raw_water: self.raw_water,
            raw_mg_l: self.raw_mg_l,
            temp_c: self.temp_c,
            wash_share: self.wash_share,
            lamp_ok: self.lamp_ok,
            ..Filter::new(self.spec.clone())
        };
        f.settle_switches();
        f
    }

    /// Whether what this switch watches is the case now.
    pub fn holds(&self, watch: Watch) -> bool {
        self.held[watch as usize]
    }

    /// The dirt in the bed over what gives the switch's pressure drop at the design flow.
    pub fn load(&self) -> f64 {
        self.dirt_kg / (self.spec.capacity_kg_m2 * self.spec.area_m2)
    }

    /// Sets the dirt in the bed as a share of what it can take.
    pub fn set_load(&mut self, share: f64) {
        self.dirt_kg = share.max(0.0) * self.spec.capacity_kg_m2 * self.spec.area_m2;
    }

    /// Pressure drop of the bed at a flow, kPa.
    pub fn drop_at(&self, flow_m3h: f64) -> f64 {
        let s = &self.spec;
        let rise = s.dirty_kpa - s.clean_kpa(s.flow_m3h, 10.0);
        s.clean_kpa(flow_m3h, self.temp_c) + rise * self.load() * flow_m3h / s.flow_m3h
    }

    /// Whether the backwash lifts the bed now.
    pub fn is_lifted(&self) -> bool {
        self.wash_m3h >= self.spec.lifting_m3h(self.temp_c)
    }

    /// Active substance a dosing pump adds now, mg per litre of water.
    pub fn dose_mg_l(&self, i: usize) -> f64 {
        match self.spec.solution_g_l.get(i) {
            Some(g_l) if self.flow_m3h > 0.0 => self.dosing_lph[i] * g_l / self.flow_m3h,
            _ => 0.0,
        }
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
        for (at, open) in self.valves.iter_mut().zip(driven.valves) {
            let by = if open { dt / VALVE_S } else { -dt / VALVE_S };
            *at = (*at + by).clamp(0.0, 1.0);
        }
        let [raw, wash, rinse] = self.valves;
        let was_washing = self.wash_m3h > 0.0;
        self.wash_m3h = self.spec.backwash_m3h
            * driven.wash_pump.clamp(0.0, 1.2)
            * self.wash_share.clamp(0.0, 1.5)
            * wash;
        if self.wash_m3h > 0.0 && !was_washing {
            self.backwashes += 1;
        }
        if driven.wash_pump > 0.0 && wash <= 0.0 {
            self.blocked_s += dt;
        }
        // The water goes one way through the bed at a time.
        let down = if self.raw_water && self.wash_m3h <= 0.0 {
            raw.max(rinse)
        } else {
            0.0
        };
        self.flow_m3h = self.spec.flow_m3h * down;
        self.rinsing = self.flow_m3h > 0.0 && rinse > raw;

        let hours = dt / 3600.0;
        // mg/l is g/m3; the bed is taken to hold all of it.
        self.dirt_kg += self.flow_m3h * hours * self.raw_mg_l.max(0.0) / 1000.0;
        if self.wash_m3h > 0.0 {
            let after = if self.is_lifted() {
                LIFTED_S
            } else {
                RESTING_S
            };
            self.dirt_kg *= (-dt / after).exp();
            self.drain_m3 += self.wash_m3h * hours;
        }
        if self.rinsing {
            self.drain_m3 += self.flow_m3h * hours;
        } else {
            self.treated_m3 += self.flow_m3h * hours;
        }
        self.drop_kpa = self.drop_at(self.flow_m3h);

        let wanted: Vec<f64> = (0..2)
            .map(|i| {
                self.spec
                    .dosing_lph
                    .get(i)
                    .map_or(0.0, |q| q * driven.dosing[i])
            })
            .collect();
        let takes = wanted.iter().sum::<f64>() * hours;
        let share = if takes > self.tank_l {
            self.tank_l / takes
        } else {
            1.0
        };
        self.dosing_lph = [wanted[0] * share, wanted[1] * share];
        self.tank_l = (self.tank_l - takes * share).max(0.0);

        self.lamp_s = if driven.lamp && self.lamp_ok {
            self.lamp_s + dt
        } else {
            0.0
        };
        self.time_s += dt;
    }

    fn settle_switches(&mut self) {
        for w in Watch::ALL {
            let was = self.held[w as usize];
            self.held[w as usize] = match w {
                Watch::RawPressure => self.raw_water,
                Watch::FilterDirty => {
                    let set = self.spec.dirty_kpa;
                    self.drop_kpa >= if was { SWITCH_BACK * set } else { set }
                }
                Watch::UvReady => self.lamp_s >= LAMP_S,
                Watch::TankLevel => {
                    self.tank_l >= self.spec.tank_l * if was { TANK_LOW } else { TANK_OK }
                }
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> FilterSpec {
        FilterSpec {
            flow_m3h: 20.0,
            area_m2: 2.0,
            bed_m: 1.0,
            grain_mm: 0.8,
            dirty_kpa: 50.0,
            capacity_kg_m2: 1.5,
            backwash_m3h: 80.0,
            dosing_lph: vec![4.0, 4.0],
            solution_g_l: vec![10.0, 10.0],
            tank_l: 100.0,
            uv: true,
        }
    }

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() < tol, "{a} is not {b}");
    }

    const SERVICE: Driven = Driven {
        valves: [true, false, false],
        wash_pump: 0.0,
        dosing: [1.0; 2],
        lamp: true,
    };
    const WASH: Driven = Driven {
        valves: [false, true, false],
        wash_pump: 1.0,
        dosing: [0.0; 2],
        lamp: true,
    };

    #[test]
    fn the_property_reads_back_and_refuses_nonsense() {
        let s = spec();
        assert_eq!(FilterSpec::parse(&s.to_toml()), Ok(s.clone()));
        let none = FilterSpec {
            area_m2: 0.0,
            ..s.clone()
        };
        assert!(FilterSpec::parse(&none.to_toml()).is_err());
        let blocked = FilterSpec {
            dirty_kpa: 4.0,
            ..s
        };
        let why = FilterSpec::parse(&blocked.to_toml()).unwrap_err();
        assert!(why.contains("clean filter"), "{why}");
        assert!(Watch::ALL.iter().all(|w| Watch::parse(w.key()) == Some(*w)));
        assert!(Drive::ALL.iter().all(|d| Drive::parse(d.key()) == Some(*d)));
    }

    /// By hand at 20 C: 180 x 1.002e-3 Pa s x 0.58^2 / 0.42^3 / (0.8e-3 m)^2 x 10 m/h x 1 m.
    #[test]
    fn the_clean_bed_follows_kozeny_and_carman() {
        let by_hand = 180.0 * 1.002e-3 * 0.3364 / 0.074_088 / 6.4e-7 * (10.0 / 3600.0) / 1000.0;
        near(by_hand, 3.555, 0.001);
        near(spec().clean_kpa(20.0, 20.0), by_hand, 0.07);
        // Cold water is thicker: about 30 % more at 10 C.
        let ratio = spec().clean_kpa(20.0, 10.0) / spec().clean_kpa(20.0, 20.0);
        near(ratio, 1.30, 0.03);
    }

    /// 0.8 mm sand at 20 C: Ar = 9.81 x 5.12e-10 x 1.655 / (1.004e-6)^2 = 8246, Re = 4.65,
    /// 5.8 mm/s, 21 m/h.
    #[test]
    fn the_bed_lifts_at_the_flow_of_wen_and_yu() {
        near(spec().lifting_m3h(20.0) / 2.0, 21.0, 0.5);
        assert!(
            spec().lifting_m3h(5.0) < spec().lifting_m3h(25.0),
            "cold water lifts the sand sooner"
        );
    }

    #[test]
    fn dirt_raises_the_pressure_drop_to_the_switch_when_the_bed_is_full() {
        let mut f = Filter::new(spec());
        f.set_load(0.0);
        // 100 mg/l at 20 m3/h is 2 kg/h: the 3 kg the bed takes come in 1.5 hours.
        f.raw_mg_l = 100.0;
        f.step(5340.0, &SERVICE);
        assert!(!f.holds(Watch::FilterDirty), "{}", f.drop_kpa);
        f.step(80.0, &SERVICE);
        assert!(f.holds(Watch::FilterDirty), "{}", f.drop_kpa);
        near(f.dirt_kg, 3.01, 0.02);
        near(f.treated_m3, 20.0 * 5420.0 / 3600.0, 0.03);
        // Without flow there is no pressure drop, so the switch lets go in the settling time.
        f.step(6.0, &Driven::default());
        assert!(!f.holds(Watch::FilterDirty));
    }

    #[test]
    fn a_backwash_cleans_the_bed_only_when_it_lifts_it() {
        let mut f = Filter::new(spec());
        f.set_load(1.0);
        f.step(180.0, &WASH);
        assert!(f.is_lifted());
        // Three minutes of 40 s time constant: about e^-4.4.
        assert!(f.load() < 0.02, "{}", f.load());
        near(f.drain_m3, 80.0 * 180.0 / 3600.0, 0.1);
        assert_eq!((f.backwashes, f.flow_m3h), (1, 0.0));
        let mut weak = Filter::new(spec());
        weak.set_load(1.0);
        weak.wash_share = 0.4;
        weak.step(180.0, &WASH);
        assert!(!weak.is_lifted());
        assert!(weak.load() > 0.8, "{}", weak.load());
    }

    #[test]
    fn the_dosing_empties_the_tank_and_gives_its_dose() {
        let mut f = Filter::new(spec());
        f.step(3600.0, &SERVICE);
        near(f.dose_mg_l(0), 2.0, 1e-9);
        near(f.tank_l, 50.0 - 8.0, 1e-6);
        assert!(f.holds(Watch::TankLevel));
        f.tank_l = 9.0;
        f.step(1.0, &SERVICE);
        assert!(!f.holds(Watch::TankLevel));
        f.step(10.0 * 3600.0, &SERVICE);
        assert_eq!((f.tank_l, f.dosing_lph), (0.0, [0.0; 2]));
    }

    #[test]
    fn the_lamp_warms_up_and_a_failed_one_never_reports() {
        let mut f = Filter::new(spec());
        f.step(40.0, &SERVICE);
        assert!(!f.holds(Watch::UvReady));
        f.step(6.0, &SERVICE);
        assert!(f.holds(Watch::UvReady));
        f.lamp_ok = false;
        f.step(1.0, &SERVICE);
        assert!(!f.holds(Watch::UvReady));
    }
}
