//! A small deterministic site world for stand-ins: one fixed clock, ports linked by name.
//!
//! This is the minimum the mini-site needs. The full world (domains, sub-steps, record and replay)
//! is lane M1; a stand-in written against [`Standin`](super::Standin) moves over unchanged.

use super::Standin;
use super::signals::Signals;

/// An output port copied to an input port before every step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// The named instance does not exist.
    UnknownInstance(String),
    /// The name is not `<instance>.<port>`.
    BadName(String),
    /// Two links write the same input.
    InputTaken(String),
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownInstance(n) => write!(f, "no machine called {n} on the site"),
            Self::BadName(n) => write!(f, "{n} is not written as machine.port"),
            Self::InputTaken(n) => write!(f, "{n} is already driven by another link"),
        }
    }
}

impl std::error::Error for LinkError {}

pub struct SiteWorld {
    dt_s: f64,
    time_s: f64,
    steps: u64,
    machines: Vec<Box<dyn Standin>>,
    links: Vec<Link>,
    pub signals: Signals,
}

impl SiteWorld {
    pub fn new(dt_s: f64) -> Self {
        assert!(
            dt_s.is_finite() && dt_s > 0.0 && dt_s <= 0.1,
            "dt_s out of range"
        );
        Self {
            dt_s,
            time_s: 0.0,
            steps: 0,
            machines: Vec::new(),
            links: Vec::new(),
            signals: Signals::new(),
        }
    }

    pub fn add(&mut self, machine: impl Standin + 'static) {
        self.machines.push(Box::new(machine));
    }

    pub fn add_boxed(&mut self, machine: Box<dyn Standin>) {
        self.machines.push(machine);
    }

    /// The signal a `machine.port` name stands for: the signal mapped to that descriptor port,
    /// or the name itself for signals no descriptor port names (operator inputs, measurements).
    fn signal_of(&self, name: &str) -> String {
        if let Some((inst, port)) = name.split_once('.')
            && let Some(m) = self.machines.iter().find(|m| m.name() == inst)
            && let Some(pm) = m.port_map().into_iter().find(|pm| pm.port == port)
        {
            return format!("{inst}.{}", pm.signal);
        }
        name.to_string()
    }

    /// Links two descriptor ports, written `machine.port`: the output port's signal is copied
    /// to the input port's signal before every step.
    pub fn link_ports(&mut self, from: &str, to: &str) -> Result<(), LinkError> {
        let (f, t) = (self.signal_of(from), self.signal_of(to));
        self.link(&f, &t)
    }

    fn has(&self, instance: &str) -> bool {
        self.machines.iter().any(|m| m.name() == instance)
    }

    fn instance_of<'a>(&self, name: &'a str) -> Result<&'a str, LinkError> {
        let (inst, port) = name
            .split_once('.')
            .ok_or_else(|| LinkError::BadName(name.to_string()))?;
        if port.is_empty() || inst.is_empty() {
            return Err(LinkError::BadName(name.to_string()));
        }
        if self.has(inst) {
            Ok(inst)
        } else {
            Err(LinkError::UnknownInstance(inst.to_string()))
        }
    }

    /// Links an output port to an input port, both written `machine.port`.
    pub fn link(&mut self, from: &str, to: &str) -> Result<(), LinkError> {
        self.instance_of(from)?;
        self.instance_of(to)?;
        if self.links.iter().any(|l| l.to == to) {
            return Err(LinkError::InputTaken(to.to_string()));
        }
        self.links.push(Link {
            from: from.to_string(),
            to: to.to_string(),
        });
        Ok(())
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    pub fn time_s(&self) -> f64 {
        self.time_s
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// Sets a signal from outside (an operator input, a fault injected by a test).
    pub fn set(&mut self, name: &str, value: f64) {
        self.signals.set(name, value);
    }

    pub fn get(&self, name: &str) -> f64 {
        self.signals.get(name)
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.signals.get_bool(name)
    }

    /// One fixed step: copy links, then step every machine in the order they were added.
    pub fn step(&mut self) {
        for l in &self.links {
            let v = self.signals.get(&l.from);
            self.signals.set(&l.to, v);
        }
        for m in &mut self.machines {
            m.step(self.dt_s, &mut self.signals);
        }
        self.steps += 1;
        self.time_s = self.steps as f64 * self.dt_s;
    }

    pub fn run_for(&mut self, seconds: f64) {
        let n = (seconds / self.dt_s).round().max(0.0) as u64;
        for _ in 0..n {
            self.step();
        }
    }

    /// Hash of the whole signal state: the same run gives the same hash.
    pub fn state_hash(&self) -> u64 {
        self.signals.hash()
    }
}
