//! Searching and grouping the Problems list.

use novo_checks::{Problem, ProblemKind, Severity};
use novo_core::{AnyId, PageId, Project, SymbolId, SymbolRole};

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
    .join(" ");
    has_words(&text, query)
}

/// Whether every word of `query` is in `text`, whatever the case.
pub(in crate::app) fn has_words(text: &str, query: &str) -> bool {
    let text = text.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// Whether the problem stands on `page`: one of its objects is drawn there, as its
/// triangles say. A tag used on three pages is on all three. With no page, none is.
pub(in crate::app) fn on_page(project: &Project, problem: &Problem, page: Option<PageId>) -> bool {
    let Some(page) = page else {
        return false;
    };
    if problem.page == Some(page) {
        return true;
    }
    // A short is a matter of its whole net, and its message names every page of it.
    if problem.kind == ProblemKind::PotentialConflict {
        let netlist = project.netlist();
        let on_net = |id: &AnyId| {
            let AnyId::Wire(w) = *id else { return false };
            project
                .wire(w)
                .and_then(|w| netlist.net_of(w.from))
                .is_some_and(|net| netlist.pages_of_net(project, net).contains(&page))
        };
        if problem.at.iter().any(on_net) {
            return true;
        }
    }
    // "Terminals N have no part" is marked on the strip's first symbol; N may be drawn
    // somewhere else, and that page lists it too.
    if bare_terminals(project, problem).any(|(p, _)| p == page) {
        return true;
    }
    // Information draws no triangle; ask as if it did.
    let mut marked = problem.clone();
    if marked.severity == Severity::Info {
        marked.severity = Severity::Warning;
    }
    crate::app::flags::draft(&marked).is_some_and(|draft| {
        let flag = novo_flags::Flag::from_draft(draft);
        !crate::app::flags::edit::mark_targets(project, &flag, page).is_empty()
    })
}

/// Where the terminals without a part are drawn, for a problem about a strip's terminals,
/// in strip order.
pub(in crate::app) fn bare_terminals<'a>(
    project: &'a Project,
    problem: &Problem,
) -> impl Iterator<Item = (PageId, SymbolId)> + 'a {
    let strip = (problem.kind == ProblemKind::MissingPart)
        .then(|| {
            let symbol = problem.at.iter().find_map(|id| match id {
                AnyId::Symbol(s) => project.symbol(*s),
                _ => None,
            })?;
            let SymbolRole::Terminal { terminals } = &symbol.role else {
                return None;
            };
            Some(project.terminal(*terminals.first()?)?.strip)
        })
        .flatten();
    strip
        .into_iter()
        .flat_map(|strip| project.terminals_of_strip(strip))
        .filter(|t| novo_terminals::terminal_part(project, t.id).is_none())
        .flat_map(|t| project.symbols_of_terminal(t.id))
        .map(|s| (s.page, s.id))
}

/// The wire of a problem that is drawn on `page`, for a jump there that has no symbol: a
/// wire of its own or of one of its cables.
pub(in crate::app) fn wire_on(project: &Project, problem: &Problem, page: PageId) -> Option<AnyId> {
    problem.at.iter().find_map(|id| {
        let wire = match *id {
            AnyId::Wire(w) => project.wire(w).filter(|w| w.page == page),
            AnyId::Cable(c) => project
                .wires()
                .find(|w| w.page == page && project.cable_of_wire(w.id) == Some(c)),
            _ => None,
        };
        wire.map(|w| AnyId::Wire(w.id))
    })
}

/// What a page is called in a heading.
pub(in crate::app) fn page_heading(project: &Project, page: Option<PageId>) -> String {
    let Some(p) = page.and_then(|id| project.page(id)) else {
        return "Not on a page".to_owned();
    };
    // Two structures may each have a page 1: the heading says which, as references do.
    let name = if p.structure.is_empty() {
        p.name.clone()
    } else {
        format!("{}/{}", p.structure, p.name)
    };
    if p.title.is_empty() {
        format!("Page {name}")
    } else {
        format!("Page {name} · {}", p.title)
    }
}

/// The rows as tab-separated text with a heading line, which pastes into a spreadsheet as
/// columns.
pub(in crate::app) fn as_table<'a>(
    rows: impl Iterator<Item = (&'a str, &'a str, String)>,
) -> String {
    let clean = |text: &str| {
        let text = text.replace(['\t', '\n', '\r'], " ");
        // A row starts with a tag, and a sheet reads "-K1" or "=A1" as a formula.
        if novo_util::csv::needs_guard(&text) {
            novo_util::csv::guard(&text, true)
        } else {
            text
        }
    };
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

/// The height of the rows from `from` on, which are out of view and drawn as one blank
/// block: folded rows take none, and each later heading takes its own.
pub(in crate::app) fn rest_height(
    headings: &[String],
    from: usize,
    folded: impl Fn(&str) -> bool,
    row: impl Fn(usize) -> f32,
    heading_height: f32,
) -> f32 {
    let mut sum = 0.0;
    for (n, heading) in headings.iter().enumerate().skip(from) {
        if !heading.is_empty() {
            if n > from && headings[n - 1] != *heading {
                sum += heading_height;
            }
            if folded(heading) {
                continue;
            }
        }
        sum += row(n);
    }
    sum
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
                let entry = worst.entry(heading.clone()).or_insert(p.severity);
                *entry = (*entry).min(p.severity);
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
    use novo_core::DeviceTag;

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
        let project = Project::default();
        let p = problem(ProblemKind::OpenWire, Severity::Warning, 3, "open");
        assert!(on_page(&project, &p, p.page));
        assert!(!on_page(&project, &p, None));
        assert!(!on_page(&project, &p, Some(PageId(4))));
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

    #[test]
    fn a_tag_in_the_copied_list_is_not_read_as_a_formula_by_a_sheet() {
        let rows = [("Warning", "-K1: A1 not connected", "=A1/2".to_owned())];
        assert_eq!(
            super::as_table(rows.into_iter()),
            "Severity\tProblem\tPage\nWarning\t=\"-K1: A1 not connected\"\t=\"=A1/2\"\n"
        );
    }

    #[test]
    fn pages_with_one_name_in_two_structures_have_their_own_heading() {
        let mut project = Project::default();
        let (mut a, mut b) = (None, None);
        project
            .transact("pages", |tx| {
                for (slot, name) in [(&mut a, "1"), (&mut b, "2")] {
                    let id = tx.add_page(name)?;
                    tx.update::<novo_core::Page>(id, |p| {
                        p.name = "1".to_owned();
                        p.title = "Motor".to_owned();
                    })?;
                    *slot = Some(id);
                }
                for (id, f) in [(a.unwrap(), "A1"), (b.unwrap(), "A2")] {
                    tx.update::<novo_core::Page>(id, |p| {
                        p.structure = DeviceTag::parse(&format!("={f}")).unwrap()
                    })?;
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(page_heading(&project, a), "Page =A1/1 · Motor");
        assert_eq!(page_heading(&project, b), "Page =A2/1 · Motor");
    }

    #[test]
    fn the_unbuilt_rest_counts_headings_once_and_no_folded_rows() {
        let headings = ["A", "A", "B", "B", "C"].map(str::to_owned);
        // From row 1 (inside A): row 1, heading B, B is folded, heading C, row 4.
        let folded = |h: &str| h == "B";
        assert_eq!(rest_height(&headings, 1, folded, |_| 10.0, 3.0), 26.0);
        let flat = vec![String::new(); 3];
        assert_eq!(rest_height(&flat, 1, folded, |_| 10.0, 3.0), 20.0);
    }

    #[test]
    fn the_blank_block_counts_later_headings_and_no_folded_rows() {
        let headings: Vec<String> = ["a", "a", "b", "b", "c"].map(str::to_owned).to_vec();
        let all = |_: &str| false;
        assert_eq!(rest_height(&headings, 2, all, |_| 10.0, 5.0), 35.0);
        assert_eq!(rest_height(&headings, 1, all, |_| 10.0, 5.0), 50.0);
        assert_eq!(rest_height(&headings, 0, all, |_| 10.0, 5.0), 60.0);
        assert_eq!(rest_height(&headings, 1, |h| h == "b", |_| 10.0, 5.0), 30.0);
    }
}
