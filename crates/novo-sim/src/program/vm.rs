//! The scan: read inputs, run the program once, write outputs.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::address::{Address, Size, Space};
use super::ast::*;
use super::blocks::{FbState, Field};
use super::coverage::Coverage;
use super::model::Program;
use super::ops;
use super::value::{DataType, Value};

/// A fault that stops a scan (the controller would go to STOP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    pub line: u32,
    pub message: String,
}

/// Longest a single loop may run, and most statements one scan may execute,
/// before the watchdog stops the program.
const LOOP_LIMIT: u32 = 100_000;
const SCAN_BUDGET: u64 = 5_000_000;

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug, Clone)]
enum Cell {
    Val(DataType, Value),
    Block(Box<FbState>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Next,
    Exit,
    Continue,
    Return,
}

/// One row of a watch table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watch {
    pub name: String,
    pub ty: String,
    pub value: String,
    pub address: Option<Address>,
}

/// One variable's value for a recorder, see [`Runtime::readings`].
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub name: String,
    pub value: Value,
    pub addressed: bool,
}

/// What an online change did to the state, see [`Runtime::adopt`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Adopted {
    /// Variables and block instances whose value or state carried over.
    pub kept: usize,
    /// In the new program only: they start from their initial value.
    pub added: Vec<String>,
    /// In the old program only: their value is gone.
    pub removed: Vec<String>,
    /// Same name, different type: not carried over.
    pub retyped: Vec<String>,
    /// Constants whose declared value changed: the new value is used.
    pub constants: Vec<String>,
    /// Outputs of the old program that the new text no longer has: they are off now.
    pub outputs_off: Vec<String>,
    /// The contacts that detect an edge (`R_TRIG`-like ladder contacts) cannot be matched to the old
    /// ones, because their number or order changed: they start with no memory, so an input that is
    /// already on can give one edge.
    pub edge_memory_reset: bool,
    /// Sequence charts whose steps changed: they start again at the initial step.
    pub charts_restarted: Vec<String>,
}

impl Adopted {
    /// One line for the window.
    pub fn summary(&self) -> String {
        let list = |v: &[String]| {
            let shown: Vec<&str> = v.iter().take(4).map(String::as_str).collect();
            let more = v.len().saturating_sub(4);
            if more > 0 {
                format!("{} and {more} more", shown.join(", "))
            } else {
                shown.join(", ")
            }
        };
        let mut s = format!("{} variable(s) kept", self.kept);
        if !self.added.is_empty() {
            s.push_str(&format!("; new: {}", list(&self.added)));
        }
        if !self.removed.is_empty() {
            s.push_str(&format!("; removed: {}", list(&self.removed)));
        }
        if !self.retyped.is_empty() {
            s.push_str(&format!(
                "; type changed, restarted: {}",
                list(&self.retyped)
            ));
        }
        if !self.constants.is_empty() {
            s.push_str(&format!("; constant changed: {}", list(&self.constants)));
        }
        if !self.outputs_off.is_empty() {
            s.push_str(&format!(
                "; output gone, now off: {}",
                list(&self.outputs_off)
            ));
        }
        if !self.charts_restarted.is_empty() {
            s.push_str(&format!(
                "; chart restarted at its initial step, its outputs off (its steps changed): {}",
                list(&self.charts_restarted)
            ));
        }
        if self.edge_memory_reset {
            s.push_str("; edge contacts restarted, one held input can give one edge");
        }
        s
    }
}

/// A program with its state: variables, block instances, the I/O image and
/// the clock.
#[derive(Debug, Clone)]
pub struct Runtime {
    program: Arc<Program>,
    cells: Vec<Cell>,
    probes: Vec<bool>,
    inputs: BTreeMap<Address, Value>,
    outputs: BTreeMap<Address, Value>,
    memory: BTreeMap<Address, Value>,
    now_us: i64,
    scans: u64,
    steps: u64,
    loop_limit: u32,
    scan_budget: u64,
    /// What the runs executed, when a test bench asked for it.
    cover: Option<Box<Coverage>>,
    /// How often each source line ran, when a profile was asked for.
    profile: Option<BTreeMap<u32, u64>>,
}

fn fresh_cells(program: &Program) -> Vec<Cell> {
    program
        .vars
        .iter()
        .map(|v| match &v.ty {
            VarType::Elem(t) => Cell::Val(*t, v.init),
            VarType::Block(kind) => {
                let mut state = FbState::new(*kind);
                for &(i, value) in &v.block_init {
                    state.inputs[i] = value;
                }
                Cell::Block(Box::new(state))
            }
        })
        .collect()
}

fn zero_of(a: Address) -> Value {
    if a.is_bit() {
        Value::Bool(false)
    } else {
        Value::Int(0)
    }
}

/// An image value as the address's size stores it.
fn image_value(a: Address, v: Value) -> Value {
    match a.size {
        Size::Bit => Value::Bool(v.as_bool()),
        Size::Byte => Value::Int(v.as_int() & 0xFF),
        Size::Word => Value::Int(v.as_int() & 0xFFFF),
        Size::DWord => Value::Int(v.as_int() & 0xFFFF_FFFF),
    }
}

impl Runtime {
    pub fn new(program: Program) -> Runtime {
        Self::from_shared(Arc::new(program))
    }

    pub fn from_shared(program: Arc<Program>) -> Runtime {
        Runtime {
            cells: fresh_cells(&program),
            probes: vec![false; program.probes],
            program,
            inputs: BTreeMap::new(),
            outputs: BTreeMap::new(),
            memory: BTreeMap::new(),
            now_us: 0,
            scans: 0,
            steps: 0,
            loop_limit: LOOP_LIMIT,
            scan_budget: SCAN_BUDGET,
            cover: None,
            profile: None,
        }
    }

    /// Both run the same loaded program (not merely the same text).
    pub fn same_program(&self, other: &Runtime) -> bool {
        Arc::ptr_eq(&self.program, &other.program)
    }

    /// Takes over the state of `old`, the runtime of the program this one replaces (an online
    /// change): every variable and block instance of the same name and type keeps its value, the
    /// I/O image, the clock, the scan count and the watchdog limits carry over. Ladder power-flow
    /// probes start clear. What could not be carried is listed in the answer.
    pub fn adopt(&mut self, old: &Runtime) -> Adopted {
        let mut report = Adopted::default();
        let by_name: BTreeMap<&str, usize> = old
            .program
            .vars
            .iter()
            .enumerate()
            .map(|(i, d)| (d.name.as_str(), i))
            .collect();
        let mut used = vec![false; old.cells.len()];
        // Compiler-made variables (edge memory) are numbered `__1`, `__2`, ...: the number says
        // nothing, so each belongs to the contact that reads the same thing (its type and the
        // variables it reads), not to the one with the same number. A contact that has no match
        // starts without memory.
        let hidden_key = |r: &Runtime, slot: usize| {
            (r.program.vars[slot].ty.clone(), r.program.edge_input(slot))
        };
        let mut old_hidden: Vec<(usize, (VarType, String))> = old
            .program
            .vars
            .iter()
            .enumerate()
            .filter(|(_, d)| d.hidden)
            .map(|(slot, _)| (slot, hidden_key(old, slot)))
            .collect();
        // A sequence chart whose steps changed starts again at its initial step: carrying the old
        // flags over left no step active, or two (a renamed step is a new flag).
        let mut chart_slots = std::collections::BTreeSet::new();
        let mut chart_outputs = std::collections::BTreeSet::new();
        for chart in &self.program.charts {
            let names = |c: &super::model::SfcChart| -> Vec<String> {
                c.steps.iter().map(|s| s.name.clone()).collect()
            };
            let unchanged = old
                .program
                .charts
                .iter()
                .any(|o| o.title == chart.title && names(o) == names(chart));
            if !unchanged {
                report.charts_restarted.push(chart.title.clone());
                // What the old chart's steps drove has no step to switch it off any more.
                for o in old.program.charts.iter().filter(|o| o.title == chart.title) {
                    chart_outputs.extend(o.driven.iter().copied());
                }
                for st in &chart.steps {
                    chart_slots.insert(st.flag);
                    chart_slots.insert(st.timer);
                }
            }
        }
        for (i, decl) in self.program.vars.iter().enumerate() {
            if decl.hidden {
                let key = hidden_key(self, i);
                let matched = old_hidden.iter().position(|(_, k)| *k == key);
                let Some(at) = matched else {
                    if !key.1.is_empty() {
                        report.edge_memory_reset = true;
                    }
                    continue;
                };
                let (j, _) = old_hidden.remove(at);
                used[j] = true;
                match (self.cells.get(i), old.cells.get(j)) {
                    (Some(Cell::Val(t1, _)), Some(Cell::Val(t2, v))) if t1 == t2 => {
                        self.cells[i] = Cell::Val(*t2, *v);
                    }
                    // An edge contact is a hidden block (R_TRIG, F_TRIG): its last input.
                    (Some(Cell::Block(b1)), Some(Cell::Block(b2))) if b1.kind == b2.kind => {
                        self.cells[i] = Cell::Block(b2.clone());
                    }
                    _ => {}
                }
                continue;
            }
            let driven_by_restarted_chart =
                decl.address.is_some_and(|a| chart_outputs.contains(&a));
            if chart_slots.contains(&i) || driven_by_restarted_chart {
                // Fresh: the initial step is active, the others are not (the old flags are dropped
                // without being listed as removed).
                if let Some(&j) = by_name.get(decl.name.as_str()) {
                    used[j] = true;
                }
                continue;
            }
            let Some(&j) = by_name.get(decl.name.as_str()) else {
                report.added.push(decl.name.clone());
                continue;
            };
            used[j] = true;
            if decl.constant {
                // A constant is part of the text: the new value counts.
                if let (Cell::Val(_, new), Cell::Val(_, was)) = (&self.cells[i], &old.cells[j])
                    && new != was
                {
                    report.constants.push(decl.name.clone());
                }
                continue;
            }
            match (&self.cells[i], &old.cells[j]) {
                (Cell::Val(t1, _), Cell::Val(t2, v)) if t1 == t2 => {
                    self.cells[i] = Cell::Val(*t2, *v);
                    report.kept += 1;
                }
                (Cell::Block(b1), Cell::Block(b2)) if b1.kind == b2.kind => {
                    self.cells[i] = Cell::Block(b2.clone());
                    report.kept += 1;
                }
                _ => report.retyped.push(decl.name.clone()),
            }
        }
        for (j, decl) in old.program.vars.iter().enumerate() {
            if !used[j] && !decl.hidden {
                report.removed.push(decl.name.clone());
            }
        }
        self.inputs = old.inputs.clone();
        // An output or marker the new text no longer has is off: nothing writes it any more, so
        // keeping its image could leave a contactor on until the next restart.
        for a in old.outputs.keys() {
            if self.program.addresses.contains(a) {
                if chart_outputs.contains(a) {
                    // Driven by a chart that starts again: off until its steps drive it.
                    continue;
                }
                if let Some(v) = old.outputs.get(a) {
                    self.outputs.insert(*a, *v);
                }
            } else {
                report.outputs_off.push(a.to_string());
            }
        }
        for (a, v) in old.memory.iter() {
            if self.program.addresses.contains(a) {
                self.memory.insert(*a, *v);
            }
        }
        self.now_us = old.now_us;
        self.scans = old.scans;
        self.loop_limit = old.loop_limit;
        self.scan_budget = old.scan_budget;
        report
    }

    /// Starts recording [`Coverage`] (from nothing); [`Runtime::coverage`] reads it.
    pub fn record_coverage(&mut self) {
        self.cover = Some(Box::default());
    }

    /// Starts counting how often each source line runs (from nothing).
    pub fn record_profile(&mut self) {
        self.profile = Some(BTreeMap::new());
    }

    /// Stops counting and forgets the counts.
    pub fn stop_profile(&mut self) {
        self.profile = None;
    }

    pub fn profiling(&self) -> bool {
        self.profile.is_some()
    }

    /// The lines that ran most since [`Runtime::record_profile`], as `(line, times)`, most first;
    /// equal counts in line order.
    pub fn profile_top(&self, n: usize) -> Vec<(u32, u64)> {
        let Some(p) = &self.profile else {
            return Vec::new();
        };
        let mut v: Vec<(u32, u64)> = p.iter().map(|(l, c)| (*l, *c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }

    /// What has run since [`Runtime::record_coverage`].
    pub fn coverage(&self) -> Option<&Coverage> {
        self.cover.as_deref()
    }

    /// Tightens the watchdog for a program nobody vouches for (a shared device
    /// model): the longest a loop may run and the most statements a scan may
    /// execute. Limits only ever shrink, never grow past the defaults.
    pub fn with_limits(mut self, loop_limit: u32, scan_budget: u64) -> Runtime {
        self.set_limits(loop_limit, scan_budget);
        self
    }

    /// [`Runtime::with_limits`] on a running program.
    pub fn set_limits(&mut self, loop_limit: u32, scan_budget: u64) {
        self.loop_limit = loop_limit.min(LOOP_LIMIT);
        self.scan_budget = scan_budget.min(SCAN_BUDGET);
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    /// Cold start: variables back to their initial values, the I/O image,
    /// the clock and every block cleared.
    pub fn reset(&mut self) {
        self.cells = fresh_cells(&self.program);
        self.probes.iter_mut().for_each(|p| *p = false);
        self.inputs.clear();
        self.outputs.clear();
        self.memory.clear();
        self.now_us = 0;
        self.scans = 0;
    }

    /// Warm restart: every variable not declared `RETAIN` or `PERSISTENT` goes back to its
    /// initial value, retained ones and their `%M` memory keep what they hold. The outputs and the
    /// ladder power flow are cleared, the input image is kept (the field did not change) and the
    /// clock keeps counting.
    pub fn warm_reset(&mut self) {
        let fresh = fresh_cells(&self.program);
        let program = Arc::clone(&self.program);
        for (slot, (decl, cell)) in program.vars.iter().zip(fresh).enumerate() {
            if decl.retain {
                continue;
            }
            self.cells[slot] = cell;
            if let Some(a) = decl.address {
                self.memory.remove(&a);
            }
        }
        self.probes.iter_mut().for_each(|p| *p = false);
        self.outputs.clear();
    }

    /// Statements the last scan executed: the basis of the modelled scan time.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// A variable (`count`) or a block parameter (`t1.Q`) as a value.
    pub fn value_of(&self, name: &str) -> Option<Value> {
        if let Some((block, field)) = name.split_once('.') {
            let found = self.block_value(block.trim(), field.trim());
            if found.is_some() {
                return found;
            }
            // A field of a structure or a variable of a user block instance is a variable of
            // its own, named with the dot.
        }
        match self.cells.get(self.program.slot(name)?)? {
            Cell::Val(_, v) => Some(*v),
            Cell::Block(_) => None,
        }
    }

    /// What the `%M` memory image holds at `address` (zero when nothing wrote it).
    pub fn memory_value(&self, address: Address) -> Value {
        self.memory
            .get(&address)
            .copied()
            .unwrap_or_else(|| zero_of(address))
    }

    /// A value of a variable (`count`, or a block parameter `t1.Q`) as a number, for a trend: bool
    /// 0/1, time in seconds.
    pub fn number(&self, name: &str) -> Option<f64> {
        if let Some((block, field)) = name.split_once('.')
            && let Some(v) = self.block_value(block.trim(), field.trim())
        {
            return Some(match v {
                Value::Time(t) => t as f64 / 1e6,
                v => v.as_real(),
            });
        }
        match self.cells.get(self.program.slot(name)?)? {
            Cell::Val(_, Value::Time(t)) => Some(*t as f64 / 1e6),
            Cell::Val(_, v) => Some(v.as_real()),
            Cell::Block(_) => None,
        }
    }

    /// A fingerprint of everything that decides what the next scan does: variables, block state,
    /// the I/O image, the clock. Two runs fed the same inputs give the same fingerprint at every
    /// scan; a replay compares them.
    pub fn state_hash(&self) -> u64 {
        use std::fmt::Write;
        let mut text = String::new();
        let _ = write!(
            text,
            "{:?}|{:?}|{:?}|{:?}|{}",
            self.cells, self.inputs, self.outputs, self.memory, self.now_us
        );
        // FNV-1a: stable across platforms and runs, unlike the std hasher.
        text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    /// Microseconds the program has been running.
    pub fn time_us(&self) -> i64 {
        self.now_us
    }

    pub fn scans(&self) -> u64 {
        self.scans
    }

    // ---- the I/O image ------------------------------------------------

    /// Sets what an input channel reads; takes effect at the next scan.
    pub fn set_input(&mut self, address: Address, value: Value) {
        self.inputs.insert(address, image_value(address, value));
    }

    pub fn set_input_bool(&mut self, address: Address, on: bool) {
        self.set_input(address, Value::Bool(on));
    }

    pub fn input(&self, address: Address) -> Value {
        self.inputs
            .get(&address)
            .copied()
            .unwrap_or_else(|| zero_of(address))
    }

    pub fn output(&self, address: Address) -> Value {
        self.outputs
            .get(&address)
            .copied()
            .unwrap_or_else(|| zero_of(address))
    }

    pub fn output_bool(&self, address: Address) -> bool {
        self.output(address).as_bool()
    }

    /// Every output the program has written, in address order.
    pub fn outputs(&self) -> impl Iterator<Item = (Address, Value)> + '_ {
        self.outputs.iter().map(|(a, v)| (*a, *v))
    }

    // ---- variables ------------------------------------------------------

    /// The value of a variable, by name; a block instance has none (read
    /// `block_value`).
    pub fn get(&self, name: &str) -> Option<Value> {
        match self.cells.get(self.program.slot(name)?)? {
            Cell::Val(_, v) => Some(*v),
            Cell::Block(_) => None,
        }
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.get(name).is_some_and(Value::as_bool)
    }

    /// Writes a variable from outside (a forced value, a test); `false`
    /// when there is no such variable or the value does not fit.
    pub fn set(&mut self, name: &str, value: Value) -> bool {
        let Some(slot) = self.program.slot(name) else {
            return false;
        };
        match &mut self.cells[slot] {
            Cell::Val(t, v) => match t.coerce(value) {
                Some(c) => {
                    *v = c;
                    true
                }
                None => false,
            },
            Cell::Block(_) => false,
        }
    }

    /// Writes a variable from text typed in a watch table: TRUE, FALSE, a number, a time such as
    /// `T#1m30s` or, for a STRING, the text itself. The reason comes back when it does not fit.
    pub fn write_text(&mut self, name: &str, text: &str) -> Result<(), String> {
        let slot = self
            .program
            .slot(name)
            .ok_or_else(|| format!("no variable `{name}`"))?;
        let ty = match self.cells.get(slot) {
            Some(Cell::Val(t, _)) => *t,
            _ => return Err(format!("`{name}` is a block instance, not a value")),
        };
        if self
            .program
            .vars
            .iter()
            .any(|d| d.name.eq_ignore_ascii_case(name) && d.constant)
        {
            return Err(format!(
                "`{name}` is a constant; change it in the program text"
            ));
        }
        let t = text.trim();
        let value = match ty {
            DataType::Str => Value::Str(super::value::Str::new(text)),
            DataType::Bool => match t.to_ascii_uppercase().as_str() {
                "TRUE" | "1" | "ON" => Value::Bool(true),
                "FALSE" | "0" | "OFF" => Value::Bool(false),
                _ => return Err(format!("`{t}` is not TRUE or FALSE")),
            },
            DataType::Time => Value::Time(
                parse_time(t).ok_or_else(|| format!("`{t}` is not a time such as T#2s"))?,
            ),
            t2 if t2.is_real() => {
                let r = t
                    .parse::<f64>()
                    .map_err(|_| format!("`{t}` is not a number"))?;
                if !r.is_finite() {
                    return Err(format!("`{t}` is not a number"));
                }
                Value::Real(r)
            }
            int => {
                let i = parse_int(t).ok_or_else(|| format!("`{t}` is not a whole number"))?;
                if int.wrap(i) != i {
                    return Err(format!(
                        "{i} does not fit {} (it would be stored as {})",
                        int.name(),
                        int.wrap(i)
                    ));
                }
                Value::Int(i)
            }
        };
        if self.set(name, value) {
            Ok(())
        } else {
            Err(format!("`{t}` does not fit {}", ty.name()))
        }
    }

    /// Every number or switch variable the author declared, for a recorder: elementary values
    /// only (no text, time or block instance), each with whether it sits at a direct address.
    pub fn readings(&self) -> Vec<Reading> {
        self.program
            .vars
            .iter()
            .zip(&self.cells)
            .filter(|(d, _)| !d.hidden)
            .filter_map(|(d, cell)| match cell {
                Cell::Val(_, v @ (Value::Bool(_) | Value::Int(_) | Value::Real(_))) => {
                    Some(Reading {
                        name: d.name.clone(),
                        value: *v,
                        addressed: d.address.is_some(),
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// Every variable the author declared, for a watch table: its name, its
    /// type and its value as text (a block shows all its parameters).
    pub fn watch(&self) -> Vec<Watch> {
        self.program
            .vars
            .iter()
            .zip(&self.cells)
            .filter(|(d, _)| !d.hidden)
            .map(|(d, cell)| {
                let (ty, value) = match cell {
                    Cell::Val(t, v) => (t.name().to_owned(), v.to_string()),
                    Cell::Block(b) => (
                        b.kind.name().to_owned(),
                        b.kind
                            .inputs()
                            .iter()
                            .map(|(n, _)| *n)
                            .zip(&b.inputs)
                            .chain(b.kind.outputs().iter().map(|(n, _)| *n).zip(&b.outputs))
                            .map(|(n, v)| format!("{n}={v}"))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                };
                Watch {
                    name: d.name.clone(),
                    ty,
                    value,
                    address: d.address,
                }
            })
            .collect()
    }

    /// A parameter of a block instance: `block_value("t1", "ET")`.
    pub fn block_value(&self, name: &str, field: &str) -> Option<Value> {
        let Cell::Block(b) = self.cells.get(self.program.slot(name)?)? else {
            return None;
        };
        match b.kind.field(field)? {
            Field::In(i) => Some(b.inputs[i]),
            Field::Out(i) => Some(b.outputs[i]),
        }
    }

    /// Whether power flows out of ladder element `probe` as of the last scan.
    pub fn power(&self, probe: usize) -> bool {
        self.probes.get(probe).copied().unwrap_or(false)
    }

    // ---- the scan -------------------------------------------------------

    /// One scan lasting `dt_us` microseconds of controller time. On a fault
    /// the outputs keep what they had before the scan.
    pub fn scan(&mut self, dt_us: i64) -> Result<(), RuntimeError> {
        self.now_us += dt_us.max(0);
        self.steps = 0;
        let program = Arc::clone(&self.program);
        // Bound variables take the image values first.
        for (slot, v) in program.vars.iter().enumerate() {
            let Some(a) = v.address else { continue };
            let source = match a.space {
                Space::Input => Some(self.input(a)),
                Space::Memory => self.memory.get(&a).copied(),
                Space::Output => None,
            };
            if let (Some(value), Cell::Val(t, cell)) = (source, &mut self.cells[slot])
                && let Some(c) = t.coerce(value)
            {
                *cell = c;
            }
        }
        let saved_outputs = self.outputs.clone();
        let saved_memory = self.memory.clone();
        let result = self.run_block(&program.body);
        match result {
            Ok(_) => {
                for (slot, v) in program.vars.iter().enumerate() {
                    let Some(a) = v.address else { continue };
                    if let Cell::Val(_, value) = self.cells[slot] {
                        match a.space {
                            Space::Output => {
                                self.outputs.insert(a, image_value(a, value));
                            }
                            Space::Memory => {
                                self.memory.insert(a, image_value(a, value));
                            }
                            Space::Input => {}
                        }
                    }
                }
                self.scans += 1;
                Ok(())
            }
            Err(e) => {
                self.outputs = saved_outputs;
                self.memory = saved_memory;
                Err(e)
            }
        }
    }

    fn cover_branch(&mut self, line: u32, arm: usize) {
        if let Some(c) = &mut self.cover {
            c.branches.insert((line, arm as u16));
        }
    }

    fn fault<T>(&self, line: u32, message: impl Into<String>) -> Result<T, RuntimeError> {
        Err(RuntimeError {
            line,
            message: message.into(),
        })
    }

    fn run_block(&mut self, stmts: &[Stmt]) -> Result<Flow, RuntimeError> {
        for s in stmts {
            match self.run(s)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    fn run(&mut self, s: &Stmt) -> Result<Flow, RuntimeError> {
        self.steps += 1;
        if self.steps > self.scan_budget {
            return self.fault(s.line, "the scan took too long (watchdog)");
        }
        let line = s.line;
        if !s.synthetic {
            if let Some(c) = &mut self.cover {
                c.lines.insert(line);
            }
            if let Some(p) = &mut self.profile {
                *p.entry(line).or_insert(0) += 1;
            }
        }
        match &s.kind {
            StmtKind::Assign(target, e) => {
                let v = self.eval(e, line)?;
                self.store(target, v, line)?;
            }
            StmtKind::If(arms, other) => {
                for (i, (cond, body)) in arms.iter().enumerate() {
                    if self.eval(cond, line)?.as_bool() {
                        self.cover_branch(line, i);
                        return self.run_block(body);
                    }
                }
                self.cover_branch(line, arms.len());
                return self.run_block(other);
            }
            StmtKind::Case(sel, arms, other) => {
                let k = self.eval(sel, line)?.as_int();
                for (i, (labels, body)) in arms.iter().enumerate() {
                    let hit = labels.iter().any(|l| match l {
                        CaseLabel::Value(v) => *v == k,
                        CaseLabel::Range(lo, hi) => (*lo..=*hi).contains(&k),
                    });
                    if hit {
                        self.cover_branch(line, i);
                        return self.run_block(body);
                    }
                }
                self.cover_branch(line, arms.len());
                return self.run_block(other);
            }
            StmtKind::For {
                var,
                from,
                to,
                by,
                body,
            } => {
                let mut i = self.eval(from, line)?.as_int();
                let end = self.eval(to, line)?.as_int();
                let step = match by {
                    Some(b) => self.eval(b, line)?.as_int(),
                    None => 1,
                };
                if step == 0 {
                    return self.fault(line, "FOR step is zero");
                }
                let mut rounds = 0u32;
                while (step > 0 && i <= end) || (step < 0 && i >= end) {
                    rounds += 1;
                    self.steps += 1;
                    if rounds > self.loop_limit || self.steps > self.scan_budget {
                        return self.fault(line, "loop ran too long (watchdog)");
                    }
                    self.store(&Target::Var(*var), Value::Int(i), line)?;
                    match self.run_block(body)? {
                        Flow::Exit => break,
                        Flow::Return => return Ok(Flow::Return),
                        _ => {}
                    }
                    match i.checked_add(step) {
                        Some(n) => i = n,
                        None => break,
                    }
                }
            }
            StmtKind::While(cond, body) => {
                let mut rounds = 0u32;
                while self.eval(cond, line)?.as_bool() {
                    rounds += 1;
                    self.steps += 1;
                    if rounds > self.loop_limit || self.steps > self.scan_budget {
                        return self.fault(line, "loop ran too long (watchdog)");
                    }
                    match self.run_block(body)? {
                        Flow::Exit => break,
                        Flow::Return => return Ok(Flow::Return),
                        _ => {}
                    }
                }
            }
            StmtKind::Repeat(body, cond) => {
                let mut rounds = 0u32;
                loop {
                    rounds += 1;
                    self.steps += 1;
                    if rounds > self.loop_limit || self.steps > self.scan_budget {
                        return self.fault(line, "loop ran too long (watchdog)");
                    }
                    match self.run_block(body)? {
                        Flow::Exit => break,
                        Flow::Return => return Ok(Flow::Return),
                        _ => {}
                    }
                    if self.eval(cond, line)?.as_bool() {
                        break;
                    }
                }
            }
            StmtKind::Exit => return Ok(Flow::Exit),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Return => return Ok(Flow::Return),
            StmtKind::CallBody(body) => self.run_body(*body, line)?,
            StmtKind::CallFb { slot, args, outs } => {
                for (i, e) in args {
                    let v = self.eval(e, line)?;
                    let Cell::Block(b) = &mut self.cells[*slot] else {
                        return self.fault(line, "not a function block");
                    };
                    let ty = b.kind.inputs()[*i].1;
                    match ty.coerce(v) {
                        Some(c) => b.inputs[*i] = c,
                        None => return self.fault(line, format!("cannot pass {v} as {ty}")),
                    }
                }
                let now = self.now_us;
                let Cell::Block(b) = &mut self.cells[*slot] else {
                    return self.fault(line, "not a function block");
                };
                b.run(now);
                for (i, target) in outs {
                    let Cell::Block(b) = &self.cells[*slot] else {
                        continue;
                    };
                    let v = b.outputs[*i];
                    self.store(target, v, line)?;
                }
            }
            StmtKind::Probe(id, e) => {
                let on = self.eval(e, line)?.as_bool();
                self.probes[*id] = on;
                if let Some(c) = &mut self.cover {
                    if on {
                        c.probes_on.insert(*id)
                    } else {
                        c.probes_off.insert(*id)
                    };
                }
            }
        }
        Ok(Flow::Next)
    }

    /// The slot of element `i` of an array, or a fault when `i` is outside it.
    fn element(
        &self,
        base: usize,
        lo: i64,
        len: usize,
        i: i64,
        line: u32,
    ) -> Result<usize, RuntimeError> {
        let offset = i.checked_sub(lo).filter(|o| *o >= 0 && (*o as usize) < len);
        match offset {
            Some(o) => Ok(base + o as usize),
            None => self.fault(
                line,
                format!(
                    "index {i} is outside the array [{lo}..{}]",
                    lo + len as i64 - 1
                ),
            ),
        }
    }

    /// Runs a compiled function block or function body. `RETURN` ends it; `EXIT` and `CONTINUE`
    /// cannot leave it.
    fn run_body(&mut self, body: usize, _line: u32) -> Result<(), RuntimeError> {
        let program = Arc::clone(&self.program);
        self.run_block(&program.bodies[body])?;
        Ok(())
    }

    fn store(&mut self, target: &Target, v: Value, line: u32) -> Result<(), RuntimeError> {
        if let Target::Index {
            base,
            lo,
            len,
            index,
        } = target
        {
            let i = self.eval(index, line)?.as_int();
            let slot = self.element(*base, *lo, *len, i, line)?;
            return self.store(&Target::Var(slot), v, line);
        }
        match target {
            Target::Index { .. } => unreachable!("handled above"),
            Target::Var(i) => {
                let Cell::Val(t, cell) = &mut self.cells[*i] else {
                    return self.fault(line, "not a variable");
                };
                match ops::store(*t, v) {
                    Ok(c) => *cell = c,
                    Err(m) => return self.fault(line, m),
                }
            }
            Target::Direct(a) => {
                let v = image_value(*a, v);
                match a.space {
                    Space::Output => self.outputs.insert(*a, v),
                    Space::Memory => self.memory.insert(*a, v),
                    Space::Input => return self.fault(line, format!("{a} is an input")),
                };
            }
            Target::Member(slot, i) => {
                let Cell::Block(b) = &mut self.cells[*slot] else {
                    return self.fault(line, "not a function block");
                };
                let ty = b.kind.inputs()[*i].1;
                match ty.coerce(v) {
                    Some(c) => b.inputs[*i] = c,
                    None => return self.fault(line, format!("cannot store {v} in a {ty}")),
                }
            }
        }
        Ok(())
    }

    fn eval(&mut self, e: &Expr, line: u32) -> Result<Value, RuntimeError> {
        let wrap = |r: ops::OpResult| r.map_err(|message| RuntimeError { line, message });
        Ok(match e {
            Expr::Lit(v) => *v,
            Expr::Var(i) => match &self.cells[*i] {
                Cell::Val(_, v) => *v,
                Cell::Block(_) => return self.fault(line, "a function block has no value"),
            },
            Expr::Direct(a) => match a.space {
                Space::Input => self.input(*a),
                Space::Output => self.output(*a),
                Space::Memory => self.memory.get(a).copied().unwrap_or_else(|| zero_of(*a)),
            },
            Expr::Member(slot, field) => {
                let Cell::Block(b) = &self.cells[*slot] else {
                    return self.fault(line, "not a function block");
                };
                match field {
                    Field::In(i) => b.inputs[*i],
                    Field::Out(i) => b.outputs[*i],
                }
            }
            Expr::Index {
                base,
                lo,
                len,
                index,
            } => {
                let i = self.eval(index, line)?.as_int();
                let slot = self.element(*base, *lo, *len, i, line)?;
                match &self.cells[slot] {
                    Cell::Val(_, v) => *v,
                    Cell::Block(_) => return self.fault(line, "a function block has no value"),
                }
            }
            Expr::UserCall { body, args, result } => {
                let mut vals = Vec::with_capacity(args.len());
                for (slot, e) in args {
                    vals.push((*slot, self.eval(e, line)?));
                }
                for (slot, v) in vals {
                    self.store(&Target::Var(slot), v, line)?;
                }
                self.run_body(*body, line)?;
                match &self.cells[*result] {
                    Cell::Val(_, v) => *v,
                    Cell::Block(_) => return self.fault(line, "a function block has no value"),
                }
            }
            Expr::Unary(op, a) => wrap(ops::unary(*op, self.eval(a, line)?))?,
            Expr::Binary(op, a, b) => {
                let a = self.eval(a, line)?;
                let b = self.eval(b, line)?;
                wrap(ops::binary(*op, a, b))?
            }
            Expr::Call(f, args) => {
                let vals = args
                    .iter()
                    .map(|a| self.eval(a, line))
                    .collect::<Result<Vec<_>, _>>()?;
                wrap(ops::call(f, &vals))?
            }
        })
    }
}

/// `T#1m30s`, `T#250ms`, `TIME#2h`, `-T#5s`: microseconds.
fn parse_time(text: &str) -> Option<i64> {
    let upper = text.trim().to_ascii_lowercase();
    let (negative, rest) = match upper.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, upper.as_str()),
    };
    let rest = rest
        .strip_prefix("time#")
        .or_else(|| rest.strip_prefix("t#"))?;
    let mut total = 0f64;
    let mut any = false;
    let mut chars = rest.chars().peekable();
    while chars.peek().is_some() {
        let mut num = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() || c == '.' {
                num.push(c);
                chars.next();
            } else {
                break;
            }
        }
        let mut unit = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_alphabetic() {
                unit.push(c);
                chars.next();
            } else {
                break;
            }
        }
        if chars.peek() == Some(&'_') {
            chars.next();
        }
        let scale = match unit.as_str() {
            "d" => 86_400_000_000.0,
            "h" => 3_600_000_000.0,
            "m" => 60_000_000.0,
            "s" => 1_000_000.0,
            "ms" => 1_000.0,
            "us" => 1.0,
            _ => return None,
        };
        total += num.parse::<f64>().ok()? * scale;
        any = true;
    }
    any.then(|| {
        let us = total.round() as i64;
        if negative { -us } else { us }
    })
}

/// A whole number as typed: decimal, or with an IEC base such as `16#FF`, `2#1010` or `8#17`.
fn parse_int(t: &str) -> Option<i64> {
    let t = t.trim().replace('_', "");
    if let Some((base, digits)) = t.split_once('#') {
        let base: u32 = base.parse().ok()?;
        if !matches!(base, 2 | 8 | 16) {
            return None;
        }
        return i64::from_str_radix(digits, base).ok();
    }
    t.parse::<i64>().ok()
}
