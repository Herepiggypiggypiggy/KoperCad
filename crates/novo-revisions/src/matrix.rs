//! Which page changed in which revision: a row per page, a column per issued revision. It answers
//! "which sheets do I replace in the folder" for more than one revision back at a glance.

use std::collections::BTreeMap;

use novo_core::{PageId, Project, RevisionId};
use novo_reports::{Cell, Column, ReportOutput, Section};

use crate::diff;

/// The report id of the table.
pub const MATRIX_REPORT_ID: &str = "revision_matrix";

/// What a revision did to a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mark {
    /// Nothing, or the page was not there yet.
    #[default]
    None,
    New,
    Changed,
}

impl Mark {
    /// The mark as it prints.
    pub fn text(self) -> &'static str {
        match self {
            Mark::None => "",
            Mark::New => "new",
            Mark::Changed => "x",
        }
    }
}

/// The pages of a project against its revisions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matrix {
    /// The revisions with a kept state, oldest first.
    pub revisions: Vec<RevisionId>,
    /// The pages of the project now, in order: a mark per revision, and one for what changed since
    /// the last.
    pub pages: Vec<(PageId, Vec<Mark>)>,
}

/// Works the table out. `snapshot` reads the kept state of a revision; one without is left out,
/// and its changes count toward the next.
pub fn matrix(
    project: &Project,
    mut snapshot: impl FnMut(RevisionId) -> Option<Project>,
) -> Matrix {
    let mut revisions = Vec::new();
    let mut marks: BTreeMap<PageId, Vec<Mark>> = project
        .pages_in_order()
        .into_iter()
        .map(|p| (p.id, Vec::new()))
        .collect();
    let mut step = |before: &Project, after: &Project| {
        let changed: Vec<PageId> = diff(before, after).changed_pages().collect();
        for (page, row) in &mut marks {
            row.push(match (before.page(*page), after.page(*page)) {
                (None, Some(_)) => Mark::New,
                (Some(_), Some(_)) if changed.contains(page) => Mark::Changed,
                _ => Mark::None,
            });
        }
    };
    let mut before = Project::default();
    for revision in project.revisions() {
        let Some(after) = snapshot(revision.id) else {
            continue;
        };
        step(&before, &after);
        revisions.push(revision.id);
        before = after;
    }
    step(&before, project);
    let pages = project
        .pages_in_order()
        .into_iter()
        .map(|p| (p.id, marks.remove(&p.id).unwrap_or_default()))
        .collect();
    Matrix { revisions, pages }
}

impl Matrix {
    /// The table with the latest `most` revisions, a header row first: number, title, the
    /// revisions and what changed since.
    pub fn rows(&self, project: &Project, most: usize) -> Vec<Vec<String>> {
        let skip = self.revisions.len().saturating_sub(most);
        let index = |id: &RevisionId| {
            project
                .issued_revision(*id)
                .map(|r| r.index.clone())
                .unwrap_or_default()
        };
        let mut head = vec!["Page".to_owned(), "Title".to_owned()];
        head.extend(self.revisions[skip..].iter().map(index));
        head.push("Since".to_owned());
        let mut out = vec![head];
        for (id, marks) in &self.pages {
            let Some(page) = project.page(*id) else {
                continue;
            };
            // Pages of two cabinets can have the same number.
            let number = if page.structure.is_empty() {
                page.name.clone()
            } else {
                format!("{}/{}", page.structure, page.name)
            };
            let mut row = vec![number, page.title.clone()];
            row.extend(marks[skip..].iter().map(|m| m.text().to_owned()));
            out.push(row);
        }
        out
    }

    /// The table as a report, for a PDF or a workbook.
    pub fn report(&self, project: &Project, title: &str, most: usize) -> ReportOutput {
        let mut rows = self.rows(project, most).into_iter();
        let head = rows.next().unwrap_or_default();
        let columns = (head.iter().enumerate())
            .map(|(i, name)| {
                let width = [24.0, 90.0].get(i).copied().unwrap_or(12.0);
                Column::new(&format!("c{i}"), name, width)
            })
            .collect();
        let mut section = Section::new("pages", "Pages by revision", columns);
        for ((id, _), row) in self.pages.iter().zip(rows) {
            let cells = row.into_iter().map(Cell::text).collect();
            section.push(cells, vec![(*id).into()]);
        }
        ReportOutput {
            report: MATRIX_REPORT_ID.to_owned(),
            title: title.to_owned(),
            revision: project.revision(),
            sections: vec![section],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::{Document, Page};

    #[test]
    fn a_page_has_a_mark_in_every_revision_that_changed_it() {
        let mut doc = Document::default();
        let (first, _) = doc
            .transact("page", |tx| {
                let page = tx.add_page("1")?;
                tx.update::<Page>(page, |p| p.title = "Mains".into())?;
                Ok(page)
            })
            .unwrap();
        let mut kept: BTreeMap<RevisionId, Project> = BTreeMap::new();
        let mut issue = |doc: &mut Document, index: &str| {
            let (id, _) = doc
                .transact("issue", |tx| tx.issue_revision(index, "2026-12-25", "", ""))
                .unwrap();
            kept.insert(id, doc.project().clone());
        };
        issue(&mut doc, "A");
        let (second, _) = doc.transact("page", |tx| tx.add_page("2")).unwrap();
        issue(&mut doc, "B");
        doc.transact("title", |tx| {
            tx.update::<Page>(first, |p| p.title = "Main supply".into())
        })
        .unwrap();
        let table = matrix(doc.project(), |id| kept.get(&id).cloned());
        assert_eq!(table.revisions.len(), 2);
        assert_eq!(
            table.pages,
            [
                (first, vec![Mark::New, Mark::None, Mark::Changed]),
                (second, vec![Mark::None, Mark::New, Mark::None]),
            ]
        );
        let rows = table.rows(doc.project(), 12);
        assert_eq!(rows[0], ["Page", "Title", "A", "B", "Since"]);
        assert_eq!(rows[1], ["1", "Main supply", "new", "", "x"]);
        // Only the latest one: the older column goes.
        assert_eq!(table.rows(doc.project(), 1)[2], ["2", "", "new", ""]);
        let report = table.report(doc.project(), "T", 12);
        assert_eq!(report.sections[0].rows.len(), 2);
        assert_eq!(report.sections[0].columns.len(), 5);
        // A revision nothing is kept of counts toward the next.
        let last = *table.revisions.last().unwrap();
        let table = matrix(doc.project(), |id| (id == last).then(|| kept[&id].clone()));
        assert_eq!(table.pages[0].1, [Mark::New, Mark::Changed]);
    }
}
