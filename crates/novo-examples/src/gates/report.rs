//! The finding/report types a gate can return when it has more to say than one cell. Same shape as
//! the P3 cabinet gate's (`Level`, `Finding`, `Report`), so gates written in `novo-app` (which needs
//! the routing and layout engines) plug into the runner through [`Report::to_cell`] and
//! [`super::run_with`].

use super::{Cell, Status};

/// How serious a finding is. A gate passes when it has no `Fail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Reported for the scorecard, never blocks.
    Info,
    /// Does not block yet.
    Warn,
    /// Breaks the gate's pass condition.
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// Stable short code such as `fill-low`, for goldens and the scorecard.
    pub code: &'static str,
    pub level: Level,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub gate: &'static str,
    pub findings: Vec<Finding>,
    /// Measured numbers in a fixed order.
    pub metrics: Vec<(&'static str, String)>,
}

impl Report {
    pub fn new(gate: &'static str) -> Self {
        Report {
            gate,
            findings: Vec::new(),
            metrics: Vec::new(),
        }
    }

    pub fn add(&mut self, code: &'static str, level: Level, message: String) {
        self.findings.push(Finding {
            code,
            level,
            message,
        });
    }

    pub fn passed(&self) -> bool {
        self.findings.iter().all(|f| f.level != Level::Fail)
    }

    /// The scorecard cell: no findings above info is `done`; a warning is `partial`; a failure is
    /// `missing`. The detail is the metrics, then the finding codes with counts.
    pub fn to_cell(&self) -> Cell {
        let worst = self.findings.iter().map(|f| f.level).max();
        let status = match worst {
            Some(Level::Fail) => Status::Missing,
            Some(Level::Warn) => Status::Partial,
            _ => Status::Done,
        };
        let mut parts: Vec<String> = self
            .metrics
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect();
        let mut codes: Vec<(&str, usize)> = Vec::new();
        for f in &self.findings {
            match codes.iter_mut().find(|(c, _)| *c == f.code) {
                Some(e) => e.1 += 1,
                None => codes.push((f.code, 1)),
            }
        }
        parts.extend(codes.iter().map(|(c, n)| format!("{c} x{n}")));
        Cell::new(status, parts.join(", "))
    }
}
