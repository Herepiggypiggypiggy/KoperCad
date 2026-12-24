//! A running PLC wired to the drawing: inputs read from the circuit, outputs
//! put back on it, one scan per step.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{Netlist, Project, SymbolId};

use super::address::{Address, Space};
use super::controller::{Controller, Fault, IoImage, IoValue, Mode, ScanConfig, ScanReport};
use super::model::Program;
use super::vm::{Runtime, RuntimeError};
use crate::{Clock, Faults, PoleState, Settled, inputs_seen, settle_faulted};

/// Which drawn channel sits at which address. Built from the I/O list: the
/// address column of each row and the symbol it is drawn at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IoMap {
    inputs: BTreeMap<Address, SymbolId>,
    outputs: BTreeMap<Address, SymbolId>,
}

impl IoMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// A digital input channel. `false` when `address` is not an address
    /// (or not an input one), so the caller can report the row.
    pub fn add_input(&mut self, address: &str, symbol: SymbolId) -> bool {
        match Address::parse(address) {
            Some(a) if a.space == Space::Input => {
                self.inputs.insert(a, symbol);
                true
            }
            _ => false,
        }
    }

    pub fn add_output(&mut self, address: &str, symbol: SymbolId) -> bool {
        match Address::parse(address) {
            Some(a) if a.space == Space::Output => {
                self.outputs.insert(a, symbol);
                true
            }
            _ => false,
        }
    }

    pub fn input_symbol(&self, address: Address) -> Option<SymbolId> {
        self.inputs.get(&address).copied()
    }

    pub fn output_symbol(&self, address: Address) -> Option<SymbolId> {
        self.outputs.get(&address).copied()
    }
}

/// A program the drawing does not provide for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unbound {
    pub address: Address,
    /// An input nothing is drawn at reads 0 forever; an output nothing is
    /// drawn at drives nothing.
    pub is_input: bool,
}

/// The program, its state and the last result.
#[derive(Debug, Clone)]
pub struct Bench {
    controller: Controller,
    map: IoMap,
    on: BTreeSet<SymbolId>,
    /// Input bits held by something outside the drawing (a controller panel), whatever the
    /// drawn channel of that address sees.
    overrides: BTreeMap<Address, bool>,
    /// Word inputs set by hand (an analog value nothing is drawn for).
    analog: BTreeMap<Address, i64>,
    last: Option<ScanReport>,
    step_once: bool,
}

impl Bench {
    /// The program in a CPU that is already in RUN, scanning once per [`Bench::step`].
    pub fn new(program: Program, map: IoMap) -> Bench {
        Bench {
            controller: Controller::running(program, ScanConfig::default()),
            map,
            on: BTreeSet::new(),
            overrides: BTreeMap::new(),
            analog: BTreeMap::new(),
            last: None,
            step_once: false,
        }
    }

    /// Holds the input bit at `address` to `value`, or lets go of it (`None`). The override
    /// wins over what the drawn channel sees and works for an address with no drawn channel.
    /// `false` when `address` is not a bit input address.
    pub fn override_input(&mut self, address: &str, value: Option<bool>) -> bool {
        match Address::parse(address) {
            Some(a) if a.space == Space::Input && a.is_bit() => {
                match value {
                    Some(v) => self.overrides.insert(a, v),
                    None => self.overrides.remove(&a),
                };
                true
            }
            _ => false,
        }
    }

    /// Lets go of every overridden input.
    pub fn clear_overrides(&mut self) {
        self.overrides.clear();
    }

    pub fn runtime(&self) -> &Runtime {
        self.controller.runtime()
    }

    /// The CPU: modes, forces, trends, breakpoints, scan timing.
    pub fn controller(&self) -> &Controller {
        &self.controller
    }

    pub fn controller_mut(&mut self) -> &mut Controller {
        &mut self.controller
    }

    /// Sets a word input from outside (an analog value set by hand); it is presented on every
    /// scan until changed.
    pub fn set_analog(&mut self, address: Address, value: i64) {
        self.analog.insert(address, value);
    }

    pub fn map(&self) -> &IoMap {
        &self.map
    }

    /// Wires the program to a changed drawing without losing its state.
    pub fn set_map(&mut self, map: IoMap) {
        self.map = map;
    }

    /// Addresses the program names that no drawn channel answers.
    pub fn unbound(&self) -> Vec<Unbound> {
        self.controller
            .runtime()
            .program()
            .addresses
            .iter()
            .filter_map(|&address| match address.space {
                Space::Input if address.is_bit() && self.map.input_symbol(address).is_none() => {
                    Some(Unbound {
                        address,
                        is_input: true,
                    })
                }
                Space::Output if address.is_bit() && self.map.output_symbol(address).is_none() => {
                    Some(Unbound {
                        address,
                        is_input: false,
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// The outputs that are on after the last scan.
    pub fn outputs_on(&self) -> &BTreeSet<SymbolId> {
        &self.on
    }

    /// The fault that put the CPU in FAULT, if it is there. A faulted CPU puts its outputs off
    /// and stays in FAULT until [`Controller::start`](super::Controller::start).
    pub fn fault(&self) -> Option<&RuntimeError> {
        match self.controller.mode() {
            Mode::Fault(Fault::Program(e)) => Some(e),
            _ => None,
        }
    }

    /// One scan: `seen` are the input channels whose pin carries a potential;
    /// `dt` is the controller time in seconds.
    pub fn step(&mut self, seen: &BTreeSet<SymbolId>, dt: f64) -> &BTreeSet<SymbolId> {
        let mut image = IoImage::new();
        for (&address, symbol) in &self.map.inputs {
            image.insert(address.to_string(), IoValue::Bool(seen.contains(symbol)));
        }
        for (&address, &value) in &self.overrides {
            image.insert(address.to_string(), IoValue::Bool(value));
        }
        for (&address, &value) in &self.analog {
            image.insert(address.to_string(), IoValue::Int(value));
        }
        let period = (dt * 1e6).round() as i64;
        let report = if std::mem::take(&mut self.step_once) {
            self.controller.step_scan_frame(&image, period)
        } else {
            self.controller.scan_frame(&image, period)
        };
        self.on = self
            .map
            .outputs
            .iter()
            .filter(|(a, _)| {
                report
                    .outputs
                    .get(&a.to_string())
                    .is_some_and(|v| v.as_bool())
            })
            .map(|(_, s)| *s)
            .collect();
        self.last = Some(report);
        &self.on
    }

    /// What the last scan did (phases, scan time, reactions), once one has run.
    pub fn last_report(&self) -> Option<&ScanReport> {
        self.last.as_ref()
    }

    /// While the CPU is paused, the next [`Bench::step`] runs exactly one scan.
    pub fn request_step(&mut self) {
        self.step_once = true;
    }
}

/// The program running against a drawing: the PLC, the coils and contacts
/// of the circuit, and the clock they share.
#[derive(Debug, Clone)]
pub struct ClosedLoop {
    pub bench: Bench,
    pub clock: Clock,
    settled: Option<Settled>,
}

impl ClosedLoop {
    pub fn new(bench: Bench) -> Self {
        ClosedLoop {
            bench,
            clock: Clock::new(),
            settled: None,
        }
    }

    pub fn settled(&self) -> Option<&Settled> {
        self.settled.as_ref()
    }

    /// Advances `dt` seconds: the PLC reads the inputs the circuit showed at
    /// the end of the last step, scans, and the circuit is solved again with
    /// its outputs. `manual` are the hand-set poles (buttons, switches);
    /// `forced` are outputs and coils held on by hand. An output that is a
    /// relay (it has switched poles) closes its pole; any other puts its
    /// supply on its pin.
    pub fn step(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        manual: &PoleState,
        forced: &BTreeSet<SymbolId>,
        dt: f64,
    ) -> &Settled {
        self.step_faulted(project, netlist, manual, forced, dt, &Faults::default())
    }

    /// [`ClosedLoop::step`] with injected [`Faults`]: dead and stuck PLC channels, welded
    /// contacts, open coils and the rest of what the plant is put through. `project` and
    /// `netlist` are the faulted drawing (wires cut), see `Prepared::project`.
    pub fn step_faulted(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        manual: &PoleState,
        forced: &BTreeSet<SymbolId>,
        dt: f64,
        faults: &Faults,
    ) -> &Settled {
        if self.settled.is_none() {
            self.settled = Some(settle_faulted(
                project,
                netlist,
                manual,
                forced,
                &BTreeSet::new(),
                &mut self.clock,
                faults,
            ));
        }
        let previous = self.settled.take().expect("settled above");
        let seen = faults.read_inputs(&inputs_seen(project, netlist, &previous.solution));
        let on = faults.drive_outputs(self.bench.step(&seen, dt));
        self.clock.advance(dt);
        let mut poles = manual.clone();
        let mut drive = forced.clone();
        for symbol in on {
            match project.symbol(symbol) {
                Some(s) if !s.pass_through.is_empty() => poles.set_all(project, symbol, true),
                _ => {
                    drive.insert(symbol);
                }
            }
        }
        self.settled = Some(settle_faulted(
            project,
            netlist,
            &poles,
            &drive,
            &previous.energized,
            &mut self.clock,
            faults,
        ));
        self.settled.as_ref().expect("just set")
    }
}
