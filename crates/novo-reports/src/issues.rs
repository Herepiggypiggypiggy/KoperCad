//! The project's issue list as every route reads it: the design checks of
//! `novo-checks` plus the wires that break the project's house wire rules,
//! which only this crate can read. The app (Issues list, marks, PDF report,
//! Ask Claude), `kopercad-cli check` and any other consumer use these
//! functions so they all show the same problems, waivers included.

use novo_checks::{Problem, ProblemKind, Waived};
use novo_core::{AnyId, Project};

use crate::autopilot::rule_breaks;

/// Every problem, waived or not: the design checks and the house-rule wire
/// breaks (under House rules only, see [`rule_breaks`]).
pub fn all(project: &Project) -> Vec<Problem> {
    let mut problems = novo_checks::check(project);
    problems.extend(rule_breaks(project).into_iter().map(|b| {
        let mut problem = Problem::new(ProblemKind::WireRule, vec![AnyId::Wire(b.wire)], b.message);
        problem.page = project.wire(b.wire).map(|w| w.page);
        problem
    }));
    problems.extend(numbering_problems(project));
    problems
}

/// The wire-number conflicts the numbering window lists and the design check
/// does not: a net whose wires carry different numbers, or only some of them
/// a number. (Two nets with one number are the design check's own row.)
/// Unnumbered nets and numbers off the scheme stay in the window: a project
/// that has not been numbered yet is not a list of warnings.
fn numbering_problems(project: &Project) -> Vec<Problem> {
    use novo_numbering::{ConflictKind, Severity as Sev};
    let scheme = novo_numbering::Scheme::load(project);
    novo_numbering::check(project, &scheme)
        .into_iter()
        .filter(|c| matches!(c.kind, ConflictKind::Split | ConflictKind::Partial))
        .map(|c| {
            let mut problem = Problem::new(
                ProblemKind::WireNumber,
                c.wires.iter().map(|w| AnyId::Wire(*w)).collect(),
                c.message,
            );
            problem.severity = match c.severity {
                Sev::Error => novo_checks::Severity::Error,
                Sev::Warning => novo_checks::Severity::Warning,
                Sev::Info => novo_checks::Severity::Info,
            };
            problem.page = c
                .wires
                .first()
                .and_then(|w| project.wire(*w))
                .map(|w| w.page);
            problem
        })
        .collect()
}

/// The problems that have not been waived.
pub fn open(project: &Project) -> Vec<Problem> {
    novo_checks::split_waived(project, all(project)).0
}

/// The waived problems with their reasons.
pub fn waived(project: &Project) -> Vec<Waived> {
    novo_checks::split_waived(project, all(project)).1
}

/// The issue list as lines of text for a printed report; see
/// [`novo_checks::report_lines`].
pub fn report_lines(project: &Project) -> Vec<(bool, String)> {
    novo_checks::report_lines_of(project, all(project))
}
