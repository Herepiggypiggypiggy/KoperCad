//! Waivers: a problem the designer accepts, with the reason why. A waiver is
//! a [`Dismissal`] named after the problem's kind and about the objects it
//! marks, with the reason in its `reason` property. It goes away with any of
//! those objects, and with it the waiver; if the problem changes (another
//! object is involved) it is a new problem and is shown again.

use novo_core::{AnyId, Dismissal, DismissalId, Project, Result, Tx, Value};

use crate::{Problem, check};

/// The property holding a waiver's reason.
pub const REASON: &str = "reason";

/// The property holding who accepted the problem.
pub const AUTHOR: &str = "author";
/// The property holding the date it was accepted (the text the person gave).
pub const DATE: &str = "date";
/// The property holding the compensating measure.
pub const MEASURE: &str = "measure";

/// What a waiver records. `reason` is the rationale; a record that carries
/// only a reason (an older waiver) has the other fields empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaiverRecord {
    /// Why the problem is acceptable (the rationale).
    pub reason: String,
    /// Who accepted it.
    pub author: String,
    /// When it was accepted.
    pub date: String,
    /// The compensating measure that makes it acceptable, if any.
    pub measure: String,
}

impl WaiverRecord {
    /// The record of a waiver as stored.
    pub fn of(d: &Dismissal) -> Self {
        let text = |key: &str| match d.properties.get(key) {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        };
        Self {
            reason: text(REASON),
            author: text(AUTHOR),
            date: text(DATE),
            measure: text(MEASURE),
        }
    }

    /// Who and when, then the measure: `By A, 2026-12-15. Measure: ...`, or
    /// nothing for a record with neither.
    pub fn detail(&self) -> String {
        let who = match (self.author.trim(), self.date.trim()) {
            ("", "") => String::new(),
            (a, "") => format!("By {a}"),
            ("", d) => format!("Dated {d}"),
            (a, d) => format!("By {a}, {d}"),
        };
        let measure = match self.measure.trim() {
            "" => String::new(),
            m => format!("Measure: {m}"),
        };
        [who, measure]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(". ")
    }

    /// The reason followed by the detail, as one line for a report.
    pub fn full(&self) -> String {
        match self.detail() {
            d if d.is_empty() => self.reason.clone(),
            d => format!("{}. {d}", self.reason.trim_end_matches('.')),
        }
    }
}

/// A problem together with the reason it was waived.
#[derive(Debug, Clone, PartialEq)]
pub struct Waived {
    pub problem: Problem,
    pub reason: String,
    pub waiver: DismissalId,
    /// Author, date and compensating measure next to the reason.
    pub record: WaiverRecord,
}

fn subjects(problem: &Problem) -> Vec<AnyId> {
    let mut at = problem.at.clone();
    at.sort();
    at.dedup();
    at
}

/// The waiver of a problem, if it has one.
pub fn waiver_of<'a>(project: &'a Project, problem: &Problem) -> Option<&'a Dismissal> {
    project.dismissal(&problem.waiver_key(), &subjects(problem))
}

/// Waives a problem with a reason. Waiving it again replaces the reason.
pub fn waive(tx: &mut Tx<'_>, problem: &Problem, reason: &str) -> Result<DismissalId> {
    waive_with(
        tx,
        problem,
        &WaiverRecord {
            reason: reason.to_owned(),
            ..WaiverRecord::default()
        },
    )
}

/// Waives a problem with the full record: rationale, who, when and the
/// compensating measure. Waiving it again replaces the record. An empty
/// field is not stored.
pub fn waive_with(
    tx: &mut Tx<'_>,
    problem: &Problem,
    record: &WaiverRecord,
) -> Result<DismissalId> {
    let id = tx.dismiss(problem.waiver_key(), subjects(problem))?;
    for (key, value) in [
        (REASON, &record.reason),
        (AUTHOR, &record.author),
        (DATE, &record.date),
        (MEASURE, &record.measure),
    ] {
        let value = value.trim();
        let stored = (key == REASON || !value.is_empty()).then(|| Value::Text(value.to_owned()));
        tx.set_property(id, key, stored)?;
    }
    Ok(id)
}

/// Splits checked problems into the open ones and the waived ones. For an
/// application that adds problems found outside this crate (their input lives
/// elsewhere) to the list from [`check`](crate::check).
pub fn split_waived(project: &Project, problems: Vec<Problem>) -> (Vec<Problem>, Vec<Waived>) {
    let mut open = Vec::new();
    let mut waived = Vec::new();
    for problem in problems {
        let Some(d) = waiver_of(project, &problem) else {
            open.push(problem);
            continue;
        };
        let record = WaiverRecord::of(d);
        waived.push(Waived {
            reason: record.reason.clone(),
            waiver: d.id,
            problem,
            record,
        });
    }
    (open, waived)
}

/// The problems that have not been waived.
pub fn check_open(project: &Project) -> Vec<Problem> {
    split_waived(project, check(project)).0
}

/// The waived problems with their reasons, in reading order.
pub fn waived_problems(project: &Project) -> Vec<Waived> {
    split_waived(project, check(project)).1
}

/// The design checks as lines of text for a printed report: a headline, the
/// open problems by severity with their page, then the waived ones with
/// their reasons. `(bold, text)` per line. Always says something, so a
/// clean project prints "No issues".
pub fn report_lines(project: &Project) -> Vec<(bool, String)> {
    report_lines_of(project, check(project))
}

/// [`report_lines`] for an already checked list of problems.
pub fn report_lines_of(project: &Project, problems: Vec<Problem>) -> Vec<(bool, String)> {
    let page_of = |p: &Problem| {
        p.page
            .and_then(|id| project.page(id))
            .map(|page| format!("  (page {})", page.name))
            .unwrap_or_default()
    };
    let (open, waived) = split_waived(project, problems);
    let mut lines = vec![
        (true, "Design checks".to_owned()),
        (false, crate::Summary::of(&open).pill_text()),
    ];
    for severity in [
        crate::Severity::Error,
        crate::Severity::Warning,
        crate::Severity::Info,
    ] {
        let of: Vec<&Problem> = open.iter().filter(|p| p.severity == severity).collect();
        if of.is_empty() {
            continue;
        }
        lines.push((false, String::new()));
        let name = match severity {
            crate::Severity::Error => "Errors",
            crate::Severity::Warning => "Warnings",
            crate::Severity::Info => "Information",
        };
        lines.push((true, format!("{name} ({})", of.len())));
        for p in of {
            lines.push((
                false,
                format!("{}: {}{}", p.kind.label(), p.message, page_of(p)),
            ));
        }
    }
    if !waived.is_empty() {
        lines.push((false, String::new()));
        lines.push((true, format!("Waived ({})", waived.len())));
        for w in &waived {
            lines.push((
                false,
                format!(
                    "{}: {}{}",
                    w.problem.kind.label(),
                    w.problem.message,
                    page_of(&w.problem)
                ),
            ));
            lines.push((false, format!("    Reason: {}", w.reason)));
            let detail = w.record.detail();
            if !detail.is_empty() {
                lines.push((false, format!("    {detail}")));
            }
        }
    }
    lines
}
