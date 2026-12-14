//! Repeated starts: how hot the winding gets when a motor is started over and over, and how many
//! starts per hour it can take (an estimate from a one-lump thermal model, not a measurement).
//!
//! # The model
//!
//! * Energy per start: the rotor slip loss `integral T s w_sync dt` and the stator copper loss
//!   `integral 3 R1 I^2 dt` of one run from [`start_time`](super::start_time), both from the
//!   same torque and current curves. For a start without load the rotor loss is exactly
//!   `J w_sync^2 / 2` whatever the torque curve (a textbook result, checked in the tests).
//! * The active parts (winding, core, rotor) are one lump of heat capacity `C`; the start is
//!   adiabatic (seconds against a time constant of minutes).
//! * Between starts the motor runs at `running_load` for the cyclic duration factor of the cycle
//!   (rise towards `rated rise x load^2` with the running time constant) and then stands still
//!   (cooling towards ambient with a longer time constant: a self-ventilated motor loses its
//!   fan). This is the S4 duty of IEC 60034-1.
//! * The cycle is repeated until the temperature at the end of each start no longer changes.
//!
//! # What is exact and what is a model
//!
//! * Exact given the inputs: the energy balance, the periodic solution of the first-order
//!   thermal lump (checked against the closed form for repeated pulses with exponential cooling).
//! * Model: the heat capacity and time constants (typical values from the motor size unless
//!   stated), the split of the rated losses (stator copper 37 %), the efficiency, one lump instead
//!   of winding, core and rotor with their own time constants, no hot spot, no saturation.
//!   A manufacturer's permissible starts per hour (key `max_starts_per_hour`) is the real limit
//!   when the plate or datasheet gives one.

use super::start::Method;

/// Share of the rated losses that is stator copper (estimate, four-pole motor).
pub const STATOR_COPPER_SHARE: f64 = 0.37;
/// Temperature rise at rated load, kelvin, by resistance (estimate: design at class B rise).
pub const RATED_RISE_K: f64 = 80.0;
/// How much longer a standing motor takes to cool than a running one (estimate).
pub const STOP_TAU_FACTOR: f64 = 3.0;
/// Upper limit of the permissible-starts search, per hour.
pub const MAX_SEARCH: f64 = 600.0;

/// Thermal class (IEC 60085) and its highest winding temperature, degrees Celsius.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThermalClass {
    B,
    F,
    H,
}

impl ThermalClass {
    pub fn parse(text: &str) -> Option<ThermalClass> {
        match text
            .trim()
            .to_uppercase()
            .trim_start_matches("CLASS ")
            .trim()
        {
            "B" | "130" => Some(ThermalClass::B),
            "F" | "155" => Some(ThermalClass::F),
            "H" | "180" => Some(ThermalClass::H),
            _ => None,
        }
    }

    pub fn limit_c(self) -> f64 {
        match self {
            ThermalClass::B => 130.0,
            ThermalClass::F => 155.0,
            ThermalClass::H => 180.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThermalClass::B => "B",
            ThermalClass::F => "F",
            ThermalClass::H => "H",
        }
    }
}

/// The thermal lump of a motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thermal {
    /// Rated losses, W.
    pub rated_loss_w: f64,
    /// Stator copper loss at rated current, W.
    pub stator_copper_w: f64,
    /// Heat capacity of the lump, J/K.
    pub capacity_j_per_k: f64,
    /// Running time constant, seconds.
    pub tau_run_s: f64,
    /// Standstill time constant, seconds.
    pub tau_stop_s: f64,
}

impl Thermal {
    /// Typical efficiency of a four-pole motor of `power_kw` (estimate).
    pub fn typical_efficiency(power_kw: f64) -> f64 {
        (0.88 + 0.055 * (power_kw.max(0.25) / 4.0).log10()).clamp(0.6, 0.97)
    }

    /// Typical running thermal time constant, minutes (estimate): grows with the size.
    pub fn typical_tau_run_min(power_kw: f64) -> f64 {
        8.0 + 3.0 * power_kw.max(0.1).powf(0.55)
    }

    /// The lump from the motor's size; `tau_run_min` and `efficiency` replace the typical values.
    pub fn of(power_kw: f64, efficiency: f64, tau_run_min: Option<f64>) -> Option<Thermal> {
        let ok = |v: f64| v.is_finite() && v > 0.0;
        if !ok(power_kw) || !(0.3..1.0).contains(&efficiency) {
            return None;
        }
        let tau_run_s = 60.0 * tau_run_min.unwrap_or_else(|| Self::typical_tau_run_min(power_kw));
        if !ok(tau_run_s) {
            return None;
        }
        let rated_loss_w = power_kw * 1000.0 * (1.0 / efficiency - 1.0);
        Some(Thermal {
            rated_loss_w,
            stator_copper_w: STATOR_COPPER_SHARE * rated_loss_w,
            // R = rise / loss, tau = R C
            capacity_j_per_k: tau_run_s * rated_loss_w / RATED_RISE_K,
            tau_run_s,
            tau_stop_s: STOP_TAU_FACTOR * tau_run_s,
        })
    }
}

/// How the motor is used between starts (S4 duty).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Duty {
    pub starts_per_hour: f64,
    /// Share of the cycle the motor runs (the rest it stands still), 0..1.
    pub cyclic_duration: f64,
    /// Running load over rated, 0..1.2.
    pub running_load: f64,
    pub ambient_c: f64,
    pub class: ThermalClass,
}

impl Duty {
    pub const DEFAULT_CYCLIC_DURATION: f64 = 0.5;
    pub const DEFAULT_RUNNING_LOAD: f64 = 1.0;
    pub const DEFAULT_AMBIENT_C: f64 = 40.0;
}

/// The winding current as a multiple of the winding's rated current, from the line current as a
/// multiple of the rated line current: star carries the line current in a winding built for
/// `1/sqrt(3)` of it, the autotransformer divides the line current by its tap.
pub fn winding_pu(method: Method, line_x_in: f64) -> f64 {
    match method {
        Method::StarDelta => line_x_in * 3.0_f64.sqrt(),
        Method::Autotransformer { tap } if tap > 0.0 => line_x_in / tap,
        _ => line_x_in,
    }
}

/// The stator copper loss in watts at a winding current of `pu` times rated.
pub fn stator_copper_w(thermal: &Thermal, pu: f64) -> f64 {
    thermal.stator_copper_w * pu * pu
}

/// Where the cycles end up.
#[derive(Debug, Clone, PartialEq)]
pub struct Heating {
    pub starts_per_hour: f64,
    /// Energy of one start, joules.
    pub energy_j: f64,
    /// Rise of the lump from one start, kelvin.
    pub step_k: f64,
    /// Winding temperature at the end of a start in the periodic state, degrees Celsius.
    pub peak_c: f64,
    /// Winding temperature just before a start in the periodic state.
    pub before_c: f64,
    pub limit_c: f64,
    /// The most starts per hour the winding takes with this duty, `None` when even one start
    /// per hour is too many.
    pub permissible: Option<f64>,
    /// The plate value, when the motor's plate or datasheet gives one.
    pub plate_max: Option<f64>,
    pub class: ThermalClass,
    pub ambient_c: f64,
    /// The temperature the running load alone reaches, degrees Celsius.
    pub running_c: f64,
}

impl Heating {
    /// The winding stays under the limit at the stated starts per hour (and under the plate value).
    pub fn ok(&self) -> bool {
        self.peak_c <= self.limit_c && self.plate_max.is_none_or(|m| self.starts_per_hour <= m)
    }
}

/// Periodic state of the cycle at `n` starts per hour: (temperature rise just before a start,
/// rise after it, rise the running load alone reaches). `None` when the cycle does not fit the
/// hour (a cycle shorter than the start itself) or an input is not positive.
fn periodic(
    th: &Thermal,
    step_k: f64,
    n: f64,
    duty: &Duty,
    start_s: f64,
) -> Option<(f64, f64, f64)> {
    if !(n.is_finite() && n > 0.0 && step_k.is_finite() && step_k >= 0.0) {
        return None;
    }
    let period = 3600.0 / n;
    if period <= start_s {
        return None;
    }
    let load = duty.running_load.clamp(0.0, 1.2);
    let run_rise = RATED_RISE_K * load * load;
    let on = ((period - start_s) * duty.cyclic_duration.clamp(0.0, 1.0)).max(0.0);
    let off = (period - start_s - on).max(0.0);
    let (a_on, a_off) = ((-on / th.tau_run_s).exp(), (-off / th.tau_stop_s).exp());
    // Fixed point of: before -> +step -> run segment -> standstill segment -> before.
    // x1 = (before + step) a_on + run_rise (1 - a_on); before' = x1 a_off.
    let gain = a_on * a_off;
    let carry = (step_k * a_on + run_rise * (1.0 - a_on)) * a_off;
    let before = carry / (1.0 - gain);
    Some((before, before + step_k, run_rise))
}

/// Judges `n` starts per hour of energy `energy_j` per start taking `start_s` seconds each.
pub fn judge(
    th: &Thermal,
    energy_j: f64,
    start_s: f64,
    duty: &Duty,
    plate_max: Option<f64>,
) -> Option<Heating> {
    let step_k = energy_j / th.capacity_j_per_k;
    let (before, peak, run_rise) = periodic(th, step_k, duty.starts_per_hour, duty, start_s)?;
    let limit_rise = duty.class.limit_c() - duty.ambient_c;
    // The most starts per hour: bisect on the peak rise, which grows with the starts per hour.
    let fits = |n: f64| periodic(th, step_k, n, duty, start_s).is_some_and(|p| p.1 <= limit_rise);
    let permissible = if !fits(1.0) {
        None
    } else if fits(MAX_SEARCH) {
        Some(MAX_SEARCH)
    } else {
        let (mut lo, mut hi) = (1.0, MAX_SEARCH);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if fits(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(lo.floor())
    };
    Some(Heating {
        starts_per_hour: duty.starts_per_hour,
        energy_j,
        step_k,
        peak_c: duty.ambient_c + peak,
        before_c: duty.ambient_c + before,
        limit_c: duty.class.limit_c(),
        permissible,
        plate_max,
        class: duty.class,
        ambient_c: duty.ambient_c,
        running_c: duty.ambient_c + run_rise,
    })
}

/// The most starts per hour only (no stated rate): for the comparison table.
pub fn permissible_only(th: &Thermal, energy_j: f64, start_s: f64, duty: &Duty) -> Option<f64> {
    let probe = Duty {
        starts_per_hour: 1.0,
        ..*duty
    };
    judge(th, energy_j, start_s, &probe, None).and_then(|h| h.permissible)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duty(n: f64) -> Duty {
        Duty {
            starts_per_hour: n,
            cyclic_duration: 0.5,
            running_load: 1.0,
            ambient_c: 40.0,
            class: ThermalClass::F,
        }
    }

    #[test]
    fn repeated_pulses_match_the_closed_form() {
        // No running segment (cyclic duration 0), so the cooling is one exponential with the
        // standstill time constant: the pulse train has the textbook periodic peak
        // step / (1 - exp(-T / tau)).
        let th = Thermal::of(30.0, 0.93, Some(25.0)).unwrap();
        let d = Duty {
            cyclic_duration: 0.0,
            ..duty(20.0)
        };
        let step_k = 6.0;
        let (_, peak, _) = periodic(&th, step_k, 20.0, &d, 1.0).unwrap();
        let t = 3600.0 / 20.0 - 1.0;
        let closed = step_k / (1.0 - (-t / th.tau_stop_s).exp());
        assert!((peak - closed).abs() < 1e-9, "{peak} vs {closed}");
    }

    #[test]
    fn a_single_start_from_cold_adds_energy_over_capacity() {
        let th = Thermal::of(11.0, 0.9, None).unwrap();
        let h = judge(&th, 20_000.0, 1.0, &duty(1.0), None).unwrap();
        assert!((h.step_k - 20_000.0 / th.capacity_j_per_k).abs() < 1e-12);
        // Hot after a cycle: never below ambient.
        assert!(h.before_c >= 40.0 && h.peak_c > h.before_c);
    }

    #[test]
    fn more_starts_per_hour_run_hotter() {
        let th = Thermal::of(30.0, 0.93, None).unwrap();
        let mut last = 0.0;
        for n in [1.0, 5.0, 20.0, 60.0] {
            let h = judge(&th, 60_000.0, 2.0, &duty(n), None).unwrap();
            assert!(h.peak_c > last, "{n}: {} vs {last}", h.peak_c);
            last = h.peak_c;
        }
    }

    #[test]
    fn the_permissible_rate_is_the_edge_of_the_limit() {
        let th = Thermal::of(30.0, 0.93, None).unwrap();
        let e = 80_000.0;
        let h = judge(&th, e, 2.0, &duty(1.0), None).unwrap();
        let n = h.permissible.expect("a start per hour fits");
        let at = judge(&th, e, 2.0, &duty(n), None).unwrap();
        let over = judge(&th, e, 2.0, &duty(n + 1.0), None).unwrap();
        assert!(at.peak_c <= at.limit_c);
        assert!(over.peak_c > over.limit_c);
    }

    #[test]
    fn too_much_energy_for_even_one_start() {
        let th = Thermal::of(4.0, 0.88, None).unwrap();
        let h = judge(&th, 5.0e7, 3.0, &duty(1.0), None).unwrap();
        assert_eq!(h.permissible, None);
        assert!(!h.ok());
    }

    #[test]
    fn the_plate_value_is_a_limit_too() {
        let th = Thermal::of(30.0, 0.93, None).unwrap();
        let h = judge(&th, 1.0, 2.0, &duty(30.0), Some(20.0)).unwrap();
        assert!(h.peak_c <= h.limit_c);
        assert!(!h.ok());
    }

    #[test]
    fn class_limits() {
        assert_eq!(
            ThermalClass::parse("class F").map(|c| c.limit_c()),
            Some(155.0)
        );
        assert_eq!(ThermalClass::parse("b").map(|c| c.limit_c()), Some(130.0));
        assert_eq!(ThermalClass::parse("180").map(|c| c.limit_c()), Some(180.0));
        assert_eq!(ThermalClass::parse("x"), None);
    }

    #[test]
    fn winding_current_of_the_methods() {
        assert!((winding_pu(Method::Dol, 6.0) - 6.0).abs() < 1e-12);
        assert!((winding_pu(Method::StarDelta, 2.0) - 2.0 * 3.0_f64.sqrt()).abs() < 1e-12);
        assert!(
            (winding_pu(Method::Autotransformer { tap: 0.65 }, 3.0) - 3.0 / 0.65).abs() < 1e-12
        );
    }
}
