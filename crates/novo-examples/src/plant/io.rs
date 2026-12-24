//! The I/O image between a PLC and a plant.
//!
//! Same shape as `novo_sim::program::{IoImage, IoValue}` that the scan-engine lane is adding
//! (agreed 2026-12-23: `BTreeMap<String, IoValue>`, `Bool/Int(i64)/Real`, analog words carry raw
//! counts). Until that lands this module holds a local copy; then it becomes a re-export.

use std::collections::BTreeMap;

use novo_sim::program::Address;

/// `%I0.0`, `I0.0` and `%IX0.0` are the same channel: keys are stored the way the PLC names them.
fn norm(address: &str) -> String {
    Address::parse(address).map_or_else(|| address.trim().to_string(), |a| a.to_string())
}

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

    fn into_sim(self) -> novo_sim::program::IoValue {
        match self {
            IoValue::Bool(b) => novo_sim::program::IoValue::Bool(b),
            IoValue::Int(i) => novo_sim::program::IoValue::Int(i),
            IoValue::Real(r) => novo_sim::program::IoValue::Real(r),
        }
    }

    fn from_sim(v: novo_sim::program::IoValue) -> Self {
        match v {
            novo_sim::program::IoValue::Bool(b) => IoValue::Bool(b),
            novo_sim::program::IoValue::Int(i) => IoValue::Int(i),
            novo_sim::program::IoValue::Real(r) => IoValue::Real(r),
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
        self.0.insert(norm(address), value);
    }

    pub fn set_bool(&mut self, address: &str, value: bool) {
        self.set(address, IoValue::Bool(value));
    }

    pub fn set_real(&mut self, address: &str, value: f64) {
        self.set(address, IoValue::Real(value));
    }

    pub fn get(&self, address: &str) -> Option<IoValue> {
        self.0.get(&norm(address)).copied()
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

    /// The image as the scan engine takes it.
    pub fn to_sim(&self) -> novo_sim::program::IoImage {
        self.0
            .iter()
            .map(|(k, v)| (k.clone(), (*v).into_sim()))
            .collect()
    }

    pub fn from_sim(image: &novo_sim::program::IoImage) -> Self {
        let mut out = Self::new();
        for (k, v) in image {
            out.set(k, IoValue::from_sim(*v));
        }
        out
    }

    /// Everything in `other` on top of this image.
    pub fn merge(&mut self, other: &IoImage) {
        for (k, v) in &other.0 {
            self.0.insert(k.clone(), *v);
        }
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
