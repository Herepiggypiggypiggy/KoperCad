//! Generated pages, live (DESIGN.md §2, §8): one `LiveReports` per open
//! project hears every change set the canvas and storage hear, so a
//! report regenerates only when something it reads changed. A generated
//! page shows its report's sheet inside the page frame, drawn the way the
//! PDF prints it (`novo_pdf::sheet_content`).

pub(in crate::app) mod queries;
pub(in crate::app) mod view;

use novo_canvas::model::SheetContent;
use novo_core::{ChangeSet, PageId, Project};
use novo_reports::{GeneratedSheet, LiveReports};

use crate::app::NovoApp;

/// The open project's live reports and the sheet on the canvas.
pub(crate) struct Reports {
    live: LiveReports,
    /// The project revision the reports last caught up with.
    since: Option<u64>,
    /// Change sets heard since then.
    pending: ChangeSet,
    /// How many of them: one per revision, unless an edit was not reported.
    heard: u64,
    /// The sheet last handed to the canvas, by page, sheet and revision.
    shown: Option<((PageId, usize, u64), Option<SheetContent>)>,
    /// Which revision each page shows, kept until the revisions change.
    pub(in crate::app) page_revisions:
        Option<(Vec<novo_core::RevisionId>, novo_revisions::PageRevisions)>,
}

impl Default for Reports {
    fn default() -> Self {
        Reports {
            live: LiveReports::standard(),
            since: None,
            pending: ChangeSet::default(),
            heard: 0,
            shown: None,
            page_revisions: None,
        }
    }
}

impl Reports {
    /// A change set the document went through (an edit, undo or redo).
    pub(crate) fn heard(&mut self, changes: &ChangeSet) {
        if !changes.is_empty() {
            self.pending.merge(changes);
            self.heard += 1;
        }
    }

    /// The live reports, caught up with `project`.
    pub(crate) fn live(&mut self, project: &Project) -> &mut LiveReports {
        // A report is kept across edits only when every one of them was heard: an edit nobody
        // reported would otherwise be stamped as read, and the report would show the old rows.
        if let Some(since) = self.since
            && !self.pending.is_empty()
            && since + self.heard == project.revision()
        {
            self.live.notify_since(project, since, &self.pending);
        }
        self.pending = ChangeSet::default();
        self.heard = 0;
        self.since = Some(project.revision());
        &mut self.live
    }

    /// The sheets of a generated page, in order; empty for any other page.
    pub(crate) fn sheets(&mut self, project: &Project, page: PageId) -> Vec<GeneratedSheet> {
        self.live(project).sheets_of_page(project, page)
    }

    /// What the canvas draws inside the frame of `page`: sheet `index` of
    /// its report, or `None` for a page that is not generated.
    pub(crate) fn content(
        &mut self,
        project: &Project,
        page: PageId,
        index: usize,
    ) -> Option<SheetContent> {
        let key = (page, index, project.revision());
        if let Some((at, content)) = &self.shown
            && *at == key
        {
            return content.clone();
        }
        let content = self.render(project, page, index);
        self.shown = Some((key, content.clone()));
        content
    }

    fn render(&mut self, project: &Project, page: PageId, index: usize) -> Option<SheetContent> {
        let generated = matches!(
            project.page(page)?.kind,
            novo_core::PageKind::Generated { .. }
        );
        if !generated {
            return None;
        }
        let sheets = self.sheets(project, page);
        // A report with nothing to list yet, or not registered, leaves the
        // frame empty, as it prints.
        let last = sheets.len().checked_sub(1)?;
        let index = index.min(last);
        let sheet = &sheets[index];
        let layout = self.live.layout_sheet(project, sheet).unwrap_or_default();
        Some(novo_pdf::sheet_content(
            &sheet.name,
            (index + 1, sheets.len()),
            &layout,
        ))
    }
}

impl NovoApp {
    /// Adds the generated pages the project should have and lacks (DESIGN.md
    /// §2: automatic): the contents first, the reports after the drawing
    /// pages, each once it has something to list. Runs on new and open, with no undo step
    /// (opening starts an empty history). A kind the user turned off (deleting a generated page
    /// does, in `ProjectRules::generated_pages_off`) is not added again.
    pub(in crate::app) fn add_generated_pages(&mut self) {
        let Some(doc) = self.backend.document_mut() else {
            return;
        };
        let project = doc.project();
        // An issued project is not changed by opening it: its frozen pages
        // are a record, and the file is not rewritten behind the user.
        if project.pages().any(|p| p.frozen.is_some()) {
            if !novo_reports::default_generated_pages(project).is_empty() {
                self.message(
                    crate::app::Level::Info,
                    "Generated pages not added: the project has frozen pages",
                );
            }
            return;
        }
        let rules = &project.info().rules;
        let specs =
            novo_reports::default_generated_pages_with(project, &|id| rules.wants_generated(id));
        // The contents comes with the first report that has something to
        // list, so a new, empty project stays a single drawing page.
        if specs
            .iter()
            .all(|s| s.generator == novo_reports::TableOfContents::ID)
        {
            return;
        }
        // Only a fresh history is reset: turning a page kind back on mid-session keeps the undo stack.
        let fresh = doc.undo_depth() == 0 && doc.redo_label().is_none();
        match doc.transact("Generated pages", |tx| {
            novo_reports::add_generated_pages(tx, &specs)
        }) {
            Ok(((), changes)) => {
                // The pages are part of opening, not an edit of the person's: a fresh
                // history (a project that was not saved with them stays unsaved).
                if fresh {
                    doc.clear_history();
                }
                self.changed_outside_canvas(&changes);
            }
            Err(e) => self.job_fail(
                "report.generated_pages",
                "Generated pages not added",
                crate::app::Level::Error,
                format!("Could not add the generated pages: {e}"),
            ),
        }
    }

    /// Tells the live reports about a change set the document went through.
    pub(in crate::app) fn reports_heard(&mut self, changes: &ChangeSet) {
        self.wb.reports.heard(changes);
    }

    /// Hands the shown page's sheet to the canvas before it draws: a
    /// generated page's report, or nothing for a schematic page.
    pub(in crate::app) fn update_sheet(&mut self) {
        let Some(page) = self.current_page else {
            return;
        };
        let sheet = self.wb.sheet_windows.sheet;
        // The generated pages show the current choice of the machine.
        let content = match self.machine_reports() {
            Some((reports, project)) => reports.content(&project, page, sheet),
            None => return,
        };
        if let Some(view) = self.canvas.schematic() {
            view.set_sheet(content);
        }
        self.update_title_revisions();
    }
}

#[cfg(test)]
mod follow_tests {
    use super::Reports;

    /// An edit that was not reported, followed by one that was: the report still shows both.
    #[test]
    fn an_edit_nobody_reported_is_not_stamped_as_read() {
        let mut project = novo_core::Document::new(novo_core::Project::new("p"));
        let mut reports = Reports::default();
        let rows = |reports: &mut Reports, doc: &novo_core::Document| {
            let out = reports
                .live(doc.project())
                .get(doc.project(), "bom")
                .unwrap();
            out.sections.iter().map(|s| s.rows.len()).sum::<usize>()
        };
        assert_eq!(rows(&mut reports, &project), 0);
        // Not reported.
        project
            .transact("add", |tx| {
                tx.add_device(novo_core::DeviceTag::product("K1"), "Relay")
            })
            .unwrap();
        // Reported, and nothing the device list reads.
        let (_, changes) = project.transact("page", |tx| tx.add_page("1")).unwrap();
        reports.heard(&changes);
        assert_eq!(rows(&mut reports, &project), 1);
    }
}
