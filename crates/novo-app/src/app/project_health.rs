//! The "Project health" summary above the Problems list: how complete the project is.

use novo_checks::{Problem, ProblemKind, Severity};
use novo_core::{DeviceKind, Project};

/// One line of the summary. `search` is what typing into the list's search shows for it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::app) struct Line {
    pub(in crate::app) text: String,
    pub(in crate::app) search: Option<String>,
}

fn line(text: String, search: Option<ProblemKind>, problems: &[Problem]) -> Line {
    let search = search
        .filter(|k| problems.iter().any(|p| p.kind == *k))
        .map(|k| k.label().to_owned());
    Line { text, search }
}

fn share(done: usize, all: usize, what: &str) -> String {
    format!("{done} of {all} {what}")
}

fn pages(n: usize) -> String {
    format!("{n} page{}", if n == 1 { "" } else { "s" })
}

/// The summary of `project`, given the problems found, how many were waived and the
/// Cabinet's (errors, warnings), which the chips above count too.
pub(in crate::app) fn health(
    project: &Project,
    problems: &[Problem],
    waived: usize,
    cabinet: (usize, usize),
) -> Vec<Line> {
    let count = |severity| problems.iter().filter(|p| p.severity == severity).count();
    let errors = count(Severity::Error) + cabinet.0;
    let warnings = count(Severity::Warning) + cabinet.1;
    let state = match (errors, warnings) {
        (0, 0) => "No errors or warnings".to_owned(),
        (e, w) => format!("{e} to fix first, {w} to look at"),
    };
    // A terminal strip is judged by its terminals, as the "no part" check does.
    let ordered = || {
        project
            .devices()
            .filter(|d| d.kind != DeviceKind::TerminalStrip)
    };
    let devices = ordered().count();
    let with_part = ordered().filter(|d| !d.parts.is_empty()).count();
    let wires = project.wires().count();
    let numbered = project
        .wires()
        .filter(|w| w.number.as_deref().is_some_and(|n| !n.is_empty()))
        .count();
    let mut lines = vec![
        line(state, None, problems),
        line(
            share(with_part, devices, "devices have a part"),
            Some(ProblemKind::MissingPart),
            problems,
        ),
        line(pages(project.pages().count()), None, problems),
    ];
    if wires > 0 {
        let numbered = share(numbered, wires, "wires have a number");
        lines.insert(2, line(numbered, None, problems));
    }
    if waived > 0 {
        lines.push(line(
            format!("{waived} waived, with reasons below"),
            None,
            problems,
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{DeviceTag, Project};

    #[test]
    fn the_summary_counts_parts_and_searches_only_what_is_listed() {
        let mut project = Project::default();
        project
            .transact("build", |tx| {
                let k1 = tx.add_device(DeviceTag::product("K1"), "")?;
                tx.add_device(DeviceTag::product("K2"), "")?;
                tx.add_terminal_strip(DeviceTag::product("X1"))?;
                let part = tx.add_part("Acme", "A1")?;
                tx.assign_part(k1, part)
            })
            .unwrap();
        let lines = health(&project, &[], 2, (0, 0));
        assert_eq!(lines[0].text, "No errors or warnings");
        assert_eq!(lines[1].text, "1 of 2 devices have a part");
        assert_eq!(lines[1].search, None);
        assert!(lines.last().unwrap().text.starts_with("2 waived"));
        let missing = Problem::new(ProblemKind::MissingPart, Vec::new(), "x".into());
        let lines = health(&project, &[missing], 0, (0, 0));
        assert_eq!(
            lines[1].search.as_deref(),
            Some(ProblemKind::MissingPart.label())
        );
    }

    #[test]
    fn cabinet_problems_count_in_the_state_line() {
        let lines = health(&Project::default(), &[], 0, (2, 1));
        assert_eq!(lines[0].text, "2 to fix first, 1 to look at");
    }

    #[test]
    fn errors_warnings_pages_and_wires_are_counted() {
        let problem = |severity| {
            let mut p = Problem::new(ProblemKind::MissingPart, Vec::new(), "x".into());
            p.severity = severity;
            p
        };
        let problems = [
            problem(Severity::Error),
            problem(Severity::Warning),
            problem(Severity::Warning),
            problem(Severity::Info),
        ];
        let mut project = Project::default();
        let texts = |project: &Project, waived| -> Vec<String> {
            health(project, &problems, waived, (0, 0))
                .into_iter()
                .map(|l| l.text)
                .collect()
        };
        project
            .transact("page", |tx| tx.add_page("1").map(|_| ()))
            .unwrap();
        assert_eq!(
            texts(&project, 0),
            [
                "1 to fix first, 2 to look at",
                "0 of 0 devices have a part",
                "1 page",
            ]
        );
        let wired = |project: &mut Project, number: Option<&str>| {
            project
                .transact("wire", |tx| {
                    let page = tx.add_page("9")?;
                    let a = tx.add_junction(page, novo_core::Point::new(0.0, 0.0))?;
                    let b = tx.add_junction(page, novo_core::Point::new(10.0, 0.0))?;
                    let wire = tx.connect(a, b)?;
                    tx.update::<novo_core::Wire>(wire, |w| w.number = number.map(str::to_owned))
                })
                .unwrap();
        };
        wired(&mut project, Some(""));
        let lines = texts(&project, 1);
        assert_eq!(lines[2], "0 of 1 wires have a number");
        assert_eq!(lines[3], "2 pages");
        assert_eq!(lines[4], "1 waived, with reasons below");
        wired(&mut project, Some("7"));
        assert_eq!(texts(&project, 0)[2], "1 of 2 wires have a number");
    }
}
