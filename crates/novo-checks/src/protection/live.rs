//! Protective devices that act in time while the circuit runs (the live view).
//!
//! The curves in [`curves`](super::curves) say how long a device takes at a constant current.
//! A running circuit does not hold the current constant: a motor warms an overload relay for
//! minutes, a breaker that carried 1.3 times its rating for an hour is closer to tripping than
//! one that was cold, a fault arrives while that is going on. This module follows that with
//! three kinds of guard, each with a state that lives between frames:
//!
//! * a **curve guard** (miniature breaker, motor protection breaker's magnetic part, fuse):
//!   cumulative damage by Miner's rule over the time-current band of the device, cooling
//!   with a time constant when the current is low;
//! * a **thermal overload relay** (the overload relay, the thermal part of a motor protection
//!   breaker): a first-order bimetal model calibrated so a cold relay trips at `class` seconds
//!   at 7.2 times its setting, cooling slower than it heats, and a manual reset that only works
//!   once the strip has cooled;
//! * a **residual current device** (RCD, the residual part of an RCBO): trips on the vector
//!   sum of the currents through its poles, which is what an earth leak downstream carries.
//!
//! What each value rests on (the program says so in the Live card too):
//!
//! | Value | Basis |
//! | --- | --- |
//! | MCB B/C/D bands, 1.13/1.45/2.55 In points | IEC 60898-1 Table 7, from the reading notes (held) |
//! | Overload relay class time at 7.2 Ir, first-order heating | physics of a bimetal strip, calibrated to the class time; IEC 60947-4-1 is **not held**, the 1.05/1.2/1.5 Ir band points of the curve library are not checked against the norm |
//! | Relay cooling 2.5 times slower than heating, reset below 75 % of the trip state | estimate (typical bimetal behaviour), listed in the card |
//! | RCD trips between 50 % and 100 % of `IΔn` | typical data-sheet values; IEC 61008-1 / 61009-1 are **not held** |
//! | RCD maximum break times 0.3 s at `IΔn`, 0.15 s at 2 `IΔn`, 0.04 s at 5 `IΔn`; selective type 0.5/0.2/0.15 s and at least 0.13 s | typical data-sheet values, not read from the norm; shown as estimates |
//! | Earth loop impedance | the circuit's calculated loop ([`earth_fault`](super::earth_fault)) when its data is complete |
//! | Loop without that data, and fault resistance | project values (`plant.earth_loop_ohm`) or a stated default per earthing system (estimate) |
//! | 30 mA as additional protection, `RA x IΔn <= 50 V`, disconnection times | NEN 1010 411.3, 415.1 (held, summary `nen-1010-ch41-43.md`) |
//!
//! Nothing here is a type test of a real device: it rehearses what the drawing would do, with
//! the tolerances of a band as a choice ([`Spread`]).

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    DeviceId, Endpoint, NetId, Netlist, PotentialKind, Project, SymbolId, SymbolInstance,
    SymbolRole,
};
use novo_sim::PoleState;
use novo_sim::analog::Complex;
use novo_sim::network::Analysis;
use novo_sim::protection::{Band, TripModel};

use super::curves::{McbCurve, RelayClass, TripCurve};
use super::model::{DeviceType, Study, lookup, number, text};

/// Where in the tolerance band of every device a run places its trips.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread(pub f64);

impl Spread {
    /// The earliest the devices may trip (does anything trip that must not?).
    pub const FAST: Spread = Spread(0.0);
    /// The middle of the band.
    pub const TYPICAL: Spread = Spread(0.5);
    /// The latest the devices may take (is the cable still protected?).
    pub const SLOW: Spread = Spread(1.0);

    fn fraction(self) -> f64 {
        self.0.clamp(0.0, 1.0)
    }

    pub fn label(self) -> &'static str {
        if self.0 <= 0.0 {
            "fast edge"
        } else if self.0 >= 1.0 {
            "slow edge"
        } else {
            "typical"
        }
    }
}

impl TripModel for TripCurve {
    fn trip_time_range(&self, i: f64) -> (f64, f64) {
        TripCurve::trip_time_range(self, i).unwrap_or((f64::INFINITY, f64::INFINITY))
    }
}

/// Why a device opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// Sustained overcurrent: the thermal part (a relay, a breaker's bimetal).
    Overload,
    /// Overcurrent above the magnetic limit (short circuit, earth fault with a stiff loop).
    Magnetic,
    /// A residual current at or above the device's trip current.
    Residual,
    /// The test button.
    Test,
    /// A current far above a motor's starting current through an overload relay. The relay
    /// opens its contactor, but it is no short-circuit protection: a fuse or a breaker has to
    /// clear such a fault, and none acted first.
    FaultThroughRelay,
}

/// Times its setting above which the current through an overload relay is a fault, not an
/// overload: a motor starts at 6 to 10 times its rated current.
pub const RELAY_FAULT_MULTIPLE: f64 = 12.0;

impl Cause {
    pub fn label(self) -> &'static str {
        match self {
            Cause::Overload => "overload (thermal)",
            Cause::Magnetic => "short circuit (magnetic)",
            Cause::Residual => "residual current",
            Cause::Test => "test button",
            Cause::FaultThroughRelay => {
                "fault current through an overload relay, which is no short-circuit protection"
            }
        }
    }
}

/// One trip.
#[derive(Debug, Clone, PartialEq)]
pub struct Trip {
    pub cause: Cause,
    /// Bench seconds when it opened.
    pub at_s: f64,
    /// The current that did it (line current, or the residual current), A.
    pub current_a: f64,
}

/// What a guard is, for the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardKind {
    Breaker,
    Fuse,
    MotorBreaker,
    OverloadRelay,
    Rcd,
    Rcbo,
}

impl GuardKind {
    pub fn label(self) -> &'static str {
        match self {
            GuardKind::Breaker => "Miniature breaker",
            GuardKind::Fuse => "Fuse",
            GuardKind::MotorBreaker => "Motor protection breaker",
            GuardKind::OverloadRelay => "Overload relay",
            GuardKind::Rcd => "Residual current device",
            GuardKind::Rcbo => "RCBO",
        }
    }
}

// ---------------------------------------------------------------- thermal relay

/// Ratio of the strip state at which the relay trips: `1.05²` (the 105 % of the setting a
/// relay holds at).
pub const TRIP_STATE: f64 = 1.05 * 1.05;
/// The multiple of the setting at which the class time is stated.
pub const CLASS_MULTIPLE: f64 = 7.2;
/// How much slower the strip cools than it heats (estimate).
pub const COOLING_FACTOR: f64 = 2.5;
/// The strip must be below this fraction of the trip state before the relay can be reset
/// (estimate).
pub const RESET_BELOW: f64 = 0.75;

/// A thermal overload relay: a first-order model of the bimetal strip.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermalRelay {
    setting_a: f64,
    class: RelayClass,
    tau_s: f64,
    /// Strip state: the square of the current ratio it is heading for.
    state: f64,
}

impl ThermalRelay {
    /// A relay set to `setting_a` of the given class, cold.
    pub fn new(setting_a: f64, class: RelayClass) -> ThermalRelay {
        let class_s = match class {
            RelayClass::C10A => 10.0,
            RelayClass::C10 => 10.0,
            RelayClass::C20 => 20.0,
            RelayClass::C30 => 30.0,
        };
        // A cold strip at 7.2 times the setting reaches the trip state at the class time.
        let tau = -class_s / (1.0 - TRIP_STATE / (CLASS_MULTIPLE * CLASS_MULTIPLE)).ln();
        ThermalRelay {
            setting_a,
            class,
            tau_s: tau,
            state: 0.0,
        }
    }

    pub fn setting_a(&self) -> f64 {
        self.setting_a
    }

    pub fn class(&self) -> RelayClass {
        self.class
    }

    /// Heating time constant, s.
    pub fn tau_s(&self) -> f64 {
        self.tau_s
    }

    /// Strip heat as a fraction of the trip state (1 trips).
    pub fn load(&self) -> f64 {
        self.state / TRIP_STATE
    }

    /// Sets the strip heat as a fraction of the trip state (a relay that has carried its rated
    /// current for hours stands at about 0.9).
    pub fn set_load(&mut self, load: f64) {
        self.state = load.max(0.0) * TRIP_STATE;
    }

    fn tau_for(&self, target: f64) -> f64 {
        if target < self.state {
            self.tau_s * COOLING_FACTOR
        } else {
            self.tau_s
        }
    }

    /// Seconds until it trips at a constant current `i_a` from the present heat; infinite when
    /// it never does.
    pub fn time_to_trip(&self, i_a: f64) -> f64 {
        let ratio = i_a / self.setting_a;
        let target = ratio * ratio;
        if target <= TRIP_STATE || self.state >= TRIP_STATE {
            return if self.state >= TRIP_STATE {
                0.0
            } else {
                f64::INFINITY
            };
        }
        -self.tau_s * ((target - TRIP_STATE) / (target - self.state)).ln()
    }

    /// Time to trip from cold at a multiple of the setting (the class curve), s.
    pub fn cold_trip_time(&self, multiple: f64) -> f64 {
        let mut cold = self.clone();
        cold.state = 0.0;
        cold.time_to_trip(multiple * self.setting_a)
    }

    /// Lets `dt` seconds pass at a constant current. Heat never goes beyond the trip state:
    /// the caller trips the device when [`Self::time_to_trip`] has run out.
    pub fn advance(&mut self, i_a: f64, dt: f64) {
        let ratio = i_a / self.setting_a;
        let target = ratio * ratio;
        let tau = self.tau_for(target);
        self.state = target + (self.state - target) * (-dt / tau).exp();
        self.state = self.state.min(TRIP_STATE);
    }

    /// Whether a manual reset takes: the strip has cooled enough.
    pub fn can_reset(&self) -> bool {
        self.load() <= RESET_BELOW
    }

    /// Lets the strip cool completely (a long wait).
    pub fn cool_down(&mut self) {
        self.state = 0.0;
    }
}

// ---------------------------------------------------------------- residual current device

/// The kind of residual current a device detects (IEC 60755 names, as printed on a device).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RcdType {
    /// Sinusoidal alternating residual current only.
    Ac,
    /// Also pulsating direct current.
    A,
    /// Also composite waveforms of single-phase loads with drives.
    F,
    /// Also smooth direct current.
    B,
}

impl RcdType {
    pub fn parse(text: &str) -> Option<RcdType> {
        match text.trim().to_ascii_uppercase().as_str() {
            "AC" => Some(RcdType::Ac),
            "A" => Some(RcdType::A),
            "F" => Some(RcdType::F),
            "B" => Some(RcdType::B),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RcdType::Ac => "AC",
            RcdType::A => "A",
            RcdType::F => "F",
            RcdType::B => "B",
        }
    }
}

/// A residual current device with its trip behaviour (all times are typical data-sheet
/// values, not read from IEC 61008-1 / 61009-1).
#[derive(Debug, Clone, PartialEq)]
pub struct Rcd {
    /// Rated residual operating current `IΔn`, A.
    pub idn_a: f64,
    pub kind: RcdType,
    /// Selective (time-delayed, "S") type.
    pub selective: bool,
    /// Damage so far (fraction of the time to trip; 1 trips).
    damage: f64,
}

/// A fraction of the break time that the fast edge of the band takes (estimate).
const RCD_FAST_FRACTION: f64 = 0.3;
/// The shortest a selective type waits before it may trip, s (estimate).
const RCD_SELECTIVE_NO_TRIP_S: f64 = 0.13;

impl Rcd {
    pub fn new(idn_a: f64, kind: RcdType, selective: bool) -> Rcd {
        Rcd {
            idn_a,
            kind,
            selective,
            damage: 0.0,
        }
    }

    /// What the device trips on: the alternating residual current, plus the direct part for
    /// type B (a type A or AC device does not see a smooth direct residual current).
    pub fn detected_a(&self, ac_a: f64, dc_a: f64) -> f64 {
        match self.kind {
            RcdType::B => (ac_a * ac_a + dc_a * dc_a).sqrt(),
            _ => ac_a,
        }
    }

    /// The residual current from which it trips, A: 50 % of `IΔn` at the fast edge of the
    /// band, 100 % at the slow edge.
    pub fn pickup_a(&self, spread: Spread) -> f64 {
        self.idn_a * (0.5 + 0.5 * spread.fraction())
    }

    /// The longest break time at a residual current, s (the data-sheet figure); infinite
    /// below `IΔn`.
    pub fn max_break_s(&self, residual_a: f64) -> f64 {
        let m = residual_a / self.idn_a;
        // (multiple of IΔn, maximum break time s), joined straight in log-log space.
        let pts: [(f64, f64); 3] = if self.selective {
            [(1.0, 0.5), (2.0, 0.2), (5.0, 0.15)]
        } else {
            [(1.0, 0.3), (2.0, 0.15), (5.0, 0.04)]
        };
        if m >= pts[2].0 {
            return pts[2].1;
        }
        if m <= pts[0].0 {
            // Between the pickup and `IΔn` the device is slower than at `IΔn`: continue the
            // line of the first segment, never beyond the first-point time times four.
            let slope = (pts[1].1.ln() - pts[0].1.ln()) / (pts[1].0.ln() - pts[0].0.ln());
            let t = pts[0].1 * (m.max(0.1).ln() * slope).exp();
            return t.min(pts[0].1 * 4.0);
        }
        let (a, b) = if m < pts[1].0 {
            (pts[0], pts[1])
        } else {
            (pts[1], pts[2])
        };
        let f = (m.ln() - a.0.ln()) / (b.0.ln() - a.0.ln());
        (a.1.ln() + f * (b.1.ln() - a.1.ln())).exp()
    }

    /// Break time at a residual current for the band: between a fraction of the maximum (fast
    /// edge) and the maximum (slow edge); a selective type never below its no-trip time.
    pub fn break_s(&self, residual_a: f64, spread: Spread) -> f64 {
        let max = self.max_break_s(residual_a);
        let t = max * RCD_FAST_FRACTION.powf(1.0 - spread.fraction());
        if self.selective {
            t.max(RCD_SELECTIVE_NO_TRIP_S)
        } else {
            t
        }
    }

    /// Seconds until it trips at a constant residual current from the damage so far;
    /// infinite below the pickup.
    pub fn time_to_trip(&self, residual_a: f64, spread: Spread) -> f64 {
        if residual_a < self.pickup_a(spread) {
            return f64::INFINITY;
        }
        ((1.0 - self.damage) * self.break_s(residual_a, spread)).max(0.0)
    }

    /// Lets `dt` seconds pass at a constant residual current. Below the pickup the damage is
    /// gone at once (the release does not remember).
    pub fn advance(&mut self, residual_a: f64, dt: f64, spread: Spread) {
        if residual_a < self.pickup_a(spread) {
            self.damage = 0.0;
        } else {
            self.damage = (self.damage + dt / self.break_s(residual_a, spread)).min(1.0);
        }
    }
}

// ---------------------------------------------------------------- curve guard

/// Seconds a cooled-down breaker needs to lose most of its heat (estimate, the value the
/// time-current simulation uses too).
pub const CURVE_COOL_TAU_S: f64 = 600.0;

#[derive(Debug, Clone)]
struct CurveGuard {
    curve: TripCurve,
    /// Fraction of the thermal life used (1 trips).
    heat: f64,
    /// Only the magnetic zone counts (a motor protection breaker whose thermal part is a
    /// relay).
    magnetic_only: bool,
    /// Lowest current of the instantaneous range, A.
    magnetic_from_a: f64,
}

impl CurveGuard {
    fn time(&self, i: f64, spread: Spread) -> f64 {
        if self.magnetic_only && i < self.magnetic_from_a {
            return f64::INFINITY;
        }
        Band::At(spread.fraction()).time(&self.curve, i)
    }

    fn time_to_trip(&self, i: f64, spread: Spread) -> f64 {
        let t = self.time(i, spread);
        if t.is_finite() {
            ((1.0 - self.heat) * t).max(0.0)
        } else {
            f64::INFINITY
        }
    }

    fn advance(&mut self, i: f64, dt: f64, spread: Spread) {
        let t = self.time(i, spread);
        if t.is_finite() && t > 0.0 {
            self.heat = (self.heat + dt / t).min(1.0);
        } else {
            self.heat *= (-dt / CURVE_COOL_TAU_S).exp();
        }
    }

    /// Magnetic when the current is in the instantaneous range.
    fn cause(&self, i: f64) -> Cause {
        match self.curve.instantaneous {
            Some(inst) if i >= inst.lo * self.curve.rated_a => Cause::Magnetic,
            _ => Cause::Overload,
        }
    }
}

// ---------------------------------------------------------------- the bench

/// What a guard is told about the circuit each step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Flow {
    /// The highest line current through one of its poles, A (rms).
    pub line_a: f64,
    /// Alternating residual current (vector sum over the poles), A.
    pub residual_ac_a: f64,
    /// Direct residual current, A.
    pub residual_dc_a: f64,
    /// The line side carries a potential (the test button needs it).
    pub line_live: bool,
}

/// One protective device of the project with its state.
#[derive(Debug, Clone)]
pub struct Guard {
    pub id: DeviceId,
    pub tag: String,
    pub kind: GuardKind,
    /// The symbols that draw the device (the poles live there).
    pub symbols: Vec<SymbolId>,
    /// `(pole group index, line pin, load pin)` of every switched pole of every symbol.
    pub poles: Vec<(SymbolId, usize, u16, u16)>,
    /// Rated current (the number printed on it), A.
    pub rated_a: Option<f64>,
    curve: Option<CurveGuard>,
    relay: Option<ThermalRelay>,
    pub rcd: Option<Rcd>,
    /// The test button is held down.
    pub test_down: bool,
    pub tripped: Option<Trip>,
    /// What the project did not say and the program assumed, in plain words.
    pub assumed: Vec<String>,
    /// The last flow it was given (for the card).
    pub last: Flow,
}

impl Guard {
    /// Strip heat of a relay or heat of the breaker's thermal element, 0..=1.
    pub fn heat(&self) -> Option<f64> {
        self.relay
            .as_ref()
            .map(ThermalRelay::load)
            .or_else(|| self.curve.as_ref().map(|c| c.heat))
    }

    pub fn relay(&self) -> Option<&ThermalRelay> {
        self.relay.as_ref()
    }

    /// The residual current the device trips on now, A (for the card), with its pickup.
    pub fn residual_a(&self) -> Option<(f64, f64)> {
        let rcd = self.rcd.as_ref()?;
        Some((
            rcd.detected_a(self.last.residual_ac_a, self.last.residual_dc_a),
            rcd.idn_a,
        ))
    }

    fn residual_with_test(&self, flow: &Flow) -> f64 {
        let Some(rcd) = &self.rcd else {
            return 0.0;
        };
        let mut r = rcd.detected_a(flow.residual_ac_a, flow.residual_dc_a);
        if self.test_down && flow.line_live {
            // The test circuit leaks the rated residual current through a resistor.
            r = r.max(rcd.idn_a);
        }
        r
    }

    /// Seconds until the first of its parts trips at this flow, with the cause.
    fn next_trip(&self, flow: &Flow, spread: Spread) -> Option<(f64, Cause, f64)> {
        let mut best: Option<(f64, Cause, f64)> = None;
        let mut offer = |t: f64, cause: Cause, i: f64| {
            if t.is_finite() && best.is_none_or(|b| t < b.0) {
                best = Some((t, cause, i));
            }
        };
        if let Some(c) = &self.curve {
            offer(
                c.time_to_trip(flow.line_a, spread),
                c.cause(flow.line_a),
                flow.line_a,
            );
        }
        if let Some(r) = &self.relay {
            let cause = if self.kind == GuardKind::OverloadRelay
                && flow.line_a > RELAY_FAULT_MULTIPLE * r.setting_a()
            {
                Cause::FaultThroughRelay
            } else {
                Cause::Overload
            };
            offer(r.time_to_trip(flow.line_a), cause, flow.line_a);
        }
        if let Some(r) = &self.rcd {
            let res = self.residual_with_test(flow);
            let cause =
                if self.test_down && res <= r.idn_a * 1.0000001 && flow.residual_ac_a < r.idn_a {
                    Cause::Test
                } else {
                    Cause::Residual
                };
            offer(r.time_to_trip(res, spread), cause, res);
        }
        best
    }

    fn advance(&mut self, flow: &Flow, dt: f64, spread: Spread) {
        let res = self.residual_with_test(flow);
        if let Some(c) = &mut self.curve {
            c.advance(flow.line_a, dt, spread);
        }
        if let Some(r) = &mut self.relay {
            r.advance(flow.line_a, dt);
        }
        if let Some(r) = &mut self.rcd {
            r.advance(res, dt, spread);
        }
        self.last = *flow;
    }
}

/// What a step did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StepResult {
    /// Seconds of the step that were used: less than asked when a device tripped.
    pub used_s: f64,
    /// The devices that opened, in the order they did.
    pub trips: Vec<DeviceId>,
}

/// The protective devices of a project and their state.
#[derive(Debug, Clone, Default)]
pub struct Bench {
    pub guards: Vec<Guard>,
    /// Seconds the bench has run.
    pub clock_s: f64,
    /// Protective devices on the pages that cannot be modelled (tag, reason).
    pub not_modelled: Vec<(String, String)>,
    /// The calculated earth fault loop at each pin that has one, ohm
    /// ([`earth_fault::loops`](super::earth_fault::loops)).
    pub loops: BTreeMap<Endpoint, f64>,
}

/// A problem that is not a guard's own: shown once above the list.
pub fn is_protection_symbol(symbol: &SymbolInstance) -> Option<&str> {
    let key = symbol.symbol.0.as_str();
    if !key.contains("/protection/") {
        return None;
    }
    key.rsplit('/').next()
}

fn relay_class(project: &Project, id: DeviceId, assumed: &mut Vec<String>) -> RelayClass {
    lookup(project, id, |p| text(p, "trip_class"))
        .and_then(|t| RelayClass::parse(&t))
        .unwrap_or_else(|| {
            assumed.push("trip class not entered, class 10 assumed".to_string());
            RelayClass::C10
        })
}

impl Bench {
    /// Reads the project's protective devices: breakers, fuses, motor breakers, overload
    /// relays, RCDs and RCBOs. Devices that cannot be modelled (no rating) are left out.
    pub fn read(project: &Project, netlist: &Netlist) -> Bench {
        let study = Study::read(project, netlist);
        let mut guards: Vec<Guard> = Vec::new();
        let mut by_id: BTreeMap<DeviceId, usize> = BTreeMap::new();
        for pd in &study.devices {
            let mut assumed = pd.assumed.clone();
            let rated = pd.device.curve.rated_a;
            let (kind, curve, relay) = match pd.kind {
                DeviceType::Mcb => (
                    GuardKind::Breaker,
                    Some(CurveGuard {
                        curve: pd.device.curve.clone(),
                        heat: 0.0,
                        magnetic_only: false,
                        magnetic_from_a: 0.0,
                    }),
                    None,
                ),
                DeviceType::Fuse => (
                    GuardKind::Fuse,
                    Some(CurveGuard {
                        curve: pd.device.curve.clone(),
                        heat: 0.0,
                        magnetic_only: false,
                        magnetic_from_a: 0.0,
                    }),
                    None,
                ),
                DeviceType::MotorBreaker => {
                    let ir = lookup(project, pd.id, |p| number(p, "setting_a"))
                        .filter(|a| *a > 0.0)
                        .unwrap_or(rated);
                    let class = relay_class(project, pd.id, &mut assumed);
                    let from = pd
                        .device
                        .curve
                        .instantaneous
                        .map_or(f64::INFINITY, |i| i.lo * pd.device.curve.rated_a);
                    (
                        GuardKind::MotorBreaker,
                        Some(CurveGuard {
                            curve: pd.device.curve.clone(),
                            heat: 0.0,
                            magnetic_only: true,
                            magnetic_from_a: from,
                        }),
                        Some(ThermalRelay::new(ir, class)),
                    )
                }
                DeviceType::OverloadRelay => {
                    let ir = lookup(project, pd.id, |p| number(p, "setting_a"))
                        .filter(|a| *a > 0.0)
                        .unwrap_or(rated);
                    let class = relay_class(project, pd.id, &mut assumed);
                    (
                        GuardKind::OverloadRelay,
                        None,
                        Some(ThermalRelay::new(ir, class)),
                    )
                }
            };
            by_id.insert(pd.id, guards.len());
            guards.push(Guard {
                id: pd.id,
                tag: pd.tag.clone(),
                kind,
                symbols: Vec::new(),
                poles: Vec::new(),
                rated_a: Some(rated),
                curve,
                relay,
                rcd: None,
                test_down: false,
                tripped: None,
                assumed,
                last: Flow::default(),
            });
        }
        // RCDs and RCBOs, and the poles of every guard.
        for symbol in project.symbols() {
            let SymbolRole::Device { device, .. } = symbol.role else {
                continue;
            };
            let Some(name) = is_protection_symbol(symbol) else {
                continue;
            };
            let is_rcd = name.starts_with("rcd");
            let is_rcbo = name.starts_with("rcbo");
            if is_rcd || is_rcbo {
                let idx = *by_id.entry(device).or_insert_with(|| {
                    let tag = project
                        .device(device)
                        .map_or_else(String::new, |d| d.tag.to_string());
                    guards.push(Guard {
                        id: device,
                        tag,
                        kind: GuardKind::Rcd,
                        symbols: Vec::new(),
                        poles: Vec::new(),
                        rated_a: crate::calc_checks::rating_a(project, device),
                        curve: None,
                        relay: None,
                        rcd: None,
                        test_down: false,
                        tripped: None,
                        assumed: Vec::new(),
                        last: Flow::default(),
                    });
                    guards.len() - 1
                });
                let g = &mut guards[idx];
                if g.rcd.is_none()
                    && let Some(spec) = super::rcd::read(project, symbol, device)
                {
                    g.assumed.extend(spec.assumed);
                    let (idn, kind, selective) = (spec.idn_ma / 1000.0, spec.kind, spec.selective);
                    g.assumed.push(
                        "break times and trip band are typical data-sheet values (IEC 61008-1 and 61009-1 are not held)"
                            .to_string(),
                    );
                    if is_rcbo {
                        g.kind = GuardKind::Rcbo;
                    }
                    g.rcd = Some(Rcd::new(idn, kind, selective));
                }
            }
        }
        for symbol in project.symbols() {
            let SymbolRole::Device { device, .. } = symbol.role else {
                continue;
            };
            let Some(&idx) = by_id.get(&device) else {
                continue;
            };
            let g = &mut guards[idx];
            if !g.symbols.contains(&symbol.id) {
                g.symbols.push(symbol.id);
            }
            // An overload relay drawn with its heaters as plain conductors (pin pairs on one net,
            // no pass-through groups): each heater is a pole, line pin first.
            if symbol.pass_through.is_empty()
                && is_protection_symbol(symbol) == Some("overload_relay")
                && symbol.pins.len() >= 2
            {
                for (group, pair) in (0..symbol.pins.len() as u16 / 2).enumerate() {
                    g.poles.push((symbol.id, group, pair * 2, pair * 2 + 1));
                }
            }
            for (group, pins) in symbol.pass_through.iter().enumerate() {
                let mut pins: Vec<u16> = pins.to_vec();
                pins.sort_by_key(|p| pin_number(symbol, *p).unwrap_or(u32::MAX));
                if let [line, load, ..] = pins[..] {
                    g.poles.push((symbol.id, group, line, load));
                }
            }
        }
        let mut not_modelled: Vec<(String, String)> = Vec::new();
        for symbol in project.symbols() {
            let SymbolRole::Device { device, .. } = symbol.role else {
                continue;
            };
            if is_protection_symbol(symbol).is_none() || by_id.contains_key(&device) {
                continue;
            }
            let tag = project
                .device(device)
                .map_or_else(String::new, |d| d.tag.to_string());
            if !tag.is_empty() && !not_modelled.iter().any(|(t, _)| *t == tag) {
                not_modelled.push((tag, "no rated current entered".to_string()));
            }
        }
        not_modelled.sort_by(|a, b| novo_core::natural_cmp(&a.0, &b.0));
        // A guard without poles cannot be measured.
        guards.retain(|g| !g.poles.is_empty());
        guards.sort_by(|a, b| novo_core::natural_cmp(&a.tag, &b.tag));
        Bench {
            guards,
            clock_s: 0.0,
            not_modelled,
            loops: super::earth_fault::loops(project, netlist),
        }
    }

    /// Takes the state of `old` over where the same device is still there (a redraw of the
    /// project must not cool every relay).
    pub fn keep_state_of(&mut self, old: &Bench) {
        for g in &mut self.guards {
            if let Some(o) = old.guards.iter().find(|o| o.id == g.id) {
                if let (Some(a), Some(b)) = (&mut g.curve, &o.curve) {
                    a.heat = b.heat;
                }
                if let (Some(a), Some(b)) = (&mut g.relay, &o.relay) {
                    a.state = b.state;
                }
                if let (Some(a), Some(b)) = (&mut g.rcd, &o.rcd) {
                    a.damage = b.damage;
                }
                g.tripped = o.tripped.clone();
                g.test_down = o.test_down;
            }
        }
        self.clock_s = old.clock_s;
    }

    pub fn guard(&self, id: DeviceId) -> Option<&Guard> {
        self.guards.iter().find(|g| g.id == id)
    }

    pub fn guard_by_tag(&self, tag: &str) -> Option<&Guard> {
        self.guards.iter().find(|g| g.tag == tag)
    }

    fn guard_mut(&mut self, id: DeviceId) -> Option<&mut Guard> {
        self.guards.iter_mut().find(|g| g.id == id)
    }

    /// Lets up to `dt` seconds pass with the given flows. Stops at the first trip; the trip is
    /// recorded in the guard and returned. A guard without a flow gets none (0 A).
    pub fn step(
        &mut self,
        flows: &BTreeMap<DeviceId, Flow>,
        dt: f64,
        spread: Spread,
    ) -> StepResult {
        if !(dt.is_finite() && dt > 0.0) {
            return StepResult::default();
        }
        let none = Flow::default();
        // The earliest trip among the guards that are closed.
        let mut first: Option<f64> = None;
        for g in &self.guards {
            if g.tripped.is_some() {
                continue;
            }
            let flow = flows.get(&g.id).unwrap_or(&none);
            if let Some((t, _, _)) = g.next_trip(flow, spread) {
                first = Some(first.map_or(t, |f: f64| f.min(t)));
            }
        }
        let used = first.filter(|t| *t <= dt).unwrap_or(dt);
        let at = self.clock_s + used;
        let mut trips = Vec::new();
        for g in &mut self.guards {
            if g.tripped.is_some() {
                // An open device cools: nothing flows through it.
                g.advance(&Flow::default(), used, spread);
                continue;
            }
            let flow = *flows.get(&g.id).unwrap_or(&none);
            let due = g.next_trip(&flow, spread);
            g.advance(&flow, used, spread);
            if let Some((t, cause, i)) = due
                && t <= used + 1e-9
            {
                g.tripped = Some(Trip {
                    cause,
                    at_s: at,
                    current_a: i,
                });
                trips.push(g.id);
            }
        }
        self.clock_s = at;
        StepResult {
            used_s: used,
            trips,
        }
    }

    /// Presses or releases the test button of an RCD. Returns whether the device has one.
    pub fn press_test(&mut self, id: DeviceId, down: bool) -> bool {
        match self.guard_mut(id) {
            Some(g) if g.rcd.is_some() => {
                g.test_down = down;
                true
            }
            _ => false,
        }
    }

    /// Resets a tripped device. A relay refuses while its strip is hot; the answer says why.
    /// A device whose fault is still there trips again at the next step.
    pub fn reset(&mut self, id: DeviceId) -> Result<(), String> {
        let Some(g) = self.guard_mut(id) else {
            return Err("not a protective device of this drawing".to_string());
        };
        if g.tripped.is_none() {
            return Ok(());
        }
        if let Some(r) = &g.relay
            && !r.can_reset()
        {
            return Err(format!(
                "the bimetal strip is still hot ({:.0} % of the trip heat): it resets below {:.0} %",
                r.load() * 100.0,
                RESET_BELOW * 100.0
            ));
        }
        g.tripped = None;
        g.test_down = false;
        if let Some(rcd) = &mut g.rcd {
            rcd.damage = 0.0;
        }
        if let Some(c) = &mut g.curve {
            // A breaker that opened on a short circuit has dumped its damage.
            if c.heat >= 1.0 {
                c.heat = 0.99;
            }
        }
        Ok(())
    }

    /// Lets every relay and breaker cool down completely and resets nothing.
    pub fn cool_down(&mut self) {
        for g in &mut self.guards {
            if let Some(r) = &mut g.relay {
                r.cool_down();
            }
            if let Some(c) = &mut g.curve {
                c.heat = 0.0;
            }
        }
    }

    /// The tags of the tripped devices.
    pub fn tripped_tags(&self) -> BTreeSet<String> {
        self.guards
            .iter()
            .filter(|g| g.tripped.is_some())
            .map(|g| g.tag.clone())
            .collect()
    }
}

fn pin_number(symbol: &SymbolInstance, pin: u16) -> Option<u32> {
    symbol
        .pins
        .get(pin as usize)?
        .name
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

// ---------------------------------------------------------------- reading the circuit

/// The default earth loop (impedance of the whole fault loop through earth) per earthing
/// system, ohm: estimates for a typical installation, replaced by `plant.earth_loop_ohm`.
pub fn default_loop_ohm(system: &str) -> f64 {
    match system.trim().to_ascii_uppercase().as_str() {
        "TT" => 40.0,
        "IT" => 2000.0,
        // TN-S, TN-C-S, TN-C: the loop is the cables, so it is short.
        _ => 0.5,
    }
}

/// The earth loop impedance in ohm and what it rests on.
pub fn earth_loop_ohm(project: &Project) -> (f64, String) {
    let props = &project.info().properties;
    let system = text(props, "plant.earthing").unwrap_or_else(|| "TN-S".to_string());
    match number(props, "plant.earth_loop_ohm").filter(|z| *z > 0.0) {
        Some(z) => (z, format!("earth loop {z} ohm (project value, {system})")),
        None => {
            let z = default_loop_ohm(&system);
            (z, format!("earth loop {z} ohm, an estimate for {system}"))
        }
    }
}

fn is_return_kind(kind: PotentialKind) -> bool {
    matches!(
        kind,
        PotentialKind::Neutral | PotentialKind::ProtectiveEarth | PotentialKind::Pen
    )
}

/// What the circuit gives every guard right now: line currents through its poles and the
/// residual current of the leaks behind it.
///
/// `poles` are the closed poles (the settled ones, with trips in them), `analysis` the analog
/// solution (load currents and net voltages), `earth_paths` the pins that reach earth through
/// a resistance and `load_factor` the loads that draw more or less than the analysis says.
#[allow(clippy::too_many_arguments)]
pub fn flows(
    project: &Project,
    netlist: &Netlist,
    solution: &novo_sim::Solution,
    poles: &PoleState,
    analysis: &Analysis,
    earth_paths: &[(Endpoint, f64)],
    load_factor: &BTreeMap<SymbolId, f64>,
    bench: &Bench,
) -> BTreeMap<DeviceId, Flow> {
    let nets = netlist.nets().len();
    // Nets joined through closed poles.
    let mut edges: Vec<Vec<(usize, SymbolId)>> = vec![Vec::new(); nets];
    for symbol in project.symbols() {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if !poles.is_closed(symbol.id, g) {
                continue;
            }
            let ids: Vec<usize> = group
                .iter()
                .filter_map(|&pin| netlist.net_of(Endpoint::pin(symbol.id, pin)))
                .map(|n| n.0 as usize)
                .collect();
            for &a in &ids {
                for &b in &ids {
                    if a != b {
                        edges[a].push((b, symbol.id));
                    }
                }
            }
        }
    }
    let return_net = |net: usize| -> bool {
        let id = NetId(net as u32);
        solution
            .net(id)
            .potential()
            .and_then(|p| project.potential(p))
            .is_some_and(|p| is_return_kind(p.kind))
    };
    // Loads: (nets of their pins, current).
    let loads: Vec<(Vec<usize>, f64)> = analysis
        .loads
        .iter()
        .filter_map(|l| {
            let s = project.symbol(l.symbol)?;
            let factor = load_factor.get(&l.symbol).copied().unwrap_or(1.0);
            let nets: Vec<usize> = (0..s.pins.len())
                .filter_map(|p| netlist.net_of(Endpoint::pin(l.symbol, p as u16)))
                .map(|n| n.0 as usize)
                .collect();
            Some((nets, l.current * factor))
        })
        .collect();
    // Leaks: net, phasor current.
    let (loop_ohm, _) = earth_loop_ohm(project);
    let leaks: Vec<(usize, Complex, f64)> = earth_paths
        .iter()
        .filter_map(|(end, ohms)| {
            let net = netlist.net_of(*end)?.0 as usize;
            let reading = analysis.net(NetId(net as u32));
            let z = ohms.max(0.0) + bench.loops.get(end).copied().unwrap_or(loop_ohm);
            Some((net, reading.ac * (1.0 / z), reading.dc / z))
        })
        .collect();
    let mut out = BTreeMap::new();
    for g in &bench.guards {
        let own: BTreeSet<SymbolId> = g.symbols.iter().copied().collect();
        let mut line_a = 0.0_f64;
        let mut residual = Complex::new(0.0, 0.0);
        let mut residual_dc = 0.0;
        let mut seen_leak: BTreeSet<usize> = BTreeSet::new();
        let mut line_live = false;
        for &(symbol, group, line, load) in &g.poles {
            if let Some(n) = netlist.net_of(Endpoint::pin(symbol, line))
                && solution.net(n).potential().is_some()
            {
                line_live = true;
            }
            let Some(start) = netlist.net_of(Endpoint::pin(symbol, load)) else {
                continue;
            };
            let start = start.0 as usize;
            // Everything downstream of this pole: through closed poles of other devices,
            // never through the device itself and never across a shared neutral or earth bar.
            let mut seen: BTreeSet<usize> = BTreeSet::from([start]);
            let mut stack = vec![start];
            while let Some(n) = stack.pop() {
                for &(next, via) in &edges[n] {
                    if own.contains(&via) || seen.contains(&next) || return_net(next) {
                        continue;
                    }
                    seen.insert(next);
                    stack.push(next);
                }
            }
            let _ = group;
            let mut pole_a: f64 = loads
                .iter()
                .filter(|(pins, _)| pins.iter().any(|n| seen.contains(n)))
                .map(|(_, a)| *a)
                .sum();
            for (net, ac, dc) in &leaks {
                if seen.contains(net) {
                    pole_a += ac.abs().max(dc.abs());
                    if seen_leak.insert(*net) {
                        residual += *ac;
                        residual_dc += dc;
                    }
                }
            }
            line_a = line_a.max(pole_a);
        }
        out.insert(
            g.id,
            Flow {
                line_a,
                residual_ac_a: residual.abs(),
                residual_dc_a: residual_dc.abs(),
                line_live,
            },
        );
    }
    out
}

/// The curve letter of a miniature breaker, for the card.
pub fn curve_letter(project: &Project, id: DeviceId) -> Option<McbCurve> {
    lookup(project, id, |p| text(p, "trip_curve")).and_then(|t| McbCurve::parse(&t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(kind: GuardKind) -> Guard {
        Guard {
            id: DeviceId(1),
            tag: "-Q1".into(),
            kind,
            symbols: Vec::new(),
            poles: Vec::new(),
            rated_a: None,
            curve: None,
            relay: None,
            rcd: None,
            test_down: false,
            tripped: None,
            assumed: Vec::new(),
            last: Flow::default(),
        }
    }

    fn mcb(letter: McbCurve, rated: f64) -> Guard {
        let mut g = guard(GuardKind::Breaker);
        g.curve = Some(CurveGuard {
            curve: TripCurve::mcb(rated, letter).unwrap(),
            heat: 0.0,
            magnetic_only: false,
            magnetic_from_a: 0.0,
        });
        g
    }

    fn bench(guards: Vec<Guard>) -> Bench {
        Bench {
            guards,
            clock_s: 0.0,
            not_modelled: Vec::new(),
            loops: BTreeMap::new(),
        }
    }

    fn flow(line_a: f64) -> Flow {
        Flow {
            line_a,
            line_live: true,
            ..Flow::default()
        }
    }

    fn residual(ac_a: f64) -> Flow {
        Flow {
            residual_ac_a: ac_a,
            line_live: true,
            ..Flow::default()
        }
    }

    /// Runs a bench at constant flows until something trips or `limit` seconds pass.
    fn run(b: &mut Bench, flows: &BTreeMap<DeviceId, Flow>, spread: Spread, limit: f64) -> f64 {
        let dt = 0.001;
        let mut t = 0.0;
        while t < limit {
            let r = b.step(flows, dt, spread);
            t += r.used_s;
            if !r.trips.is_empty() {
                return t;
            }
        }
        f64::INFINITY
    }

    /// A motor circuit with gG 16 A fuses and a 4.8 A overload relay, and the fault current of
    /// a phase touching earth at the motor. By hand: the pre-arcing I²t taken for a gG 16 A
    /// fuse is 0.7 x 16^2.5 = 716.8 A²s, within 0.8 and 2.5 times that; at 466 A the melting
    /// time is I²t / 466² = 2.6 to 8.3 ms. The relay needs seconds.
    #[test]
    fn a_motor_earth_fault_is_cleared_by_the_fuse_long_before_the_overload_relay() {
        let mut fuse = guard(GuardKind::Fuse);
        fuse.id = DeviceId(2);
        fuse.curve = Some(CurveGuard {
            curve: TripCurve::fuse_gg(16.0, None).unwrap(),
            heat: 0.0,
            magnetic_only: false,
            magnetic_from_a: 0.0,
        });
        let mut relay = guard(GuardKind::OverloadRelay);
        relay.relay = Some(ThermalRelay::new(4.8, RelayClass::C10));
        let flows: BTreeMap<DeviceId, Flow> =
            [(DeviceId(1), flow(466.0)), (DeviceId(2), flow(466.0))].into();
        let mut b = bench(vec![relay, fuse]);
        let hand = 716.8 / (466.0 * 466.0);
        let t = run(&mut b, &flows, Spread::TYPICAL, 1.0);
        assert!(
            (0.8 * hand - 0.001..=2.5 * hand + 0.001).contains(&t),
            "fuse after {t} s, by hand {hand} s"
        );
        assert!(b.guards[1].tripped.is_some());
        assert!(b.guards[0].tripped.is_none(), "the relay is too slow");
    }

    /// Without a modelled fuse the relay still opens its contactor, but it is not presented as
    /// what protects against the fault.
    #[test]
    fn a_relay_that_sees_a_fault_current_is_not_called_the_protection() {
        let mut relay = guard(GuardKind::OverloadRelay);
        relay.relay = Some(ThermalRelay::new(4.8, RelayClass::C10));
        let flows: BTreeMap<DeviceId, Flow> = [(DeviceId(1), flow(466.0))].into();
        let mut b = bench(vec![relay]);
        run(&mut b, &flows, Spread::TYPICAL, 30.0);
        let trip = b.guards[0].tripped.as_ref().expect("trips");
        assert_eq!(trip.cause, Cause::FaultThroughRelay);
        assert!(trip.cause.label().contains("no short-circuit protection"));
        // A locked rotor current is an overload.
        let mut relay = guard(GuardKind::OverloadRelay);
        relay.relay = Some(ThermalRelay::new(4.8, RelayClass::C10));
        let flows: BTreeMap<DeviceId, Flow> = [(DeviceId(1), flow(35.0))].into();
        let mut b = bench(vec![relay]);
        run(&mut b, &flows, Spread::TYPICAL, 60.0);
        let trip = b.guards[0].tripped.as_ref().expect("trips");
        assert_eq!(trip.cause, Cause::Overload);
    }

    #[test]
    fn relay_class_time_at_seven_point_two_times_the_setting() {
        for (class, secs) in [
            (RelayClass::C10, 10.0),
            (RelayClass::C20, 20.0),
            (RelayClass::C30, 30.0),
        ] {
            let r = ThermalRelay::new(10.0, class);
            let t = r.cold_trip_time(7.2);
            assert!((t - secs).abs() < 1e-9, "class {}: {t}", class.label());
        }
    }

    #[test]
    fn relay_holds_at_105_percent_and_trips_just_above() {
        let r = ThermalRelay::new(10.0, RelayClass::C10);
        assert!(r.time_to_trip(10.5).is_infinite());
        // 1.06 squared is above the trip state: it trips, after a long time.
        let t = r.time_to_trip(10.6);
        assert!(t.is_finite() && t > 1000.0, "{t}");
        // Heavier overload is faster, monotonically.
        assert!(r.time_to_trip(12.0) < r.time_to_trip(11.0));
        assert!(r.time_to_trip(15.0) < r.time_to_trip(12.0));
    }

    #[test]
    fn a_warm_relay_trips_sooner_than_a_cold_one() {
        let mut r = ThermalRelay::new(10.0, RelayClass::C10);
        let cold = r.time_to_trip(72.0);
        r.advance(12.0, 200.0);
        assert!(r.load() > 0.3 && r.load() < 1.0);
        assert!(r.time_to_trip(72.0) < cold);
        // Closed form against stepping.
        let mut a = ThermalRelay::new(10.0, RelayClass::C10);
        let t = a.time_to_trip(15.0);
        a.advance(15.0, t * 0.999);
        assert!(a.load() < 1.0);
        a.advance(15.0, t * 0.002);
        assert!((a.load() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_relay_cools_slower_than_it_heats_and_resets_only_when_cool() {
        let mut r = ThermalRelay::new(10.0, RelayClass::C10);
        r.set_load(1.0);
        let tau = r.tau_s();
        r.advance(0.0, tau);
        // Heating tau would leave e^-1 of the heat; cooling is 2.5 times slower.
        let expect = (-1.0_f64 / COOLING_FACTOR).exp();
        assert!((r.load() - expect).abs() < 1e-9, "{}", r.load());
        // Half a time constant later it is still above the reset limit; much later it is below.
        let mut hot = ThermalRelay::new(10.0, RelayClass::C10);
        hot.set_load(1.0);
        hot.advance(0.0, tau * 0.5);
        assert!(!hot.can_reset(), "{}", hot.load());
        hot.advance(0.0, tau * COOLING_FACTOR * 2.0);
        assert!(hot.can_reset());
    }

    #[test]
    fn rcd_pickup_band_and_times() {
        let r = Rcd::new(0.030, RcdType::A, false);
        assert!((r.pickup_a(Spread::FAST) - 0.015).abs() < 1e-12);
        assert!((r.pickup_a(Spread::SLOW) - 0.030).abs() < 1e-12);
        // Below half of IΔn it never trips.
        assert!(r.time_to_trip(0.014, Spread::FAST).is_infinite());
        // At IΔn the slow edge is the 0.3 s maximum, at 5 IΔn the 0.04 s maximum.
        assert!((r.break_s(0.030, Spread::SLOW) - 0.3).abs() < 1e-9);
        assert!((r.break_s(0.150, Spread::SLOW) - 0.04).abs() < 1e-9);
        assert!((r.break_s(0.060, Spread::SLOW) - 0.15).abs() < 1e-9);
        // Faster with more residual current, and the fast edge is quicker.
        assert!(r.break_s(0.100, Spread::SLOW) < r.break_s(0.040, Spread::SLOW));
        assert!(r.break_s(0.030, Spread::FAST) < r.break_s(0.030, Spread::SLOW));
        // A selective type waits at least its non-actuating time.
        let s = Rcd::new(0.300, RcdType::A, true);
        assert!(s.break_s(3.0, Spread::FAST) >= RCD_SELECTIVE_NO_TRIP_S);
        assert!(s.break_s(0.300, Spread::SLOW) > r.break_s(0.030, Spread::SLOW));
    }

    #[test]
    fn rcd_type_decides_what_a_direct_residual_current_does() {
        let a = Rcd::new(0.030, RcdType::A, false);
        let b = Rcd::new(0.030, RcdType::B, false);
        assert!(a.detected_a(0.0, 0.1) < 1e-12);
        assert!((b.detected_a(0.0, 0.1) - 0.1).abs() < 1e-12);
        assert!((b.detected_a(0.03, 0.04) - 0.05).abs() < 1e-12);
    }

    #[test]
    fn rcd_trips_at_the_break_time_and_forgets_below_pickup() {
        let mut g = guard(GuardKind::Rcd);
        g.rcd = Some(Rcd::new(0.030, RcdType::A, false));
        let mut b = bench(vec![g]);
        let flows = BTreeMap::from([(DeviceId(1), residual(0.030))]);
        let t = run(&mut b, &flows, Spread::SLOW, 5.0);
        assert!((t - 0.3).abs() < 0.002, "{t}");
        assert_eq!(b.guards[0].tripped.as_ref().unwrap().cause, Cause::Residual);
        // A current that comes and goes under the pickup never adds up.
        let mut g = guard(GuardKind::Rcd);
        g.rcd = Some(Rcd::new(0.030, RcdType::A, false));
        let mut b = bench(vec![g]);
        let low = BTreeMap::from([(DeviceId(1), residual(0.010))]);
        assert!(run(&mut b, &low, Spread::FAST, 60.0).is_infinite());
    }

    #[test]
    fn the_test_button_trips_a_live_rcd_and_not_a_dead_one() {
        let mut g = guard(GuardKind::Rcd);
        g.rcd = Some(Rcd::new(0.030, RcdType::A, false));
        let mut b = bench(vec![g]);
        assert!(b.press_test(DeviceId(1), true));
        let dead = BTreeMap::from([(DeviceId(1), Flow::default())]);
        assert!(run(&mut b, &dead, Spread::SLOW, 2.0).is_infinite());
        let live = BTreeMap::from([(DeviceId(1), residual(0.0))]);
        let t = run(&mut b, &live, Spread::SLOW, 2.0);
        assert!(t < 0.31, "{t}");
        assert_eq!(b.guards[0].tripped.as_ref().unwrap().cause, Cause::Test);
    }

    #[test]
    fn a_c16_follows_iec_60898_1_table_7() {
        // 1.13 In: no trip within the hour; 1.45 In: trips within the hour.
        let c = TripCurve::mcb(16.0, McbCurve::C).unwrap();
        let slow = |m: f64| Band::At(1.0).time(&c, m * 16.0);
        let fast = |m: f64| Band::At(0.0).time(&c, m * 16.0);
        assert!(fast(1.13) >= 3600.0 - 1e-6);
        assert!(slow(1.45) <= 3600.0 + 1e-6);
        // 2.55 In: between 1 s and 60 s (16 A is up to 32 A).
        assert!(fast(2.55) >= 1.0 - 1e-6 && slow(2.55) <= 60.0 + 1e-6);
        // 5 In must not trip within 0.1 s, 10 In must have tripped within 0.1 s.
        assert!(fast(5.0) >= 0.1 - 1e-9);
        assert!(slow(10.0) <= 0.1 + 1e-9);
    }

    #[test]
    fn a_breaker_adds_up_overload_and_cools_between() {
        let mut b = bench(vec![mcb(McbCurve::C, 16.0)]);
        // 1.5 In: in the zone where the band says it trips within the hour.
        let flows = BTreeMap::from([(DeviceId(1), flow(24.0))]);
        let t_cold = run(&mut b, &flows, Spread::TYPICAL, 20_000.0);
        assert!(t_cold.is_finite(), "must trip eventually");
        // A breaker that already carried the load for 70 % of the time trips sooner.
        let mut warm = bench(vec![mcb(McbCurve::C, 16.0)]);
        warm.guards[0].curve.as_mut().unwrap().heat = 0.7;
        let t_warm = run(&mut warm, &flows, Spread::TYPICAL, 20_000.0);
        assert!(t_warm < t_cold * 0.35, "{t_warm} vs {t_cold}");
        // Out of the overload the heat leaves.
        let mut cool = bench(vec![mcb(McbCurve::C, 16.0)]);
        cool.guards[0].curve.as_mut().unwrap().heat = 0.8;
        let idle = BTreeMap::from([(DeviceId(1), flow(5.0))]);
        for _ in 0..3000 {
            cool.step(&idle, 1.0, Spread::TYPICAL);
        }
        assert!(cool.guards[0].heat().unwrap() < 0.01);
    }

    #[test]
    fn a_short_circuit_trips_the_magnetic_part_fast_and_says_so() {
        let mut b = bench(vec![mcb(McbCurve::C, 16.0)]);
        let flows = BTreeMap::from([(DeviceId(1), flow(400.0))]);
        let t = run(&mut b, &flows, Spread::SLOW, 1.0);
        assert!(t <= 0.1, "{t}");
        assert_eq!(b.guards[0].tripped.as_ref().unwrap().cause, Cause::Magnetic);
    }

    #[test]
    fn the_relay_trips_before_the_breaker_ahead_of_it_on_a_motor_overload() {
        let mut q = mcb(McbCurve::C, 16.0);
        q.id = DeviceId(1);
        let mut f = guard(GuardKind::OverloadRelay);
        f.id = DeviceId(2);
        f.tag = "-F2".into();
        f.relay = Some(ThermalRelay::new(8.0, RelayClass::C10));
        let mut b = bench(vec![q, f]);
        // 1.5 times the relay setting is 12 A: the C16 would hold for over an hour.
        let flows = BTreeMap::from([(DeviceId(1), flow(12.0)), (DeviceId(2), flow(12.0))]);
        let t = run(&mut b, &flows, Spread::TYPICAL, 3600.0);
        assert!(t > 100.0 && t < 600.0, "{t}");
        assert!(b.guards[0].tripped.is_none());
        assert_eq!(b.guards[1].tripped.as_ref().unwrap().cause, Cause::Overload);
    }

    #[test]
    fn reset_refuses_a_hot_relay_and_a_device_trips_again_while_the_fault_stays() {
        let mut f = guard(GuardKind::OverloadRelay);
        f.relay = Some(ThermalRelay::new(8.0, RelayClass::C10));
        let mut b = bench(vec![f]);
        let flows = BTreeMap::from([(DeviceId(1), flow(60.0))]);
        run(&mut b, &flows, Spread::TYPICAL, 100.0);
        assert!(b.guards[0].tripped.is_some());
        let why = b.reset(DeviceId(1)).unwrap_err();
        assert!(why.contains("still hot"), "{why}");
        // Cool down: with no current the strip cools, then reset works.
        let idle = BTreeMap::new();
        for _ in 0..60 {
            b.step(&idle, 10.0, Spread::TYPICAL);
        }
        assert!(b.reset(DeviceId(1)).is_ok());
        assert!(b.guards[0].tripped.is_none());
        // The fault is still there: the relay trips again quickly, it kept little heat.
        let t = run(&mut b, &flows, Spread::TYPICAL, 100.0);
        assert!(t.is_finite());
    }

    #[test]
    fn default_loop_is_stated_per_earthing_system() {
        assert!(default_loop_ohm("TT") > 10.0);
        assert!(default_loop_ohm("TN-S") < 2.0);
        assert!(default_loop_ohm("IT") > 100.0);
    }
}
