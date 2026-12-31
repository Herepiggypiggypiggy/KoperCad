//! A virtual PLC around the program interpreter: a CPU that is in STOP, RUN or FAULT, scans on a
//! fixed cycle (or free running) with a modelled scan time and a watchdog, restarts cold or warm,
//! holds forces, records trends, stops on a break condition, and records and replays a run.
//!
//! Everything is deterministic: the scan jitter comes from a seed in the [`ScanConfig`], the
//! controller never reads a wall clock, and two runs fed the same inputs and the same operator
//! actions give the same state at every scan. That is what [`Recording`] relies on.
//!
//! The timing is a model, not firmware. The scan time of a program is its statement count times
//! `ns_per_step` plus a fixed cost for moving the I/O image; both numbers are estimates until a
//! CPU family profile supplies them. The interpreter runs the IEC 61131-3 subset documented in
//! [`program`](super); it is not any maker's firmware.
//!
//! Field side: a plant model hands the controller its input image and takes the output image the
//! controller reports (see [`IoImage`]). Nothing here depends on a plant.

use std::collections::{BTreeMap, VecDeque};

use super::address::{Address, Space};
use super::model::Program;
use super::value::Value;
use super::vm::{Runtime, RuntimeError};

// ---- the I/O image ----------------------------------------------------------------------------

/// One value in an I/O image. A `Real` on a word address is rounded to the nearest count; the
/// image carries raw counts, scaling belongs to the card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IoValue {
    Bool(bool),
    Int(i64),
    Real(f64),
}

impl IoValue {
    fn to_value(self, address: Address) -> Value {
        if address.is_bit() {
            Value::Bool(self.as_bool())
        } else {
            Value::Int(self.as_int())
        }
    }

    fn from_value(value: Value) -> IoValue {
        match value {
            Value::Bool(b) => IoValue::Bool(b),
            Value::Int(i) | Value::Time(i) => IoValue::Int(i),
            Value::Real(r) => IoValue::Real(r),
            // Text never reaches an I/O address; a count of characters is the closest number.
            Value::Str(t) => IoValue::Int(t.len() as i64),
        }
    }

    pub fn as_bool(self) -> bool {
        match self {
            IoValue::Bool(b) => b,
            IoValue::Int(i) => i != 0,
            IoValue::Real(r) => r != 0.0,
        }
    }

    pub fn as_int(self) -> i64 {
        match self {
            IoValue::Bool(b) => i64::from(b),
            IoValue::Int(i) => i,
            IoValue::Real(r) => r.round() as i64,
        }
    }

    pub fn as_real(self) -> f64 {
        match self {
            IoValue::Bool(b) => f64::from(u8::from(b)),
            IoValue::Int(i) => i as f64,
            IoValue::Real(r) => r,
        }
    }
}

/// Addresses to values, keyed by the normalised address text (`%IX0.0`, `%QW66`). `%I0.0` and
/// `I0.0` name the same bit; a key that is not an address is ignored.
pub type IoImage = BTreeMap<String, IoValue>;

// ---- configuration -----------------------------------------------------------------------------

/// How the CPU's scan behaves. All times are microseconds.
#[derive(Debug, Clone, PartialEq)]
pub struct ScanConfig {
    /// The period of the cyclic task; `None` scans as fast as the program allows (free running),
    /// the period then being the previous scan's own time.
    pub cycle_us: Option<i64>,
    /// The cyclic task starts up to this much early or late, drawn from `seed`.
    pub jitter_us: i64,
    pub seed: u64,
    /// A scan that takes longer than this puts the CPU in FAULT.
    pub watchdog_us: i64,
    /// Fixed cost of reading the input image and writing the output image, half each.
    pub io_us: i64,
    /// Cost of one executed statement, in nanoseconds (an estimate).
    pub ns_per_step: i64,
    /// Input filter of the digital input cards; part of the latency estimate, not of the scan.
    pub input_filter_us: i64,
}

impl Default for ScanConfig {
    fn default() -> Self {
        ScanConfig {
            cycle_us: Some(10_000),
            jitter_us: 0,
            seed: 1,
            watchdog_us: 150_000,
            io_us: 200,
            ns_per_step: 100,
            input_filter_us: 3_000,
        }
    }
}

impl ScanConfig {
    /// A cyclic task of `ms` milliseconds.
    pub fn cyclic_ms(ms: i64) -> ScanConfig {
        ScanConfig {
            cycle_us: Some(ms * 1_000),
            ..ScanConfig::default()
        }
    }

    /// Statements one scan may run before the watchdog stops it.
    fn step_budget(&self) -> u64 {
        let logic_us = (self.watchdog_us - self.io_us).max(0);
        (logic_us.saturating_mul(1_000) / self.ns_per_step.max(1)).max(1) as u64
    }
}

// ---- modes, faults -----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// The scan ran past the watchdog time.
    Watchdog { limit_us: i64 },
    /// The program stopped itself (division by zero, a runaway loop, an index out of range).
    Program(RuntimeError),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Watchdog { limit_us } => {
                write!(
                    f,
                    "scan time exceeded the watchdog ({} ms)",
                    *limit_us as f64 / 1e3
                )
            }
            Fault::Program(e) => write!(f, "program fault, {e}"),
        }
    }
}

/// The CPU's state, as its LEDs would show it.
#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    /// Not running the program; outputs are off (forced outputs stay forced).
    Stop,
    Run,
    /// Stopped by a fault; leaves FAULT only through [`Controller::start`].
    Fault(Fault),
}

/// What a start does with the program's variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    /// Everything back to its initial value, retained variables included.
    Cold,
    /// `VAR RETAIN` and `VAR PERSISTENT` variables keep their values; the rest start again.
    Warm,
}

// ---- signals, breakpoints, trends --------------------------------------------------------------

/// Something that has a number: an I/O address or a program variable.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    Address(Address),
    Variable(String),
}

impl Signal {
    /// `%IX0.0` or `I0.0` is an address; anything else is a variable name. (A variable cannot
    /// contain a dot or start with `%`, so the two never collide.)
    pub fn parse(text: &str) -> Signal {
        let t = text.trim();
        match Address::parse(t) {
            Some(a) if t.starts_with('%') || t.contains('.') => Signal::Address(a),
            _ => Signal::Variable(t.to_owned()),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Signal::Address(a) => a.to_string(),
            Signal::Variable(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    fn test(self, a: f64, b: f64) -> bool {
        match self {
            Cmp::Eq => (a - b).abs() < 1e-9,
            Cmp::Ne => (a - b).abs() >= 1e-9,
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Cmp::Eq => "=",
            Cmp::Ne => "<>",
            Cmp::Lt => "<",
            Cmp::Le => "<=",
            Cmp::Gt => ">",
            Cmp::Ge => ">=",
        }
    }
}

/// A condition to stop on: `run = TRUE`, `count >= 5`, `%IX0.0 = 1`.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub signal: Signal,
    pub cmp: Cmp,
    pub value: f64,
}

impl Condition {
    pub fn parse(text: &str) -> Result<Condition, String> {
        // Two-character operators first.
        for (op, cmp) in [
            ("<>", Cmp::Ne),
            ("<=", Cmp::Le),
            (">=", Cmp::Ge),
            ("=", Cmp::Eq),
            ("<", Cmp::Lt),
            (">", Cmp::Gt),
        ] {
            if let Some((left, right)) = text.split_once(op) {
                let right = right.trim();
                let value = match right.to_ascii_uppercase().as_str() {
                    "TRUE" => 1.0,
                    "FALSE" => 0.0,
                    other => other
                        .parse::<f64>()
                        .map_err(|_| format!("`{right}` is not TRUE, FALSE or a number"))?,
                };
                if left.trim().is_empty() {
                    return Err("the condition has no signal on its left".into());
                }
                return Ok(Condition {
                    signal: Signal::parse(left),
                    cmp,
                    value,
                });
            }
        }
        Err(format!("`{text}` has no comparison (=, <>, <, <=, >, >=)"))
    }

    /// Whether a value meets the condition.
    pub fn holds(&self, value: f64) -> bool {
        self.cmp.test(value, self.value)
    }

    pub fn label(&self) -> String {
        format!(
            "{} {} {}",
            self.signal.label(),
            self.cmp.symbol(),
            self.value
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Breakpoint {
    pub id: u32,
    pub condition: Condition,
    /// Whether the condition held at the end of the last scan; the breakpoint fires on the scan
    /// it turns true, not on every scan it stays true.
    armed_true: bool,
}

/// Why the controller is paused.
#[derive(Debug, Clone, PartialEq)]
pub enum Pause {
    Requested,
    Breakpoint { id: u32, label: String },
    Stepped,
}

/// One sample of every trend channel at the start of a scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub scan: u64,
    pub time_us: i64,
    pub values: Vec<f64>,
}

/// A recorder of signals over time, kept in a ring of the last `capacity` samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Trend {
    pub channels: Vec<Signal>,
    /// Sample every this many scans.
    pub every: u32,
    pub capacity: usize,
    samples: VecDeque<Sample>,
}

impl Default for Trend {
    fn default() -> Self {
        Trend {
            channels: Vec::new(),
            every: 1,
            capacity: 4_000,
            samples: VecDeque::new(),
        }
    }
}

impl Trend {
    pub fn samples(&self) -> impl Iterator<Item = &Sample> {
        self.samples.iter()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    /// The samples as CSV: a header with the channel labels, then one line per sample with the
    /// scan number, the time in seconds and every value.
    pub fn to_csv(&self) -> String {
        let mut out = String::from("scan,seconds");
        for c in &self.channels {
            out.push(',');
            out.push_str(&c.label().replace([',', '"', '\n'], "_"));
        }
        out.push('\n');
        for s in &self.samples {
            out.push_str(&format!("{},{}", s.scan, s.time_us as f64 / 1e6));
            for v in &s.values {
                out.push_str(&format!(",{v}"));
            }
            out.push('\n');
        }
        out
    }

    /// The values of channel `index` over time, as `(seconds, value)`.
    pub fn series(&self, index: usize) -> Vec<(f64, f64)> {
        self.samples
            .iter()
            .filter_map(|s| s.values.get(index).map(|v| (s.time_us as f64 / 1e6, *v)))
            .collect()
    }
}

// ---- forces ------------------------------------------------------------------------------------

/// A forced I/O point. An input force replaces what the field presents; an output force replaces
/// what the program writes, in RUN and in STOP.
#[derive(Debug, Clone, PartialEq)]
pub struct Force {
    pub address: Address,
    pub value: IoValue,
}

// ---- reports -----------------------------------------------------------------------------------

/// An input edge and the output edge it led to, with the latency the model gives. The input
/// changed somewhere between the previous scan's read and this one's, so the latency is a range:
/// best case the change came just before the read, worst case just after the previous read.
/// The input filter is included in both. An estimate, not a measurement.
#[derive(Debug, Clone, PartialEq)]
pub struct Reaction {
    pub input: String,
    pub output: String,
    pub input_scan: u64,
    pub output_scan: u64,
    pub best_us: i64,
    pub worst_us: i64,
}

/// What one scan did.
#[derive(Debug, Clone, PartialEq)]
pub struct ScanReport {
    pub scan: u64,
    /// Controller time at the start of the scan.
    pub time_us: i64,
    pub mode: Mode,
    /// Time since the previous scan started (the cycle, plus jitter).
    pub period_us: i64,
    /// Modelled scan time: read, logic and write.
    pub exec_us: i64,
    pub read_us: i64,
    pub logic_us: i64,
    pub write_us: i64,
    /// Statements the program executed.
    pub steps: u64,
    /// The scan took longer than the cycle, so the next one starts late.
    pub overrun: bool,
    /// What the output cards present to the field: the program's outputs with forces on top.
    pub outputs: IoImage,
    /// Output edges this scan, paired with the input edge they followed.
    pub reactions: Vec<Reaction>,
    pub paused: Option<Pause>,
}

impl ScanReport {
    /// Share of the period the scan used, 0..1 and over when it overran.
    pub fn load(&self) -> f64 {
        if self.period_us > 0 {
            self.exec_us as f64 / self.period_us as f64
        } else {
            0.0
        }
    }
}

/// Counters over the whole run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanStats {
    pub scans: u64,
    pub overruns: u64,
    pub min_exec_us: Option<i64>,
    pub max_exec_us: i64,
    pub last_exec_us: i64,
    pub last_period_us: i64,
}

// ---- record and replay -------------------------------------------------------------------------

/// What an operator or the field did, in the order it happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A scan, with the inputs presented for it.
    Scan(IoImage),
    Start(Restart),
    Stop,
    Force(String, IoValue),
    Unforce(String),
    UnforceAll,
}

/// A run to replay: the controller as it was when recording began and every event after it, each
/// scan with the state fingerprint it ended in.
#[derive(Debug, Clone)]
pub struct Recording {
    start: Box<Controller>,
    events: Vec<(Event, u64)>,
}

impl Recording {
    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.iter().map(|(e, _)| e)
    }

    pub fn scans(&self) -> usize {
        self.events
            .iter()
            .filter(|(e, _)| matches!(e, Event::Scan(_)))
            .count()
    }
}

/// The first scan whose state differed from the recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    pub event: usize,
    pub expected: u64,
    pub got: u64,
}

#[derive(Debug, Clone)]
pub struct Replay {
    /// The controller at the end of the replay.
    pub controller: Controller,
    pub scans: usize,
    pub divergence: Option<Divergence>,
}

/// The state of a controller at one moment, see [`Controller::snapshot_state`].
#[derive(Debug, Clone)]
pub struct Snapshot {
    runtime: Runtime,
    time_us: i64,
    scans: u64,
}

impl Snapshot {
    /// Controller time when it was taken, microseconds.
    pub fn time_us(&self) -> i64 {
        self.time_us
    }

    pub fn scans(&self) -> u64 {
        self.scans
    }
}

// ---- the controller ----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Controller {
    runtime: Runtime,
    config: ScanConfig,
    mode: Mode,
    /// What the field presented last, by address; the next scan reads this plus the forces.
    inputs: BTreeMap<Address, Value>,
    forces: BTreeMap<Address, Value>,
    rng: u64,
    time_us: i64,
    scan_no: u64,
    stats: ScanStats,
    breakpoints: Vec<Breakpoint>,
    next_break: u32,
    pause: Option<Pause>,
    trend: Trend,
    /// Effective inputs (field plus forces) at the previous scan.
    prev_inputs: BTreeMap<Address, Value>,
    prev_outputs: BTreeMap<Address, Value>,
    last_edge: Option<(Address, u64)>,
    reactions: VecDeque<Reaction>,
    recorder: Option<Recording>,
    /// The caller's period for the next scan only (a frame of the live view).
    frame_period: Option<i64>,
}

const REACTION_KEEP: usize = 64;

impl Controller {
    /// A CPU holding `program`, in STOP.
    pub fn new(program: Program, config: ScanConfig) -> Controller {
        let runtime = Runtime::new(program).with_limits(100_000, config.step_budget());
        Controller {
            runtime,
            rng: config.seed,
            config,
            mode: Mode::Stop,
            inputs: BTreeMap::new(),
            forces: BTreeMap::new(),
            time_us: 0,
            scan_no: 0,
            stats: ScanStats::default(),
            breakpoints: Vec::new(),
            next_break: 1,
            pause: None,
            trend: Trend::default(),
            prev_inputs: BTreeMap::new(),
            prev_outputs: BTreeMap::new(),
            last_edge: None,
            reactions: VecDeque::new(),
            recorder: None,
            frame_period: None,
        }
    }

    /// A CPU already in RUN after a cold start.
    pub fn running(program: Program, config: ScanConfig) -> Controller {
        let mut c = Controller::new(program, config);
        c.start(Restart::Cold);
        c
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    /// A copy of the program's state (every variable, timer and block, the I/O image, the clock),
    /// to come back to with [`Controller::restore_state`]. Forces, breakpoints and the mode are not
    /// part of it; going back drops the trend samples taken after the snapshot.
    pub fn snapshot_state(&self) -> Snapshot {
        Snapshot {
            runtime: self.runtime.clone(),
            time_us: self.time_us,
            scans: self.scan_no,
        }
    }

    /// Puts the state of `snapshot` back. The program text must be the one the snapshot was taken
    /// from; after an online change it may not be, and `false` says nothing was restored.
    pub fn restore_state(&mut self, snapshot: &Snapshot) -> bool {
        if !self.runtime.same_program(&snapshot.runtime) {
            return false;
        }
        self.runtime = snapshot.runtime.clone();
        self.time_us = snapshot.time_us;
        self.scan_no = snapshot.scans;
        // The trend must not run backwards: samples from after the snapshot belong to a run that
        // no longer happened.
        let back = snapshot.scans;
        self.trend.samples.retain(|s| s.scan <= back);
        true
    }

    /// An online change: `program` replaces the running one without a restart. Variables and
    /// blocks of the same name and type keep their state (see [`Runtime::adopt`]); the mode,
    /// forces, trend, breakpoints and the clock are untouched. The next scan runs the new program.
    pub fn online_change(&mut self, program: Program) -> super::vm::Adopted {
        let mut fresh = Runtime::new(program);
        let report = fresh.adopt(&self.runtime);
        self.runtime = fresh;
        report
    }

    /// For writing a variable from the watch table. The write is not recorded: replay a run that
    /// uses it and the states diverge, which is what a hand edit of program memory is.
    pub fn runtime_mut(&mut self) -> &mut Runtime {
        &mut self.runtime
    }

    pub fn config(&self) -> &ScanConfig {
        &self.config
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    pub fn is_running(&self) -> bool {
        self.mode == Mode::Run
    }

    pub fn time_us(&self) -> i64 {
        self.time_us
    }

    pub fn stats(&self) -> &ScanStats {
        &self.stats
    }

    pub fn paused(&self) -> Option<&Pause> {
        self.pause.as_ref()
    }

    pub fn reactions(&self) -> impl Iterator<Item = &Reaction> {
        self.reactions.iter()
    }

    /// Changes the scan behaviour while running (cycle, jitter, watchdog, speed).
    pub fn set_config(&mut self, config: ScanConfig) {
        self.runtime.set_limits(100_000, config.step_budget());
        self.rng = config.seed;
        self.config = config;
    }

    // ---- modes ----------------------------------------------------------------------------

    /// STOP or FAULT to RUN. A cold start clears every variable; a warm start keeps the retained
    /// ones. Either way the outputs start from off.
    pub fn start(&mut self, how: Restart) {
        self.log(Event::Start(how), 0);
        match how {
            Restart::Cold => self.runtime.reset(),
            Restart::Warm => self.runtime.warm_reset(),
        }
        self.mode = Mode::Run;
        self.prev_outputs.clear();
        self.last_edge = None;
    }

    pub fn stop(&mut self) {
        self.log(Event::Stop, 0);
        self.mode = Mode::Stop;
    }

    // ---- forces ---------------------------------------------------------------------------

    /// Forces an input or output point. `false` when `address` is not an input or output address.
    pub fn force(&mut self, address: &str, value: IoValue) -> bool {
        match Address::parse(address) {
            Some(a) if a.space != Space::Memory => {
                self.log(Event::Force(a.to_string(), value), 0);
                self.forces.insert(a, value.to_value(a));
                true
            }
            _ => false,
        }
    }

    pub fn unforce(&mut self, address: &str) {
        if let Some(a) = Address::parse(address) {
            self.log(Event::Unforce(a.to_string()), 0);
            self.forces.remove(&a);
        }
    }

    pub fn unforce_all(&mut self) {
        self.log(Event::UnforceAll, 0);
        self.forces.clear();
    }

    pub fn forces(&self) -> Vec<Force> {
        self.forces
            .iter()
            .map(|(a, v)| Force {
                address: *a,
                value: IoValue::from_value(*v),
            })
            .collect()
    }

    /// What a handover must say: forced points are still in the controller. One line per force,
    /// empty when none is left.
    pub fn handover_findings(&self) -> Vec<String> {
        self.forces
            .iter()
            .map(|(a, v)| {
                format!(
                    "{a} is forced to {v}: a forced point ignores the {}",
                    if a.space == Space::Input {
                        "field"
                    } else {
                        "program"
                    }
                )
            })
            .collect()
    }

    // ---- debugging ------------------------------------------------------------------------

    pub fn add_breakpoint(&mut self, condition: Condition) -> u32 {
        let id = self.next_break;
        self.next_break += 1;
        self.breakpoints.push(Breakpoint {
            id,
            condition,
            armed_true: false,
        });
        id
    }

    pub fn remove_breakpoint(&mut self, id: u32) {
        self.breakpoints.retain(|b| b.id != id);
    }

    pub fn breakpoints(&self) -> &[Breakpoint] {
        &self.breakpoints
    }

    /// Holds the controller between scans: [`Controller::scan`] does nothing until
    /// [`Controller::resume`] or [`Controller::step_scan`].
    pub fn pause(&mut self) {
        self.pause.get_or_insert(Pause::Requested);
    }

    pub fn resume(&mut self) {
        self.pause = None;
    }

    /// Exactly one scan while paused (or not), then paused again.
    pub fn step_scan(&mut self, inputs: &IoImage) -> ScanReport {
        self.step_with(inputs, None)
    }

    /// [`Controller::step_scan`] for a caller that owns the clock, see [`Controller::scan_frame`].
    pub fn step_scan_frame(&mut self, inputs: &IoImage, period_us: i64) -> ScanReport {
        self.step_with(inputs, Some(period_us))
    }

    fn step_with(&mut self, inputs: &IoImage, period_us: Option<i64>) -> ScanReport {
        self.pause = None;
        self.frame_period = period_us;
        let mut report = self.run_scan(inputs);
        if report.paused.is_none() {
            self.pause = Some(Pause::Stepped);
            report.paused = self.pause.clone();
        }
        report
    }

    pub fn trend(&self) -> &Trend {
        &self.trend
    }

    pub fn trend_mut(&mut self) -> &mut Trend {
        &mut self.trend
    }

    /// Adds a channel (an address or a variable name) to the trend. Existing samples keep their
    /// shape: the new channel reads 0 for them.
    pub fn trend_add(&mut self, text: &str) {
        self.trend.channels.push(Signal::parse(text));
        for s in &mut self.trend.samples {
            s.values.push(0.0);
        }
    }

    // ---- the scan -------------------------------------------------------------------------

    /// One scan. `inputs` updates the input image (addresses it does not name keep their last
    /// value); the report carries the output image for the field side. While paused nothing runs
    /// and the report says so.
    pub fn scan(&mut self, inputs: &IoImage) -> ScanReport {
        if let Some(p) = &self.pause {
            return self.idle_report(Some(p.clone()));
        }
        self.run_scan(inputs)
    }

    /// One scan lasting `period_us` of controller time, for a caller that owns the clock (a frame
    /// of the live view) instead of letting the cyclic task set it. Cycle and jitter are ignored
    /// for this scan; scan time, watchdog and overrun work as usual.
    pub fn scan_frame(&mut self, inputs: &IoImage, period_us: i64) -> ScanReport {
        if let Some(p) = &self.pause {
            return self.idle_report(Some(p.clone()));
        }
        self.frame_period = Some(period_us);
        self.run_scan(inputs)
    }

    fn run_scan(&mut self, inputs: &IoImage) -> ScanReport {
        for (key, value) in inputs {
            if let Some(a) = Address::parse(key) {
                self.inputs.insert(a, value.to_value(a));
            }
        }
        let report = match self.mode {
            Mode::Run => self.run_cpu(),
            _ => self.stopped_scan(),
        };
        if let Some(rec) = &mut self.recorder {
            // The hash is of the state after the scan, filled in once it is known.
            rec.events.push((Event::Scan(inputs.clone()), 0));
        }
        let hash = self.runtime.state_hash();
        if let Some(rec) = &mut self.recorder
            && let Some(last) = rec.events.last_mut()
        {
            last.1 = hash;
        }
        report
    }

    fn effective_inputs(&self) -> BTreeMap<Address, Value> {
        let mut image = self.inputs.clone();
        for (a, v) in &self.forces {
            if a.space == Space::Input {
                image.insert(*a, *v);
            }
        }
        image
    }

    fn next_period(&mut self) -> (i64, i64) {
        if let Some(p) = self.frame_period.take() {
            let p = p.max(1);
            return (p, p);
        }
        match self.config.cycle_us {
            Some(cycle) => {
                let j = self.config.jitter_us.max(0);
                let offset = if j == 0 {
                    0
                } else {
                    self.rng = self
                        .rng
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    ((self.rng >> 33) % (2 * j as u64 + 1)) as i64 - j
                };
                ((cycle + offset).max(1), cycle)
            }
            None => {
                let p = self.stats.last_exec_us.max(self.config.io_us).max(1);
                (p, p)
            }
        }
    }

    fn run_cpu(&mut self) -> ScanReport {
        let (period, nominal) = self.next_period();
        let start = self.time_us;
        self.scan_no += 1;
        let effective = self.effective_inputs();
        for (a, v) in &effective {
            self.runtime.set_input(*a, *v);
        }
        let result = self.runtime.scan(period);
        let steps = self.runtime.steps();
        let logic_us = (steps as i64 * self.config.ns_per_step) / 1_000;
        let read_us = self.config.io_us / 2;
        let write_us = self.config.io_us - read_us;
        let mut exec_us = read_us + logic_us + write_us;
        if let Err(e) = result {
            let fault = if e.message.contains("watchdog") {
                exec_us = self.config.watchdog_us;
                Fault::Watchdog {
                    limit_us: self.config.watchdog_us,
                }
            } else {
                Fault::Program(e)
            };
            self.mode = Mode::Fault(fault);
        } else if exec_us > self.config.watchdog_us {
            self.mode = Mode::Fault(Fault::Watchdog {
                limit_us: self.config.watchdog_us,
            });
        }
        let overrun = self.config.cycle_us.is_some() && exec_us > nominal;
        self.time_us += if overrun { exec_us } else { period };
        self.stats.scans += 1;
        self.stats.overruns += u64::from(overrun);
        self.stats.min_exec_us = Some(self.stats.min_exec_us.map_or(exec_us, |m| m.min(exec_us)));
        self.stats.max_exec_us = self.stats.max_exec_us.max(exec_us);
        self.stats.last_exec_us = exec_us;
        self.stats.last_period_us = period;

        let faulted = matches!(self.mode, Mode::Fault(_));
        let outputs = self.output_image(!faulted);
        let mut reactions = Vec::new();
        if !faulted {
            reactions = self.find_reactions(&effective, &outputs, exec_us, period);
        }
        self.prev_inputs = effective;
        self.prev_outputs = outputs
            .iter()
            .filter_map(|(k, v)| Address::parse(k).map(|a| (a, v.to_value(a))))
            .collect();
        for r in &reactions {
            if self.reactions.len() == REACTION_KEEP {
                self.reactions.pop_front();
            }
            self.reactions.push_back(r.clone());
        }
        self.sample_trend(start);
        let paused = if faulted {
            None
        } else {
            self.check_breakpoints()
        };
        if paused.is_some() {
            self.pause = paused.clone();
        }
        ScanReport {
            scan: self.scan_no,
            time_us: start,
            mode: self.mode.clone(),
            period_us: period,
            exec_us,
            read_us,
            logic_us,
            write_us,
            steps,
            overrun,
            outputs,
            reactions,
            paused,
        }
    }

    fn stopped_scan(&mut self) -> ScanReport {
        let (period, _) = self.next_period();
        let start = self.time_us;
        self.time_us += period;
        self.scan_no += 1;
        self.prev_inputs = self.effective_inputs();
        let outputs = self.output_image(false);
        self.prev_outputs = outputs
            .iter()
            .filter_map(|(k, v)| Address::parse(k).map(|a| (a, v.to_value(a))))
            .collect();
        self.sample_trend(start);
        ScanReport {
            scan: self.scan_no,
            time_us: start,
            mode: self.mode.clone(),
            period_us: period,
            exec_us: 0,
            read_us: 0,
            logic_us: 0,
            write_us: 0,
            steps: 0,
            overrun: false,
            outputs,
            reactions: Vec::new(),
            paused: None,
        }
    }

    fn idle_report(&self, paused: Option<Pause>) -> ScanReport {
        ScanReport {
            scan: self.scan_no,
            time_us: self.time_us,
            mode: self.mode.clone(),
            period_us: 0,
            exec_us: 0,
            read_us: 0,
            logic_us: 0,
            write_us: 0,
            steps: 0,
            overrun: false,
            outputs: self.output_image(self.mode == Mode::Run),
            reactions: Vec::new(),
            paused,
        }
    }

    /// What the output cards present: the program's outputs when `live`, off otherwise, with the
    /// forced points on top.
    fn output_image(&self, live: bool) -> IoImage {
        let mut image = IoImage::new();
        for a in self
            .runtime
            .program()
            .addresses
            .iter()
            .filter(|a| a.space == Space::Output)
        {
            let v = if live {
                self.runtime.output(*a)
            } else if a.is_bit() {
                Value::Bool(false)
            } else {
                Value::Int(0)
            };
            image.insert(a.to_string(), IoValue::from_value(v));
        }
        if live {
            for (a, v) in self.runtime.outputs() {
                image.insert(a.to_string(), IoValue::from_value(v));
            }
        }
        for (a, v) in &self.forces {
            if a.space == Space::Output {
                image.insert(a.to_string(), IoValue::from_value(*v));
            }
        }
        image
    }

    fn find_reactions(
        &mut self,
        effective: &BTreeMap<Address, Value>,
        outputs: &IoImage,
        exec_us: i64,
        period_us: i64,
    ) -> Vec<Reaction> {
        for (a, v) in effective {
            if a.is_bit()
                && self
                    .prev_inputs
                    .get(a)
                    .is_some_and(|p| p.as_bool() != v.as_bool())
            {
                self.last_edge = Some((*a, self.scan_no));
            }
        }
        let mut found = Vec::new();
        let Some((input, input_scan)) = self.last_edge else {
            return found;
        };
        for (key, value) in outputs {
            let Some(a) = Address::parse(key) else {
                continue;
            };
            if !a.is_bit() {
                continue;
            }
            let before = self.prev_outputs.get(&a).is_some_and(|p| p.as_bool());
            if before != value.as_bool() && !self.forces.contains_key(&a) {
                let scans_later = (self.scan_no - input_scan) as i64;
                let filter = self.config.input_filter_us;
                found.push(Reaction {
                    input: input.to_string(),
                    output: key.clone(),
                    input_scan,
                    output_scan: self.scan_no,
                    best_us: filter + scans_later * period_us + exec_us,
                    worst_us: filter + (scans_later + 1) * period_us + exec_us,
                });
            }
        }
        found
    }

    // ---- reading signals ------------------------------------------------------------------

    /// The number a signal has now: an input as the program saw it (forces included), an output
    /// as the field sees it, a variable as held.
    pub fn read(&self, signal: &Signal) -> Option<f64> {
        match signal {
            Signal::Address(a) => Some(match a.space {
                Space::Input => self.effective_inputs().get(a).map_or(0.0, |v| v.as_real()),
                Space::Output => self
                    .forces
                    .get(a)
                    .copied()
                    .unwrap_or_else(|| self.runtime.output(*a))
                    .as_real(),
                Space::Memory => self.runtime.get(&a.to_string()).map_or(0.0, Value::as_real),
            }),
            Signal::Variable(name) => self.runtime.number(name),
        }
    }

    fn sample_trend(&mut self, start: i64) {
        if self.trend.channels.is_empty()
            || !self
                .scan_no
                .is_multiple_of(u64::from(self.trend.every.max(1)))
        {
            return;
        }
        let values = self
            .trend
            .channels
            .iter()
            .map(|c| self.read(c).unwrap_or(f64::NAN))
            .collect();
        if self.trend.samples.len() >= self.trend.capacity.max(1) {
            self.trend.samples.pop_front();
        }
        self.trend.samples.push_back(Sample {
            scan: self.scan_no,
            time_us: start,
            values,
        });
    }

    fn check_breakpoints(&mut self) -> Option<Pause> {
        let mut hit = None;
        let truth: Vec<bool> = self
            .breakpoints
            .iter()
            .map(|b| {
                self.read(&b.condition.signal)
                    .is_some_and(|v| b.condition.cmp.test(v, b.condition.value))
            })
            .collect();
        for (b, now) in self.breakpoints.iter_mut().zip(truth) {
            if now && !b.armed_true && hit.is_none() {
                hit = Some(Pause::Breakpoint {
                    id: b.id,
                    label: b.condition.label(),
                });
            }
            b.armed_true = now;
        }
        hit
    }

    // ---- record and replay ----------------------------------------------------------------

    fn log(&mut self, event: Event, hash: u64) {
        if let Some(rec) = &mut self.recorder {
            rec.events.push((event, hash));
        }
    }

    /// Starts recording from this exact state. Anything done after this, scans, starts, stops and
    /// forces, can be replayed with [`Recording::replay`].
    pub fn start_recording(&mut self) {
        let mut snapshot = self.clone();
        snapshot.recorder = None;
        self.recorder = Some(Recording {
            start: Box::new(snapshot),
            events: Vec::new(),
        });
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.is_some()
    }

    pub fn stop_recording(&mut self) -> Option<Recording> {
        self.recorder.take()
    }

    /// A fingerprint of the program state, see [`Runtime::state_hash`].
    pub fn state_hash(&self) -> u64 {
        self.runtime.state_hash()
    }
}

impl Recording {
    /// Runs the recording again from its start and checks every scan ends in the recorded state.
    pub fn replay(&self) -> Replay {
        let mut c = (*self.start).clone();
        let mut divergence = None;
        let mut scans = 0;
        for (i, (event, expected)) in self.events.iter().enumerate() {
            match event {
                Event::Scan(inputs) => {
                    c.run_scan(inputs);
                    scans += 1;
                    let got = c.state_hash();
                    if got != *expected && divergence.is_none() {
                        divergence = Some(Divergence {
                            event: i,
                            expected: *expected,
                            got,
                        });
                    }
                }
                Event::Start(how) => c.start(*how),
                Event::Stop => c.stop(),
                Event::Force(a, v) => {
                    c.force(a, *v);
                }
                Event::Unforce(a) => c.unforce(a),
                Event::UnforceAll => c.unforce_all(),
            }
        }
        Replay {
            controller: c,
            scans,
            divergence,
        }
    }
}
