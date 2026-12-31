//! The live signal recorder: what coils, contacts, inputs, lamps and motors do
//! over time while the live view runs, one row per symbol, and the current each
//! motor draws.
//!
//! The recorder does not solve anything itself. The caller hands it each
//! settled circuit with the time that passed since the one before, so what it
//! records is exactly what was on screen. [`Recorder::diagram`] turns the
//! recording into a [`TimingDiagram`], which also exports it (SVG, VCD, CSV).
//!
//! Limits, stated so the chart is not read as more than it is: a change is
//! stamped with the time of the sample that first saw it (one screen frame),
//! and contacts have no operate or bounce time of their own.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use novo_core::{Netlist, Project, SymbolId, SymbolInstance};

use crate::explain::{HandKind, hand_kind};
use crate::recorder_trigger::Watch;
use crate::timing::{DigitalChannel, Level, TimingDiagram};
use crate::trace::Trace;
use crate::{MotorRun, Settled, device_states, is_coil, is_load};

/// How much history is kept, seconds.
pub const KEEP_SECONDS: f64 = 600.0;

/// The longest step one sample may advance the clock, seconds: a frozen window
/// does not turn into a long flat stretch.
const MAX_STEP: f64 = 1.0;

/// What a row shows. The order is the order of the groups on the chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignalKind {
    /// Operated by hand or by the process: buttons, switches, sensors,
    /// protective devices. High is a closed contact.
    Input,
    /// High is energized.
    Coil,
    /// A contact a coil or timer drives. High is closed.
    Contact,
    /// High is lit.
    Lamp,
    /// High is running; alarm is a lost phase or a short.
    Motor,
}

impl SignalKind {
    pub const ALL: [SignalKind; 5] = [
        SignalKind::Input,
        SignalKind::Coil,
        SignalKind::Contact,
        SignalKind::Lamp,
        SignalKind::Motor,
    ];

    /// The group heading on the chart.
    pub fn heading(self) -> &'static str {
        match self {
            SignalKind::Input => "Inputs",
            SignalKind::Coil => "Coils",
            SignalKind::Contact => "Contacts",
            SignalKind::Lamp => "Lamps",
            SignalKind::Motor => "Motors",
        }
    }
}

/// Identifies a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignalKey {
    pub kind: SignalKind,
    pub symbol: SymbolId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub key: SignalKey,
    pub channel: DigitalChannel,
}

impl Signal {
    /// The signal changed at least once since it was first seen.
    pub fn changed(&self) -> bool {
        self.channel.edges.len() > 1
    }
}

/// Which change of a signal the trigger waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Rise,
    Fall,
    Either,
}

pub use crate::recorder_trigger::{Condition, Trigger};

/// The most trigger marks kept.
const MAX_MARKS: usize = 1000;

/// The heading of the rows a PLC program adds to the chart.
pub const PROGRAM_GROUP: &str = "PLC program";

/// One program variable at one instant, to record next to the electrical signals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProgramValue {
    /// A switch: a row of the digital chart under [`PROGRAM_GROUP`].
    Bool(bool),
    /// A number: an analog trace.
    Number(f64),
}

#[derive(Debug, Clone)]
enum ProgramRow {
    Digital(DigitalChannel),
    Analog(Trace),
}

impl ProgramRow {
    /// The row took more than one value since it was first seen.
    fn changed(&self) -> bool {
        match self {
            ProgramRow::Digital(c) => c.edges.len() > 1,
            ProgramRow::Analog(t) => t.v.windows(2).any(|w| w[0] != w[1]),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Recorder {
    /// The program variables recorded with the circuit, by name; same clock as the circuit.
    program: BTreeMap<String, ProgramRow>,
    now: f64,
    started: bool,
    paused: bool,
    signals: Vec<Signal>,
    index: BTreeMap<SignalKey, usize>,
    currents: BTreeMap<SymbolId, Trace>,
    /// Times where the recording was paused and taken up again.
    breaks: Vec<f64>,
    trigger: Option<Trigger>,
    watch: Watch,
    fired: Option<f64>,
    /// Where a trigger fired: the stop, or every mark.
    marks: Vec<f64>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seconds recorded so far.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// The earliest time still kept.
    pub fn start(&self) -> f64 {
        (self.now - KEEP_SECONDS).max(0.0)
    }

    pub fn is_empty(&self) -> bool {
        !self.started
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused && !paused {
            if self.started {
                self.breaks.push(self.now);
            }
            self.fired = None;
            self.watch.reset();
        }
        self.paused = paused;
    }

    pub fn breaks(&self) -> &[f64] {
        &self.breaks
    }

    pub fn signals(&self) -> &[Signal] {
        &self.signals
    }

    pub fn signal(&self, key: SignalKey) -> Option<&Signal> {
        self.index.get(&key).map(|&i| &self.signals[i])
    }

    /// The current trace of a motor, A.
    pub fn current(&self, motor: SymbolId) -> Option<&Trace> {
        self.currents.get(&motor)
    }

    pub fn trigger(&self) -> Option<&Trigger> {
        self.trigger.as_ref()
    }

    /// Arms (or with `None` removes) the trigger. The marks of the trigger
    /// before it go, so the chart and the count are about this one only.
    pub fn set_trigger(&mut self, trigger: Option<Trigger>) {
        self.trigger = trigger;
        self.marks.clear();
        self.watch.reset();
        self.fired = None;
    }

    /// What the armed trigger waits for was already true when it began watching.
    pub fn already_true(&self) -> bool {
        self.watch.held()
    }

    /// Where the trigger fired, oldest first.
    pub fn marks(&self) -> &[f64] {
        &self.marks
    }

    /// When the armed trigger last saw its change.
    pub fn fired(&self) -> Option<f64> {
        self.fired
    }

    /// Forgets the recording. The trigger stays armed.
    pub fn clear(&mut self) {
        let trigger = self.trigger.take();
        *self = Self::default();
        self.trigger = trigger;
    }

    /// Records the settled circuit `dt` seconds after the previous sample.
    /// `currents` is what each motor draws now, A.
    pub fn sample(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        settled: &Settled,
        currents: &[(SymbolId, f64)],
        dt: f64,
    ) {
        if self.paused {
            return;
        }
        let first = !self.started;
        if !first {
            self.now += dt.clamp(0.0, MAX_STEP);
        }
        self.started = true;
        let t = self.now;

        // Devices with a coil: their contacts follow it, nobody operates them.
        let driven: BTreeSet<_> = project
            .symbols()
            .filter(|s| is_coil(s))
            .filter_map(|s| s.device())
            .collect();
        let states = device_states(project, netlist, settled);
        let mut seen: Vec<(SignalKey, Level)> = Vec::new();
        for symbol in project.symbols() {
            let kind = if is_coil(symbol) {
                SignalKind::Coil
            } else if let Some(kind) = contact_kind(symbol, &driven) {
                kind
            } else {
                continue;
            };
            let on = match kind {
                SignalKind::Coil => settled.energized.contains(&symbol.id),
                _ => (0..symbol.pass_through.len()).any(|g| settled.poles.is_closed(symbol.id, g)),
            };
            seen.push((
                SignalKey {
                    kind,
                    symbol: symbol.id,
                },
                level(on),
            ));
        }
        seen.extend(states.lamps.iter().map(|(&symbol, &on)| {
            let kind = SignalKind::Lamp;
            (SignalKey { kind, symbol }, level(on))
        }));
        seen.extend(states.motors.iter().map(|(&symbol, &run)| {
            let kind = SignalKind::Motor;
            let level = match run {
                MotorRun::Stopped => Level::Low,
                MotorRun::Running { .. } => Level::High,
                MotorRun::PhaseLoss | MotorRun::Fault => Level::Alarm,
            };
            (SignalKey { kind, symbol }, level)
        }));

        for (key, level) in seen {
            let i = *self.index.entry(key).or_insert_with(|| {
                self.signals.push(Signal {
                    key,
                    channel: DigitalChannel::new("", key.kind.heading()),
                });
                self.signals.len() - 1
            });
            let channel = &mut self.signals[i].channel;
            // The tag may have been renamed since the last sample.
            if let Some(symbol) = project.symbol(key.symbol) {
                channel.name = signal_name(project, symbol, key.kind);
            }
            if channel.edges.last().map(|e| e.1) != Some(level) {
                channel.set(t, level);
            }
        }

        for &(motor, amps) in currents {
            let name = project
                .symbol(motor)
                .map(|s| signal_name(project, s, SignalKind::Motor))
                .unwrap_or_default();
            let trace = self
                .currents
                .entry(motor)
                .or_insert_with(|| Trace::new("", "A"));
            trace.name = name;
            // Only the changes are stored, plus the latest instant.
            let n = trace.v.len();
            if n >= 2 && trace.v[n - 1] == amps && trace.v[n - 2] == amps {
                trace.t[n - 1] = t;
            } else {
                trace.push_step(t, amps);
            }
        }

        self.judge(t);
        self.trim();
        if let (Some(at), Some(trigger)) = (self.fired, &self.trigger)
            && t >= at + trigger.after
        {
            // Single shot: the recording stands still until it is resumed.
            self.paused = true;
        }
    }

    /// While the program runs: a row whose variable is no longer ticked is taken away (its picture
    /// so far goes with it) instead of being drawn as a fall that never took place. Does nothing
    /// while paused or before the first sample, like [`Recorder::sample_program`]: a stopped
    /// recording keeps the rows it captured.
    pub fn forget_unticked_program_rows(&mut self, values: &[(String, ProgramValue)]) {
        if self.paused || !self.started {
            return;
        }
        self.program
            .retain(|name, _| values.iter().any(|(n, _)| n == name));
    }

    /// Records the program variables at the time of the last circuit sample, so a coil and the
    /// program variable that drives it line up on one time axis. Call it right after
    /// [`Recorder::sample`]; it does nothing while paused or before the first sample. A name that
    /// changes between a switch and a number starts a new row.
    pub fn sample_program(&mut self, values: &[(String, ProgramValue)]) {
        if self.paused || !self.started {
            return;
        }
        let t = self.now;
        // A switch row whose variable is not sampled any more (the CPU stopped, or the variable
        // was unticked) goes low instead of staying drawn on for as long as the recorder runs.
        for (name, row) in &mut self.program {
            if let ProgramRow::Digital(c) = row
                && !values.iter().any(|(n, _)| n == name)
            {
                c.set(t, Level::Low);
            }
        }
        for (name, v) in values {
            match v {
                ProgramValue::Bool(on) => {
                    let row = self.program.entry(name.clone()).or_insert_with(|| {
                        ProgramRow::Digital(DigitalChannel::new(name.clone(), PROGRAM_GROUP))
                    });
                    match row {
                        ProgramRow::Digital(c) => c.set(t, level(*on)),
                        ProgramRow::Analog(_) => {
                            let mut c = DigitalChannel::new(name.clone(), PROGRAM_GROUP);
                            c.set(t, level(*on));
                            *row = ProgramRow::Digital(c);
                        }
                    }
                }
                ProgramValue::Number(x) => {
                    let row = self
                        .program
                        .entry(name.clone())
                        .or_insert_with(|| ProgramRow::Analog(Trace::new(name.clone(), "")));
                    if let ProgramRow::Digital(_) = row {
                        *row = ProgramRow::Analog(Trace::new(name.clone(), ""));
                    }
                    if let ProgramRow::Analog(trace) = row {
                        let n = trace.v.len();
                        if n >= 2 && trace.v[n - 1] == *x && trace.v[n - 2] == *x {
                            trace.t[n - 1] = t;
                        } else {
                            trace.push_step(t, *x);
                        }
                    }
                }
            }
        }
        self.trim_program();
    }

    /// The names of the program variables recorded so far, switches first.
    pub fn program_names(&self) -> Vec<(String, bool)> {
        let mut v: Vec<(String, bool)> = self
            .program
            .iter()
            .map(|(n, r)| (n.clone(), matches!(r, ProgramRow::Digital(_))))
            .collect();
        v.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| natural(&a.0).cmp(&natural(&b.0)))
        });
        v
    }

    fn trim_program(&mut self) {
        let start = self.start();
        if start <= 0.0 {
            return;
        }
        for row in self.program.values_mut() {
            match row {
                ProgramRow::Digital(c) => {
                    let older = c.edges.partition_point(|e| e.0 <= start);
                    if older > 1 {
                        c.edges.drain(..older - 1);
                    }
                }
                ProgramRow::Analog(t) => {
                    let older = t.t.partition_point(|&x| x <= start);
                    if older > 1 {
                        t.t.drain(..older - 1);
                        t.v.drain(..older - 1);
                    }
                }
            }
        }
    }

    /// Lets the armed trigger see the sample at `t`.
    fn judge(&mut self, t: f64) {
        let Some(trigger) = &self.trigger else {
            return;
        };
        // A stop that is running out its time is not fired again.
        if self.fired.is_some() {
            return;
        }
        let (signals, index, currents) = (&self.signals, &self.index, &self.currents);
        let fires = self.watch.step(
            trigger,
            t,
            |key| {
                let &i = index.get(&key)?;
                signals[i].channel.edges.last().map(|e| e.1)
            },
            |motor| currents.get(&motor).and_then(|c| c.v.last().copied()),
        );
        if fires {
            if trigger.stop {
                self.fired = Some(t);
            }
            self.marks.push(t);
            if self.marks.len() > MAX_MARKS {
                self.marks.remove(0);
            }
        }
    }

    /// Drops what is older than [`KEEP_SECONDS`], keeping the level that was
    /// in force at the new start.
    fn trim(&mut self) {
        let start = self.start();
        if start <= 0.0 {
            return;
        }
        for signal in &mut self.signals {
            let edges = &mut signal.channel.edges;
            let older = edges.partition_point(|e| e.0 <= start);
            if older > 1 {
                edges.drain(..older - 1);
            }
        }
        for trace in self.currents.values_mut() {
            let older = trace.t.partition_point(|&x| x <= start);
            if older > 1 {
                trace.t.drain(..older - 1);
                trace.v.drain(..older - 1);
            }
        }
        self.breaks.retain(|&b| b >= start);
        self.marks.retain(|&b| b >= start);
    }

    /// The recording as a timing diagram: the rows `keep` accepts, grouped and
    /// sorted by name, then the current of each motor `current` accepts. The
    /// keys are in the order of the diagram's channels.
    pub fn diagram(
        &self,
        keep: impl Fn(&Signal) -> bool,
        current: impl Fn(SymbolId) -> bool,
    ) -> (TimingDiagram, Vec<SignalKey>) {
        self.diagram_with(keep, current, |_, _| true)
    }

    /// [`Recorder::diagram`] with a say over the program variables: the rows `program` accepts
    /// (by name) follow the circuit's rows, switches as digital rows under [`PROGRAM_GROUP`] and
    /// numbers as analog traces. The returned keys cover the circuit's rows only, so they are
    /// shorter than the channels when program rows are shown.
    pub fn diagram_with(
        &self,
        keep: impl Fn(&Signal) -> bool,
        current: impl Fn(SymbolId) -> bool,
        // The row's name and whether it changed since it was first seen.
        program: impl Fn(&str, bool) -> bool,
    ) -> (TimingDiagram, Vec<SignalKey>) {
        let mut rows: Vec<&Signal> = self.signals.iter().filter(|s| keep(s)).collect();
        rows.sort_by(|a, b| {
            (a.key.kind, natural(&a.channel.name), a.key.symbol).cmp(&(
                b.key.kind,
                natural(&b.channel.name),
                b.key.symbol,
            ))
        });
        let mut diagram = TimingDiagram::new(self.now);
        diagram.channels = rows.iter().map(|s| s.channel.clone()).collect();
        diagram.analog = self
            .currents
            .iter()
            .filter(|(id, _)| current(**id))
            .map(|(_, t)| t.clone())
            .collect();
        let keys: Vec<SignalKey> = rows.iter().map(|s| s.key).collect();
        let mut names: Vec<&String> = self
            .program
            .iter()
            .filter(|(n, row)| program(n, row.changed()))
            .map(|(n, _)| n)
            .collect();
        names.sort_by_key(|n| natural(n));
        for n in names {
            match &self.program[n] {
                ProgramRow::Digital(c) => diagram.channels.push(c.clone()),
                ProgramRow::Analog(t) => diagram.analog.push(t.clone()),
            }
        }
        (diagram, keys)
    }
}

/// The digital rows and analog traces of a diagram as CSV: one line at every
/// instant something changed, levels as 0, 1 or 2 (alarm).
pub fn to_csv(diagram: &TimingDiagram) -> String {
    let mut out = String::from("time_s");
    for c in &diagram.channels {
        let _ = write!(out, ",{}", quoted(&format!("{} {}", c.group, c.name)));
    }
    for t in &diagram.analog {
        let _ = write!(out, ",{}", quoted(&format!("{} ({})", t.name, t.unit)));
    }
    out.push('\n');
    let micros = |t: f64| (t * 1e6).round() as i64;
    let mut times: BTreeSet<i64> = diagram
        .channels
        .iter()
        .flat_map(|c| c.edges.iter().map(|e| micros(e.0)))
        .chain(
            diagram
                .analog
                .iter()
                .flat_map(|a| a.t.iter().map(|&t| micros(t))),
        )
        .collect();
    times.insert(micros(diagram.duration));
    for us in times {
        let t = us as f64 / 1e6;
        let _ = write!(out, "{t:.6}");
        for c in &diagram.channels {
            let v = match c.level_at(t + 1e-7) {
                Level::Low => 0,
                Level::High => 1,
                Level::Alarm => 2,
            };
            let _ = write!(out, ",{v}");
        }
        for a in &diagram.analog {
            // Sample and hold: the value of the last sample at or before `t`.
            let at = a.t.partition_point(|&x| x <= t + 1e-7);
            match at.checked_sub(1) {
                Some(i) => {
                    let _ = write!(out, ",{:.3}", a.v[i]);
                }
                None => out.push(','),
            }
        }
        out.push('\n');
    }
    out
}

fn quoted(s: &str) -> String {
    // A leading =, + or - would be run as a formula by a spreadsheet.
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn level(on: bool) -> Level {
    if on { Level::High } else { Level::Low }
}

/// Input or driven contact, for a symbol that switches; `None` for the rest.
fn contact_kind(
    symbol: &SymbolInstance,
    driven: &BTreeSet<novo_core::DeviceId>,
) -> Option<SignalKind> {
    let key = symbol.symbol.0.as_str();
    if symbol.pass_through.is_empty() || is_load(symbol) || key.contains("/terminals/") {
        return None;
    }
    if symbol.device().is_some_and(|d| driven.contains(&d)) {
        return Some(SignalKind::Contact);
    }
    let operated = ["/operators/", "/switches/", "/sensors/", "/contacts/"]
        .iter()
        .any(|part| key.contains(part));
    (operated || hand_kind(key) == HandKind::Protective).then_some(SignalKind::Input)
}

/// `-K1`, `-K1 13-14`, `-K1 1-2 (3 poles)`.
fn signal_name(project: &Project, symbol: &SymbolInstance, kind: SignalKind) -> String {
    let tag = symbol
        .device()
        .and_then(|d| project.device(d))
        .map_or_else(|| format!("symbol {}", symbol.id.0), |d| d.tag.to_string());
    if kind != SignalKind::Contact {
        return tag;
    }
    let pins: Vec<&str> = symbol
        .pass_through
        .first()
        .into_iter()
        .flatten()
        .filter_map(|&p| symbol.pins.get(usize::from(p)))
        .map(|p| p.name.as_str())
        .collect();
    let mut name = format!("{tag} {}", pins.join("-"));
    if symbol.pass_through.len() > 1 {
        let _ = write!(name, " ({} poles)", symbol.pass_through.len());
    }
    name
}

/// Sort key that puts `-K2` before `-K10`.
fn natural(name: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut number: Option<u64> = None;
    for c in name.chars() {
        match c.to_digit(10) {
            Some(d) => number = Some(number.unwrap_or(0).saturating_mul(10) + u64::from(d)),
            None => {
                if let Some(n) = number.take() {
                    out.push((std::mem::take(&mut text), n));
                }
                text.push(c);
            }
        }
    }
    out.push((text, number.unwrap_or(0)));
    out
}
