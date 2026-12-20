//! The signal bus the stand-ins talk over: named values, booleans as 0 or 1.
//!
//! A name is `<instance>.<port>`. Units are SI except where a port name says otherwise
//! (`flow` ports are m³/h, the unit pump data sheets use).

use std::collections::BTreeMap;

/// Named values at one instant. Unknown names read as 0.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Signals(BTreeMap<String, f64>);

impl Signals {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, name: &str) -> f64 {
        self.0.get(name).copied().unwrap_or(0.0)
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.get(name) >= 0.5
    }

    pub fn set(&mut self, name: &str, value: f64) {
        self.0.insert(name.to_string(), value);
    }

    pub fn set_bool(&mut self, name: &str, value: bool) {
        self.set(name, if value { 1.0 } else { 0.0 });
    }

    pub fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, f64)> {
        self.0.iter().map(|(k, v)| (k.as_str(), *v))
    }

    /// A stable hash of every name and value (FNV-1a over the bit patterns), for the
    /// determinism check: the same run gives the same hash.
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for b in bytes {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        for (k, v) in &self.0 {
            eat(k.as_bytes());
            eat(&v.to_bits().to_le_bytes());
        }
        h
    }
}

/// Which way a port points, from the machine's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    In,
    Out,
}

/// Links a port of the module descriptor to the signal the stand-in reads (`In`) or writes (`Out`).
///
/// Power, fluid and product ports carry scalars in the stand-in: a power port reports the line
/// current drawn (A), a fluid port the flow (m³/h), a product port a 0 or 1 offer or pulse.
/// Signals that no descriptor port names are measurements (`current_a`, `overflow`, counters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortMap {
    pub port: &'static str,
    pub signal: &'static str,
    pub dir: Dir,
}

pub(crate) const fn map(port: &'static str, signal: &'static str, dir: Dir) -> PortMap {
    PortMap { port, signal, dir }
}

/// Full signal name of a port of an instance.
pub fn key(instance: &str, port: &str) -> String {
    format!("{instance}.{port}")
}

/// Resolves two limits of a hysteresis switch into the next state.
pub(crate) fn hysteresis(
    state: bool,
    value: f64,
    on_at_or_below: f64,
    off_at_or_above: f64,
) -> bool {
    if value <= on_at_or_below {
        true
    } else if value >= off_at_or_above {
        false
    } else {
        state
    }
}
