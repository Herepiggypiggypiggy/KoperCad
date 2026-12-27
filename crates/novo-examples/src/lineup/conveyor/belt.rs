//! Belt and roller conveyor sizing: pulling force, power and the standard motor.
//!
//! A pure calculation with the textbook formulas (running resistance of the belt and the load, the
//! lift of an incline, the force to accelerate the moving masses). Every number is a planning value
//! (estimate), not a verified design: the friction coefficients, the efficiency of the drive train
//! and the belt mass per square metre are typical values, and the result says so.
//!
//! ```text
//! F_run  = f * g * (2 * q_belt + q_load) * L * cos(a) + q_load * L * g * sin(a)
//! F_acc  = (2 * q_belt + q_load) * L * v / t_start
//! P_pull = F_run * v / eta             (running)
//! P_peak = (F_run + F_acc) * v / eta   (while starting)
//! ```
//!
//! `q_belt` is the belt mass per metre (both strands carry it), `q_load` the load per metre on the
//! carrying strand, `L` the length between the pulleys, `v` the speed, `eta` the efficiency of gear
//! and pulleys together.

/// Gravity, m/s2.
pub const G: f64 = 9.81;
/// Efficiency of gear, couplings and pulleys together (planning value).
pub const TRAIN_EFFICIENCY: f64 = 0.85;
/// Belt mass per square metre of belt surface, kg/m2 (a typical two-ply PVC belt; planning value).
pub const BELT_KG_PER_M2: f64 = 5.0;
/// Time to bring the line to speed, s (planning value).
pub const START_TIME_S: f64 = 1.0;
/// A motor starts the line with at most this multiple of its rated torque (planning value).
const START_TORQUE_FACTOR: f64 = 1.8;
/// The running power is rated with this margin (planning value).
const RUN_MARGIN: f64 = 1.15;

/// What carries the belt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Idler rollers under both strands: low friction.
    Rollers,
    /// The belt slides on a steel or plastic bed: much higher friction.
    Slider,
}

impl Support {
    /// The friction coefficient (planning value).
    pub fn friction(self) -> f64 {
        match self {
            Support::Rollers => 0.03,
            Support::Slider => 0.30,
        }
    }

    pub fn parse(word: &str) -> Option<Support> {
        match word.trim() {
            "" | "rollers" => Some(Support::Rollers),
            "slider" => Some(Support::Slider),
            _ => None,
        }
    }
}

/// The standard motor sizes of the planning catalogue and their rated current at 400 V (four pole,
/// IE3; planning values), kW and A.
pub const MOTORS: &[(f64, f64)] = &[
    (0.37, 1.0),
    (0.55, 1.4),
    (0.75, 1.9),
    (1.1, 2.6),
    (1.5, 3.4),
    (2.2, 4.8),
    (3.0, 6.4),
    (4.0, 8.4),
    (5.5, 11.2),
    (7.5, 15.0),
];

/// Rated current of a catalogue motor size, A.
pub fn motor_current_a(kw: f64) -> Option<f64> {
    MOTORS
        .iter()
        .find(|(k, _)| (k - kw).abs() < 1e-9)
        .map(|(_, a)| *a)
}

/// The belt to size.
#[derive(Debug, Clone, PartialEq)]
pub struct BeltLoad {
    pub length_m: f64,
    pub width_mm: f64,
    pub speed_m_s: f64,
    /// Load on the carrying strand, kg per metre of belt.
    pub load_kg_per_m: f64,
    /// Incline in degrees (0 = level, negative = downhill).
    pub incline_deg: f64,
    pub support: Support,
}

/// The result of the sizing, every step visible.
#[derive(Debug, Clone, PartialEq)]
pub struct BeltSizing {
    pub friction: f64,
    /// Belt mass per metre, kg/m.
    pub belt_kg_per_m: f64,
    /// Running pulling force, N.
    pub running_force_n: f64,
    /// Extra force while accelerating, N.
    pub accel_force_n: f64,
    /// Power at the pulley while running, kW.
    pub pulley_kw: f64,
    /// Motor shaft power while running (pulley power over the train efficiency), kW.
    pub motor_running_kw: f64,
    /// Motor shaft power at the end of the start, kW.
    pub motor_peak_kw: f64,
    /// What the motor has to be at least, kW.
    pub required_kw: f64,
    /// The smallest standard motor that is enough, kW.
    pub motor_kw: f64,
}

/// The forces and powers of a belt without choosing a motor: `motor_kw` stays 0. A typed motor is
/// checked against `required_kw` of this.
pub fn demand(load: &BeltLoad) -> Result<BeltSizing, String> {
    for (what, v) in [
        ("length", load.length_m),
        ("width", load.width_mm),
        ("speed", load.speed_m_s),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("the belt {what} must be above 0"));
        }
    }
    if !(load.load_kg_per_m.is_finite() && load.load_kg_per_m >= 0.0) {
        return Err("the load per metre cannot be negative".into());
    }
    if !(load.incline_deg.is_finite() && load.incline_deg.abs() <= 30.0) {
        return Err("the incline must be within 30 degrees up or down".into());
    }
    let friction = load.support.friction();
    let belt_kg_per_m = BELT_KG_PER_M2 * load.width_mm / 1000.0;
    let moving_kg = (2.0 * belt_kg_per_m + load.load_kg_per_m) * load.length_m;
    let a = load.incline_deg.to_radians();
    let running_force_n =
        friction * G * moving_kg * a.cos() + load.load_kg_per_m * load.length_m * G * a.sin();
    let accel_force_n = moving_kg * load.speed_m_s / START_TIME_S;
    let pulley_kw = running_force_n * load.speed_m_s / 1000.0;
    let motor_running_kw = pulley_kw / TRAIN_EFFICIENCY;
    let motor_peak_kw =
        (running_force_n + accel_force_n) * load.speed_m_s / 1000.0 / TRAIN_EFFICIENCY;
    let required_kw = (RUN_MARGIN * motor_running_kw).max(motor_peak_kw / START_TORQUE_FACTOR);
    Ok(BeltSizing {
        friction,
        belt_kg_per_m,
        running_force_n,
        accel_force_n,
        pulley_kw,
        motor_running_kw,
        motor_peak_kw,
        required_kw,
        motor_kw: 0.0,
    })
}

/// Sizes the belt. Refuses what cannot be a conveyor in plain words: the smallest planning motor that covers [`demand`].
pub fn size(load: &BeltLoad) -> Result<BeltSizing, String> {
    let mut z = demand(load)?;
    z.motor_kw = MOTORS
        .iter()
        .map(|(k, _)| *k)
        .find(|k| *k >= z.required_kw)
        .ok_or_else(|| {
            format!(
                "this belt needs about {:.1} kW, above the largest planning motor ({} kW): split it into sections or lighten the belt",
                z.required_kw,
                MOTORS[MOTORS.len() - 1].0
            )
        })?;
    Ok(z)
}

/// Items per minute a belt carries when the items of `item_mm` length stand `gap_mm` apart.
pub fn items_per_minute(speed_m_s: f64, item_mm: f64, gap_mm: f64) -> f64 {
    let pitch_m = (item_mm + gap_mm) / 1000.0;
    if pitch_m <= 0.0 {
        return 0.0;
    }
    speed_m_s / pitch_m * 60.0
}
