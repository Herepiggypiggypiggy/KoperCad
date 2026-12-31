//! One PDF for each part of the installation: the pages of every function (`=A1`) or every
//! location (`+CAB`) in a file of their own, in one folder beside the project's PDFs.
//!
//! Where the user finds it: File > Export > Export PDF with options > Pages > One per part.

use std::collections::VecDeque;
use std::path::PathBuf;

use novo_core::{PageId, Project};
use novo_pdf::PageSet;

use crate::app::{Level, NovoApp};
use crate::settings::PdfChoice;

/// The page selections of [`PdfChoice::scope`] that make a PDF per part, with their names.
pub(crate) const WAYS: [(&str, &str); 2] =
    [("function", "Function (=)"), ("location", "Location (+)")];

/// The exports that still have to run.
pub(in crate::app) type Queue = VecDeque<(PathBuf, PageSet, PdfChoice)>;

/// The pages of each part in page order, the parts in the order of their first page. Pages
/// outside every part come last, under an empty name.
pub(crate) fn parts(project: &Project, way: &str) -> Vec<(String, Vec<PageId>)> {
    let mut out: Vec<(String, Vec<PageId>)> = Vec::new();
    for page in project.pages_in_order() {
        let (sign, levels) = if way == "location" {
            ('+', &page.structure.location)
        } else {
            ('=', &page.structure.function)
        };
        let name: String = levels.iter().map(|l| format!("{sign}{l}")).collect();
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, pages)) => pages.push(page.id),
            None => out.push((name, vec![page.id])),
        }
    }
    out.sort_by_key(|(name, _)| name.is_empty());
    out
}

/// What a part is called to the person.
pub(crate) fn called(name: &str) -> &str {
    if name.is_empty() { "Other pages" } else { name }
}

impl NovoApp {
    /// Starts one export for every part, one after the other.
    pub(in crate::app) fn export_pdf_parts(&mut self, choice: &PdfChoice) {
        if self.wb.exports.pdf_job.is_some() || !self.wb.exports.pdf_queue.is_empty() {
            self.message(Level::Info, "A PDF export is already running");
            return;
        }
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let parts = parts(project, &choice.scope);
        let Some((dir, stem)) = self.pdf_base() else {
            return;
        };
        self.settings.pdf_choice = PdfChoice {
            stamp: String::new(),
            ..choice.clone()
        };
        // They say something about the whole project, not about one part of it.
        let each = PdfChoice {
            checks_appendix: false,
            cabinet_picture: false,
            ..choice.clone()
        };
        let clean = crate::app::workshop::clean;
        let folder = dir.join(clean(&format!("{stem} per {}", choice.scope)));
        if let Err(e) = std::fs::create_dir_all(&folder) {
            self.job_fail(
                "export.pdf",
                "PDF export failed",
                Level::Error,
                format!("Could not make the folder {}: {e}", folder.display()),
            );
            return;
        }
        for (name, pages) in parts {
            let file = clean(&format!("{stem} {}.pdf", called(&name)));
            let path = self.own_pdf_path(&folder.join(file));
            self.wb
                .exports
                .pdf_queue
                .push_back((path, PageSet::Pages(pages), each.clone()));
        }
        self.next_pdf_part();
    }

    /// Runs what waits until an export goes to the background; that one calls this again.
    pub(super) fn next_pdf_part(&mut self) {
        while self.wb.exports.pdf_job.is_none() {
            let Some((path, pages, choice)) = self.wb.exports.pdf_queue.pop_front() else {
                return;
            };
            self.export_pdf_choice_in_background(&path, pages, &choice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::gate1_tests::Drive;
    use novo_core::{Document, Page};

    fn project() -> Document {
        let mut doc = Document::new(Project::new("T"));
        doc.transact("pages", |tx| {
            for (name, function, location) in [
                ("1", "A1", "CAB"),
                ("2", "", "CAB"),
                ("3", "A2", "FLD"),
                ("4", "A1", "FLD"),
            ] {
                let page = tx.add_page(name)?;
                tx.update::<Page>(page, |p| {
                    let level = |l: &str| Some(l.to_owned()).filter(|l| !l.is_empty());
                    p.structure.function = level(function).into_iter().collect();
                    p.structure.location = level(location).into_iter().collect();
                })?;
            }
            Ok(())
        })
        .unwrap();
        doc
    }

    #[test]
    fn every_page_is_in_one_part_and_pages_without_one_come_last() {
        let doc = project();
        let names = |way| {
            parts(doc.project(), way)
                .into_iter()
                .map(|(n, p)| (n, p.len()))
                .collect::<Vec<_>>()
        };
        let want = |list: &[(&str, usize)]| {
            list.iter()
                .map(|(n, c)| ((*n).to_owned(), *c))
                .collect::<Vec<_>>()
        };
        assert_eq!(names("function"), want(&[("=A1", 2), ("=A2", 1), ("", 1)]));
        assert_eq!(names("location"), want(&[("+CAB", 2), ("+FLD", 2)]));
    }

    #[test]
    fn one_file_is_written_for_each_part() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, crate::actions::Action::NewProject);
        d.frame();
        d.app.wb.exports.pdf_dir = Some(dir.path().to_owned());
        let doc = d.app.backend.document_mut().unwrap();
        doc.transact("second part", |tx| {
            let page = tx.add_page("9")?;
            tx.update::<Page>(page, |p| p.structure.location = vec!["FLD".into()])
        })
        .unwrap();
        let count = parts(doc.project(), "location").len();
        assert!(count >= 2);
        let choice = PdfChoice {
            scope: "location".into(),
            ..PdfChoice::default()
        };
        d.app.export_pdf_parts(&choice);
        let folder = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.is_dir() && p.to_string_lossy().ends_with("per location"))
            .expect("the folder of the parts");
        let files: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(files.len(), count, "{files:?}");
        assert!(files.iter().any(|f| f.ends_with("+FLD.pdf")), "{files:?}");
        assert!(d.app.wb.exports.pdf_queue.is_empty());
    }
}
