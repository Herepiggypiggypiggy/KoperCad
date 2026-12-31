//! Device models: what the loads of a circuit do under a [`Settled`] state.
//! A lamp lights when its two pins carry different potentials; a motor runs
//! when its windings are fed, in the direction the phase sequence gives, and
//! hums on two phases. Nothing here moves or is stored: it reads the
//! solution, and the live view animates the result.
//!
//! Loads are recognised by their library key, like contacts and coils in
//! `coupling`: `iec/signalling/lamp...` and `iec/motors/motor_...`.

use crate::coupling::TimerMode;
use std::collections::{BTreeMap, BTreeSet};

use novo_core::{
    Endpoint, Netlist, PotentialId, PotentialKind, Project, SymbolId, SymbolInstance, Value,
};

use crate::{Clock, Live, Settled, delay_seconds, is_coil};

/// How a motor behaves right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotorRun {
    /// Not fed.
    Stopped,
    /// Turning at `speed` (0 = the first winding set, 1 = the second).
    Running { direction: Direction, speed: u8 },
    /// Fed on two of three phases: hums, does not turn.
    PhaseLoss,
    /// A short on a winding pin, or two speeds fed at once.
    Fault,
}

/// Which way a motor turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Reverse,
}

/// The derived state of every lamp and motor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeviceStates {
    pub lamps: BTreeMap<SymbolId, bool>,
    pub motors: BTreeMap<SymbolId, MotorRun>,
    /// Motors on a powered frequency drive that stand because their brake is shut.
    pub waiting: BTreeSet<SymbolId>,
    /// Motors on a powered frequency drive without a shut brake and without a drawn run input:
    /// they run because the drive is taken to have its run command.
    pub assumed: BTreeSet<SymbolId>,
    /// Motors on a powered frequency drive that stand because its drawn run input (`U1:DI1`, `FWD` or `REV`)
    /// is not fed.
    pub idle: BTreeSet<SymbolId>,
    /// Those of `idle` whose drive shares its tag with another one, so the plain name of the drawn
    /// command does not say which drive is meant.
    pub unclear: BTreeSet<SymbolId>,
}

/// Whether a symbol is an indicator lamp.
pub fn is_lamp(symbol: &SymbolInstance) -> bool {
    symbol.pins.len() >= 2
        && novo_symbols::Pack::path_of(&symbol.symbol.0).starts_with("signalling/lamp")
}

/// Whether a symbol is a motor.
pub fn is_motor(symbol: &SymbolInstance) -> bool {
    symbol.pins.len() >= 2
        && novo_symbols::Pack::path_of(&symbol.symbol.0).starts_with("motors/motor_")
}

/// The colour name of a lamp: the `color` or `lens_colour` property of its device, else the
/// colour of the symbol it is drawn with (`lamp_green`).
pub fn lamp_color(project: &Project, symbol: &SymbolInstance) -> Option<String> {
    let property = |key: &str| match project.device(symbol.device()?)?.properties.get(key)? {
        Value::Text(t) if !t.trim().is_empty() => Some(t.trim().to_lowercase()),
        _ => None,
    };
    property("color")
        .or_else(|| property("lens_colour"))
        .or_else(|| {
            novo_symbols::Pack::path_of(&symbol.symbol.0)
                .strip_prefix("signalling/lamp_")
                .map(str::to_owned)
        })
}

/// Derives lamp and motor states from a settled solution.
pub fn device_states(project: &Project, netlist: &Netlist, settled: &Settled) -> DeviceStates {
    let mut out = DeviceStates::default();
    for symbol in project.symbols() {
        if is_lamp(symbol) {
            let a = settled.solution.of(netlist, Endpoint::pin(symbol.id, 0));
            let b = settled.solution.of(netlist, Endpoint::pin(symbol.id, 1));
            out.lamps.insert(symbol.id, differ(a, b));
        } else if is_motor(symbol) {
            let mut run = motor_run(project, netlist, settled, symbol);
            if settled.phases_swapped.contains(&symbol.id)
                && let MotorRun::Running { direction, .. } = &mut run
            {
                *direction = match direction {
                    Direction::Forward => Direction::Reverse,
                    Direction::Reverse => Direction::Forward,
                };
            }
            out.motors.insert(symbol.id, run);
        }
    }
    [out.waiting, out.assumed, out.idle, out.unclear] =
        crate::motors_waiting(project, netlist, settled);
    for motor in out.waiting.iter().chain(&out.idle) {
        out.motors.insert(*motor, MotorRun::Stopped);
    }
    out
}

/// Two nets each carrying one potential, and not the same one.
fn differ(a: &Live, b: &Live) -> bool {
    matches!((a.potential(), b.potential()), (Some(a), Some(b)) if a != b)
}

/// The phase a potential's name states: the digit after a line `L` (`L2`, and `L2.3` on the
/// third stage of a board, are both 2), else the last digit in the name.
pub fn phase_number(name: &str) -> Option<u32> {
    let chars: Vec<char> = name.chars().collect();
    let after_l = chars.windows(2).enumerate().find_map(|(i, w)| {
        // Not the L of a longer word (`PL1`).
        let alone = i == 0 || !chars[i - 1].is_alphabetic();
        (w[0] == 'L' && alone).then(|| w[1].to_digit(10)).flatten()
    });
    after_l.or_else(|| chars.iter().rev().find_map(|c| c.to_digit(10)))
}

/// The phase of a potential, for phase order.
fn phase_digit(project: &Project, id: PotentialId) -> Option<i64> {
    let name = &project.potential(id)?.name;
    if name.contains(':') {
        return None;
    }
    phase_number(name).map(i64::from)
}

fn motor_run(
    project: &Project,
    netlist: &Netlist,
    settled: &Settled,
    symbol: &SymbolInstance,
) -> MotorRun {
    let name = symbol.symbol.0.rsplit('/').next().unwrap_or("");
    // Winding pins in order; the protective earth clamp is no winding.
    let windings: Vec<u16> = symbol
        .pins
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.name.eq_ignore_ascii_case("pe"))
        .map(|(i, _)| i as u16)
        .collect();
    let live_of = |pin: u16| settled.solution.of(netlist, Endpoint::pin(symbol.id, pin));
    if windings
        .iter()
        .any(|&p| matches!(live_of(p), Live::Shorted(_)))
    {
        return MotorRun::Fault;
    }
    let potential = |pin: u16| live_of(pin).potential();
    let supply = |pin: u16| lines_behind(project, netlist, settled, Endpoint::pin(symbol.id, pin));

    if name.starts_with("motor_3ph") {
        // Dahlander: each group of three is a speed. The 6-terminal motor
        // is fed at its first three pins (the star point is its own wiring).
        let sets: Vec<&[u16]> = if name == "motor_3ph_dahlander" {
            windings.chunks(3).collect()
        } else {
            vec![&windings[..windings.len().min(3)]]
        };
        if windings.is_empty() {
            return MotorRun::Stopped;
        }
        let mut result = MotorRun::Stopped;
        let mut fed = 0;
        for (speed, set) in sets.iter().enumerate() {
            let run = three_phase(project, set, &potential, &supply, speed as u8);
            if run != MotorRun::Stopped {
                fed += 1;
                result = run;
            }
        }
        // Two separate windings (the crane's two-speed motor): the second terminal set alone
        // turns it too.
        if result == MotorRun::Stopped && name == "motor_3ph_6t_spare" && windings.len() >= 6 {
            result = three_phase(project, &windings[3..6], &potential, &supply, 0);
        }
        return if fed > 1 { MotorRun::Fault } else { result };
    }

    // Single phase and DC: two winding pins on two different potentials.
    if windings.len() < 2 {
        return MotorRun::Stopped;
    }
    let (a, b) = (potential(windings[0]), potential(windings[1]));
    match (a, b) {
        (Some(a), Some(b)) if a != b => {
            let negative = |id| {
                project
                    .potential(id)
                    .is_some_and(|p| p.kind == PotentialKind::DcNegative)
            };
            let direction = if name == "motor_dc" && negative(a) {
                Direction::Reverse
            } else {
                Direction::Forward
            };
            MotorRun::Running {
                direction,
                speed: 0,
            }
        }
        _ => MotorRun::Stopped,
    }
}

/// The numbered lines that reach `from` through closed poles and the potentials' names, each
/// by its name without the number (`MC3` is line 3 of `MC`), the nearest first.
fn lines_behind(
    project: &Project,
    netlist: &Netlist,
    settled: &Settled,
    from: Endpoint,
) -> BTreeMap<String, i64> {
    let mut lines = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut named = BTreeSet::new();
    let mut queue: std::collections::VecDeque<_> = netlist.net_of(from).into_iter().collect();
    while let Some(id) = queue.pop_front() {
        if !seen.insert(id) {
            continue;
        }
        let net = &netlist.nets()[id.0 as usize];
        for name in net
            .defined
            .iter()
            .filter_map(|&p| Some(&project.potential(p)?.name))
        {
            let stem = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
            if let Some(number) = phase_number(name) {
                lines
                    .entry(stem.to_owned())
                    .or_insert_with(|| i64::from(number));
            }
        }
        // The same name drawn elsewhere (a motor feed and the contactor's outlet) is one wire.
        // Each name's nets are looked up once.
        let new: Vec<_> = net.defined.iter().filter(|&&p| named.insert(p)).collect();
        if !new.is_empty() {
            queue.extend(
                netlist
                    .nets()
                    .iter()
                    .filter(|other| other.defined.iter().any(|p| new.contains(&p)))
                    .map(|other| other.id),
            );
        }
        for &end in &net.endpoints {
            let Endpoint::Pin { symbol, pin } = end else {
                continue;
            };
            let Some(pole) = project.symbol(symbol) else {
                continue;
            };
            for (group, pins) in pole.pass_through.iter().enumerate() {
                if pins.contains(&pin) && settled.poles.is_closed(symbol, group) {
                    queue.extend(
                        pins.iter()
                            .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol, p))),
                    );
                }
            }
        }
    }
    lines
}

/// Three winding pins fed from `potential`: three different potentials run
/// the motor in the direction of their sequence, two hum.
fn three_phase(
    project: &Project,
    set: &[u16],
    potential: &dyn Fn(u16) -> Option<PotentialId>,
    supply: &dyn Fn(u16) -> BTreeMap<String, i64>,
    speed: u8,
) -> MotorRun {
    let fed: Vec<Option<PotentialId>> = set.iter().map(|&p| potential(p)).collect();
    let mut distinct: Vec<PotentialId> = fed.iter().flatten().copied().collect();
    distinct.sort();
    distinct.dedup();
    match (set.len(), distinct.len()) {
        (3, 3) => {
            // Rank of each pin's potential: the name's digit, else the
            // order of the three ids.
            let rank = |id: PotentialId| -> i64 {
                phase_digit(project, id)
                    .unwrap_or_else(|| distinct.iter().position(|&d| d == id).unwrap_or(0) as i64)
            };
            let mut r: Vec<i64> = fed.iter().flatten().map(|&p| rank(p)).collect();
            // Motor-side names (M_HST01_U1, V1, W1) state no phase: follow each pin back to
            // lines that number all three.
            let different = |r: &[i64]| r.iter().map(|n| n.rem_euclid(3)).collect::<BTreeSet<_>>();
            if different(&r).len() < 3 {
                let behind: Vec<BTreeMap<String, i64>> = set.iter().map(|&p| supply(p)).collect();
                let traced = behind[0].keys().find_map(|stem| {
                    let r: Vec<i64> = behind.iter().filter_map(|b| b.get(stem).copied()).collect();
                    (r.len() == 3 && different(&r).len() == 3).then_some(r)
                });
                if let Some(traced) = traced {
                    r = traced;
                }
            }
            let step = |a: i64, b: i64| (b - a).rem_euclid(3);
            let direction = if step(r[0], r[1]) == 1 && step(r[1], r[2]) == 1 {
                Direction::Forward
            } else {
                Direction::Reverse
            };
            MotorRun::Running { direction, speed }
        }
        (_, 2) | (_, 3) => MotorRun::PhaseLoss,
        _ => MotorRun::Stopped,
    }
}

/// Which delay a timer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerKind {
    /// Its contacts operate once the coil has been on for the set time.
    OnDelay,
    /// Its contacts release the set time after the coil went off.
    OffDelay,
    /// An interval relay: its contacts fall back once the set time has passed.
    Interval,
    /// A flasher: its contacts change each time the set time has passed.
    Flasher,
}

/// A timer that is counting right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimerProgress {
    pub kind: TimerKind,
    /// Share of the set time that has passed, 0 to 1 (exclusive of 1: a
    /// finished timer is not reported).
    pub elapsed: f64,
    /// Seconds still to go.
    pub remaining: f64,
}

/// The timers counting on `clock`, keyed by the coil symbol of their device.
/// A device is a timer when it has an on-delay or off-delay contact.
pub fn timer_progress(project: &Project, clock: &Clock) -> BTreeMap<SymbolId, TimerProgress> {
    let mut out = BTreeMap::new();
    for coil in project.symbols().filter(|s| is_coil(s)) {
        let Some(device) = coil.device() else {
            continue;
        };
        let kind = project
            .symbols()
            .filter(|s| s.device() == Some(device))
            .find_map(|s| {
                let name = s.symbol.0.rsplit('/').next().unwrap_or("");
                if name.contains("_delay_on") {
                    Some(TimerKind::OnDelay)
                } else if name.contains("_delay_off") {
                    Some(TimerKind::OffDelay)
                } else {
                    None
                }
            });
        let (Some(kind), Some((on, age))) = (kind, clock.coil_age(coil.id)) else {
            continue;
        };
        let mut wait = delay_seconds(project, device);
        let mut age = age;
        let kind = match (kind, crate::coupling::timer_mode(project, device)) {
            (TimerKind::OnDelay, TimerMode::Interval) => TimerKind::Interval,
            (TimerKind::OnDelay, TimerMode::Flasher) => {
                // It counts again after every change, for as long as the coil is on.
                let (_, left) = crate::coupling::flash(wait, age);
                wait = wait.max(crate::coupling::FLASHER_MIN);
                age = wait - left;
                TimerKind::Flasher
            }
            _ => kind,
        };
        let counting = match kind {
            TimerKind::OffDelay => !on,
            _ => on,
        };
        if counting && wait > 0.0 && age < wait {
            out.insert(
                coil.id,
                TimerProgress {
                    kind,
                    elapsed: (age / wait).clamp(0.0, 1.0),
                    remaining: wait - age,
                },
            );
        }
    }
    out
}

#[cfg(test)]
mod phase_tests {
    use super::phase_number;

    #[test]
    fn the_digit_after_the_l_is_the_phase() {
        for (name, phase) in [
            ("L2", 2),
            ("L1.0", 1),
            ("L3.2", 3),
            ("Q1.L2", 2),
            ("PL1.3", 3),
            ("T12", 2),
        ] {
            assert_eq!(phase_number(name), Some(phase), "{name}");
        }
        assert_eq!(phase_number("L"), None);
    }
}
