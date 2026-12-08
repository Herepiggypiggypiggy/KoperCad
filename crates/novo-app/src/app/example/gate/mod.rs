//! Quality gates of the example pipeline (`docs/examples/PIPELINE.md`, section 3). Each gate reads a
//! built example and returns a [`Report`]; the gate runner (lane P2) collects them. Only G-cabinet
//! lives here so far, in [`cabinet`].
//!
//! A gate never changes the project and never reimplements an algorithm: it asks the engines
//! (`novo-layout` sizing and collisions, `novo-routing` entry assignment, `novo-thermal`) and judges
//! the answer against a stated rule.

pub(in crate::app) mod cabinet;

/// How serious a finding is. A gate passes when it has no `Fail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::app) enum Level {
    /// Reported for the scorecard, never blocks.
    Info,
    /// Does not block yet: a feature the example should have but the engines cannot judge, or an
    /// estimate near its limit.
    Warn,
    /// The example breaks the gate's pass condition.
    Fail,
}

/// One thing a gate found.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Finding {
    /// Stable short code, such as `fill-low`, for goldens and the scorecard.
    pub code: &'static str,
    pub level: Level,
    /// One sentence naming the device, duct, rail or entry concerned.
    pub message: String,
}

/// What one gate says about one example.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Report {
    /// The gate's name in the pipeline table, such as `G-cabinet`.
    pub gate: &'static str,
    pub findings: Vec<Finding>,
    /// Measured numbers for the scorecard, in a fixed order: (name, value as text).
    pub metrics: Vec<(&'static str, String)>,
}

impl Report {
    pub(in crate::app) fn new(gate: &'static str) -> Self {
        Report {
            gate,
            findings: Vec::new(),
            metrics: Vec::new(),
        }
    }

    pub(in crate::app) fn add(&mut self, code: &'static str, level: Level, message: String) {
        self.findings.push(Finding {
            code,
            level,
            message,
        });
    }

    /// True when nothing failed.
    pub(in crate::app) fn passed(&self) -> bool {
        self.findings.iter().all(|f| f.level != Level::Fail)
    }

    /// The failing findings.
    pub(in crate::app) fn failures(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(|f| f.level == Level::Fail)
    }

    /// The report as lines for a console or a scorecard.
    pub(in crate::app) fn lines(&self) -> Vec<String> {
        let mut out = vec![format!(
            "{} {}",
            self.gate,
            if self.passed() { "pass" } else { "FAIL" }
        )];
        out.extend(self.metrics.iter().map(|(k, v)| format!("  {k}: {v}")));
        out.extend(
            self.findings
                .iter()
                .map(|f| format!("  {:?} {}: {}", f.level, f.code, f.message)),
        );
        out
    }
}
