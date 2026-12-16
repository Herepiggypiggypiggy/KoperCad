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

/// A port a stand-in declares: its short name, direction and the role it plays.
/// (The full typed descriptor is the `module_interface` schema; this is the same
/// information in the form the stand-in needs to run.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortInfo {
    pub name: &'static str,
    pub dir: Dir,
    /// Role tag from the fixed vocabulary of plan section 2.1 (`run_cmd`, `fault`, ...).
    pub role: &'static str,
}

pub(crate) const fn port(name: &'static str, dir: Dir, role: &'static str) -> PortInfo {
    PortInfo { name, dir, role }
}

/// Full signal name of a port of an instance.
pub fn key(instance: &str, port: &str) -> String {
    format!("{instance}.{port}")
}

/// Resolves two limits of a hysteresis switch into the next state.
pub(crate) fn hysteresis(state: bool, value: f64, on_at_or_below: f64, off_at_or_above: f64) -> bool {
    if value <= on_at_or_below {
        true
    } else if value >= off_at_or_above {
        false
    } else {
        state
    }
}
