//! Device models running in the live circuit.
//!
//! A device whose `sim.cog` property names a model gets its own program
//! runtime. Each frame it reads its inputs off the solved circuit (what the
//! circuit looked like at the end of the last step, as a real controller
//! does), scans once, and its outputs go back into the circuit as contact
//! positions and driven potentials, which the next solve uses. A model that
//! faults, or cannot be bound, falls back to its rest state (contacts at rest,
//! nothing driven) and reports why.

use std::collections::{BTreeMap, BTreeSet};

use novo_core::{DeviceId, Endpoint, Netlist, PotentialId, Project, SymbolId, Value};

use super::model::Cog;
use super::spec::{Action, Param, Sense};
use crate::program::{Address, DataType, Runtime, Value as Plc, VarType};
use crate::{Faults, PoleState, Settled, settle_faulted};

/// The device property that names the model file.
pub const COG_KEY: &str = "sim.cog";
/// Prefix of the device properties that override a model's parameters.
pub const PARAM_PREFIX: &str = "sim.cog.param.";
/// Most models that run at once; the rest are reported and left at rest.
pub const MAX_RUNNING: usize = 64;
/// Most problems one sync keeps; the rest is counted.
const MAX_PROBLEMS: usize = 64;
/// Most different cog names one sync looks up.
const MAX_LOOKUPS: usize = 32;
/// Longest problem text kept.
const MAX_TEXT: usize = 200;
/// Longest controller time of one scan, seconds. A longer step is scanned in parts.
const MAX_SCAN: f64 = 0.1;
/// Most scans of one step: more time than these cover is dropped.
const MAX_SCANS: f64 = 10.0;

/// Something a person should look at on a device with a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub device: DeviceId,
    pub text: String,
}

/// A contact between two terminals: a pole the device's symbol draws, or, on
/// a block symbol that draws none, a link the cog adds between the two pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Contact {
    Pole(SymbolId, usize),
    Link(Endpoint, Endpoint),
}

/// One device with its model, program state and last result.
#[derive(Debug, Clone)]
struct Bound {
    device: DeviceId,
    model: Cog,
    runtime: Runtime,
    /// Terminal designation to the pin it is, on the device's symbols.
    terminals: BTreeMap<String, (SymbolId, u16)>,
    /// Every symbol of the device; their own poles never count as an
    /// external path.
    symbols: BTreeSet<SymbolId>,
    /// The contacts each `switch_contacts` output moves.
    poles: BTreeMap<Address, Vec<Contact>>,
    /// The inputs read at the last scan.
    inputs: BTreeMap<Address, bool>,
    /// The outputs after the last scan; all off at rest.
    outputs: BTreeMap<Address, bool>,
    params_key: String,
    fault: Option<String>,
    /// The program has scanned without a fault, so its outputs are in force;
    /// otherwise every contact sits in its rest state and nothing is driven.
    live: bool,
    notes: Vec<String>,
}

/// Every running device model of a drawing.
#[derive(Debug, Clone, Default)]
pub struct CogBench {
    bound: Vec<Bound>,
    problems: Vec<Problem>,
}

/// What `sync` asks the caller for: the model called `name`.
pub type Lookup<'a> = &'a dyn Fn(&str) -> Result<Cog, String>;

/// Text that is safe to show: control and direction characters dropped, cut short.
pub fn clean(text: &str) -> String {
    let mut out: String = text
        .chars()
        .filter(|c| !c.is_control() && !matches!(*c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .take(MAX_TEXT)
        .collect();
    if text.chars().count() > MAX_TEXT {
        out.push('…');
    }
    out
}

fn model_name(project: &Project, device: DeviceId) -> Option<String> {
    match project.device(device)?.properties.get(COG_KEY) {
        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.trim().to_owned()),
        _ => None,
    }
}

/// The parameters of a device: the model's, then the device's own.
fn params_of(project: &Project, device: DeviceId, model: &Cog) -> BTreeMap<String, Param> {
    let mut params = model.spec.params.clone();
    if let Some(d) = project.device(device) {
        for (key, value) in d.properties.iter() {
            let Some(name) = key.strip_prefix(PARAM_PREFIX) else {
                continue;
            };
            // Only a parameter the model declares can be overridden.
            let Some(own) = params.get_mut(name) else {
                continue;
            };
            match (value, &*own) {
                (Value::Int(i), Param::Number(_)) => *own = Param::Number(*i as f64),
                (Value::Float(f), Param::Number(_)) if f.is_finite() => *own = Param::Number(*f),
                (Value::Text(t), Param::Number(_)) => {
                    let t = t.trim();
                    let end = t
                        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                        .unwrap_or(t.len());
                    if let Ok(f) = t[..end].parse::<f64>()
                        && f.is_finite()
                    {
                        *own = Param::Number(f);
                    }
                }
                (Value::Bool(b), Param::Bool(_)) => *own = Param::Bool(*b),
                _ => {}
            }
        }
    }
    params
}

fn params_key(params: &BTreeMap<String, Param>) -> String {
    format!("{params:?}")
}

fn apply_params(runtime: &mut Runtime, params: &BTreeMap<String, Param>) {
    for (name, value) in params {
        // A parameter is a variable the program declares; a number for a TIME
        // variable is in seconds. When the value does not fit its type the
        // program keeps its own initial value.
        let is_time = runtime.program().slot(name).is_some_and(|slot| {
            matches!(
                runtime.program().vars[slot].ty,
                VarType::Elem(DataType::Time)
            )
        });
        let _ = match *value {
            Param::Bool(b) => runtime.set(name, Plc::Bool(b)),
            Param::Number(n) if is_time => runtime.set(
                name,
                Plc::Int((n.clamp(0.0, 86_400.0) * 1e6).round() as i64),
            ),
            Param::Number(n) => {
                runtime.set(name, Plc::Real(n)) || runtime.set(name, Plc::Int(n.round() as i64))
            }
        };
    }
}

impl Bound {
    fn bind(project: &Project, device: DeviceId, model: Cog, runtime: Runtime) -> Bound {
        let mut symbols: Vec<_> = project
            .symbols()
            .filter(|s| s.device() == Some(device))
            .collect();
        symbols.sort_by_key(|s| s.id);
        let mut terminals = BTreeMap::new();
        for s in &symbols {
            for (i, pin) in s.pins.iter().enumerate() {
                if let Ok(i) = u16::try_from(i) {
                    terminals.entry(pin.name.clone()).or_insert((s.id, i));
                }
            }
        }
        let mut notes = Vec::new();
        let mut poles = BTreeMap::new();
        let need = |name: &str, what: &str, notes: &mut Vec<String>| {
            if !terminals.contains_key(name) {
                let note = format!("{what}: the device has no terminal {name}");
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
        };
        for (address, sense) in &model.spec.inputs {
            let what = format!("input {address}");
            match sense {
                Sense::Powered { terminals: t } => {
                    t.iter().for_each(|n| need(n, &what, &mut notes))
                }
                Sense::ExternalPathsClosed { pairs } => pairs
                    .iter()
                    .flatten()
                    .for_each(|n| need(n, &what, &mut notes)),
            }
        }
        for (address, action) in &model.spec.outputs {
            let what = format!("output {address}");
            match action {
                Action::SwitchContacts { pairs, .. } => {
                    let mut found = Vec::new();
                    for [a, b] in pairs {
                        match pole_between(&symbols, a, b) {
                            Some((s, g)) => found.push(Contact::Pole(s, g)),
                            None => match (terminals.get(a), terminals.get(b)) {
                                (Some(&(sa, pa)), Some(&(sb, pb))) => found.push(Contact::Link(
                                    Endpoint::pin(sa, pa),
                                    Endpoint::pin(sb, pb),
                                )),
                                _ => notes.push(format!(
                                    "{what}: the device has no terminals {a} and {b}"
                                )),
                            },
                        }
                    }
                    poles.insert(*address, found);
                }
                Action::DrivePotential {
                    terminal,
                    source,
                    reference,
                } => [terminal, source, reference]
                    .iter()
                    .for_each(|n| need(n, &what, &mut notes)),
            }
        }
        Bound {
            device,
            model,
            runtime,
            terminals,
            symbols: symbols.iter().map(|s| s.id).collect(),
            poles,
            inputs: BTreeMap::new(),
            outputs: BTreeMap::new(),
            params_key: String::new(),
            fault: None,
            live: false,
            notes,
        }
    }

    fn pin(&self, name: &str) -> Option<Endpoint> {
        self.terminals
            .get(name)
            .map(|&(symbol, pin)| Endpoint::pin(symbol, pin))
    }

    /// What the output means now: for a contact, whether it is closed (the
    /// program's bit is the contact position; `rest` is where it sits until
    /// the program has run, and after a fault); for a driven terminal,
    /// whether it is driven.
    fn on(&self, address: Address) -> bool {
        match self.model.spec.outputs.get(&address) {
            Some(Action::SwitchContacts { rest_closed, .. }) if !self.live => *rest_closed,
            _ if !self.live => false,
            _ => self.outputs.get(&address).copied().unwrap_or(false),
        }
    }

    /// Reads every input off the solved circuit.
    fn read(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        settled: &Settled,
        links: &[(DeviceId, Endpoint, Endpoint)],
    ) {
        let potential = |name: &str| {
            self.pin(name)
                .and_then(|e| settled.solution.of(netlist, e).potential())
        };
        let mut inputs = BTreeMap::new();
        let mut adjacency = None;
        for (&address, sense) in &self.model.spec.inputs {
            let value = match sense {
                Sense::Powered { terminals: [a, b] } => {
                    matches!((potential(a), potential(b)), (Some(x), Some(y)) if x != y)
                }
                Sense::ExternalPathsClosed { pairs } => {
                    let comp = adjacency.get_or_insert_with(|| {
                        external_components(
                            project,
                            netlist,
                            &settled.poles,
                            &self.symbols,
                            links.iter().filter(|l| l.0 != self.device),
                        )
                    });
                    pairs.iter().all(|[a, b]| match (self.pin(a), self.pin(b)) {
                        (Some(a), Some(b)) => match (netlist.net_of(a), netlist.net_of(b)) {
                            (Some(a), Some(b)) => comp[a.0 as usize] == comp[b.0 as usize],
                            _ => false,
                        },
                        _ => false,
                    })
                }
            };
            inputs.insert(address, value);
        }
        self.inputs = inputs;
    }

    /// One scan of `dt` seconds on the inputs read; true when an output
    /// changed.
    fn scan(&mut self, dt: f64) -> bool {
        for (&address, &value) in &self.inputs {
            self.runtime.set_input(address, Plc::Bool(value));
        }
        let scans = (dt / MAX_SCAN - 1e-6).ceil().clamp(1.0, MAX_SCANS);
        let micros = ((dt / scans).clamp(0.0, MAX_SCAN) * 1e6).round() as i64;
        let before: Vec<bool> = self
            .model
            .spec
            .outputs
            .keys()
            .map(|&a| self.on(a))
            .collect();
        match (0..scans as usize).try_for_each(|_| self.runtime.scan(micros)) {
            Ok(()) => {
                self.fault = None;
                self.live = true;
                self.outputs = self
                    .model
                    .spec
                    .outputs
                    .keys()
                    .map(|&a| (a, self.runtime.output_bool(a)))
                    .collect();
            }
            Err(e) => {
                // A stopped program lets go of everything.
                self.fault = Some(e.to_string());
                self.live = false;
                self.outputs.clear();
            }
        }
        let after: Vec<bool> = self
            .model
            .spec
            .outputs
            .keys()
            .map(|&a| self.on(a))
            .collect();
        before != after
    }
}

/// The contact between terminals `a` and `b`: the pole of a symbol of the
/// device whose group holds both pins.
fn pole_between(
    symbols: &[&novo_core::SymbolInstance],
    a: &str,
    b: &str,
) -> Option<(SymbolId, usize)> {
    symbols.iter().find_map(|s| {
        let (pa, pb) = (s.pin_index(a)?, s.pin_index(b)?);
        s.pass_through
            .iter()
            .position(|g| g.contains(&pa) && g.contains(&pb))
            .map(|g| (s.id, g))
    })
}

/// The connected components of the nets through every closed pole that does not belong
/// to `skip`, and through the contacts other cogs closed on block symbols. One pass, linear
/// in the size of the drawing: each group joins its nets to its first (a star), so a huge
/// group costs no more than its size. Two nets are one path when their labels are equal.
fn external_components<'a>(
    project: &Project,
    netlist: &Netlist,
    poles: &PoleState,
    skip: &BTreeSet<SymbolId>,
    links: impl Iterator<Item = &'a (DeviceId, Endpoint, Endpoint)>,
) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..netlist.nets().len()).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    }
    let join = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (a, b) = (find(parent, a), find(parent, b));
        if a != b {
            parent[a] = b;
        }
    };
    for &(_, a, b) in links {
        if let (Some(a), Some(b)) = (netlist.net_of(a), netlist.net_of(b)) {
            join(&mut parent, a.0 as usize, b.0 as usize);
        }
    }
    for symbol in project.symbols().filter(|s| !skip.contains(&s.id)) {
        for (g, group) in symbol.pass_through.iter().enumerate() {
            if !poles.is_closed(symbol.id, g) {
                continue;
            }
            let mut nets = group
                .iter()
                .filter_map(|&p| netlist.net_of(Endpoint::pin(symbol.id, p)))
                .map(|n| n.0 as usize);
            if let Some(first) = nets.next() {
                for other in nets {
                    join(&mut parent, first, other);
                }
            }
        }
    }
    (0..parent.len()).map(|i| find(&mut parent, i)).collect()
}

impl CogBench {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether no device runs a model.
    pub fn is_empty(&self) -> bool {
        self.bound.is_empty()
    }

    /// The devices running a model.
    pub fn devices(&self) -> impl Iterator<Item = DeviceId> + '_ {
        self.bound.iter().map(|b| b.device)
    }

    /// What is wrong with the models of this drawing.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Binds every device that names a model. A device keeps its program
    /// state across calls while its model and parameters stay the same;
    /// anything else starts again. `lookup` finds a model by name.
    pub fn sync(&mut self, project: &Project, lookup: Lookup<'_>) {
        let mut old: BTreeMap<DeviceId, Bound> =
            self.bound.drain(..).map(|b| (b.device, b)).collect();
        self.problems.clear();
        let mut names: Vec<(DeviceId, String)> = project
            .devices()
            .filter_map(|d| {
                model_name(project, d.id)
                    .or_else(|| super::builtin_name(project, d.id))
                    .map(|n| (d.id, n))
            })
            .collect();
        names.sort();
        let mut cache: BTreeMap<String, Result<Cog, String>> = BTreeMap::new();
        let mut dropped = 0usize;
        let mut note = |problems: &mut Vec<Problem>, device: DeviceId, text: String| {
            if problems.len() < MAX_PROBLEMS {
                problems.push(Problem {
                    device,
                    text: clean(&text),
                });
            } else {
                dropped += 1;
            }
        };
        for (device, name) in names {
            if self.bound.len() >= MAX_RUNNING {
                note(
                    &mut self.problems,
                    device,
                    format!("more than {MAX_RUNNING} device models; this one is left at rest"),
                );
                continue;
            }
            if !cache.contains_key(&name) {
                let found = if super::is_builtin(&name) {
                    super::builtin(&name).ok_or_else(|| "unknown built-in model".to_owned())
                } else if !super::valid_file_name(&name) {
                    Err("not a cog file name".to_owned())
                } else if cache.len() >= MAX_LOOKUPS {
                    Err(format!(
                        "more than {MAX_LOOKUPS} different cogs in one project"
                    ))
                } else {
                    lookup(&name)
                };
                cache.insert(name.clone(), found);
            }
            let model = match cache[&name].clone() {
                Ok(m) => m,
                Err(text) => {
                    note(&mut self.problems, device, format!("cog {name}: {text}"));
                    continue;
                }
            };
            let params = params_of(project, device, &model);
            let key = params_key(&params);
            let kept = old
                .remove(&device)
                .filter(|b| b.model.digest == model.digest && b.params_key == key);
            let mut bound = match kept {
                Some(prev) => {
                    // Same program and parameters: keep the state, take the
                    // new wiring.
                    let mut b = Bound::bind(project, device, model, prev.runtime.clone());
                    b.inputs = prev.inputs;
                    b.outputs = prev.outputs;
                    b.live = prev.live;
                    b.fault = prev.fault;
                    b
                }
                None => {
                    let mut runtime = model.runtime();
                    apply_params(&mut runtime, &params);
                    Bound::bind(project, device, model, runtime)
                }
            };
            bound.params_key = key;
            for text in &bound.notes {
                note(&mut self.problems, device, text.clone());
            }
            self.bound.push(bound);
        }
        if dropped > 0
            && let Some(first) = self.problems.first().map(|p| p.device)
        {
            self.problems.push(Problem {
                device: first,
                text: format!("and {dropped} more problems"),
            });
        }
    }

    /// Runtime faults and binding notes together, for display.
    pub fn issues(&self) -> Vec<Problem> {
        let mut all = self.problems.clone();
        for b in &self.bound {
            if let Some(f) = &b.fault {
                all.push(Problem {
                    device: b.device,
                    text: clean(&format!("program stopped: {f}")),
                });
            }
        }
        all
    }

    /// Cold start of every model: program state and outputs back to rest.
    pub fn reset(&mut self) {
        for b in &mut self.bound {
            b.runtime.reset();
            b.inputs.clear();
            b.outputs.clear();
            b.live = false;
            b.fault = None;
        }
    }

    /// Puts the contact positions and driven potentials the models' outputs
    /// call for into `faults`, on top of what is already there.
    pub fn overlay(&self, faults: &mut Faults, settled: Option<(&Netlist, &Settled)>) {
        for b in &self.bound {
            for (&address, action) in &b.model.spec.outputs {
                match action {
                    Action::SwitchContacts { .. } => {
                        let closed = b.on(address);
                        for &contact in b.poles.get(&address).into_iter().flatten() {
                            match contact {
                                Contact::Pole(s, g) if closed => {
                                    faults.welded.insert((s, g));
                                }
                                Contact::Pole(s, g) => {
                                    faults.stuck_open.insert((s, g));
                                }
                                Contact::Link(a, b) if closed => faults.defects.links.push((a, b)),
                                Contact::Link(..) => {}
                            }
                        }
                    }
                    Action::DrivePotential {
                        terminal,
                        source,
                        reference,
                    } => {
                        let Some((netlist, settled)) = settled else {
                            continue;
                        };
                        if !b.on(address) {
                            continue;
                        }
                        let potential = |name: &str| -> Option<PotentialId> {
                            settled.solution.of(netlist, b.pin(name)?).potential()
                        };
                        if let (Some(s), Some(r), Some(t)) =
                            (potential(source), potential(reference), b.pin(terminal))
                            && s != r
                        {
                            faults.drives.push((t, s));
                        }
                    }
                }
            }
        }
    }

    /// Reads inputs off `settled`, scans every model once for `dt` seconds
    /// and returns whether any output changed.
    pub fn scan(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        settled: &Settled,
        dt: f64,
    ) -> bool {
        let mut changed = false;
        let links: Vec<(DeviceId, Endpoint, Endpoint)> = self
            .bound
            .iter()
            .flat_map(|b| {
                b.poles.iter().flat_map(move |(address, list)| {
                    let closed = b.on(*address);
                    list.iter().filter_map(move |c| match c {
                        Contact::Link(x, y) if closed => Some((b.device, *x, *y)),
                        _ => None,
                    })
                })
            })
            .collect();
        for b in &mut self.bound {
            b.read(project, netlist, settled, &links);
            changed |= b.scan(dt);
        }
        changed
    }

    /// Solves the circuit with the outputs now in force (contacts where the
    /// cogs put them, driven terminals fed). `held` is the energized set of
    /// the last solution.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve(
        &self,
        project: &Project,
        netlist: &Netlist,
        manual: &PoleState,
        forced: &BTreeSet<SymbolId>,
        held: &BTreeSet<SymbolId>,
        clock: &mut crate::Clock,
        base: &Faults,
    ) -> Settled {
        let solve =
            |held: &BTreeSet<SymbolId>, clock: &mut crate::Clock, seen: Option<&Settled>| {
                let mut faults = base.clone();
                self.overlay(&mut faults, seen.map(|s| (netlist, s)));
                settle_faulted(project, netlist, manual, forced, held, clock, &faults)
            };
        let first = solve(held, clock, None);
        // A driven terminal takes the potential its source pin carries, which
        // the first solution shows.
        if self.bound.iter().any(|b| b.live) {
            solve(&first.energized, clock, Some(&first))
        } else {
            first
        }
    }

    /// One step for the circuit: [`resolve`](Self::resolve), then every cog
    /// scans on what that solution shows and, when an output moved, the
    /// circuit is solved again. Returns the final solution.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        manual: &PoleState,
        forced: &BTreeSet<SymbolId>,
        held: &BTreeSet<SymbolId>,
        clock: &mut crate::Clock,
        base: &Faults,
        dt: f64,
    ) -> Settled {
        let first = self.resolve(project, netlist, manual, forced, held, clock, base);
        self.step_on(project, netlist, first, manual, forced, clock, base, dt)
    }

    /// [`run`](Self::run) for a solution that already carries the outputs in
    /// force (the caller kept it from the last step).
    #[allow(clippy::too_many_arguments)]
    pub fn step_on(
        &mut self,
        project: &Project,
        netlist: &Netlist,
        settled: Settled,
        manual: &PoleState,
        forced: &BTreeSet<SymbolId>,
        clock: &mut crate::Clock,
        base: &Faults,
        dt: f64,
    ) -> Settled {
        if !self.scan(project, netlist, &settled, dt) {
            return settled;
        }
        let mut faults = base.clone();
        self.overlay(&mut faults, Some((netlist, &settled)));
        settle_faulted(
            project,
            netlist,
            manual,
            forced,
            &settled.energized,
            clock,
            &faults,
        )
    }

    // ---- the monitor ------------------------------------------------

    /// The state of one device's model for display: inputs read, outputs
    /// set and the program's variables.
    pub fn monitor(&self, device: DeviceId) -> Option<Monitor> {
        let b = self.bound.iter().find(|b| b.device == device)?;
        Some(Monitor {
            model: b.model.name.clone(),
            inputs: b.inputs.iter().map(|(a, v)| (*a, *v)).collect(),
            outputs: b.outputs.iter().map(|(a, v)| (*a, *v)).collect(),
            variables: b
                .runtime
                .watch()
                .into_iter()
                .filter(|w| w.address.is_none())
                .map(|w| (w.name, w.value))
                .collect(),
            fault: b.fault.clone(),
        })
    }
}

/// What a device's model is doing, for the live monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    pub model: String,
    pub inputs: Vec<(Address, bool)>,
    pub outputs: Vec<(Address, bool)>,
    pub variables: Vec<(String, String)>,
    pub fault: Option<String>,
}
