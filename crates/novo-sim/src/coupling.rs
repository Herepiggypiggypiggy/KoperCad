//! Coil to contact coupling: a coil with two different live potentials on
//! its pins is energized, and that closes the normally open contacts of its
//! device and opens the normally closed ones. Contacts feed back into the
//! circuit, so [`settle`] iterates until the coils agree with their own
//! supply; a coil that was energized stays so while its own contact (a seal-in
//! circuit) keeps it fed, which is why the previous state is passed in.
//!
//! Timer contacts (`..._delay_on`, `..._delay_off`) count on a [`Clock`]: an
//! on-delay contact operates once its coil has been on for the device's
//! `delay` property (seconds), an off-delay contact releases that long after
//! the coil went off. Nothing moves until the caller advances the clock.
//!
//! Only devices that draw a coil are driven. A contact of a device without
//! one (a push button) stays under the hand-set [`PoleState`], as before. A
//! contact a coil does drive ignores any hand-set state: it is closed or open
//! by its coil alone.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use novo_core::{
    DeviceId, Endpoint, Netlist, PotentialId, PotentialKind, Project, SymbolId, SymbolInstance,
    Value,
};

use crate::{Defects, PoleState, Solution, Wiring, output_drives, solve_wired};

/// Most rounds before a circuit that never settles (a buzzer) is given up
/// on; the last round stands.
const ROUNDS: usize = 32;

/// Seconds a timer device delays when it carries no `delay` property.
pub const DEFAULT_DELAY: f64 = 5.0;

/// How a switched symbol reacts to its device's coil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// Normally open: closes when the coil is on.
    Open,
    /// Normally closed: opens when the coil is on.
    Closed,
    /// Changeover: pole 0 (the break side) is closed at rest, pole 1 (the
    /// make side) when the coil is on, as `Symbol::pass_through` lists them.
    Changeover,
}

/// The delay of a timer contact (IEC 60617 draws it on the contact itself).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delay {
    /// Follows the coil at once.
    None,
    /// Operates only after the coil has been on for the set time; releases
    /// at once.
    On,
    /// Operates at once; releases the set time after the coil went off.
    Off,
}

/// Time of the bench: how long each coil has been on or off, so timer
/// contacts can count. It only moves when the caller advances it.
#[derive(Debug, Clone, Default)]
pub struct Clock {
    now: f64,
    /// Per coil: whether it was on at its last change, and when that was.
    coils: BTreeMap<SymbolId, (bool, f64)>,
    /// The drawing's [`Wiring`], kept between settles by a run whose drawing does not change.
    /// Only such a run sets it, and clears it when its drawing does change.
    pub(crate) wiring: Option<Arc<Wiring>>,
}

impl Clock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seconds since the clock started.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// Lets `seconds` pass.
    pub fn advance(&mut self, seconds: f64) {
        self.now += seconds.max(0.0);
    }

    /// Whether `coil` was on at its last change and how many seconds ago that
    /// was; `None` for a coil the clock has not seen. A coil first seen off
    /// reports an infinite age.
    pub fn coil_age(&self, coil: SymbolId) -> Option<(bool, f64)> {
        self.coils.get(&coil).map(|&(on, at)| (on, self.now - at))
    }

    /// Forgets all coil history: every timer starts from rest.
    pub fn reset(&mut self) {
        self.coils.clear();
    }
}

/// What an on-delay timer does with its delayed contacts: its device's `timer` property.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TimerMode {
    /// As drawn: the contacts wait for the delay (on-delay or off-delay).
    #[default]
    Delay,
    /// Interval relay: the contacts operate at once when the coil is energised and fall back
    /// after the set time, though the coil stays on.
    Interval,
    /// Flasher: while the coil is on the contacts rest for the set time, operate for the set
    /// time, and so on.
    Flasher,
}

impl TimerMode {
    pub const ALL: [TimerMode; 3] = [TimerMode::Delay, TimerMode::Interval, TimerMode::Flasher];

    /// The text of the `timer` property; `None` for the plain delay.
    pub fn property(self) -> Option<&'static str> {
        match self {
            TimerMode::Delay => None,
            TimerMode::Interval => Some("interval"),
            TimerMode::Flasher => Some("flasher"),
        }
    }
}

/// How a timer device works, from its `timer` property.
pub fn timer_mode(project: &Project, device: DeviceId) -> TimerMode {
    let text = match project
        .device(device)
        .and_then(|d| d.properties.get("timer"))
    {
        Some(Value::Text(t)) => t.trim().to_lowercase(),
        _ => return TimerMode::Delay,
    };
    TimerMode::ALL
        .into_iter()
        .find(|m| m.property() == Some(text.as_str()))
        .unwrap_or_default()
}

/// The shortest half period a flasher runs at, so a time of zero cannot spin the simulation.
pub(crate) const FLASHER_MIN: f64 = 0.05;

/// The set time of a timer device in seconds: its `delay` property (what the
/// Inspector writes), else `delay_s` (what the starter macros write), a number
/// or text starting with one (`"3.5 s"`).
fn delay_of(project: &Project, device: Option<DeviceId>) -> f64 {
    let value = device.and_then(|d| project.device(d)).and_then(|d| {
        d.properties
            .get("delay")
            .or_else(|| d.properties.get("delay_s"))
    });
    let seconds = match value {
        Some(Value::Int(v)) => *v as f64,
        Some(Value::Float(v)) => *v,
        Some(Value::Text(t)) => {
            let t = t.trim();
            let end = t
                .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                .unwrap_or(t.len());
            t[..end].parse().unwrap_or(DEFAULT_DELAY)
        }
        _ => DEFAULT_DELAY,
    };
    seconds.max(0.0)
}

/// Whether a symbol is an on-delay or off-delay contact, which waits for the
/// `delay` of its device.
pub fn is_timer_contact(symbol: &SymbolInstance) -> bool {
    contact_of(symbol).is_some_and(|(_, delay)| !matches!(delay, Delay::None))
}

/// The time a timer device is set to, in seconds (its `delay` property, or
/// [`DEFAULT_DELAY`] when it has none).
pub fn delay_seconds(project: &Project, device: DeviceId) -> f64 {
    delay_of(project, Some(device))
}

fn name_of(symbol: &SymbolInstance) -> &str {
    symbol.symbol.0.rsplit('/').next().unwrap_or("")
}

/// A coil is a device symbol with exactly the two pins of a winding and no
/// switched poles, drawn from a `coil` library symbol.
pub fn is_coil(symbol: &SymbolInstance) -> bool {
    symbol.device().is_some()
        && symbol.pass_through.is_empty()
        && symbol.pins.len() >= 2
        && (symbol.symbol.0.contains("coil")
            // The crane's monitoring relays are drawn as module boxes with their winding
            // on A1-A2: energised means healthy.
            || symbol.symbol.0.ends_with("/modules/ptc_relay")
            || symbol.symbol.0.ends_with("/modules/load_cell_relay"))
        // A transformer drawn as coils is no relay: it never "pulls in".
        && !symbol.symbol.0.contains("/transformers/")
}

/// The rest state of a contact: normally closed ones are named `nc` or
/// `..._nc`, changeover ones `co`, `..._co` or `changeover`; a timer contact
/// adds `_delay_on` or `_delay_off`.
fn contact_of(symbol: &SymbolInstance) -> Option<(Rest, Delay)> {
    symbol.device()?;
    rest_of(symbol)
}

/// [`contact_of`] without the need for a device: hand-operated contacts that
/// have no tag yet still have a rest state.
fn rest_of(symbol: &SymbolInstance) -> Option<(Rest, Delay)> {
    if symbol.pass_through.is_empty() {
        return None;
    }
    let full = name_of(symbol);
    let (name, delay) = match full.split_once("_delay_") {
        Some((base, "on")) => (base, Delay::On),
        Some((base, "off")) => (base, Delay::Off),
        _ => (full, Delay::None),
    };
    let rest = if name == "co" || name.ends_with("_co") || name.contains("changeover") {
        // A changeover without its two paths cannot be driven.
        if symbol.pass_through.len() != 2 {
            return None;
        }
        Rest::Changeover
    } else if name == "nc"
        || name.ends_with("_nc")
        || name == "emergency_stop"
        || name.starts_with("emergency_stop_")
        // The crane's limit switch module: its two drawn break contacts.
        || name == "limit_switch_2c"
        // A light curtain's receiver drives its outputs while the field is clear.
        || name == "light_curtain_rx"
    {
        Rest::Closed
    } else {
        Rest::Open
    };
    Some((rest, delay))
}

/// Whether a symbol is a protective or isolating device (fuse, breaker,
/// disconnector, switch disconnector) that conducts in a plant that is
/// switched on.
fn conducts_when_on(symbol: &SymbolInstance) -> bool {
    let path = &symbol.symbol.0;
    !symbol.pass_through.is_empty()
        && (path.contains("/protection/")
            || (path.contains("/switches/") && !path.contains("changeover")))
}

/// Whether the design says this device starts switched off: a text `state`
/// property of `open`, `off`, `0`, `false` or `aus`.
fn designed_off(project: &Project, symbol: &SymbolInstance) -> bool {
    let value = symbol
        .device()
        .and_then(|d| project.device(d))
        .and_then(|d| d.properties.get("state"));
    match value {
        Some(Value::Text(t)) => matches!(
            t.trim().to_lowercase().as_str(),
            "open" | "off" | "0" | "false" | "aus"
        ),
        Some(Value::Int(0)) => true,
        _ => false,
    }
}

/// A group of a distribution block that hands one feed on to several pins. A switch drawn in a
/// box joins two pins per contact, so a group of three or more has nothing in it that can open.
fn feed_group(symbol: &SymbolInstance, group: &[u16]) -> bool {
    let path = &symbol.symbol.0;
    (path.contains("/modules/module_box") || path.contains("/modules/junction_col"))
        && group.len() > 2
}

/// A converter that only switches its phases (a soft starter): each output takes the potential
/// of the input beside it, so its poles are closed in a powered plant.
fn passes_phases(symbol: &SymbolInstance) -> bool {
    use novo_symbols::{Library, Pack};
    Pack::of(&symbol.symbol.0)
        .and_then(|pack| Library::shared(pack).get(&symbol.symbol.0))
        .is_some_and(|def| {
            def.behavior.kind == "converter"
                && def.behavior.params.get("carries").and_then(|v| v.as_bool()) == Some(true)
        })
}

/// The poles of a plant at rest: normally closed contacts and
/// pushbuttons closed, a changeover on its first path, fuses, breakers and
/// disconnectors on unless their device's `state` property says it is off.
/// Contacts a coil drives are corrected by [`settle`].
pub fn rest_state(project: &Project) -> PoleState {
    let mut poles = PoleState::all_open();
    for symbol in project.symbols() {
        if conducts_when_on(symbol) || passes_phases(symbol) {
            if !designed_off(project, symbol) {
                poles.set_all(project, symbol.id, true);
            }
            continue;
        }
        match rest_of(symbol) {
            Some((Rest::Closed, _)) => poles.set_all(project, symbol.id, true),
            Some((Rest::Changeover, _)) => poles.set(symbol.id, 0, true),
            _ => {}
        }
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if feed_group(symbol, group) {
                poles.set(symbol.id, g, true);
            }
        }
    }
    let followers = handle_followers(project);
    follow_handles(project, &followers, &mut poles);
    poles
}

/// Whether a person works this symbol's contacts: a button, selector or switch of a control
/// circuit. Not a contact a coil or a breaker handle moves, and not a protective or isolating
/// device.
pub(crate) fn is_hand_operated(project: &Project, symbol: &SymbolInstance) -> bool {
    if conducts_when_on(symbol) || rest_of(symbol).is_none() {
        return false;
    }
    let Some(device) = symbol.device() else {
        return true;
    };
    !project
        .symbols_of_device(device)
        .iter()
        .any(|m| is_coil(m) || has_handle(m))
}

/// Whether a symbol is a device with a handle that moves its auxiliary contacts: a breaker,
/// RCD, RCBO, motor protection breaker or a switch. Overload relays, monitoring relays and fuses
/// are not: their auxiliary contacts are signalling contacts of their own.
fn has_handle(symbol: &SymbolInstance) -> bool {
    if !conducts_when_on(symbol) {
        return false;
    }
    let path = &symbol.symbol.0;
    if path.contains("/switches/") {
        return true;
    }
    let name = path.rsplit('/').next().unwrap_or_default();
    ["mcb", "rcbo", "rcd", "motor_", "mv_breaker"]
        .iter()
        .any(|p| name.starts_with(p))
}

/// Auxiliary contacts of a breaker or switch: a contact symbol of a device that has no coil but
/// has main poles (a protection or switch symbol) is moved by the handle, not by hand. Pairs of
/// (contact symbol, the main symbols of its device).
fn handle_followers(project: &Project) -> Vec<(SymbolId, Vec<SymbolId>)> {
    let coil_devices: BTreeSet<DeviceId> = project
        .symbols()
        .filter(|s| is_coil(s))
        .filter_map(|c| c.device())
        .collect();
    let mut out = Vec::new();
    for s in project.symbols() {
        let Some(device) = s.device() else { continue };
        if conducts_when_on(s) || contact_of(s).is_none() || coil_devices.contains(&device) {
            continue;
        }
        let mains: Vec<SymbolId> = project
            .symbols()
            .filter(|m| m.device() == Some(device) && m.id != s.id && has_handle(m))
            .map(|m| m.id)
            .collect();
        if !mains.is_empty() {
            out.push((s.id, mains));
        }
    }
    out
}

/// Whether the pins are an ordinary make contact's (13-14, 23-24, 53-54...), not the 97-98 of a
/// trip signal.
fn is_position_make(symbol: &SymbolInstance) -> bool {
    let mut names: Vec<&str> = symbol.pins.iter().map(|p| p.name.trim()).collect();
    names.sort_unstable();
    matches!(names[..], [a, b]
        if a.len() == 2 && b.len() == 2
            && a.ends_with('3') && b.ends_with('4') && a[..1] == b[..1] && !a.starts_with('9'))
}

/// Sets the auxiliary contacts of breakers and switches from the state of their main poles. A
/// contact is drawn in its state with the handle on (the plant at rest): while the handle is on
/// it is there, and when the handle is off or the device has tripped it is the other way round (a
/// normally closed contact opens, a normally open one closes), like the signalling contact of a
/// motor protection breaker.
fn follow_handles(
    project: &Project,
    followers: &[(SymbolId, Vec<SymbolId>)],
    poles: &mut PoleState,
) {
    for (aux, mains) in followers {
        let (Some(symbol), on) = (
            project.symbol(*aux),
            mains.iter().any(|m| {
                project
                    .symbol(*m)
                    .is_some_and(|m| (0..m.pass_through.len()).any(|g| poles.is_closed(m.id, g)))
            }),
        ) else {
            continue;
        };
        match contact_of(symbol) {
            // A make contact numbered 13-14, 23-24... is a position contact (maker data sheets of
            // breaker auxiliary blocks): closed while the breaker is on. Others are the trip
            // signal (97-98), which closes when it is off or tripped (B5-64).
            Some((Rest::Open, _)) if is_position_make(symbol) => poles.set_all(project, *aux, on),
            Some((Rest::Open, _)) => poles.set_all(project, *aux, !on),
            Some((Rest::Closed, _)) => poles.set_all(project, *aux, on),
            Some((Rest::Changeover, _)) => {
                poles.set(*aux, 0, on);
                poles.set(*aux, 1, !on);
            }
            None => {}
        }
    }
}

/// The result of [`settle`].
#[derive(Debug, Clone)]
pub struct Settled {
    /// The poles closed now: the hand-set ones plus those the coils drive.
    pub poles: PoleState,
    pub solution: Solution,
    /// Coils that are energized (fed by two different potentials, or forced).
    pub energized: BTreeSet<SymbolId>,
    /// Contacts a coil drives; they follow the coil, whatever was set by hand.
    pub driven: BTreeSet<SymbolId>,
    /// A timer is counting: the state will change by itself as the clock
    /// advances, so the caller should keep stepping.
    pub timing: bool,
    /// The sources put on pins from outside the drawing: PLC outputs that are on.
    pub drives: Vec<(Endpoint, PotentialId)>,
    /// Seconds until the last running timer is done; 0 when none runs.
    pub remaining: f64,
    /// Motors whose direction is reversed by crossed cores ([`Faults::phases_swapped`]).
    pub phases_swapped: BTreeSet<SymbolId>,
}

/// Solves `manual` poles with the coils coupled to their contacts, with
/// every timer at rest (time does not pass). See [`settle_timed`].
pub fn settle(
    project: &Project,
    netlist: &Netlist,
    manual: &PoleState,
    forced: &BTreeSet<SymbolId>,
    held: &BTreeSet<SymbolId>,
) -> Settled {
    settle_timed(
        project,
        netlist,
        manual,
        forced,
        held,
        &mut Clock::default(),
    )
}

/// Solves `manual` poles with the coils coupled to their contacts.
/// `forced` coils are energized whatever feeds them (the bench's own
/// switch); `held` is the energized set of the previous solution, the
/// starting point that lets a seal-in circuit keep itself on. `clock`
/// remembers when each coil switched, and is updated to this solution.
pub fn settle_timed(
    project: &Project,
    netlist: &Netlist,
    manual: &PoleState,
    forced: &BTreeSet<SymbolId>,
    held: &BTreeSet<SymbolId>,
    clock: &mut Clock,
) -> Settled {
    settle_faulted(
        project,
        netlist,
        manual,
        forced,
        held,
        clock,
        &Faults::default(),
    )
}

/// The poles of a plant with the supply isolated, for resistance and continuity readings: no
/// coil is energized, so every contact a coil drives sits at its rest position, the hand-set
/// `manual` poles (a held push button) stay as they are and welded or stuck contacts keep what
/// the fault says.
pub fn unpowered_poles(project: &Project, manual: &PoleState, faults: &Faults) -> PoleState {
    let coils: Vec<&SymbolInstance> = project.symbols().filter(|s| is_coil(s)).collect();
    let coil_devices: BTreeSet<DeviceId> = coils.iter().filter_map(|c| c.device()).collect();
    let driven: BTreeSet<SymbolId> = project
        .symbols()
        .filter(|s| s.device().is_some_and(|d| coil_devices.contains(&d)))
        .filter(|s| contact_of(s).is_some())
        .map(|s| s.id)
        .collect();
    let (mut poles, _) = poles_for(
        project,
        manual,
        &driven,
        &coils,
        &BTreeSet::new(),
        &Clock::default(),
    );
    // Unpowered, a soft starter's thyristors block: no continuity to measure through it.
    for symbol in project.symbols().filter(|s| passes_phases(s)) {
        poles.set_all(project, symbol.id, false);
    }
    for &(symbol, group) in &faults.stuck_open {
        poles.set(symbol, group, false);
    }
    for &(symbol, group) in &faults.welded {
        poles.set(symbol, group, true);
    }
    poles
}

/// What injected faults do inside the coil and contact coupling (the solver part is
/// [`Defects`]). Built by [`crate::inject`].
#[derive(Debug, Clone, Default)]
pub struct Faults {
    /// Coils whose winding is open: they never energize.
    pub coil_open: BTreeSet<SymbolId>,
    /// Coils that are energized whatever feeds them (a jammed armature, a shorted driver).
    pub coil_stuck_on: BTreeSet<SymbolId>,
    /// Poles that stay closed whatever the coil or the hand says (welded).
    pub welded: BTreeSet<(SymbolId, usize)>,
    /// Poles that stay open (burnt out, tripped).
    pub stuck_open: BTreeSet<(SymbolId, usize)>,
    pub defects: Defects,
    /// PLC output channels that never drive their pin.
    pub plc_out_dead: BTreeSet<SymbolId>,
    /// PLC output channels that drive their pin all the time.
    pub plc_out_stuck_on: BTreeSet<SymbolId>,
    /// PLC input channels that read off whatever their pin carries.
    pub plc_in_dead: BTreeSet<SymbolId>,
    /// PLC input channels that read on whatever their pin carries.
    pub plc_in_stuck_on: BTreeSet<SymbolId>,
    /// Potentials put on pins from outside the drawing (a device model's driven terminal),
    /// as `(pin, potential)` sources like an output switched on.
    pub drives: Vec<(Endpoint, PotentialId)>,
    /// Pins that reach protective earth through a resistance in ohm (0 for a bolted earth
    /// fault). Unlike [`Defects::leaks`] this does not change the potentials of the nets: it
    /// is what a residual current device and the overcurrent devices measure.
    pub earth_paths: Vec<(Endpoint, f64)>,
    /// Loads that draw a multiple of what the circuit analysis says (an overloaded motor).
    pub load_factor: std::collections::BTreeMap<SymbolId, f64>,
    /// Motors with two supply cores crossed at their terminals: they turn the other way.
    pub phases_swapped: BTreeSet<SymbolId>,
}

impl Faults {
    /// Drives `potential` onto `pin` (see [`Faults::drives`]).
    /// The PLC inputs a program reads, given the ones whose pin carries a potential: dead
    /// channels read off, stuck ones on.
    pub fn read_inputs(&self, seen: &BTreeSet<SymbolId>) -> BTreeSet<SymbolId> {
        seen.iter()
            .copied()
            .filter(|s| !self.plc_in_dead.contains(s))
            .chain(self.plc_in_stuck_on.iter().copied())
            .collect()
    }

    /// The output channels that really drive their pin, given those switched on by hand or by
    /// a program.
    pub fn drive_outputs(&self, on: &BTreeSet<SymbolId>) -> BTreeSet<SymbolId> {
        on.iter()
            .copied()
            .filter(|s| !self.plc_out_dead.contains(s))
            .chain(self.plc_out_stuck_on.iter().copied())
            .collect()
    }

    pub fn defects_drive(&mut self, pin: Endpoint, potential: PotentialId) {
        self.drives.push((pin, potential));
    }
}

/// [`settle_timed`] with injected [`Faults`].
pub fn settle_faulted(
    project: &Project,
    netlist: &Netlist,
    manual: &PoleState,
    forced: &BTreeSet<SymbolId>,
    held: &BTreeSet<SymbolId>,
    clock: &mut Clock,
    faults: &Faults,
) -> Settled {
    settle_observed(
        project,
        netlist,
        manual,
        forced,
        held,
        clock,
        faults,
        &mut |_, _| {},
    )
}

/// [`settle_faulted`], telling `observe` the contacts and the coils after every round.
#[allow(clippy::too_many_arguments)]
pub(crate) fn settle_observed(
    project: &Project,
    netlist: &Netlist,
    manual: &PoleState,
    forced: &BTreeSet<SymbolId>,
    held: &BTreeSet<SymbolId>,
    clock: &mut Clock,
    faults: &Faults,
    observe: &mut dyn FnMut(&PoleState, &BTreeSet<SymbolId>),
) -> Settled {
    let coils: Vec<&SymbolInstance> = project.symbols().filter(|s| is_coil(s)).collect();
    let coil_devices: BTreeSet<DeviceId> = coils.iter().filter_map(|c| c.device()).collect();
    let driven: BTreeSet<SymbolId> = project
        .symbols()
        .filter(|s| s.device().is_some_and(|d| coil_devices.contains(&d)))
        .filter(|s| contact_of(s).is_some())
        .map(|s| s.id)
        .collect();

    let followers = handle_followers(project);
    let driven: BTreeSet<SymbolId> = driven
        .into_iter()
        .chain(followers.iter().map(|(a, _)| *a))
        .collect();
    let mut energized: BTreeSet<SymbolId> = held
        .iter()
        .chain(forced)
        .chain(&faults.coil_stuck_on)
        .copied()
        .filter(|c| coils.iter().any(|k| k.id == *c) && !faults.coil_open.contains(c))
        .collect();
    // Outputs switched on by hand put their supply on their pin.
    let mut drives = output_drives(project, &faults.drive_outputs(forced));
    drives.extend(faults.drives.iter().copied());
    let wiring = match &clock.wiring {
        Some(kept) => kept.clone(),
        None => Arc::new(Wiring::of(project, netlist)),
    };
    let mut last = None;
    for _ in 0..ROUNDS {
        let (mut poles, _) = poles_for(project, manual, &driven, &coils, &energized, clock);
        for &(symbol, group) in &faults.stuck_open {
            poles.set(symbol, group, false);
        }
        for &(symbol, group) in &faults.welded {
            poles.set(symbol, group, true);
        }
        follow_handles(project, &followers, &mut poles);
        let solution = solve_wired(project, netlist, &poles, &drives, &faults.defects, &wiring);
        let next: BTreeSet<SymbolId> = coils
            .iter()
            .filter(|c| !faults.coil_open.contains(&c.id))
            .filter(|c| {
                forced.contains(&c.id)
                    || faults.coil_stuck_on.contains(&c.id)
                    || fed(project, c, netlist, &solution)
            })
            .map(|c| c.id)
            .collect();
        record(clock, &coils, &next);
        observe(&poles, &next);
        let settled = next == energized;
        energized = next;
        last = Some((poles, solution));
        if settled {
            break;
        }
    }
    let (poles, solution) = last.expect("at least one round");
    let (_, remaining) = poles_for(project, manual, &driven, &coils, &energized, clock);
    Settled {
        poles,
        solution,
        energized,
        driven,
        drives,
        timing: remaining > 0.0,
        remaining,
        phases_swapped: faults.phases_swapped.clone(),
    }
}

/// Notes the coils whose state differs from what the clock last saw.
fn record(clock: &mut Clock, coils: &[&SymbolInstance], on: &BTreeSet<SymbolId>) {
    let now = clock.now;
    for coil in coils {
        let state = on.contains(&coil.id);
        match clock.coils.get(&coil.id) {
            Some(&(was, _)) if was == state => {}
            // A coil first seen off has been off forever.
            None if !state => {
                clock.coils.insert(coil.id, (false, f64::NEG_INFINITY));
            }
            _ => {
                clock.coils.insert(coil.id, (state, now));
            }
        }
    }
}

/// Two different potentials on the two pins of the winding. Neutral, protective earth and PEN are
/// bonded at the source and carry no voltage between them: a coil between a neutral and an earthed
/// conductor (an earth fault on its other side) is not fed.
fn fed(project: &Project, coil: &SymbolInstance, netlist: &Netlist, solution: &Solution) -> bool {
    let a = solution.of(netlist, Endpoint::pin(coil.id, 0)).potential();
    let b = solution.of(netlist, Endpoint::pin(coil.id, 1)).potential();
    let reference = |p| {
        project.potential(p).is_some_and(|p| {
            matches!(
                p.kind,
                PotentialKind::Neutral | PotentialKind::ProtectiveEarth | PotentialKind::Pen
            )
        })
    };
    matches!((a, b), (Some(a), Some(b)) if a != b && !(reference(a) && reference(b)))
}

/// The poles for the coils in `energized`, and whether a timer is counting.
fn poles_for(
    project: &Project,
    manual: &PoleState,
    driven: &BTreeSet<SymbolId>,
    coils: &[&SymbolInstance],
    energized: &BTreeSet<SymbolId>,
    clock: &Clock,
) -> (PoleState, f64) {
    let mut poles = manual.clone();
    let mut remaining = 0.0_f64;
    for symbol in project.symbols().filter(|s| driven.contains(&s.id)) {
        let Some((rest, delay)) = contact_of(symbol) else {
            continue;
        };
        let coil = coils.iter().find(|c| c.device() == symbol.device());
        let on = coil.is_some_and(|c| energized.contains(&c.id));
        let seen = coil.and_then(|c| clock.coils.get(&c.id)).copied();
        let operated = match delay {
            Delay::None => on,
            Delay::On => {
                let wait = delay_of(project, symbol.device());
                let elapsed = seen.filter(|&(was, _)| was).map(|(_, at)| clock.now - at);
                let mode = symbol
                    .device()
                    .map_or(TimerMode::Delay, |d| timer_mode(project, d));
                match mode {
                    TimerMode::Delay => {
                        let done = on && elapsed.is_some_and(|e| e >= wait);
                        if on && !done {
                            remaining = remaining.max(wait - elapsed.unwrap_or(0.0));
                        }
                        done
                    }
                    TimerMode::Interval => {
                        let running = on && elapsed.unwrap_or(0.0) < wait;
                        if running {
                            remaining = remaining.max(wait - elapsed.unwrap_or(0.0));
                        }
                        running
                    }
                    TimerMode::Flasher => {
                        let (operated, left) = flash(wait, elapsed.unwrap_or(0.0));
                        if on {
                            remaining = remaining.max(left);
                        }
                        on && operated
                    }
                }
            }
            Delay::Off => {
                let wait = delay_of(project, symbol.device());
                // Right after the coil dropped, before the clock has seen
                // it, the contact still holds.
                let holding = !on && seen.is_some_and(|(was, at)| was || clock.now - at < wait);
                if let Some((false, at)) = seen.filter(|_| holding) {
                    remaining = remaining.max(wait - (clock.now - at));
                }
                on || holding
            }
        };
        match rest {
            Rest::Open => poles.set_all(project, symbol.id, operated),
            Rest::Closed => poles.set_all(project, symbol.id, !operated),
            Rest::Changeover => {
                poles.set(symbol.id, 0, !operated);
                poles.set(symbol.id, 1, operated);
            }
        }
    }
    (poles, remaining)
}

/// Where a flasher is `elapsed` seconds after its coil came on: whether its contacts are
/// operated, and the seconds to the next change.
pub(crate) fn flash(wait: f64, elapsed: f64) -> (bool, f64) {
    let wait = wait.max(FLASHER_MIN);
    // A hair past the boundary counts as past it: the clock is advanced by exactly the time
    // that was left, which floating point may put a few millionths short.
    let phase = ((elapsed + 1e-9) / wait).floor();
    let left = (phase + 1.0) * wait - elapsed;
    (phase % 2.0 >= 1.0, left.max(1e-6))
}
