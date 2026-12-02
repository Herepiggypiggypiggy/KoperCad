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
///
/// The numbering engine keeps a terminal transparent, so the wires on both
/// sides of a terminal are one net to it. On a drawing, cable cores and the
/// wires above a terminal strip normally carry their own numbers, so here a
/// terminal ends a wire run: only runs that really carry two numbers, or are
/// half numbered, are listed.
fn numbering_problems(project: &Project) -> Vec<Problem> {
    use novo_numbering::{ConflictKind, Severity as Sev};
    let scheme = novo_numbering::Scheme::load(project);
    novo_numbering::check(project, &scheme)
        .into_iter()
        .filter(|c| matches!(c.kind, ConflictKind::Split | ConflictKind::Partial))
        .filter_map(|c| {
            let (wires, message, soft) = runs_with_the_conflict(project, &c)?;
            let mut problem = Problem::new(
                ProblemKind::WireNumber,
                wires.iter().map(|w| AnyId::Wire(*w)).collect(),
                message,
            );
            problem.severity = match c.severity {
                // A branch point numbered segment by segment is a style the
                // engine would unify, not a broken drawing.
                _ if soft => novo_checks::Severity::Info,
                Sev::Error => novo_checks::Severity::Error,
                Sev::Warning => novo_checks::Severity::Warning,
                Sev::Info => novo_checks::Severity::Info,
            };
            problem.page = wires.first().and_then(|w| project.wire(*w)).map(|w| w.page);
            Some(problem)
        })
        .collect()
}

/// The wires of the conflict that still conflict when a terminal ends a run,
/// and the message for them; `None` when no single run has the problem.
fn runs_with_the_conflict(
    project: &Project,
    c: &novo_numbering::Conflict,
) -> Option<(Vec<novo_core::WireId>, String, bool)> {
    use novo_core::{Endpoint, SymbolRole};
    use novo_numbering::ConflictKind;
    use std::collections::{BTreeSet, HashMap};

    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    #[derive(Hash, PartialEq, Eq)]
    enum Key {
        End(Endpoint),
        Symbol(novo_core::SymbolId),
        Interruption(String),
    }
    // What a wire end hangs on. Terminal pins and device pins are single
    // points; interruption points and feeds join their wires.
    let key = |end: Endpoint| -> Key {
        let Endpoint::Pin { symbol, .. } = end else {
            return Key::End(end);
        };
        match project.symbol(symbol).map(|s| &s.role) {
            Some(SymbolRole::Interruption { name }) => Key::Interruption(name.clone()),
            Some(SymbolRole::PotentialFeed { .. } | SymbolRole::Unassigned) => Key::Symbol(symbol),
            _ => Key::End(end),
        }
    };
    let wires = &c.wires;
    // Parallel wires (the same two ends) may each carry their own number:
    // each is a run of its own.
    let pair = |id: &novo_core::WireId| {
        project.wire(*id).map(|w| {
            let mut ends = w.ends().map(|e| format!("{e:?}"));
            ends.sort();
            ends
        })
    };
    let mut pairs: HashMap<[String; 2], usize> = HashMap::new();
    for id in wires {
        if let Some(p) = pair(id) {
            *pairs.entry(p).or_default() += 1;
        }
    }
    let mut parent: Vec<usize> = (0..wires.len()).collect();
    let mut first: HashMap<(Key, Option<usize>), usize> = HashMap::new();
    for (i, id) in wires.iter().enumerate() {
        let Some(wire) = project.wire(*id) else {
            continue;
        };
        let parallel = pair(id).filter(|p| pairs.get(p).copied().unwrap_or(0) > 1);
        let own = parallel.map(|_| i);
        for end in wire.ends() {
            let other = *first.entry((key(end), own)).or_insert(i);
            let (a, b) = (find(&mut parent, i), find(&mut parent, other));
            parent[a] = b;
        }
    }
    let mut runs: std::collections::BTreeMap<usize, Vec<novo_core::WireId>> = Default::default();
    for (i, id) in wires.iter().enumerate() {
        runs.entry(find(&mut parent, i)).or_default().push(*id);
    }
    let at_junction = |run: &[novo_core::WireId]| {
        run.iter().any(|w| {
            project.wire(*w).is_some_and(|w| {
                w.ends()
                    .iter()
                    .any(|e| matches!(e, Endpoint::Junction { .. }))
            })
        })
    };
    if runs.len() == 1 {
        let soft = at_junction(&c.wires);
        return Some((c.wires.clone(), c.message.clone(), soft));
    }
    // The page the engine named, kept for the row text.
    let place = c
        .message
        .rsplit_once(" on page ")
        .map(|(_, p)| p.to_string());
    let mut found: Vec<novo_core::WireId> = Vec::new();
    let mut message = None;
    let mut soft = true;
    for run in runs.into_values() {
        let numbers: Vec<Option<String>> = run
            .iter()
            .map(|w| {
                project
                    .wire(*w)
                    .and_then(|w| w.number.clone())
                    .filter(|n| !n.is_empty())
            })
            .collect();
        let distinct: BTreeSet<&String> = numbers.iter().flatten().collect();
        let numbered = numbers.iter().flatten().count();
        let text = match c.kind {
            ConflictKind::Split if distinct.len() > 1 => Some(format!(
                "One run of wires carries {}",
                distinct
                    .iter()
                    .map(|n| n.as_str())
                    .collect::<Vec<_>>()
                    .join(" and ")
            )),
            ConflictKind::Partial if distinct.len() == 1 && numbered < run.len() => Some(format!(
                "{} has {} wire(s) without the number",
                distinct.iter().next().map(|n| n.as_str()).unwrap_or(""),
                run.len() - numbered
            )),
            _ => None,
        };
        if let Some(text) = text {
            soft &= at_junction(&run);
            found.extend(run);
            message.get_or_insert(match &place {
                Some(p) => format!("{text} on page {p}"),
                None => text,
            });
        }
    }
    message.map(|m| (found, m, soft))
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
