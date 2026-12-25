//! Pumps running together on one pipe, sound or broken: what each one gives ([`share`]) and its
//! running record ([`PumpRun`]). A pit ([`super::pit`]) and a booster set ([`super::booster`]) both
//! step with it.

use super::hydraulics::System;

/// Flow back through a standing pump whose check valve does not close: the pump then resists like
/// `H = k_back Q^2` with `k_back` this many times the `k` of its own curve. At the design head about
/// 0.65 of the design flow comes back. Estimate: the usual order for a standing radial pump.
const BACK_RESISTANCE: f64 = 12.0;
/// A worn pump: share of its head without flow that is left, and how much steeper the curve falls
/// (water slips back past the worn rings). Estimate.
const WORN_HEAD: f64 = 0.88;
const WORN_SLIP: f64 = 1.5;
/// A blocked inlet lets a tenth of the flow through at the same head: a hundred times the resistance.
const BLOCKED: f64 = 100.0;
/// The winding of a submersible motor: how much warmer than the water it gets at the design load, K,
/// and in which time, s. Estimates for a small motor in class F.
const WINDING_RISE_K: f64 = 70.0;
const WINDING_TAU_S: f64 = 1200.0;
/// Heat of a motor that stands under voltage against the design load: six times the current.
const LOCKED_HEAT: f64 = 36.0;
/// Share of the cooling that is left with the motor above the water, and under a crust of grease.
const COOLING_DRY: f64 = 0.4;
const COOLING_CRUST: f64 = 0.2;
/// The thermostat in the winding opens here and closes again below, degrees C (common values).
pub const THERMOSTAT_OPENS_C: f64 = 130.0;
pub const THERMOSTAT_CLOSES_C: f64 = 100.0;

/// What is wrong with a pump.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Trouble {
    #[default]
    None,
    /// The impeller and its rings are worn.
    Worn,
    /// A rag or gravel before the inlet.
    Blocked,
    /// The impeller cannot turn; the motor stands under voltage.
    Jammed,
    /// The check valve behind the pump does not close.
    LeakyValve,
    /// The shaft seal lets water into the oil chamber.
    SealLeak,
    /// A crust of grease around the motor keeps its heat in.
    Crust,
}

impl Trouble {
    pub const ALL: [Trouble; 7] = [
        Trouble::None,
        Trouble::Worn,
        Trouble::Blocked,
        Trouble::Jammed,
        Trouble::LeakyValve,
        Trouble::SealLeak,
        Trouble::Crust,
    ];

    /// Whether only the monitoring of a submersible pump shows it.
    pub fn needs_monitoring(self) -> bool {
        matches!(self, Trouble::SealLeak | Trouble::Crust)
    }

    pub fn name(self) -> &'static str {
        match self {
            Trouble::None => "Works",
            Trouble::Worn => "Worn impeller",
            Trouble::Blocked => "Blocked inlet",
            Trouble::Jammed => "Jammed impeller",
            Trouble::LeakyValve => "Check valve stays open",
            Trouble::SealLeak => "Leaking shaft seal",
            Trouble::Crust => "Grease around the motor",
        }
    }

    /// How a station shows it.
    pub fn signs(self) -> &'static str {
        match self {
            Trouble::None => "Nothing is wrong with this pump.",
            Trouble::Worn => {
                "The pump runs and gives less than the others: it runs longer for the same water."
            }
            Trouble::Blocked => {
                "The pump runs, gives next to nothing and takes less power. The water stays until \
                 another pump comes to help."
            }
            Trouble::Jammed => {
                "The motor has voltage and does not turn. It draws its starting current until the \
                 motor protection trips."
            }
            Trouble::LeakyValve => {
                "Water runs back through this pump while it stands: the other pumps pump it round, \
                 and the pipe empties after every stop."
            }
            Trouble::SealLeak => {
                "Water comes into the oil behind the shaft seal. The pump goes on, and the leak \
                 sensor asks for a new seal before the motor gets wet."
            }
            Trouble::Crust => {
                "The motor loses its heat badly. After long runs the thermostat in its winding opens \
                 and stops the pump until it has cooled."
            }
        }
    }
}

/// A pump as the pipe sees it now: `H = head0 - k Q^2`, and backwards `H = head0 + back Q^2` when
/// nothing holds the water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    /// Head without flow at its speed, m; 0 when it stands.
    pub head0: f64,
    pub k: f64,
    pub back: Option<f64>,
}

impl Unit {
    /// A sound pump at this share of full speed.
    pub fn new(h0: f64, k: f64, speed: f64) -> Unit {
        Unit {
            head0: h0 * speed.max(0.0).powi(2),
            k,
            back: None,
        }
    }

    fn flow(&self, head: f64) -> f64 {
        if self.head0 > head {
            ((self.head0 - head) / self.k).sqrt()
        } else {
            self.back.map_or(0.0, |k| -((head - self.head0) / k).sqrt())
        }
    }
}

/// The flow of each pump into one pipe and the head they share. A flow below zero runs back through
/// the pump. `gives_back`: the pipe holds water that can run back when the pumps let it.
/// Bisection on the flow in the pipe.
pub fn share(units: &[Unit], sys: &System, gives_back: bool) -> (Vec<f64>, f64) {
    let each = |head: f64| -> Vec<f64> { units.iter().map(|u| u.flow(head)).collect() };
    let total = |head: f64| each(head).iter().sum::<f64>();
    let at_rest = total(sys.static_head_m);
    if at_rest == 0.0 {
        return (vec![0.0; units.len()], 0.0);
    }
    if at_rest < 0.0 && !gives_back {
        // Nothing reaches the end of the pipe: the running pumps only fill what runs back.
        let (mut lo, mut hi) = (0.0, sys.static_head_m);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if total(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let head = 0.5 * (lo + hi);
        return if head < 1e-6 {
            (vec![0.0; units.len()], 0.0)
        } else {
            (each(head), head)
        };
    }
    // The pipe resists either way.
    let pipe = |q: f64| sys.static_head_m + sys.loss_m(q.abs()) * q.signum();
    let (mut lo, mut hi) = (at_rest.min(0.0), at_rest.max(0.0));
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if total(pipe(mid)) > mid {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let head = pipe(0.5 * (lo + hi)).max(0.0);
    (each(head), head)
}

/// What sound pumps with this curve deliver into one pipe, each at its own share of full speed (0 is
/// standing still): the flow of each and the head they share. Every pump has a check valve, so a pump
/// too slow for the head gives nothing.
pub fn flows(h0: f64, k: f64, speeds: &[f64], sys: &System) -> (Vec<f64>, f64) {
    let units: Vec<Unit> = speeds.iter().map(|r| Unit::new(h0, k, *r)).collect();
    share(&units, sys, false)
}

/// One pump's running record.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PumpRun {
    /// Share of full speed now; 0 is standing still.
    pub speed: f64,
    /// Below zero: water runs back through it.
    pub flow_m3h: f64,
    pub hours: f64,
    /// Energy at the shaft, kWh.
    pub shaft_kwh: f64,
    /// Time it ran without water, s.
    pub dry_s: f64,
    /// When it started, s of process time.
    pub starts: Vec<f64>,
    pub trouble: Trouble,
    /// How much warmer than the water its winding is, K.
    pub winding_rise_k: f64,
    /// The thermostat in the winding is open.
    pub hot: bool,
    /// The motor has voltage, whether it turns or not.
    pub(super) fed: bool,
}

impl PumpRun {
    /// The same pump at rest: only what is broken stays.
    pub fn at_rest(&self) -> PumpRun {
        PumpRun {
            trouble: self.trouble,
            ..PumpRun::default()
        }
    }

    /// Takes over the speed its motor asks for, at `now_s`. A jammed pump stands.
    pub fn drive(&mut self, speed: f64, now_s: f64) {
        self.fed = speed > 0.0;
        let speed = match self.trouble {
            Trouble::Jammed => 0.0,
            _ => speed.clamp(0.0, 1.2),
        };
        if speed > 0.0 && self.speed <= 0.0 {
            self.starts.push(now_s);
        }
        self.speed = speed;
    }

    /// The pump on the pipe, from the curve of a sound one. `wet`: it has water at its inlet.
    pub fn unit(&self, h0: f64, k: f64, wet: bool) -> Unit {
        let mut unit = Unit::new(h0, k, if wet { self.speed } else { 0.0 });
        match self.trouble {
            Trouble::None | Trouble::Jammed | Trouble::SealLeak | Trouble::Crust => {}
            Trouble::Worn => {
                unit.head0 *= WORN_HEAD;
                unit.k *= WORN_SLIP;
            }
            Trouble::Blocked => unit.k *= BLOCKED,
            Trouble::LeakyValve => unit.back = Some(BACK_RESISTANCE * k),
        }
        unit
    }

    /// Whether the leak sensor in the oil chamber reports water.
    pub fn leaks(&self) -> bool {
        self.trouble == Trouble::SealLeak
    }

    /// The winding warms with the square of the load and cools to the water, or badly to the air.
    fn heat(&mut self, dt_s: f64, wet: bool, water_c: f64, load: f64) {
        let mut cooling = if wet { 1.0 } else { COOLING_DRY };
        if self.trouble == Trouble::Crust {
            cooling *= COOLING_CRUST;
        }
        let heat = match (self.fed, self.speed > 0.0) {
            (false, _) => 0.0,
            (true, false) => LOCKED_HEAT,
            (true, true) => load * load,
        };
        let ends_at = WINDING_RISE_K * heat / cooling;
        let left = (-dt_s * cooling / WINDING_TAU_S).exp();
        self.winding_rise_k = ends_at + (self.winding_rise_k - ends_at) * left;
        let limit = if self.hot {
            THERMOSTAT_CLOSES_C
        } else {
            THERMOSTAT_OPENS_C
        };
        self.hot = water_c + self.winding_rise_k >= limit;
    }

    /// Writes down a step of `dt_s` seconds at this flow. `shaft_kw`: the power for a flow and speed,
    /// `design_kw` at the design point.
    pub fn record(
        &mut self,
        flow_m3h: f64,
        dt_s: f64,
        wet: bool,
        water_c: f64,
        design_kw: f64,
        shaft_kw: impl Fn(f64, f64) -> f64,
    ) {
        self.flow_m3h = flow_m3h;
        self.heat(
            dt_s,
            wet,
            water_c,
            shaft_kw(flow_m3h.max(0.0), self.speed) / design_kw,
        );
        if self.speed <= 0.0 {
            return;
        }
        let hours = dt_s / 3600.0;
        self.hours += hours;
        if wet {
            self.shaft_kwh += shaft_kw(flow_m3h.max(0.0), self.speed) * hours;
        } else {
            self.dry_s += dt_s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::hydraulics::{Fluid, PumpCurve};
    use super::*;

    const DUTY: (f64, f64) = (36.0, 15.0);

    fn sys() -> System {
        System {
            static_head_m: 12.0,
            length_m: 120.0,
            diameter_mm: 100.0,
            roughness_mm: 0.046,
            minor_k: 8.0,
            temp_c: 15.0,
            fluid: Fluid::Water,
        }
    }

    fn pump(trouble: Trouble, speed: f64) -> Unit {
        let PumpCurve::Quadratic { h0, k } = PumpCurve::planning(DUTY.0, DUTY.1) else {
            unreachable!()
        };
        let mut run = PumpRun {
            trouble,
            ..PumpRun::default()
        };
        run.drive(speed, 0.0);
        run.unit(h0, k, true)
    }

    fn alone(trouble: Trouble) -> f64 {
        share(&[pump(trouble, 1.0)], &sys(), true).0[0]
    }

    #[test]
    fn every_broken_pump_gives_less_than_a_sound_one() {
        let sound = alone(Trouble::None);
        let worn = alone(Trouble::Worn);
        assert!(
            worn > 0.3 * sound && worn < 0.8 * sound,
            "{worn} of {sound}"
        );
        let blocked = alone(Trouble::Blocked);
        assert!(blocked > 0.0 && blocked < 0.15 * sound, "{blocked}");
        assert_eq!(alone(Trouble::Jammed), 0.0);
        // The valve of a pump that runs has nothing to hold.
        assert!((alone(Trouble::LeakyValve) - sound).abs() < 1e-9);
    }

    #[test]
    fn a_standing_pump_with_an_open_valve_takes_part_of_the_water() {
        let units = [pump(Trouble::None, 1.0), pump(Trouble::LeakyValve, 0.0)];
        let (each, head) = share(&units, &sys(), true);
        let sound = alone(Trouble::None);
        assert!(each[1] < 0.0 && each[0] > sound, "{each:?}");
        let out = each[0] + each[1];
        assert!(out < 0.7 * sound, "{out} of {sound}");
        // What the pumps give together is what the pipe takes at that head, forwards or back.
        let pipe = sys().static_head_m + sys().loss_m(out.abs()) * out.signum();
        assert!((pipe - head).abs() < 1e-6);
    }

    #[test]
    fn the_pipe_runs_empty_and_then_nothing_flows() {
        let standing = [pump(Trouble::LeakyValve, 0.0)];
        let (each, head) = share(&standing, &sys(), true);
        assert!(each[0] < -0.3 * DUTY.0 && head < 12.0, "{each:?} {head}");
        assert_eq!(share(&standing, &sys(), false).0, vec![0.0]);
        // With a closed valve it stays full.
        assert_eq!(share(&[pump(Trouble::None, 0.0)], &sys(), true).0[0], 0.0);
    }

    #[test]
    fn a_weak_pump_pumps_round_through_the_open_valve() {
        let units = [pump(Trouble::Blocked, 1.0), pump(Trouble::LeakyValve, 0.0)];
        let (each, head) = share(&units, &sys(), false);
        assert!(
            (each[0] + each[1]).abs() < 1e-6 && each[0] > 0.0,
            "{each:?}"
        );
        assert!(head > 0.0 && head < 12.0);
    }

    /// A pump at its design load for this many hours, in water of 15 degrees.
    fn hours(run: &mut PumpRun, speed: f64, hours: f64) {
        for _ in 0..(hours * 360.0) as usize {
            run.drive(speed, 0.0);
            run.record(36.0, 10.0, true, 15.0, 2.0, |_, _| 2.0);
        }
    }

    #[test]
    fn only_a_motor_that_keeps_its_heat_opens_its_thermostat() {
        let mut sound = PumpRun::default();
        hours(&mut sound, 1.0, 5.0);
        assert!((sound.winding_rise_k - 70.0).abs() < 0.01 && !sound.hot);
        let mut crust = PumpRun {
            trouble: Trouble::Crust,
            ..PumpRun::default()
        };
        hours(&mut crust, 1.0, 1.0);
        assert!(crust.hot, "{}", crust.winding_rise_k);
        // It closes again thirty degrees lower, not at once.
        hours(&mut crust, 0.0, 0.1);
        assert!(crust.hot);
        hours(&mut crust, 0.0, 2.0);
        assert!(!crust.hot);
    }

    #[test]
    fn a_jammed_motor_is_hot_within_two_minutes() {
        let mut run = PumpRun {
            trouble: Trouble::Jammed,
            ..PumpRun::default()
        };
        hours(&mut run, 1.0, 0.01);
        assert!(!run.hot);
        hours(&mut run, 1.0, 1.0 / 30.0);
        assert!(run.hot && run.shaft_kwh == 0.0);
    }
}
