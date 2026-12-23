//! The I/O image between a PLC and a plant.
//!
//! Same shape as `novo_sim::program::{IoImage, IoValue}` that the scan-engine lane is adding
//! (agreed 2026-12-23: `BTreeMap<String, IoValue>`, `Bool/Int(i64)/Real`, analog words carry raw
//! counts). Until that lands this module holds a local copy; then it becomes a re-export.

use std::collections::BTreeMap;

/// One channel value. Analog values are engineering units inside a plant; the card scaling
/// ([`super::sensor::counts_from_ma`]) turns them into raw counts where a test needs them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IoValue {
    Bool(bool),
    Int(i64),
    Real(f64),
}

impl IoValue {
    pub fn as_bool(self) -> bool {
        match self {
            IoValue::Bool(b) => b,
            IoValue::Int(i) => i != 0,
            IoValue::Real(r) => r != 0.0,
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

/// Channel address to value. Ordered, so runs and dumps are deterministic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IoImage(BTreeMap<String, IoValue>);

impl IoImage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, address: &str, value: IoValue) {
        self.0.insert(address.to_string(), value);
    }

    pub fn set_bool(&mut self, address: &str, value: bool) {
        self.set(address, IoValue::Bool(value));
    }

    pub fn set_real(&mut self, address: &str, value: f64) {
        self.set(address, IoValue::Real(value));
    }

    pub fn get(&self, address: &str) -> Option<IoValue> {
        self.0.get(address).copied()
    }

    /// An address nobody wrote reads as `false`, like an unwired PLC output.
    pub fn bool_at(&self, address: &str) -> bool {
        self.get(address).is_some_and(IoValue::as_bool)
    }

    pub fn real_at(&self, address: &str) -> f64 {
        self.get(address).map_or(0.0, IoValue::as_real)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, IoValue)> {
        self.0.iter().map(|(k, v)| (k.as_str(), *v))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The field side of a PLC: it reads the PLC's output image and presents the input image.
pub trait Plant {
    /// Advance by `dt_s` seconds with the outputs the PLC wrote; return the inputs it will read.
    fn step(&mut self, dt_s: f64, outputs: &IoImage) -> IoImage;
    /// Back to the initial state (cold start); faults are cleared.
    fn reset(&mut self);
}
