//! The first sizing of an overhead crane from a few answers (crane kit configurator, K11).
//!
//! It chains the other sizing engines: rope pull and rope selection, hoist power and holding
//! brake, the travel drive of trolley and bridge, rail wheel loads and the duty group. Every
//! line says whether it is an exact calculation or a model, and whether the table or coefficient
//! behind it is checked against the standard (`TableStatus`). Nothing here is a design approval.
//!
//! Assumptions are plain numbers in [`Assumptions`], so a caller can show and replace them. The
//! motor sizes are the next standard rating above the mechanical power (IEC series); the real
//! duty (S3 40 percent, starts per hour, thermal check) is the motor check of K12.

use super::TableStatus;
use super::brake_stop::UNVERIFIED_HOLDING_FACTOR;
use super::class_tables::{ClassTables, SpectrumStep};
use super::rope_wheel::{
    BridgeLoads, DynamicFactor, RopeRules, block_efficiency, rope_pull_n, select_rope,
    wheel_load_range,
};
use super::travel::{TravelCase, TravelMachine, size_travel};
use crate::error::{self, InputError};
use crate::{Fidelity, GRAVITY};

/// What the person answers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CraneInputs {
    /// Rated load in kg.
    pub capacity_kg: f64,
    pub hoist_height_m: f64,
    pub hoist_speed_m_min: f64,
    /// Rope parts under the hook block (2, 4, 6, 8).
    pub falls: u32,
    /// Rail centre to rail centre in m.
    pub span_m: f64,
    /// Length of the runway in m.
    pub runway_m: f64,
    pub trolley_speed_m_min: f64,
    pub bridge_speed_m_min: f64,
    /// Typical share of the rated load, as the load spectrum: 1 light, 2 moderate, 3 heavy,
    /// 4 very heavy.
    pub spectrum: u8,
    pub lifts_per_hour: f64,
    pub hours_per_day: f64,
    pub days_per_year: f64,
    pub years: f64,
}

impl Default for CraneInputs {
    fn default() -> Self {
        Self {
            capacity_kg: 5_000.0,
            hoist_height_m: 8.0,
            hoist_speed_m_min: 8.0,
            falls: 4,
            span_m: 12.0,
            runway_m: 30.0,
            trolley_speed_m_min: 20.0,
            bridge_speed_m_min: 40.0,
            spectrum: 2,
            lifts_per_hour: 20.0,
            hours_per_day: 8.0,
            days_per_year: 250.0,
            years: 20.0,
        }
    }
}

/// The numbers the sizing assumes. Typical values, each one to replace for a real design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Assumptions {
    pub hook_block_fraction: f64,
    pub sheave_efficiency: f64,
    pub lead_sheaves: u32,
    pub gearbox_efficiency: f64,
    pub rope_grade_mpa: f64,
    /// Synchronous speed of the motors in rpm (4 poles at 50 Hz).
    pub motor_rpm: f64,
    pub trolley_mass_fraction: f64,
    pub bridge_mass_per_span_m_kg: f64,
    pub approach_m: f64,
    pub wheels_per_rail: u32,
    pub trolley_accel_s: f64,
    pub bridge_accel_s: f64,
}

impl Default for Assumptions {
    fn default() -> Self {
        Self {
            hook_block_fraction: 0.03,
            sheave_efficiency: 0.98,
            lead_sheaves: 1,
            gearbox_efficiency: 0.9,
            rope_grade_mpa: 1_770.0,
            motor_rpm: 1_450.0,
            trolley_mass_fraction: 0.15,
            bridge_mass_per_span_m_kg: 330.0,
            approach_m: 1.0,
            wheels_per_rail: 2,
            trolley_accel_s: 4.0,
            bridge_accel_s: 6.0,
        }
    }
}

/// One shown line of the result.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Stable key, for example `hoist.motor_kw`.
    pub key: &'static str,
    pub label: &'static str,
    pub value: f64,
    pub unit: &'static str,
    pub fidelity: Fidelity,
    /// `Some(Unverified)` while a table or coefficient behind the line is unchecked.
    pub status: Option<TableStatus>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CraneSizing {
    pub lines: Vec<Line>,
    /// Crane group A1..A8 (structure) and mechanism group M1..M8 from the answers.
    pub crane_group: u8,
    pub mechanism_group: u8,
    pub class_status: TableStatus,
}

impl CraneSizing {
    pub fn line(&self, key: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.key == key)
    }

    pub fn value(&self, key: &str) -> Option<f64> {
        self.line(key).map(|l| l.value)
    }

    /// The text the project keeps: one line per result, with the tags.
    pub fn report(&self) -> String {
        let mut out = String::from(
            "Crane sizing (estimate, a calculation aid; not a design approval or a certification)\n",
        );
        for l in &self.lines {
            let tag = match (l.fidelity, l.status) {
                (_, Some(TableStatus::Unverified)) => "estimate, table unverified",
                (Fidelity::Exact, _) => "exact for the stated model",
                (Fidelity::Model, _) => "estimate",
            };
            let unit = if l.unit.is_empty() {
                String::new()
            } else {
                format!(" {}", l.unit)
            };
            out.push_str(&format!(
                "{}: {}{unit} ({tag})\n",
                l.label,
                trimmed(l.value)
            ));
        }
        out.push_str(&format!(
            "Groups: A{} structure, M{} mechanism (class tables {})\n",
            self.crane_group,
            self.mechanism_group,
            match self.class_status {
                TableStatus::Unverified => "unverified: compare with EN 13001, EN 15011, ISO 4301",
                TableStatus::Verified => "checked",
            }
        ));
        out
    }
}

fn trimmed(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.0}")
    } else if v.abs() >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// Standard motor ratings in kW (IEC series, 4 poles) used to round the power up.
pub const MOTOR_KW: [f64; 22] = [
    0.18, 0.25, 0.37, 0.55, 0.75, 1.1, 1.5, 2.2, 3.0, 4.0, 5.5, 7.5, 11.0, 15.0, 18.5, 22.0, 30.0,
    37.0, 45.0, 55.0, 75.0, 90.0,
];

/// Whether the largest standard rating is at least `kw`.
pub fn standard_motor_covers(kw: f64) -> bool {
    MOTOR_KW[MOTOR_KW.len() - 1] >= kw
}

/// The smallest standard rating that is at least `kw` (the largest when none is; ask
/// `standard_motor_covers` first, a result below `kw` does not carry the load).
pub fn standard_motor_kw(kw: f64) -> f64 {
    MOTOR_KW
        .iter()
        .copied()
        .find(|&r| r >= kw)
        .unwrap_or(MOTOR_KW[MOTOR_KW.len() - 1])
}

pub(super) fn spectrum_steps(spectrum: u8) -> Vec<SpectrumStep> {
    // Rated-load share per class; km = x^3 of the typical fraction, enough to fall in Q1..Q4.
    let fraction = match spectrum {
        1 => 0.35,
        2 => 0.55,
        3 => 0.75,
        _ => 0.95,
    };
    vec![SpectrumStep {
        weight: 1.0,
        load_fraction: fraction,
    }]
}

impl CraneInputs {
    /// Every answer as `(key, value)`; the project keeps them as `crane.config.<key>` so a later
    /// check (the duty class and motor check, K12) can read them back.
    pub fn to_pairs(&self) -> [(&'static str, f64); 13] {
        [
            ("capacity_kg", self.capacity_kg),
            ("hoist_height_m", self.hoist_height_m),
            ("hoist_speed_m_min", self.hoist_speed_m_min),
            ("falls", f64::from(self.falls)),
            ("span_m", self.span_m),
            ("runway_m", self.runway_m),
            ("trolley_speed_m_min", self.trolley_speed_m_min),
            ("bridge_speed_m_min", self.bridge_speed_m_min),
            ("spectrum", f64::from(self.spectrum)),
            ("lifts_per_hour", self.lifts_per_hour),
            ("hours_per_day", self.hours_per_day),
            ("days_per_year", self.days_per_year),
            ("years", self.years),
        ]
    }

    /// The answers back from their keys; `None` when any is missing.
    pub fn from_pairs(get: impl Fn(&str) -> Option<f64>) -> Option<Self> {
        Some(Self {
            capacity_kg: get("capacity_kg")?,
            hoist_height_m: get("hoist_height_m")?,
            hoist_speed_m_min: get("hoist_speed_m_min")?,
            falls: get("falls")? as u32,
            span_m: get("span_m")?,
            runway_m: get("runway_m")?,
            trolley_speed_m_min: get("trolley_speed_m_min")?,
            bridge_speed_m_min: get("bridge_speed_m_min")?,
            spectrum: get("spectrum")? as u8,
            lifts_per_hour: get("lifts_per_hour")?,
            hours_per_day: get("hours_per_day")?,
            days_per_year: get("days_per_year")?,
            years: get("years")?,
        })
    }

    fn validate(&self) -> Result<(), InputError> {
        error::positive("capacity_kg", self.capacity_kg)?;
        error::positive("hoist_height_m", self.hoist_height_m)?;
        error::positive("hoist_speed_m_min", self.hoist_speed_m_min)?;
        error::positive("span_m", self.span_m)?;
        error::positive("runway_m", self.runway_m)?;
        error::positive("trolley_speed_m_min", self.trolley_speed_m_min)?;
        error::positive("bridge_speed_m_min", self.bridge_speed_m_min)?;
        if !(1..=4).contains(&self.spectrum) {
            return Err(InputError::Inconsistent {
                what: "spectrum is 1 to 4",
            });
        }
        if self.falls == 0 || !self.falls.is_multiple_of(2) || self.falls > 16 {
            return Err(InputError::Inconsistent {
                what: "falls is an even number up to 16",
            });
        }
        Ok(())
    }
}

/// Sizes the crane with the given assumptions and class tables.
pub fn size_crane(
    i: &CraneInputs,
    a: &Assumptions,
    tables: &ClassTables,
) -> Result<CraneSizing, InputError> {
    i.validate()?;
    let mut lines: Vec<Line> = Vec::new();
    let mut add = |key, label, value, unit, fidelity, status| {
        lines.push(Line {
            key,
            label,
            value,
            unit,
            fidelity,
            status,
        });
    };
    let unverified = Some(TableStatus::Unverified);
    let g = GRAVITY;

    // Hoist: rope, drum, power, brake.
    let hook_kg = i.capacity_kg * (1.0 + a.hook_block_fraction);
    let v = i.hoist_speed_m_min / 60.0;
    let eta_block = block_efficiency(i.falls, a.sheave_efficiency)?
        * a.sheave_efficiency.powi(a.lead_sheaves as i32);
    let pull = rope_pull_n(hook_kg, i.falls, a.sheave_efficiency, a.lead_sheaves)?;
    let rules = RopeRules::unverified_default();
    let rope = select_rope(pull, a.rope_grade_mpa, &rules)?;
    let rope_d = rope.min_rope_diameter_mm.ceil();
    let drum_d_m = (rope.min_drum_diameter_mm / 1000.0 / 0.04).ceil() * 0.04;
    add(
        "hoist.rope_pull_kn",
        "Rope pull",
        pull / 1000.0,
        "kN",
        Fidelity::Exact,
        None,
    );
    add(
        "hoist.rope_mm",
        "Rope diameter at least",
        rope_d,
        "mm",
        Fidelity::Model,
        unverified,
    );
    add(
        "hoist.drum_mm",
        "Drum diameter at least",
        drum_d_m * 1000.0,
        "mm",
        Fidelity::Model,
        unverified,
    );
    let hoist_kw = hook_kg * g * v / (eta_block * a.gearbox_efficiency) / 1000.0;
    let hoist_motor = standard_motor_kw(hoist_kw);
    add(
        "hoist.power_kw",
        "Hoist mechanical power",
        hoist_kw,
        "kW",
        Fidelity::Exact,
        None,
    );
    add(
        "hoist.motor_kw",
        if standard_motor_covers(hoist_kw) {
            "Hoist motor, next standard size"
        } else {
            "Hoist motor: no standard size covers it, largest listed"
        },
        hoist_motor,
        "kW",
        Fidelity::Model,
        None,
    );
    // Gear ratio from the rope speed on the drum: motor shaft speed over drum speed.
    let rope_speed = v * f64::from(i.falls);
    let drum_rpm = rope_speed / (std::f64::consts::PI * drum_d_m) * 60.0;
    let ratio = a.motor_rpm / drum_rpm;
    // Backdriven load: the gearbox loses part of the torque, so the brake holds `F r eta / i`.
    let static_torque = pull * drum_d_m / 2.0 * a.gearbox_efficiency / ratio;
    add(
        "hoist.gear_ratio",
        "Hoist gearbox ratio",
        ratio,
        "",
        Fidelity::Model,
        None,
    );
    add(
        "hoist.brake_nm",
        "Holding brake torque at the motor shaft at least",
        static_torque * UNVERIFIED_HOLDING_FACTOR,
        "N m",
        Fidelity::Model,
        unverified,
    );

    // Masses.
    let trolley_kg = i.capacity_kg * a.trolley_mass_fraction;
    let bridge_kg = a.bridge_mass_per_span_m_kg * i.span_m;
    let dynamic = DynamicFactor::unverified_default();
    let phi2 = dynamic.factor(v)?;

    // Wheel loads.
    let loads = BridgeLoads {
        span_m: i.span_m,
        bridge_mass_kg: bridge_kg,
        trolley_mass_kg: trolley_kg,
        approach_m: a.approach_m.min(i.span_m / 2.0),
        wheels_per_rail: a.wheels_per_rail,
    };
    let wl = wheel_load_range(&loads, hook_kg, phi2)?;
    add(
        "bridge.wheel_max_kn",
        "Largest wheel load",
        wl.max_wheel_n / 1000.0,
        "kN",
        Fidelity::Exact,
        unverified,
    );
    add(
        "bridge.wheel_min_kn",
        "Smallest wheel load",
        wl.min_wheel_n / 1000.0,
        "kN",
        Fidelity::Exact,
        None,
    );

    // Travel drives.
    let travel = |mass: f64, wheel_d: f64, speed_min: f64, accel: f64, motors: f64| {
        let wheel_rpm = speed_min / (std::f64::consts::PI * wheel_d);
        let m = TravelMachine {
            mass_kg: mass,
            wheel_diameter_m: wheel_d,
            axle_diameter_m: wheel_d * 0.25,
            rolling_arm_m: 0.0005,
            bearing_mu: 0.001,
            flange_factor: 2.0,
            driven_fraction: 0.5,
            rotating_inertia_at_wheel_kg_m2: 0.0,
            gear_ratio: a.motor_rpm / wheel_rpm,
            efficiency: 0.85,
        };
        let c = TravelCase {
            speed_m_s: speed_min / 60.0,
            accel_time_s: accel,
            slope: 0.0,
            wind_n: 0.0,
        };
        size_travel(&m, &c).map(|s| (s, motors))
    };
    let (trolley, _) = travel(
        trolley_kg + hook_kg,
        0.25,
        i.trolley_speed_m_min,
        a.trolley_accel_s,
        1.0,
    )?;
    let trolley_kw = trolley.peak_power_w / 1000.0;
    add(
        "trolley.motor_kw",
        if standard_motor_covers(trolley_kw) {
            "Trolley motor, next standard size"
        } else {
            "Trolley motor: no standard size covers it, largest listed"
        },
        standard_motor_kw(trolley_kw),
        "kW",
        Fidelity::Model,
        None,
    );
    let (bridge, motors) = travel(
        bridge_kg + trolley_kg + hook_kg,
        0.4,
        i.bridge_speed_m_min,
        a.bridge_accel_s,
        2.0,
    )?;
    let bridge_kw = bridge.peak_power_w / 1000.0 / motors;
    add(
        "bridge.motor_kw",
        if standard_motor_covers(bridge_kw) {
            "Bridge motor (one of two), next standard size"
        } else {
            "Bridge motor (one of two): no standard size covers it, largest listed"
        },
        standard_motor_kw(bridge_kw),
        "kW",
        Fidelity::Model,
        None,
    );
    add(
        "bridge.accel_m_s2",
        "Bridge acceleration",
        bridge.acceleration_m_s2,
        "m/s2",
        Fidelity::Exact,
        None,
    );

    // Duty group.
    let cycles = i.lifts_per_hour * i.hours_per_day * i.days_per_year * i.years;
    let hours = cycles * (i.hoist_height_m * 2.0 / v.max(0.001)) / 3600.0;
    let steps = spectrum_steps(i.spectrum);
    let crane = tables.crane_group(&steps, cycles)?;
    let mech = tables.mechanism_group(&steps, hours)?;
    add(
        "duty.cycles",
        "Lifting cycles over the service life",
        cycles,
        "",
        Fidelity::Exact,
        None,
    );
    add(
        "duty.hours",
        "Hoist running hours over the service life",
        hours,
        "h",
        Fidelity::Model,
        None,
    );
    Ok(CraneSizing {
        lines,
        crane_group: crane.group,
        mechanism_group: mech.group,
        class_status: crane.status,
    })
}

/// Sizes with the built-in assumptions and the (unverified) built-in class tables.
pub fn size_crane_default(i: &CraneInputs) -> Result<CraneSizing, InputError> {
    size_crane(
        i,
        &Assumptions::default(),
        &ClassTables::unverified_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-9), "{a} vs {b}");
    }

    #[test]
    fn standard_ratings_round_up() {
        assert_eq!(standard_motor_kw(0.1), 0.18);
        assert_eq!(standard_motor_kw(6.0), 7.5);
        assert_eq!(standard_motor_kw(7.5), 7.5);
        assert_eq!(standard_motor_kw(500.0), 90.0);
    }

    #[test]
    fn the_hoist_power_is_the_hand_calculation() {
        // 5 t + 3 % block, 8 m/min, 4 falls, sheaves 0.98 with one lead sheave, gearbox 0.9:
        // eta_block = (1 - 0.98^4) / (4 * 0.02) = 0.9702..., times 0.98 for the lead sheave.
        let s = size_crane_default(&CraneInputs::default()).unwrap();
        let eta = (1.0 - 0.98_f64.powi(4)) / (4.0 * 0.02) * 0.98;
        let want = 5_150.0 * GRAVITY * (8.0 / 60.0) / (eta * 0.9) / 1000.0;
        close(s.value("hoist.power_kw").unwrap(), want, 1e-9);
        assert_eq!(s.value("hoist.motor_kw"), Some(standard_motor_kw(want)));
        // About 7.7 kW mechanical: the next size up is 11 kW.
        assert_eq!(s.value("hoist.motor_kw"), Some(11.0));
    }

    #[test]
    fn the_rope_is_picked_from_the_pull_and_tagged_unverified() {
        let s = size_crane_default(&CraneInputs::default()).unwrap();
        let pull = s.value("hoist.rope_pull_kn").unwrap() * 1000.0;
        let d = (pull * 5.0 / (0.356 * 1770.0)).sqrt().ceil();
        assert_eq!(s.value("hoist.rope_mm"), Some(d));
        assert_eq!(
            s.line("hoist.rope_mm").unwrap().status,
            Some(TableStatus::Unverified)
        );
        assert!(s.value("hoist.drum_mm").unwrap() >= d * 18.0);
    }

    #[test]
    fn a_heavier_crane_gets_a_bigger_motor_and_group() {
        let small = size_crane_default(&CraneInputs::default()).unwrap();
        let big = size_crane_default(&CraneInputs {
            capacity_kg: 20_000.0,
            spectrum: 4,
            lifts_per_hour: 60.0,
            ..CraneInputs::default()
        })
        .unwrap();
        assert!(big.value("hoist.motor_kw") > small.value("hoist.motor_kw"));
        assert!(big.crane_group >= small.crane_group);
        assert!(big.value("bridge.wheel_max_kn") > small.value("bridge.wheel_max_kn"));
    }

    #[test]
    fn the_report_says_what_is_an_estimate() {
        let r = size_crane_default(&CraneInputs::default())
            .unwrap()
            .report();
        assert!(r.contains("estimate, table unverified"));
        assert!(r.contains("exact for the stated model"));
        assert!(r.contains("not a design approval"));
        assert!(r.contains("unverified: compare with EN 13001"));
    }

    #[test]
    fn the_answers_round_trip_through_their_keys() {
        let i = CraneInputs {
            capacity_kg: 12_500.0,
            falls: 6,
            spectrum: 3,
            ..CraneInputs::default()
        };
        let pairs = i.to_pairs();
        let back = CraneInputs::from_pairs(|k| pairs.iter().find(|p| p.0 == k).map(|p| p.1));
        assert_eq!(back, Some(i));
        assert_eq!(CraneInputs::from_pairs(|_| None), None);
    }

    #[test]
    fn bad_answers_are_refused() {
        let bad = |f: fn(&mut CraneInputs)| {
            let mut i = CraneInputs::default();
            f(&mut i);
            assert!(size_crane_default(&i).is_err());
        };
        bad(|i| i.capacity_kg = 0.0);
        bad(|i| i.falls = 3);
        bad(|i| i.spectrum = 5);
        bad(|i| i.span_m = -1.0);
    }

    #[test]
    fn the_duty_group_follows_the_cycles() {
        let light = size_crane_default(&CraneInputs {
            lifts_per_hour: 1.0,
            years: 1.0,
            ..CraneInputs::default()
        })
        .unwrap();
        let busy = size_crane_default(&CraneInputs {
            lifts_per_hour: 120.0,
            spectrum: 3,
            ..CraneInputs::default()
        })
        .unwrap();
        assert!(busy.crane_group > light.crane_group);
        close(
            busy.value("duty.cycles").unwrap(),
            120.0 * 8.0 * 250.0 * 20.0,
            1e-12,
        );
    }
}

#[cfg(test)]
mod standard_motor_tests {
    use super::*;

    #[test]
    fn largest_size_covers_only_up_to_itself() {
        assert!(standard_motor_covers(90.0));
        assert!(!standard_motor_covers(90.1));
        assert_eq!(standard_motor_kw(327.0), 90.0);
        assert_eq!(standard_motor_kw(10.0), 11.0);
    }
}
