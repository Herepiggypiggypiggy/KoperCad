//! "Changed pages as PDF" of the Compare window: every page that differs, with both states over
//! each other (`novo_pdf::compared_pdf`), written beside the project.

use std::path::{Path, PathBuf};

use novo_canvas::model::PlaceholderArt;
use novo_core::Project;
use novo_pdf::{ComparedSide, PdfOptions};
use novo_revisions::Side;

use super::CompareWindow;
use crate::app::pdf::{free_path, replaceable_path, write_replacing};
use crate::app::xref::note;
use crate::app::{Level, NovoApp, projects_dir};

const JOB: &str = "compare.pdf";

/// A PDF that is ready to be written.
pub(super) struct ComparedPrint {
    /// `None` when no page looks different.
    pdf: Option<(Vec<u8>, usize)>,
    /// What the file is called after the project's name: `A against Now`.
    what: String,
}

#[cfg(test)]
impl ComparedPrint {
    pub(super) fn pages(&self) -> usize {
        self.pdf.as_ref().map_or(0, |(_, pages)| *pages)
    }
}

impl NovoApp {
    /// The PDF of what the window compares; `None` when a side has no stored drawing.
    pub(super) fn compared_print(&self, win: &CompareWindow) -> Option<ComparedPrint> {
        let drawing = win.drawing.as_ref()?;
        let project = self.backend.document()?.project();
        let name = |side: Side| match side {
            Side::Now => "Now".to_owned(),
            Side::Revision(id) => project
                .issued_revision(id)
                .map_or_else(|| "?".to_owned(), |r| r.index.clone()),
            Side::File => win
                .file
                .as_ref()
                .map_or_else(|| "the other file".to_owned(), |(name, _)| name.clone()),
        };
        let side = |state: &'_ super::State, side: Side| {
            super::project_of(state).map(|project| (self.side_options(project), name(side)))
        };
        let (old, was) = side(&drawing.from, win.from)?;
        let (new, is) = side(&drawing.to, win.to)?;
        let what = format!("{was} against {is}");
        let old = ComparedSide {
            project: super::project_of(&drawing.from)?,
            options: old,
            name: was,
        };
        let new = ComparedSide {
            project: super::project_of(&drawing.to)?,
            options: new,
            name: is,
        };
        let style = new.options.style.symbol;
        let art = self
            .library()
            .map(|lib| novo_editor::art::LibraryArt::new(lib, style));
        let pdf = match &art {
            Some(art) => novo_pdf::compared_pdf(&old, &new, art),
            None => novo_pdf::compared_pdf(&old, &new, &PlaceholderArt),
        };
        Some(ComparedPrint {
            pdf: pdf.ok()?,
            what,
        })
    }

    /// How `project` prints here: the look of the PDF export, with its own cross references.
    fn side_options(&self, project: &Project) -> PdfOptions {
        let mut options = PdfOptions::default();
        options.style.part_numbers_default = !self.settings.part_numbers_off;
        options.title = Some(format!("{}: changed pages", project.info().name));
        if let Some(library) = self.library() {
            let (density, spare) = (self.settings.xref_density(), !self.settings.xref_hide_spare);
            let index = novo_xref::XrefIndex::build(project, library);
            options.notes = project
                .pages()
                .map(|p| {
                    let notes = index.labels_on_page(p.id).into_iter();
                    (p.id, notes.map(|l| note(l, density, spare)).collect())
                })
                .collect();
        }
        options
    }

    pub(super) fn write_compared(&mut self, print: ComparedPrint) -> Option<PathBuf> {
        let Some((bytes, pages)) = print.pdf else {
            self.message(
                Level::Info,
                "No page looks different, so there is nothing to print",
            );
            return None;
        };
        let kind = format!("changed pages {}", print.what);
        let saved = self.backend.file().filter(|_| !self.backend.is_untitled());
        let path = match saved {
            Some(file) => {
                let stem = file.file_stem()?.to_string_lossy();
                replaceable_path(&file.with_file_name(format!("{stem} {kind}.pdf")))
            }
            None => free_path(
                &projects_dir()?,
                &format!("{} {kind}", self.project_name()?),
            ),
        };
        self.write_compared_to(&path, &bytes, pages)
    }

    fn write_compared_to(&mut self, path: &Path, bytes: &[u8], pages: usize) -> Option<PathBuf> {
        match write_replacing(path, bytes) {
            Ok(()) => {
                self.job_ok(JOB);
                let s = if pages == 1 { "" } else { "s" };
                self.message_file(
                    format!("Wrote {pages} changed page{s} to {}", path.display()),
                    path,
                );
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail(
                    JOB,
                    "PDF of the changed pages not written",
                    Level::Error,
                    format!("Could not write {}: {e}", path.display()),
                );
                None
            }
        }
    }
}
