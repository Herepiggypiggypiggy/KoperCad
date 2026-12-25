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
}

impl Trouble {
    pub const ALL: [Trouble; 5] = [
        Trouble::None,
        Trouble::Worn,
        Trouble::Blocked,
        Trouble::Jammed,
        Trouble::LeakyValve,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Trouble::None => "Works",
            Trouble::Worn => "Worn impeller",
            Trouble::Blocked => "Blocked inlet",
            Trouble::Jammed => "Jammed impeller",
            Trouble::LeakyValve => "Check valve stays open",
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
            Trouble::None | Trouble::Jammed => {}
            Trouble::Worn => {
                unit.head0 *= WORN_HEAD;
                unit.k *= WORN_SLIP;
            }
            Trouble::Blocked => unit.k *= BLOCKED,
            Trouble::LeakyValve => unit.back = Some(BACK_RESISTANCE * k),
        }
        unit
    }

    /// Writes down a step of `dt_s` seconds at this flow. `shaft_kw`: the power for a flow and speed.
    pub fn record(
        &mut self,
        flow_m3h: f64,
        dt_s: f64,
        wet: bool,
        shaft_kw: impl Fn(f64, f64) -> f64,
    ) {
        self.flow_m3h = flow_m3h;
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
}
