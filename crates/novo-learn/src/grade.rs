//! Grading (docs/learning/CURRICULUM.md section 2): the engine gates a
//! capstone or a self-check is judged by, and the plain list of gates met.
//!
//! The gates are the same questions the shipped examples are held to. This
//! crate is pure: the application measures them on the open project and
//! hands the answers over in [`Facts::gates`](crate::Facts); this module
//! only names them, turns them into a list and keeps the record.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::check::Facts;
use crate::lesson::Lesson;

/// The gates, in the order they are listed.
pub const GATES: [&str; 5] = ["checks", "safety", "cabinet", "heat", "calcs"];

pub fn is_gate(name: &str) -> bool {
    GATES.contains(&name)
}

/// The key of the words that name a gate in `ui.toml`.
pub fn gate_key(name: &str) -> String {
    format!("gate_{name}")
}

/// One gate and whether it is met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRow {
    pub gate: String,
    pub met: bool,
}

/// A capstone or self-check graded against the open project: one row per
/// gate the lesson lists, nothing hidden.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Grade {
    pub rows: Vec<GateRow>,
}

impl Grade {
    pub fn met(&self) -> usize {
        self.rows.iter().filter(|r| r.met).count()
    }

    pub fn total(&self) -> usize {
        self.rows.len()
    }

    /// Every listed gate is met, and there is at least one.
    pub fn passed(&self) -> bool {
        !self.rows.is_empty() && self.met() == self.total()
    }

    /// The gates not met, in order: what to fix next.
    pub fn missing(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().filter(|r| !r.met).map(|r| r.gate.as_str())
    }

    /// The record kept for the Programme page.
    pub fn record(&self, today: &str) -> GradeRecord {
        GradeRecord {
            date: today.to_owned(),
            met: self
                .rows
                .iter()
                .filter(|r| r.met)
                .map(|r| r.gate.clone())
                .collect(),
            missed: self
                .rows
                .iter()
                .filter(|r| !r.met)
                .map(|r| r.gate.clone())
                .collect(),
        }
    }
}

/// Grades the open project against a lesson's `grade` list.
pub fn grade(lesson: &Lesson, facts: &Facts) -> Grade {
    Grade {
        rows: lesson
            .grade
            .iter()
            .map(|gate| GateRow {
                gate: gate.clone(),
                met: facts.gates.get(gate).copied().unwrap_or(false),
            })
            .collect(),
    }
}

/// The last grading of a capstone or self-check, kept locally.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GradeRecord {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub met: Vec<String>,
    pub missed: Vec<String>,
}

impl GradeRecord {
    pub fn score(&self) -> (usize, usize) {
        (self.met.len(), self.met.len() + self.missed.len())
    }
}

/// The records by lesson id.
pub type Grades = BTreeMap<String, GradeRecord>;

#[cfg(test)]
mod tests {
    use super::*;

    fn lesson(grade: &[&str]) -> Lesson {
        let list = grade
            .iter()
            .map(|g| format!("\"{g}\""))
            .collect::<Vec<_>>()
            .join(", ");
        Lesson::parse(&format!(
            r#"
format = 1
id = "cap"
version = 1
title = "C"
summary = "S"
track = "x"
kind = "capstone"
grade = [{list}]
[[step]]
id = "a"
title = "A"
text = "t"
expect = {{ gate = "checks" }}
"#
        ))
        .unwrap()
    }

    #[test]
    fn a_grade_lists_every_gate_and_passes_only_when_all_are_met() {
        let l = lesson(&["checks", "heat"]);
        let mut facts = Facts::default();
        facts.gates.insert("checks".into(), true);
        let g = grade(&l, &facts);
        assert_eq!((g.met(), g.total()), (1, 2));
        assert!(!g.passed());
        assert_eq!(g.missing().collect::<Vec<_>>(), ["heat"]);
        facts.gates.insert("heat".into(), true);
        assert!(grade(&l, &facts).passed());
    }

    #[test]
    fn a_gate_that_was_not_measured_is_not_met() {
        let g = grade(&lesson(&["safety"]), &Facts::default());
        assert!(!g.passed());
        assert_eq!(g.record("2026-12-09").missed, ["safety"]);
    }
}
