//! One answer for "export" on a project with nothing in it: a plain message
//! that says why no file was written, instead of a PDF with only a header.

use super::{Level, NovoApp};

impl NovoApp {
    /// True (after saying so) when the project has no devices, so a report
    /// called `what` would only repeat its own headings.
    pub(super) fn refuse_empty_report(&mut self, what: &str) -> bool {
        let empty = self
            .backend
            .document()
            .is_some_and(|d| d.project().devices().next().is_none());
        if empty {
            self.message(
                Level::Info,
                format!(
                    "Nothing to report: the project has no devices yet, so no {what} was written"
                ),
            );
        }
        empty
    }
}

#[cfg(test)]
mod tests {
    use super::super::gate1_tests::Drive;
    use crate::actions::Action;

    #[test]
    fn an_empty_project_writes_no_commissioning_safety_or_standards_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
        for command in [
            "export.commissioning",
            "export.safety_sheets",
            "export.standards_report",
            "export.standards_xlsx",
        ] {
            d.app.wb.queued.push(command);
            d.frame();
            let last = d.app.messages().last().unwrap().text.clone();
            assert!(last.starts_with("Nothing to report"), "{command}: {last}");
        }
        let reports: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|x| x == "pdf" || x == "xlsx" || x == "html")
            })
            .collect();
        assert!(
            reports.is_empty(),
            "no report file was written: {reports:?}"
        );
    }
}
