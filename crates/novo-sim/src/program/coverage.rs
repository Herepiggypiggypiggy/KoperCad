//! What a test run executed: statement lines, branch outcomes and ladder power flow.
//!
//! A run records into a [`Coverage`]; the program knows what there was to cover
//! ([`CoverageTargets`]). [`CoverageReport`] puts the two side by side. This is structural
//! coverage of the source as written (the lines and the `IF`/`CASE` outcomes, each ladder element
//! seen both energised and de-energised), the usual measure for a PLC test bench. It says what the
//! tests touched, not that the program is right.

use std::collections::BTreeSet;

use super::ast::{Stmt, StmtKind};
use super::model::Program;

/// A branch outcome: the line of the `IF` or `CASE`, and the arm taken. The arm after the last
/// written one is the `ELSE` (taken when no arm matched, also when no `ELSE` is written).
pub type Branch = (u32, u16);

/// What one or more runs executed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage {
    pub lines: BTreeSet<u32>,
    pub branches: BTreeSet<Branch>,
    pub probes_on: BTreeSet<usize>,
    pub probes_off: BTreeSet<usize>,
}

impl Coverage {
    /// Adds what `other` covered (the union over several test cases).
    pub fn merge(&mut self, other: &Coverage) {
        self.lines.extend(other.lines.iter().copied());
        self.branches.extend(other.branches.iter().copied());
        self.probes_on.extend(other.probes_on.iter().copied());
        self.probes_off.extend(other.probes_off.iter().copied());
    }
}

/// Everything a program offers to cover.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverageTargets {
    pub lines: BTreeSet<u32>,
    pub branches: BTreeSet<Branch>,
    pub probes: usize,
}

impl CoverageTargets {
    pub fn of(program: &Program) -> CoverageTargets {
        let mut t = CoverageTargets {
            probes: program.probes,
            ..Default::default()
        };
        t.walk(&program.body);
        for b in &program.bodies {
            t.walk(b);
        }
        t
    }

    fn walk(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            if !s.synthetic {
                self.lines.insert(s.line);
            }
            match &s.kind {
                StmtKind::If(arms, other) => {
                    for i in 0..=arms.len() {
                        self.branches.insert((s.line, i as u16));
                    }
                    arms.iter().for_each(|(_, b)| self.walk(b));
                    self.walk(other);
                }
                StmtKind::Case(_, arms, other) => {
                    for i in 0..=arms.len() {
                        self.branches.insert((s.line, i as u16));
                    }
                    arms.iter().for_each(|(_, b)| self.walk(b));
                    self.walk(other);
                }
                StmtKind::For { body, .. }
                | StmtKind::While(_, body)
                | StmtKind::Repeat(body, _) => self.walk(body),
                _ => {}
            }
        }
    }
}

/// Covered against total, with what was missed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageReport {
    pub lines: (usize, usize),
    pub branches: (usize, usize),
    /// Ladder element outcomes: each element counts twice, power on and power off.
    pub power: (usize, usize),
    pub missed_lines: Vec<u32>,
    pub missed_branches: Vec<Branch>,
}

impl CoverageReport {
    pub fn new(targets: &CoverageTargets, got: &Coverage) -> CoverageReport {
        let missed_lines: Vec<u32> = targets.lines.difference(&got.lines).copied().collect();
        let missed_branches: Vec<Branch> = targets
            .branches
            .difference(&got.branches)
            .copied()
            .collect();
        let on = got
            .probes_on
            .iter()
            .filter(|p| **p < targets.probes)
            .count();
        let off = got
            .probes_off
            .iter()
            .filter(|p| **p < targets.probes)
            .count();
        CoverageReport {
            lines: (
                targets.lines.len() - missed_lines.len(),
                targets.lines.len(),
            ),
            branches: (
                targets.branches.len() - missed_branches.len(),
                targets.branches.len(),
            ),
            power: (on + off, targets.probes * 2),
            missed_lines,
            missed_branches,
        }
    }

    /// A percentage, 100 when there was nothing to cover.
    pub fn percent((covered, total): (usize, usize)) -> f64 {
        if total == 0 {
            100.0
        } else {
            covered as f64 * 100.0 / total as f64
        }
    }

    /// One line for a report: `lines 12/14 (86 %), branches 5/8 (63 %), ladder power 6/10 (60 %)`.
    pub fn summary(&self) -> String {
        let part = |name: &str, v: (usize, usize)| {
            if v.1 == 0 {
                return format!("{name} none in the program");
            }
            format!("{name} {}/{} ({:.0} %)", v.0, v.1, Self::percent(v))
        };
        let mut s = format!(
            "{}, {}",
            part("lines", self.lines),
            part("branches", self.branches)
        );
        if self.power.1 > 0 {
            s.push_str(&format!(", {}", part("ladder power", self.power)));
        }
        s
    }
}
