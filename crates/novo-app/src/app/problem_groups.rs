//! Searching and grouping the Problems list.

use novo_checks::{Problem, Severity};
use novo_core::{PageId, Project};

/// How the Problems list is grouped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::app) enum GroupBy {
    /// Errors, warnings and infos, without headings.
    #[default]
    Severity,
    /// What is wrong.
    Kind,
    /// The page to go to.
    Page,
}

impl GroupBy {
    pub(in crate::app) const ALL: [GroupBy; 3] = [GroupBy::Severity, GroupBy::Kind, GroupBy::Page];

    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            GroupBy::Severity => "Severity",
            GroupBy::Kind => "Kind",
            GroupBy::Page => "Page",
        }
    }
}

/// Fewer problems than this are read at a glance: the list shows no search or grouping.
pub(in crate::app) const TOOLS_FROM: usize = 5;

/// Whether every word of `query` is in the problem's message, detail or kind.
pub(in crate::app) fn matches(problem: &Problem, query: &str) -> bool {
    let text = [
        problem.message.as_str(),
        problem.detail.as_deref().unwrap_or(""),
        problem.kind.label(),
    ]
    .join(" ")
    .to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// Whether the problem is on the page shown. With no page, none is.
pub(in crate::app) fn on_page(problem: &Problem, page: Option<PageId>) -> bool {
    page.is_some() && problem.page == page
}

fn rank(severity: Severity) -> usize {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

/// What a page is called in a heading.
pub(in crate::app) fn page_heading(project: &Project, page: Option<PageId>) -> String {
    match page.and_then(|id| project.page(id)) {
        Some(p) if p.title.is_empty() => format!("Page {}", p.name),
        Some(p) => format!("Page {} · {}", p.name, p.title),
        None => "Not on a page".to_owned(),
    }
}

/// The rows as tab-separated text with a heading line, which pastes into a spreadsheet as
/// columns.
pub(in crate::app) fn as_table<'a>(
    rows: impl Iterator<Item = (&'a str, &'a str, String)>,
) -> String {
    let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
    let mut out = String::from("Severity\tProblem\tPage\n");
    for (severity, message, page) in rows {
        out.push_str(&format!(
            "{severity}\t{}\t{}\n",
            clean(message),
            clean(&page)
        ));
    }
    out
}

/// The rows (already in severity order) put together by group, each with its heading. Kinds
/// come worst first, pages in the order of `pages`, and what is on no page comes last. With
/// [`GroupBy::Severity`] the rows stay as they are and have no heading.
pub(in crate::app) fn arrange(
    rows: Vec<(usize, Problem)>,
    by: GroupBy,
    pages: &[PageId],
    heading_of: impl Fn(&Problem) -> String,
) -> Vec<(String, usize, Problem)> {
    let mut rows: Vec<(String, usize, Problem)> = rows
        .into_iter()
        .map(|(i, p)| {
            let heading = if by == GroupBy::Severity {
                String::new()
            } else {
                heading_of(&p)
            };
            (heading, i, p)
        })
        .collect();
    match by {
        GroupBy::Severity => {}
        GroupBy::Kind => {
            let mut worst = std::collections::HashMap::new();
            for (heading, _, p) in &rows {
                let entry = worst.entry(heading.clone()).or_insert(rank(p.severity));
                *entry = (*entry).min(rank(p.severity));
            }
            rows.sort_by(|a, b| (worst[&a.0], &a.0).cmp(&(worst[&b.0], &b.0)));
        }
        GroupBy::Page => {
            rows.sort_by_key(|(_, _, p)| {
                p.page
                    .and_then(|id| pages.iter().position(|&x| x == id))
                    .unwrap_or(usize::MAX)
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_checks::ProblemKind;

    fn problem(kind: ProblemKind, severity: Severity, page: u64, message: &str) -> Problem {
        let mut p = Problem::new(kind, Vec::new(), message.to_owned());
        p.severity = severity;
        p.page = (page > 0).then_some(PageId(page));
        p
    }

    #[test]
    fn a_search_needs_every_word_and_reads_the_kind_too() {
        let p = problem(
            ProblemKind::MissingPart,
            Severity::Info,
            1,
            "-K1 has no part",
        );
        assert!(matches(&p, "k1 part"));
        assert!(matches(&p, ProblemKind::MissingPart.label()));
        assert!(matches(&p, ""));
        assert!(!matches(&p, "k1 breaker"));
    }

    #[test]
    fn this_page_keeps_only_the_problems_of_the_page_shown() {
        let p = problem(ProblemKind::OpenWire, Severity::Warning, 3, "open");
        assert!(on_page(&p, p.page));
        assert!(!on_page(&p, None));
        let other = problem(ProblemKind::OpenWire, Severity::Warning, 4, "open");
        assert!(!on_page(&p, other.page));
    }

    #[test]
    fn groups_keep_the_worst_kind_first_and_pages_in_order() {
        let rows = vec![
            (
                0,
                problem(ProblemKind::WireOverlap, Severity::Error, 2, "a"),
            ),
            (
                1,
                problem(ProblemKind::MissingPart, Severity::Warning, 0, "b"),
            ),
            (2, problem(ProblemKind::WireOverlap, Severity::Info, 1, "c")),
        ];
        let order = |v: &[(String, usize, Problem)]| v.iter().map(|r| r.1).collect::<Vec<_>>();
        let pages = [PageId(1), PageId(2)];
        let by_kind = arrange(rows.clone(), GroupBy::Kind, &pages, |p| {
            p.kind.label().to_owned()
        });
        assert_eq!(order(&by_kind), [0, 2, 1]);
        let by_page = arrange(rows.clone(), GroupBy::Page, &pages, |p| {
            format!("{:?}", p.page)
        });
        assert_eq!(order(&by_page), [2, 0, 1]);
        let plain = arrange(rows, GroupBy::Severity, &pages, |_| "x".to_owned());
        assert_eq!(order(&plain), [0, 1, 2]);
        assert!(plain.iter().all(|r| r.0.is_empty()));
    }

    #[test]
    fn the_copied_list_has_one_row_per_problem_and_stays_in_its_columns() {
        let rows = [("Error", "a\tb\nc", "Page 1".to_owned())];
        assert_eq!(
            super::as_table(rows.into_iter()),
            "Severity\tProblem\tPage\nError\ta b c\tPage 1\n"
        );
    }
}
