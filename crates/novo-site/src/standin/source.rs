//! Fixed-value source: stands in for whatever is outside the site (a demand, an operator switch).

use super::signals::{key, port, Dir, PortInfo, Signals};
use super::Standin;

#[derive(Debug, Clone)]
pub struct Source {
    name: String,
    values: Vec<(&'static str, f64)>,
}

impl Source {
    pub fn new(name: &str, values: &[(&'static str, f64)]) -> Self {
        Self {
            name: name.to_string(),
            values: values.to_vec(),
        }
    }

    /// Changes one value (an operator pressing a button in a test or a scenario).
    pub fn set(&mut self, port: &str, value: f64) {
        for (n, v) in &mut self.values {
            if *n == port {
                *v = value;
            }
        }
    }
}

impl Standin for Source {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> &'static str {
        "source"
    }

    fn ports(&self) -> Vec<PortInfo> {
        self.values
            .iter()
            .map(|(n, _)| port(n, Dir::Out, "signal-out"))
            .collect()
    }

    fn step(&mut self, _dt_s: f64, sig: &mut Signals) {
        for (n, v) in &self.values {
            sig.set(&key(&self.name, n), *v);
        }
    }
}
