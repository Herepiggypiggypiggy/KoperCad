//! How long a start takes, how hot it makes the rotor, and the star-delta changeover spike
//! (an estimate from a simple torque curve, not a measurement).
//!
//! The run steps the speed up from standstill. At each speed the motor has a torque and a
//! current from a piecewise curve (see below); [`start::evaluate`] puts that current through the
//! supply impedance, which gives the motor voltage and the torque the method really delivers
//! (torque follows the voltage squared); the load takes its share; the rest accelerates the
//! inertia. Summing the time per step gives the start time. The rotor heat is the slip loss,
//! `torque x slip`, expressed as seconds at locked rotor and full voltage and set against the
//! motor's locked-rotor withstand time.
//!
//! # What is exact and what is a model
//!
//! * Exact given the inputs: the acceleration equation `J dw/dt = Tm - Tl`, the supply solve
//!   per step, torque with the voltage squared, the star and autotransformer torque factors.
//! * Model: the motor torque curve (a Kloss curve to the breakdown torque, then a straight
//!   line to the locked torque), the current curve (locked current from standstill to the
//!   breakdown slip, then a straight line to the rated current), the load curve (constant or
//!   fan-like), the typical inertia and breakdown torque when not stated, the rotor heat
//!   without the stator copper loss and the cooling of a running rotor.
//! * Spike: the residual rotor voltage at reclosing after an open transition adds to the line
//!   voltage across the winding in the worst phase; the current is the locked current times
//!   `1 + e`. Transient direct-current offset is not modelled.
//! * Closed transition: the motor stays on the supply through transition resistors while the
//!   winding is changed to delta, so there is no residual voltage to add. The current is the
//!   larger of two steps: the delta winding in series with the resistors (the motor's impedance
//!   at the changeover speed from the same current curve, plus the resistance), then the
//!   resistors shorted (the delta current at that speed). The resistors are given as a
//!   fraction of the locked-rotor impedance; the speed lost while they are in circuit is not
//!   modelled.

use super::start::{self, Fault, Limits, Method, MotorData, Supply};

/// Share of the locked-rotor withstand time a start may use.
pub const HEAT_SHARE: f64 = 0.8;
/// Torque left over for acceleration below which the motor is called stalled, per unit.
const STALL_NET: f64 = 0.02;
/// Speed (of synchronous) where star-delta changes over when nothing says otherwise.
pub const DEFAULT_CHANGEOVER_PCT: f64 = 85.0;
/// Time the motor is off the supply during an open-transition changeover.
pub const DEFAULT_OPEN_MS: f64 = 80.0;
/// Transition resistors of a closed transition, over the locked-rotor impedance (estimate).
pub const DEFAULT_TRANSITION_PU: f64 = 0.5;
/// Open-circuit time constant of the rotor field, seconds (estimate).
const ROTOR_TAU_S: f64 = 0.5;

/// The shape of the load torque over speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadKind {
    /// Same torque at every speed (conveyor, crane, compressor).
    Constant,
    /// Torque grows with the speed squared (fan, centrifugal pump).
    Fan,
}

impl LoadKind {
    pub fn parse(text: &str) -> Option<LoadKind> {
        match text.trim().to_lowercase().as_str() {
            "constant" | "const" | "conveyor" => Some(LoadKind::Constant),
            "fan" | "pump" | "quadratic" => Some(LoadKind::Fan),
            _ => None,
        }
    }
}

/// The mechanics of the start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dynamics {
    pub power_kw: f64,
    pub rated_rpm: f64,
    pub sync_rpm: f64,
    /// Motor plus load inertia, kg m2, at the motor shaft.
    pub inertia_kgm2: f64,
    /// Breakdown torque over rated torque.
    pub breakdown_ratio: f64,
    /// Load torque at standstill over the rated torque; at rated speed the load takes 1.0.
    pub breakaway: f64,
    pub load: LoadKind,
    /// Locked-rotor withstand time (hot), seconds.
    pub withstand_s: f64,
    pub changeover_pct: f64,
    pub open_ms: f64,
    /// Closed-transition star-delta: the transition resistors as a fraction of the locked-rotor
    /// impedance. `None` is an open transition.
    pub closed_resistor_pu: Option<f64>,
    /// Whether load data was stated: only then does the run count as a check.
    pub judged: bool,
    /// Motor efficiency at rated load (sets the rated losses for the repeated-start heating).
    pub efficiency: f64,
}

impl Dynamics {
    /// Typical motor inertia, kg m2, for a four-pole motor (estimate).
    pub fn typical_inertia(power_kw: f64) -> f64 {
        0.0045 * power_kw.max(0.1).powf(1.25)
    }

    /// Typical values for a four-pole 50 Hz motor with the load equal to the motor's own inertia
    /// and a constant torque of a fifth of rated at standstill.
    pub fn typical(power_kw: f64) -> Dynamics {
        Dynamics {
            power_kw,
            rated_rpm: 1450.0,
            sync_rpm: 1500.0,
            inertia_kgm2: 2.0 * Self::typical_inertia(power_kw),
            breakdown_ratio: 2.5,
            breakaway: 0.2,
            load: LoadKind::Constant,
            withstand_s: 10.0,
            changeover_pct: DEFAULT_CHANGEOVER_PCT,
            open_ms: DEFAULT_OPEN_MS,
            closed_resistor_pu: None,
            judged: false,
            efficiency: super::start_heat::Thermal::typical_efficiency(power_kw),
        }
    }

    fn rated_slip(&self) -> f64 {
        (1.0 - self.rated_rpm / self.sync_rpm).clamp(0.002, 0.2)
    }

    fn rated_torque_nm(&self) -> f64 {
        self.power_kw * 1000.0 / (self.rated_rpm * std::f64::consts::TAU / 60.0)
    }

    fn load_pu(&self, n: f64) -> f64 {
        match self.load {
            LoadKind::Constant => self.breakaway.max(0.0),
            LoadKind::Fan => self.breakaway + (1.0 - self.breakaway) * n * n,
        }
    }
}

/// One start, run to speed or to a stall.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Time from standstill to the end speed, or to the stall, seconds.
    pub time_s: f64,
    /// Whether the motor got up to speed.
    pub reached: bool,
    /// Speed where it stalled, percent of synchronous.
    pub stall_pct: Option<f64>,
    /// Star-delta: speed where the changeover happened, percent of synchronous.
    pub changeover_pct: Option<f64>,
    /// Star-delta: the star step ran out of torque before the set speed and changed over early.
    pub star_stalled: bool,
    /// Rotor heat in seconds at locked rotor and full voltage. `None` for a drive.
    pub locked_equiv_s: Option<f64>,
    /// That heat over the share of the withstand time allowed.
    pub heat_ratio: Option<f64>,
    /// Rotor slip loss of the run, joules (`integral T s w_sync dt`). Zero for a drive.
    pub rotor_energy_j: f64,
    /// `integral (winding current / rated)^2 dt`, seconds: times the stator copper loss at rated
    /// current this is the stator loss of the run.
    pub winding_pu2_s: f64,
}

/// The torque (per unit of rated) and the current (multiple of rated) at slip `s`, and the
/// power factor.
struct Curve {
    mk: f64,
    mlr: f64,
    sk: f64,
    sn: f64,
    ilr: f64,
    cos_lr: f64,
}

impl Curve {
    fn new(motor: &MotorData, d: &Dynamics) -> Curve {
        let sn = d.rated_slip();
        let mlr = motor.locked_torque_ratio;
        let mk = d.breakdown_ratio.max(1.05).max(mlr * 1.02);
        let sk = (sn * (mk + (mk * mk - 1.0).sqrt())).min(0.9);
        Curve {
            mk,
            mlr,
            sk,
            sn,
            ilr: motor.locked_current_ratio,
            cos_lr: motor.locked_cos_phi,
        }
    }

    fn torque(&self, s: f64) -> f64 {
        if s >= self.sk {
            let t = (s - self.sk) / (1.0 - self.sk).max(1e-6);
            self.mk + (self.mlr - self.mk) * t
        } else {
            2.0 * self.mk / (s / self.sk + self.sk / s)
        }
    }

    fn current_x(&self, s: f64) -> f64 {
        if s >= self.sk {
            self.ilr
        } else {
            let t = ((s - self.sn) / (self.sk - self.sn).max(1e-6)).clamp(0.0, 1.0);
            1.0 + (self.ilr - 1.0) * t
        }
    }

    fn cos(&self, s: f64) -> f64 {
        let t = ((s - self.sn) / (self.sk - self.sn).max(1e-6)).clamp(0.0, 1.0);
        0.85 + (self.cos_lr - 0.85) * t
    }
}

/// Runs one start with `method`. `None` for inputs that are not positive and finite.
pub fn simulate(
    supply: &Supply,
    motor: &MotorData,
    d: &Dynamics,
    method: Method,
    limits: &Limits,
) -> Option<Run> {
    let ok = |v: f64| v.is_finite() && v > 0.0;
    if !(ok(d.power_kw)
        && ok(d.inertia_kgm2)
        && ok(d.rated_rpm)
        && d.sync_rpm > d.rated_rpm
        && ok(d.withstand_s))
    {
        return None;
    }
    let curve = Curve::new(motor, d);
    let tn = d.rated_torque_nm();
    let w_sync = d.sync_rpm * std::f64::consts::TAU / 60.0;
    let n_end = 1.0 - 1.5 * curve.sn;
    let steps = 400usize;
    let dn = n_end / steps as f64;

    let mut method_now = method;
    let mut time = 0.0;
    let mut heat = 0.0;
    let mut changeover = None;
    let mut star_stalled = false;
    let mut rotor_j = 0.0;
    let mut pu2_s = 0.0;
    let line_drive = matches!(method, Method::Drive { .. });
    for k in 0..steps {
        let n = (k as f64 + 0.5) * dn;
        let s = 1.0 - n;
        if matches!(method_now, Method::StarDelta) && n * 100.0 >= d.changeover_pct {
            method_now = Method::Dol;
            changeover = Some(n * 100.0);
        }
        let step = MotorData {
            locked_current_ratio: curve.current_x(s),
            locked_torque_ratio: curve.torque(s),
            locked_cos_phi: curve.cos(s).clamp(0.05, 1.0),
            ..*motor
        };
        let mut o = start::evaluate(supply, &step, method_now, limits)?;
        let mut net = o.torque_pct / 100.0 - d.load_pu(n);
        if net <= STALL_NET && matches!(method_now, Method::StarDelta) {
            // The star step cannot go on: the timer would close the delta here.
            star_stalled = true;
            method_now = Method::Dol;
            changeover = Some(n * 100.0);
            o = start::evaluate(supply, &step, method_now, limits)?;
            net = o.torque_pct / 100.0 - d.load_pu(n);
        }
        if net <= STALL_NET {
            return Some(Run {
                time_s: time,
                reached: false,
                stall_pct: Some(n * 100.0),
                changeover_pct: changeover,
                star_stalled,
                locked_equiv_s: heat_of(method, heat, motor),
                heat_ratio: heat_of(method, heat, motor).map(|h| h / (HEAT_SHARE * d.withstand_s)),
                rotor_energy_j: rotor_j,
                winding_pu2_s: pu2_s,
            });
        }
        let dt = d.inertia_kgm2 * dn * w_sync / (net * tn);
        time += dt;
        heat += o.torque_pct / 100.0 * s * dt / motor.locked_torque_ratio.max(1e-6);
        if !line_drive {
            rotor_j += o.torque_pct / 100.0 * tn * s * w_sync * dt;
        }
        let wp = super::start_heat::winding_pu(method_now, o.line_x_in);
        pu2_s += wp * wp * dt;
    }
    let equiv = heat_of(method, heat, motor);
    Some(Run {
        time_s: time,
        reached: true,
        stall_pct: None,
        changeover_pct: changeover,
        star_stalled,
        locked_equiv_s: equiv,
        heat_ratio: equiv.map(|h| h / (HEAT_SHARE * d.withstand_s)),
        rotor_energy_j: rotor_j,
        winding_pu2_s: pu2_s,
    })
}

/// A drive controls the slip, so the rotor does not take the slip loss of a line start.
fn heat_of(method: Method, heat: f64, _motor: &MotorData) -> Option<f64> {
    match method {
        Method::Drive { .. } => None,
        _ => Some(heat),
    }
}

/// The faults a run adds when the load was stated.
pub fn faults(run: &Run, d: &Dynamics) -> Vec<Fault> {
    let mut out = Vec::new();
    if !d.judged {
        return out;
    }
    if !run.reached || run.star_stalled {
        out.push(Fault::Stall);
    }
    if run.heat_ratio.is_some_and(|h| h > 1.0) {
        out.push(Fault::Heat);
    }
    out
}

/// The current when a star-delta motor is switched to delta again.
#[derive(Debug, Clone, PartialEq)]
pub struct Spike {
    /// Residual rotor voltage over the delta winding voltage, worst phase (zero for a closed
    /// transition).
    pub residual: f64,
    /// Closed transition through resistors.
    pub closed: bool,
    pub line_a: f64,
    pub line_x_in: f64,
    pub bus_pct: f64,
    pub dip_pct: f64,
}

impl Spike {
    pub fn faults(&self, limits: &Limits) -> Vec<Fault> {
        let mut out = Vec::new();
        if self.dip_pct > limits.max_dip_pct || self.bus_pct < limits.min_bus_pct {
            out.push(Fault::Spike);
        }
        out
    }
}

/// The worst-case current when the motor, at `speed_pct` of synchronous speed, is reconnected
/// in delta after `open_ms` without supply. The star winding carried 1/sqrt(3) of the delta
/// voltage, which decays with the rotor time constant; in the worst phase it adds to the line.
pub fn changeover_spike(
    supply: &Supply,
    motor: &MotorData,
    limits: &Limits,
    speed_pct: f64,
    open_ms: f64,
) -> Option<Spike> {
    if !(speed_pct.is_finite() && (0.0..=100.0).contains(&speed_pct) && open_ms >= 0.0) {
        return None;
    }
    let residual =
        (speed_pct / 100.0) * (1.0 / 3.0_f64.sqrt()) * (-(open_ms / 1000.0) / ROTOR_TAU_S).exp();
    let hot = MotorData {
        locked_current_ratio: motor.locked_current_ratio * (1.0 + residual),
        ..*motor
    };
    let o = start::evaluate(supply, &hot, Method::Dol, limits)?;
    Some(Spike {
        residual,
        closed: false,
        line_a: o.line_a,
        line_x_in: o.line_x_in,
        bus_pct: o.bus_pct,
        dip_pct: o.dip_pct,
    })
}

/// The worst current of a closed-transition changeover at `speed_pct` of synchronous speed with
/// transition resistors of `resistor_pu` times the locked-rotor impedance: the larger of the step
/// onto the delta winding in series with the resistors and the step when they are shorted.
pub fn closed_transition(
    supply: &Supply,
    motor: &MotorData,
    d: &Dynamics,
    limits: &Limits,
    speed_pct: f64,
    resistor_pu: f64,
) -> Option<Spike> {
    if !(speed_pct.is_finite() && (0.0..=100.0).contains(&speed_pct))
        || !(resistor_pu.is_finite() && resistor_pu >= 0.0)
    {
        return None;
    }
    let curve = Curve::new(motor, d);
    let s = 1.0 - speed_pct / 100.0;
    let x_s = curve.current_x(s);
    let cos_s = curve.cos(s).clamp(0.05, 1.0);
    // Per unit of the locked-rotor impedance: the motor at slip s is ilr / x_s of it, at the
    // angle of its power factor there, and the resistors add real resistance.
    let zm = motor.locked_current_ratio / x_s.max(1e-6);
    let (re, im) = (zm * cos_s + resistor_pu, zm * (1.0 - cos_s * cos_s).sqrt());
    let z_abs = (re * re + im * im).sqrt();
    // Current of the winding in series with the resistors, as a multiple of rated.
    let through_resistors = MotorData {
        locked_current_ratio: motor.locked_current_ratio / z_abs,
        locked_cos_phi: (re / z_abs).clamp(0.05, 1.0),
        ..*motor
    };
    let shorted = MotorData {
        locked_current_ratio: x_s,
        locked_cos_phi: cos_s,
        ..*motor
    };
    let a = start::evaluate(supply, &through_resistors, Method::Dol, limits)?;
    let b = start::evaluate(supply, &shorted, Method::Dol, limits)?;
    let o = if a.line_a >= b.line_a { a } else { b };
    Some(Spike {
        residual: 0.0,
        closed: true,
        line_a: o.line_a,
        line_x_in: o.line_x_in,
        bus_pct: o.bus_pct,
        dip_pct: o.dip_pct,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::short_circuit::Impedance;

    fn supply(source_ohm: f64) -> Supply {
        Supply {
            un: 400.0,
            source: Impedance {
                r: source_ohm * 0.2,
                x: source_ohm,
            },
            feeder: Impedance::default(),
            running_a: 0.0,
            running_cos: 0.85,
        }
    }

    fn motor() -> MotorData {
        MotorData::typical(14.5, 7.5)
    }

    fn dynamics() -> Dynamics {
        Dynamics {
            judged: true,
            ..Dynamics::typical(7.5)
        }
    }

    fn run(s: &Supply, d: &Dynamics, m: Method) -> Run {
        simulate(s, &motor(), d, m, &Limits::DEFAULT).unwrap()
    }

    /// Textbook: starting an induction motor without load, the rotor dissipates exactly the
    /// kinetic energy it gains, J w_sync^2 / 2, whatever the torque curve or the voltage.
    #[test]
    fn the_rotor_loss_of_a_no_load_start_is_the_kinetic_energy() {
        let d = Dynamics {
            breakaway: 0.0,
            judged: true,
            ..Dynamics::typical(7.5)
        };
        let w = d.sync_rpm * std::f64::consts::TAU / 60.0;
        let n_end = 1.0 - 1.5 * d.rated_slip();
        // The run stops at n_end: the energy up to there is J w^2 (n_end - n_end^2 / 2).
        let expect = d.inertia_kgm2 * w * w * (n_end - 0.5 * n_end * n_end);
        for (name, m, source) in [
            ("dol", Method::Dol, 0.001),
            ("dol on a weak supply", Method::Dol, 0.25),
            ("star-delta", Method::StarDelta, 0.001),
            (
                "autotransformer",
                Method::Autotransformer { tap: 0.65 },
                0.001,
            ),
        ] {
            let r = run(&supply(source), &d, m);
            assert!(r.reached, "{name}");
            let err = (r.rotor_energy_j - expect).abs() / expect;
            assert!(err < 0.01, "{name}: {} J vs {expect} J", r.rotor_energy_j);
        }
    }

    #[test]
    fn a_load_adds_to_the_rotor_loss() {
        let free = Dynamics {
            breakaway: 0.0,
            ..dynamics()
        };
        let loaded = Dynamics {
            breakaway: 0.5,
            ..dynamics()
        };
        let a = run(&supply(0.001), &free, Method::Dol).rotor_energy_j;
        let b = run(&supply(0.001), &loaded, Method::Dol).rotor_energy_j;
        assert!(b > a * 1.2, "{a} -> {b}");
    }

    #[test]
    fn a_drive_start_has_no_slip_loss_but_the_winding_current_counts() {
        let r = run(
            &supply(0.001),
            &dynamics(),
            Method::Drive { line_x_in: 1.1 },
        );
        assert_eq!(r.rotor_energy_j, 0.0);
        assert!(r.winding_pu2_s > 0.0);
    }

    #[test]
    fn a_closed_transition_has_no_residual_and_a_smaller_spike_than_an_open_one() {
        let d = dynamics();
        let weak = supply(0.12);
        let open = changeover_spike(&weak, &motor(), &Limits::DEFAULT, 85.0, 80.0).unwrap();
        let closed = closed_transition(
            &weak,
            &motor(),
            &d,
            &Limits::DEFAULT,
            85.0,
            DEFAULT_TRANSITION_PU,
        )
        .unwrap();
        assert!(closed.closed && !open.closed);
        assert_eq!(closed.residual, 0.0);
        assert!(closed.line_x_in < open.line_x_in, "{closed:?} vs {open:?}");
        assert!(closed.dip_pct < open.dip_pct);
        // It never goes below the plain delta current at that speed.
        assert!(closed.line_x_in > 1.0);
    }

    #[test]
    fn bigger_transition_resistors_cut_the_first_step_but_not_the_shorting_step() {
        let d = dynamics();
        let s = supply(0.05);
        let mut last = f64::MAX;
        for r in [0.0, 0.5, 2.0, 8.0] {
            let c = closed_transition(&s, &motor(), &d, &Limits::DEFAULT, 85.0, r).unwrap();
            assert!(c.line_x_in <= last + 1e-9, "{r}: {} vs {last}", c.line_x_in);
            last = c.line_x_in;
        }
        // With huge resistors the shorting step (delta current at that speed) is what is left.
        let huge = closed_transition(&s, &motor(), &d, &Limits::DEFAULT, 85.0, 1.0e3).unwrap();
        let curve = Curve::new(&motor(), &d);
        let expect = curve.current_x(0.15);
        assert!(
            (huge.line_x_in - expect).abs() / expect < 0.02,
            "{} vs {expect}",
            huge.line_x_in
        );
    }

    #[test]
    fn a_closed_transition_needs_sane_inputs() {
        let d = dynamics();
        assert!(
            closed_transition(&supply(0.05), &motor(), &d, &Limits::DEFAULT, 120.0, 0.5).is_none()
        );
        assert!(
            closed_transition(&supply(0.05), &motor(), &d, &Limits::DEFAULT, 85.0, -1.0).is_none()
        );
    }

    #[test]
    fn a_light_motor_on_a_stiff_supply_starts_in_a_fraction_of_a_second_to_seconds() {
        let r = run(&supply(0.001), &dynamics(), Method::Dol);
        assert!(r.reached);
        assert!((0.05..3.0).contains(&r.time_s), "{}", r.time_s);
    }

    #[test]
    fn a_weak_supply_takes_longer_than_a_stiff_one() {
        let stiff = run(&supply(0.001), &dynamics(), Method::Dol);
        let weak = run(&supply(0.25), &dynamics(), Method::Dol);
        assert!(weak.time_s > stiff.time_s * 1.1);
    }

    #[test]
    fn twice_the_inertia_takes_twice_as_long_and_heats_twice_as_much() {
        let a = run(&supply(0.001), &dynamics(), Method::Dol);
        let mut d = dynamics();
        d.inertia_kgm2 *= 2.0;
        let b = run(&supply(0.001), &d, Method::Dol);
        assert!((b.time_s / a.time_s - 2.0).abs() < 0.05);
        let (ha, hb) = (a.heat_ratio.unwrap(), b.heat_ratio.unwrap());
        assert!(hb > ha * 1.9 && hb < ha * 2.1, "{ha} {hb}");
    }

    #[test]
    fn star_delta_is_slower_and_switches_over_at_the_set_speed() {
        let dol = run(&supply(0.001), &dynamics(), Method::Dol);
        let sd = run(&supply(0.001), &dynamics(), Method::StarDelta);
        assert!(sd.time_s > dol.time_s);
        let at = sd.changeover_pct.unwrap();
        assert!((at - DEFAULT_CHANGEOVER_PCT).abs() < 1.0, "{at}");
        assert!(!sd.star_stalled);
    }

    #[test]
    fn star_delta_into_a_heavy_load_runs_out_of_torque_in_star() {
        let mut d = dynamics();
        d.breakaway = 0.9;
        let sd = run(&supply(0.001), &d, Method::StarDelta);
        assert!(sd.star_stalled);
        assert!(faults(&sd, &d).contains(&Fault::Stall));
        let dol = run(&supply(0.001), &d, Method::Dol);
        assert!(dol.reached && !dol.star_stalled);
    }

    #[test]
    fn a_load_the_motor_cannot_lift_stalls_and_is_flagged() {
        let mut d = dynamics();
        d.breakaway = 2.4;
        d.load = LoadKind::Constant;
        let r = run(&supply(0.001), &d, Method::Dol);
        assert!(!r.reached);
        assert!(faults(&r, &d).contains(&Fault::Stall));
    }

    #[test]
    fn a_long_start_is_flagged_for_heat_only_when_the_load_was_stated() {
        let mut d = dynamics();
        d.inertia_kgm2 *= 400.0;
        let r = run(&supply(0.001), &d, Method::Dol);
        assert!(r.heat_ratio.unwrap() > 1.0);
        assert!(faults(&r, &d).contains(&Fault::Heat));
        d.judged = false;
        assert!(faults(&r, &d).is_empty());
    }

    #[test]
    fn a_drive_has_no_slip_heat_and_a_soft_starter_takes_longer_than_dol() {
        let d = dynamics();
        let drive = run(
            &supply(0.001),
            &d,
            Method::Drive {
                line_x_in: Method::DEFAULT_DRIVE_LINE,
            },
        );
        assert!(drive.heat_ratio.is_none());
        let soft = run(
            &supply(0.001),
            &d,
            Method::Soft {
                limit_x_in: Method::DEFAULT_SOFT_LIMIT,
            },
        );
        let dol = run(&supply(0.001), &d, Method::Dol);
        assert!(soft.time_s > dol.time_s);
    }

    #[test]
    fn the_changeover_spike_is_above_the_locked_current_and_fades_with_the_open_time() {
        let s = supply(0.02);
        let m = motor();
        let fast = changeover_spike(&s, &m, &Limits::DEFAULT, 85.0, 20.0).unwrap();
        let slow = changeover_spike(&s, &m, &Limits::DEFAULT, 85.0, 400.0).unwrap();
        let dol = start::evaluate(&s, &m, Method::Dol, &Limits::DEFAULT).unwrap();
        assert!(fast.line_x_in > dol.line_x_in * 1.3);
        assert!(slow.line_x_in < fast.line_x_in);
        assert!(slow.line_x_in > dol.line_x_in);
        assert!(fast.dip_pct > dol.dip_pct);
    }

    #[test]
    fn the_spike_is_flagged_when_it_pulls_the_busbar_down_too_far() {
        let m = motor();
        let weak = changeover_spike(&supply(0.35), &m, &Limits::DEFAULT, 85.0, 50.0).unwrap();
        assert!(weak.faults(&Limits::DEFAULT).contains(&Fault::Spike));
        let stiff = changeover_spike(&supply(0.0005), &m, &Limits::DEFAULT, 85.0, 50.0).unwrap();
        assert!(stiff.faults(&Limits::DEFAULT).is_empty());
    }

    #[test]
    fn bad_inputs_give_nothing() {
        let mut d = dynamics();
        d.inertia_kgm2 = 0.0;
        assert!(simulate(&supply(0.01), &motor(), &d, Method::Dol, &Limits::DEFAULT).is_none());
        assert!(changeover_spike(&supply(0.01), &motor(), &Limits::DEFAULT, 120.0, 10.0).is_none());
    }
}
