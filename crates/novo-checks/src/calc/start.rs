//! Motor starting methods and the voltage dip they cause (an estimate, not a measurement).
//!
//! A motor at standstill is an impedance (locked rotor); a soft starter or a drive is a current
//! limit. Either draws its start current through the supply impedance (source, transformer,
//! feeder) and pulls the busbar voltage down. This module solves that one-node network with
//! complex numbers for each starting method and reads off the line current, the busbar and
//! motor voltage, the dip and the torque the motor then has.
//!
//! # What is exact and what is a model
//!
//! * Exact given the inputs: the series impedance solve, torque ∝ voltage² for a locked rotor,
//!   the star-delta factors (a third of the current and torque) and the autotransformer
//!   factors (tap² of both).
//! * Model: the locked-rotor current and torque ratios and the locked-rotor power factor when
//!   the plate does not give them ([`MotorData::typical`]); the running load as a constant
//!   current; a soft starter held at its current limit; a drive drawing a fixed multiple of the
//!   rated current; the star-delta changeover spike, which is not modelled at all.
//!
//! The user's limits are inputs ([`Limits`]); the defaults are planning values.

use super::short_circuit::Impedance;

/// How a motor is started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Method {
    /// Direct on line.
    Dol,
    /// Star start, then delta (open transition).
    StarDelta,
    /// Autotransformer with a tap, 0.4 to 0.9 of the line voltage.
    Autotransformer { tap: f64 },
    /// Soft starter held at a current limit, multiple of the rated current.
    Soft { limit_x_in: f64 },
    /// Frequency drive: line current a fixed multiple of the rated current.
    Drive { line_x_in: f64 },
}

impl Method {
    pub const DEFAULT_TAP: f64 = 0.65;
    pub const DEFAULT_SOFT_LIMIT: f64 = 3.0;
    pub const DEFAULT_DRIVE_LINE: f64 = 1.1;

    /// The four methods the advisor compares, simplest first.
    pub fn standard_set() -> [Method; 5] {
        [
            Method::Dol,
            Method::StarDelta,
            Method::Autotransformer {
                tap: Method::DEFAULT_TAP,
            },
            Method::Soft {
                limit_x_in: Method::DEFAULT_SOFT_LIMIT,
            },
            Method::Drive {
                line_x_in: Method::DEFAULT_DRIVE_LINE,
            },
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Method::Dol => "Direct on line",
            Method::StarDelta => "Star-delta",
            Method::Autotransformer { .. } => "Autotransformer",
            Method::Soft { .. } => "Soft starter",
            Method::Drive { .. } => "Drive",
        }
    }

    /// The key a device property uses.
    pub fn key(self) -> &'static str {
        match self {
            Method::Dol => "dol",
            Method::StarDelta => "star-delta",
            Method::Autotransformer { .. } => "autotransformer",
            Method::Soft { .. } => "soft",
            Method::Drive { .. } => "drive",
        }
    }

    /// Reads a property text (`dol`, `star-delta`, `soft`, `drive`, `autotransformer` and a
    /// few spellings); the numeric parameters take their defaults.
    pub fn parse(text: &str) -> Option<Method> {
        let t = text.trim().to_lowercase().replace(['_', ' '], "-");
        Some(match t.as_str() {
            "dol" | "direct" | "direct-on-line" => Method::Dol,
            "star-delta" | "stardelta" | "y-d" | "yd" | "wye-delta" => Method::StarDelta,
            "autotransformer" | "auto" | "korndorfer" => Method::Autotransformer {
                tap: Method::DEFAULT_TAP,
            },
            "soft" | "soft-starter" | "softstarter" => Method::Soft {
                limit_x_in: Method::DEFAULT_SOFT_LIMIT,
            },
            "drive" | "vfd" | "vsd" | "frequency-drive" | "inverter" => Method::Drive {
                line_x_in: Method::DEFAULT_DRIVE_LINE,
            },
            _ => return None,
        })
    }
}

/// The motor's starting data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorData {
    /// Rated line current, A.
    pub rated_a: f64,
    /// Locked-rotor current over rated current at full voltage.
    pub locked_current_ratio: f64,
    /// Locked-rotor torque over rated torque at full voltage.
    pub locked_torque_ratio: f64,
    /// Power factor at locked rotor.
    pub locked_cos_phi: f64,
    /// Breakaway load torque over rated torque, when known.
    pub load_torque_ratio: Option<f64>,
    /// Whether the three locked-rotor figures are typical values and not the plate's.
    pub estimated: bool,
}

impl MotorData {
    /// Typical IE3 four-pole values for a motor of `power_kw` (estimate: the plate or the
    /// maker's data replaces them).
    pub fn typical(rated_a: f64, power_kw: f64) -> MotorData {
        let (ilr, mlr, cos) = if power_kw < 4.0 {
            (6.5, 2.4, 0.5)
        } else if power_kw < 30.0 {
            (7.0, 2.2, 0.4)
        } else {
            (7.0, 2.0, 0.3)
        };
        MotorData {
            rated_a,
            locked_current_ratio: ilr,
            locked_torque_ratio: mlr,
            locked_cos_phi: cos,
            load_torque_ratio: None,
            estimated: true,
        }
    }
}

/// What the supply side looks like from the busbar the motor hangs on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Supply {
    /// Line-to-line voltage, V.
    pub un: f64,
    /// Impedance per phase of the supply behind the busbar (source and transformer), ohm,
    /// without the voltage factor `c`.
    pub source: Impedance,
    /// Impedance per phase of the feeder from the busbar to the motor, ohm.
    pub feeder: Impedance,
    /// Current of everything else that keeps running, A, and its power factor.
    pub running_a: f64,
    pub running_cos: f64,
}

/// What counts as too much.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Largest step in busbar voltage when the motor starts, percent of the voltage before.
    pub max_dip_pct: f64,
    /// Lowest busbar voltage during the start, percent of nominal; below this control
    /// contactors may drop out.
    pub min_bus_pct: f64,
    /// Start torque over load torque needed to get moving.
    pub torque_margin: f64,
}

impl Limits {
    pub const DEFAULT_DIP_PCT: f64 = 10.0;
    /// Same figure the transformer pull-in check uses.
    pub const DEFAULT_MIN_BUS_PCT: f64 = 85.0;
    pub const DEFAULT: Limits = Limits {
        max_dip_pct: Self::DEFAULT_DIP_PCT,
        min_bus_pct: Self::DEFAULT_MIN_BUS_PCT,
        torque_margin: 1.3,
    };
}

/// Why a method is not acceptable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Busbar step above the limit.
    Dip,
    /// Busbar voltage falls below the contactor level.
    BusLow,
    /// Not enough torque to move the load.
    Torque,
    /// Another branch of the distribution falls below the contactor level.
    Branch,
    /// The motor does not get up to speed with this method and this load.
    Stall,
    /// The start heats the rotor beyond the share of the locked-rotor withstand time.
    Heat,
    /// The star-delta changeover spike pulls the busbar down too far.
    Spike,
    /// The stated starts per hour heat the winding beyond its thermal class (or the plate value).
    Starts,
}

/// One method judged.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub method: Method,
    /// Line current while starting, A and as a multiple of the rated current.
    pub line_a: f64,
    pub line_x_in: f64,
    /// Busbar voltage while starting, percent of nominal.
    pub bus_pct: f64,
    /// Busbar voltage before the start, percent of nominal.
    pub before_pct: f64,
    /// Step at the busbar, percent of the voltage before.
    pub dip_pct: f64,
    /// Motor terminal voltage, percent of nominal.
    pub motor_pct: f64,
    /// Start torque, percent of rated torque.
    pub torque_pct: f64,
    /// Start torque over load torque, when the load is known.
    pub torque_margin: Option<f64>,
    pub faults: Vec<Fault>,
    /// Phasors behind the numbers, per phase: the busbar voltage while starting and before the
    /// start (V), and the line current (A). The busbar voltage is the reference for
    /// [`Outcome::voltage_behind`].
    pub bus_v: (f64, f64),
    pub before_v: (f64, f64),
    pub current_a: (f64, f64),
    /// The run from standstill to speed ([`super::start_time`]), filled in by the reader.
    pub run: Option<super::start_time::Run>,
    /// The star-delta changeover spike, filled in by the reader.
    pub spike: Option<super::start_time::Spike>,
    /// The winding temperature of repeated starts ([`super::start_heat`]), filled in by the reader.
    pub heating: Option<super::start_heat::Heating>,
}

/// A point behind the busbar: its voltage while the motor starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Behind {
    /// Percent of nominal.
    pub pct: f64,
    /// Step against the voltage there before the start, percent.
    pub dip_pct: f64,
}

impl Outcome {
    pub fn ok(&self) -> bool {
        self.faults.is_empty()
    }

    /// The voltage at a point whose connection to the busbar shares `shared` (ohm per phase)
    /// with the motor's current path: the start current drops across that part only.
    pub fn voltage_behind(&self, un: f64, shared: Impedance) -> Behind {
        let vp = un / 3.0_f64.sqrt();
        let bus = C::new(self.bus_v.0, self.bus_v.1);
        let i = C::new(self.current_a.0, self.current_a.1);
        let v = bus.sub(i.mul(z(shared)));
        let before = C::new(self.before_v.0, self.before_v.1).abs();
        Behind {
            pct: v.abs() / vp * 100.0,
            dip_pct: (1.0 - v.abs() / before) * 100.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct C {
    re: f64,
    im: f64,
}

impl C {
    fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    fn polar(mag: f64, angle: f64) -> C {
        C::new(mag * angle.cos(), mag * angle.sin())
    }
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
    fn mul(self, o: C) -> C {
        C::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        C::new(
            (self.re * o.re + self.im * o.im) / d,
            (self.im * o.re - self.re * o.im) / d,
        )
    }
}

fn z(i: Impedance) -> C {
    C::new(i.r, i.x)
}

/// Judges one starting method. `None` for inputs that are not positive and finite.
pub fn evaluate(
    supply: &Supply,
    motor: &MotorData,
    method: Method,
    limits: &Limits,
) -> Option<Outcome> {
    let ok = |v: f64| v.is_finite() && v > 0.0;
    if !(ok(supply.un)
        && ok(motor.rated_a)
        && ok(motor.locked_current_ratio)
        && ok(motor.locked_torque_ratio)
        && (0.05..=1.0).contains(&motor.locked_cos_phi)
        && supply.running_a.is_finite()
        && supply.running_a >= 0.0)
    {
        return None;
    }
    let vp = supply.un / 3.0_f64.sqrt();
    let zs = z(supply.source);
    let zf = z(supply.feeder);
    let phi_lr = motor.locked_cos_phi.acos();
    let zm = C::polar(vp / (motor.locked_current_ratio * motor.rated_a), phi_lr);
    let running = C::polar(
        supply.running_a,
        -supply.running_cos.clamp(0.05, 1.0).acos(),
    );
    let before = C::new(vp, 0.0).sub(zs.mul(running));

    // Constant-impedance methods: (impedance scale seen at the line, torque factor).
    let impedance_method = match method {
        Method::Dol => Some((1.0, 1.0)),
        Method::StarDelta => Some((3.0, 1.0 / 3.0)),
        Method::Autotransformer { tap } => {
            if !(0.2..=1.0).contains(&tap) {
                return None;
            }
            Some((1.0 / (tap * tap), tap * tap))
        }
        _ => None,
    };

    let (bus, motor_v, line_a, torque_pct, current) = if let Some((scale, k_t)) = impedance_method {
        let zeq = zm.mul(C::new(scale, 0.0));
        let zt = zf.add(zeq);
        // V_bus = (Vp - Zs·I_run) / (1 + Zs/Zt)
        let bus = before.div(C::new(1.0, 0.0).add(zs.div(zt)));
        let i = bus.div(zt);
        let vm = i.mul(zeq);
        let u = vm.abs() / vp;
        (
            bus,
            vm.abs(),
            i.abs(),
            motor.locked_torque_ratio * k_t * u * u * 100.0,
            i,
        )
    } else {
        let (i_mag, cos) = match method {
            Method::Soft { limit_x_in } => (limit_x_in * motor.rated_a, motor.locked_cos_phi),
            Method::Drive { line_x_in } => (line_x_in * motor.rated_a, 0.95),
            _ => return None,
        };
        if !ok(i_mag) {
            return None;
        }
        let i = C::polar(i_mag, -cos.acos());
        let bus = before.sub(zs.mul(i));
        let vm = bus.sub(zf.mul(i));
        let torque = match method {
            // Locked rotor: torque follows the current squared.
            Method::Soft { .. } => {
                let r = (i_mag / (motor.locked_current_ratio * motor.rated_a)).min(1.0);
                motor.locked_torque_ratio * r * r * 100.0
            }
            // The drive holds up to its overload torque from standstill (estimate: 150 %).
            _ => 150.0,
        };
        (bus, vm.abs(), i_mag, torque, i)
    };

    let bus_pct = bus.abs() / vp * 100.0;
    let before_pct = before.abs() / vp * 100.0;
    let dip_pct = (1.0 - bus.abs() / before.abs()) * 100.0;
    let torque_margin = motor
        .load_torque_ratio
        .filter(|l| ok(*l))
        .map(|l| torque_pct / 100.0 / l);
    let mut faults = Vec::new();
    if dip_pct > limits.max_dip_pct {
        faults.push(Fault::Dip);
    }
    if bus_pct < limits.min_bus_pct {
        faults.push(Fault::BusLow);
    }
    if torque_margin.is_some_and(|m| m < limits.torque_margin) {
        faults.push(Fault::Torque);
    }
    Some(Outcome {
        method,
        line_a,
        line_x_in: line_a / motor.rated_a,
        bus_pct,
        before_pct,
        dip_pct,
        motor_pct: motor_v / vp * 100.0,
        torque_pct,
        torque_margin,
        faults,
        bus_v: (bus.re, bus.im),
        before_v: (before.re, before.im),
        current_a: (current.re, current.im),
        run: None,
        spike: None,
        heating: None,
    })
}

/// Every method of [`Method::standard_set`] for the same motor and supply.
pub fn compare(supply: &Supply, motor: &MotorData, limits: &Limits) -> Vec<Outcome> {
    Method::standard_set()
        .into_iter()
        .filter_map(|m| evaluate(supply, motor, m, limits))
        .collect()
}

/// The simplest method that passes every limit, the first of [`compare`]. `None` when none does.
pub fn recommend(outcomes: &[Outcome]) -> Option<Method> {
    outcomes.iter().find(|o| o.ok()).map(|o| o.method)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply() -> Supply {
        // 400 V, 20 kA source: Z = 400/(sqrt3*20k) = 11.5 mohm, R/X 0.1.
        let z = 400.0 / (3.0_f64.sqrt() * 20_000.0);
        let x = z / (1.0_f64 + 0.01).sqrt();
        Supply {
            un: 400.0,
            source: Impedance::new(0.1 * x, x),
            feeder: Impedance::default(),
            running_a: 0.0,
            running_cos: 0.85,
        }
    }

    fn motor() -> MotorData {
        MotorData {
            rated_a: 100.0,
            locked_current_ratio: 7.0,
            locked_torque_ratio: 2.0,
            locked_cos_phi: 0.35,
            load_torque_ratio: None,
            estimated: false,
        }
    }

    #[test]
    fn dol_dip_matches_the_textbook_ratio() {
        // Start power 7*100*400*sqrt3 = 485 kVA over a 13.86 MVA source: about 3.4 %.
        let o = evaluate(&supply(), &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        assert!((o.dip_pct - 3.4).abs() < 0.5, "{}", o.dip_pct);
        assert!(o.line_x_in < 7.0 && o.line_x_in > 6.7);
        // Torque follows the terminal voltage squared.
        let u = o.motor_pct / 100.0;
        assert!((o.torque_pct - 200.0 * u * u).abs() < 0.01);
    }

    #[test]
    fn star_delta_takes_a_third_of_current_and_torque() {
        let d = evaluate(&supply(), &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        let s = evaluate(&supply(), &motor(), Method::StarDelta, &Limits::DEFAULT).unwrap();
        assert!((s.line_a / d.line_a - 1.0 / 3.0).abs() < 0.01);
        assert!((s.torque_pct / d.torque_pct - 1.0 / 3.0).abs() < 0.02);
        assert!(s.dip_pct < d.dip_pct / 2.5);
    }

    #[test]
    fn autotransformer_scales_by_tap_squared() {
        let d = evaluate(&supply(), &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        let a = evaluate(
            &supply(),
            &motor(),
            Method::Autotransformer { tap: 0.65 },
            &Limits::DEFAULT,
        )
        .unwrap();
        assert!((a.line_a / d.line_a - 0.4225).abs() < 0.01);
        assert!((a.torque_pct / d.torque_pct - 0.4225).abs() < 0.02);
    }

    #[test]
    fn soft_starter_holds_its_current_and_a_weak_supply_dips_more() {
        let s = evaluate(
            &supply(),
            &motor(),
            Method::Soft { limit_x_in: 3.0 },
            &Limits::DEFAULT,
        )
        .unwrap();
        assert!((s.line_x_in - 3.0).abs() < 1e-9);
        // Torque goes with the current squared: (3/7)^2 * 200 %.
        assert!((s.torque_pct - 200.0 * (3.0_f64 / 7.0).powi(2)).abs() < 0.01);
        let mut weak = supply();
        weak.source = Impedance::new(weak.source.r * 4.0, weak.source.x * 4.0);
        let w = evaluate(&weak, &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        let d = evaluate(&supply(), &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        assert!(w.dip_pct > 3.0 * d.dip_pct);
    }

    #[test]
    fn running_load_lowers_the_starting_voltage_but_not_the_step_much() {
        let mut busy = supply();
        busy.running_a = 400.0;
        let a = evaluate(&busy, &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        let b = evaluate(&supply(), &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        assert!(a.before_pct < b.before_pct);
        assert!(a.bus_pct < b.bus_pct);
    }

    #[test]
    fn limits_flag_dip_and_torque_and_the_advisor_picks_the_simplest_pass() {
        let mut weak = supply();
        weak.source = Impedance::new(weak.source.r * 5.0, weak.source.x * 5.0);
        let mut m = motor();
        m.load_torque_ratio = Some(0.5);
        let all = compare(&weak, &m, &Limits::DEFAULT);
        assert!(all[0].faults.contains(&Fault::Dip));
        let pick = recommend(&all).unwrap();
        assert_ne!(pick, Method::Dol);
        // A heavy load kills star-delta (a third of 200 % is 67 %, margin 0.67/1.0).
        m.load_torque_ratio = Some(1.0);
        let all = compare(&weak, &m, &Limits::DEFAULT);
        let sd = all.iter().find(|o| o.method == Method::StarDelta).unwrap();
        assert!(sd.faults.contains(&Fault::Torque));
    }

    #[test]
    fn a_point_behind_a_shared_cable_sees_a_deeper_dip_than_the_busbar() {
        let o = evaluate(&supply(), &motor(), Method::Dol, &Limits::DEFAULT).unwrap();
        let at_bus = o.voltage_behind(400.0, Impedance::default());
        assert!((at_bus.pct - o.bus_pct).abs() < 1e-9);
        assert!((at_bus.dip_pct - o.dip_pct).abs() < 1e-9);
        // 50 mohm of shared cable carrying about 680 A at power factor 0.35: the in-phase
        // part of the drop is 680 * 0.05 * 0.35 = 12 V of 231 V, over 4 % more.
        let behind = o.voltage_behind(400.0, Impedance::new(0.05, 0.0));
        assert!(behind.pct < at_bus.pct - 3.5, "{behind:?}");
        assert!(behind.dip_pct > at_bus.dip_pct + 3.5);
    }

    #[test]
    fn bad_input_is_none() {
        let mut m = motor();
        m.rated_a = 0.0;
        assert!(evaluate(&supply(), &m, Method::Dol, &Limits::DEFAULT).is_none());
        assert!(
            evaluate(
                &supply(),
                &motor(),
                Method::Autotransformer { tap: 1.5 },
                &Limits::DEFAULT
            )
            .is_none()
        );
    }

    #[test]
    fn parse_names() {
        assert_eq!(Method::parse("Star-Delta"), Some(Method::StarDelta));
        assert_eq!(Method::parse("VFD").map(|m| m.key()), Some("drive"));
        assert!(Method::parse("nonsense").is_none());
    }
}
