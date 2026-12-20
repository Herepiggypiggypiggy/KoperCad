//! Generic PLC stand-in: a scan cycle running a short list of boolean rules.
//!
//! This is not the IEC 61131-3 runtime of the PLC kit. It is the placeholder that lets a site
//! run with logic when no PLC kit is installed: it reads named inputs, evaluates its rules once
//! per scan, and holds the outputs between scans (so a signal takes at least one scan to cross).

use super::Standin;
use super::signals::{PortMap, Signals, hysteresis, key};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One rule. Names are the PLC's own port names (`<plc>.<name>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Rule {
    /// `output = input`
    Pass { input: String, output: String },
    /// `output = not input`
    Not { input: String, output: String },
    /// `output = all inputs, each optionally inverted ("!name")`
    And { inputs: Vec<String>, output: String },
    /// `output = any input`
    Or { inputs: Vec<String>, output: String },
    /// Output on at or below `on_at_or_below`, off at or above `off_at_or_above`, memory between.
    Hysteresis {
        input: String,
        on_at_or_below: f64,
        off_at_or_above: f64,
        output: String,
    },
    /// On-delay: `output` follows `input` after it has been true for `delay_s`.
    OnDelay {
        input: String,
        delay_s: f64,
        output: String,
    },
}

#[derive(Debug, Clone)]
pub struct PlcStandin {
    name: String,
    scan_s: f64,
    rules: Vec<Rule>,
    since_scan_s: f64,
    memory: BTreeMap<String, bool>,
    timers: BTreeMap<String, f64>,
    out: BTreeMap<String, f64>,
    pub scans: u64,
}

impl PlcStandin {
    /// `scan_s` is the cycle time (10 ms is typical). Port names are free: whatever the rules
    /// read is an input, whatever they write is an output.
    pub fn new(name: &str, scan_s: f64, rules: Vec<Rule>) -> Self {
        Self {
            name: name.to_string(),
            scan_s: scan_s.max(0.001),
            rules,
            since_scan_s: f64::INFINITY, // scan at the first step
            memory: BTreeMap::new(),
            timers: BTreeMap::new(),
            out: BTreeMap::new(),
            scans: 0,
        }
    }

    fn read(&self, sig: &Signals, name: &str) -> f64 {
        match name.strip_prefix('!') {
            Some(n) => 1.0 - f64::from(sig.get_bool(&key(&self.name, n))),
            None => sig.get(&key(&self.name, name)),
        }
    }

    fn scan(&mut self, sig: &Signals) {
        self.scans += 1;
        let rules = self.rules.clone();
        for rule in &rules {
            match rule {
                Rule::Pass { input, output } => {
                    let v = self.read(sig, input);
                    self.out.insert(output.clone(), v);
                }
                Rule::Not { input, output } => {
                    let v = f64::from(self.read(sig, input) < 0.5);
                    self.out.insert(output.clone(), v);
                }
                Rule::And { inputs, output } => {
                    let v = inputs.iter().all(|i| self.read(sig, i) >= 0.5);
                    self.out.insert(output.clone(), f64::from(v));
                }
                Rule::Or { inputs, output } => {
                    let v = inputs.iter().any(|i| self.read(sig, i) >= 0.5);
                    self.out.insert(output.clone(), f64::from(v));
                }
                Rule::Hysteresis {
                    input,
                    on_at_or_below,
                    off_at_or_above,
                    output,
                } => {
                    let state = self.memory.get(output).copied().unwrap_or(false);
                    let next = hysteresis(
                        state,
                        self.read(sig, input),
                        *on_at_or_below,
                        *off_at_or_above,
                    );
                    self.memory.insert(output.clone(), next);
                    self.out.insert(output.clone(), f64::from(next));
                }
                Rule::OnDelay {
                    input,
                    delay_s,
                    output,
                } => {
                    let on = self.read(sig, input) >= 0.5;
                    let t = self.timers.entry(output.clone()).or_insert(0.0);
                    *t = if on { *t + self.scan_s } else { 0.0 };
                    let done = on && *t >= *delay_s;
                    self.out.insert(output.clone(), f64::from(done));
                }
            }
        }
    }
}

impl Standin for PlcStandin {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> &'static str {
        "plc"
    }

    fn port_map(&self) -> Vec<PortMap> {
        // The channels (`di0`.., `do0`.., `ai0`..) are named by the rules and map one to one.
        Vec::new()
    }

    fn step(&mut self, dt_s: f64, sig: &mut Signals) {
        self.since_scan_s += dt_s;
        if self.since_scan_s + 1e-9 >= self.scan_s {
            self.since_scan_s = 0.0;
            self.scan(sig);
        }
        for (name, v) in &self.out {
            sig.set(&key(&self.name, name), *v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, rules: Vec<Rule>) -> PlcStandin {
        PlcStandin::new(name, 0.01, rules)
    }

    #[test]
    fn outputs_change_one_scan_after_the_input() {
        let mut c = p(
            "C",
            vec![Rule::Pass {
                input: "in".into(),
                output: "out".into(),
            }],
        );
        let mut s = Signals::new();
        c.step(0.01, &mut s);
        s.set_bool("C.in", true);
        // Same step: the scan sees the new input, so the output follows in that step.
        c.step(0.01, &mut s);
        assert!(s.get_bool("C.out"));
        // With a slower scan the output waits for the next scan.
        let mut slow = PlcStandin::new(
            "C",
            0.1,
            vec![Rule::Pass {
                input: "in".into(),
                output: "out".into(),
            }],
        );
        let mut s = Signals::new();
        slow.step(0.01, &mut s);
        s.set_bool("C.in", true);
        for _ in 0..5 {
            slow.step(0.01, &mut s);
        }
        assert!(!s.get_bool("C.out"));
        for _ in 0..6 {
            slow.step(0.01, &mut s);
        }
        assert!(s.get_bool("C.out"));
    }

    #[test]
    fn and_with_an_inverted_input_and_the_on_delay() {
        let mut c = p(
            "C",
            vec![
                Rule::And {
                    inputs: vec!["ok".into(), "!low".into()],
                    output: "go".into(),
                },
                Rule::OnDelay {
                    input: "go".into(),
                    delay_s: 0.05,
                    output: "go_late".into(),
                },
            ],
        );
        let mut s = Signals::new();
        s.set_bool("C.ok", true);
        for _ in 0..3 {
            c.step(0.01, &mut s);
        }
        assert!(s.get_bool("C.go"));
        assert!(!s.get_bool("C.go_late"));
        for _ in 0..10 {
            c.step(0.01, &mut s);
        }
        assert!(s.get_bool("C.go_late"));
        s.set_bool("C.low", true);
        c.step(0.01, &mut s);
        assert!(!s.get_bool("C.go"));
    }

    #[test]
    fn hysteresis_keeps_its_state_between_the_limits() {
        let mut c = p(
            "C",
            vec![Rule::Hysteresis {
                input: "level".into(),
                on_at_or_below: 30.0,
                off_at_or_above: 70.0,
                output: "fill".into(),
            }],
        );
        let mut s = Signals::new();
        for (level, expect) in [
            (50.0, false),
            (30.0, true),
            (50.0, true),
            (70.0, false),
            (50.0, false),
        ] {
            s.set("C.level", level);
            c.step(0.01, &mut s);
            assert_eq!(s.get_bool("C.fill"), expect, "level {level}");
        }
    }
}
