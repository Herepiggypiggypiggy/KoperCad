//! PDF export in the app (novo-pdf, WS-09), never blocked by problems.
//! Every PDF goes to `<Documents>\KoperCAD` (the profile's Documents folder
//! under `--profile-dir`), wherever the project file is. A saved project's
//! PDF takes its file name (`Plant 2.novo` gives `Plant 2.pdf`) unless the project has a
//! pattern of its own (`file_name`). Two
//! projects with the same file name in different folders (`D:\A\Pump.novo`,
//! `D:\B\Pump.novo`) would share it, so every PDF ends with a comment line
//! holding a short hash of the project file's path (never the path, which
//! would leak folder and user names) and a project only replaces its
//! own: the other takes `Pump 2.pdf`. A project with no file yet gets
//! `<name>.pdf` under a name not used yet.
//!
//! Only a PDF KoperCAD wrote (its `/Producer`) is ever replaced: a
//! user's own `<stem>.pdf` stays, and the export takes `<stem> 2.pdf`.
//! The PDF is written to a temporary file first and renamed into place, so
//! a failed export never leaves a half-written file.

use std::path::{Path, PathBuf};

use novo_checks::Summary;

use super::checks::BACKGROUND_FROM;
use super::{Level, NovoApp};
use crate::settings::PdfChoice;

mod file_name;
pub(in crate::app) mod options;
pub(in crate::app) mod split;
pub(in crate::app) mod three_d;

impl NovoApp {
    /// Exports every page to the project's PDF (see the module notes).
    pub(super) fn export_pdf(&mut self) -> Option<PathBuf> {
        let path = self.pdf_path()?;
        self.export_pdf_to(&path)
    }

    /// Folder and file stem of this project's PDFs: always the default
    /// Documents folder (`<Documents>\KoperCAD`, which follows
    /// `--profile-dir`), named after the saved project.
    pub(super) fn pdf_base(&mut self) -> Option<(PathBuf, String)> {
        let (_, file) = self.export_base()?;
        let stem = self.pdf_stem(file);
        #[cfg(test)]
        if let Some(dir) = self.wb.exports.pdf_dir.clone() {
            return Some((dir, stem));
        }
        let Some(dir) = self.default_output_dir() else {
            self.job_fail(
                "export.pdf",
                "PDF export failed",
                Level::Error,
                "Could not find the Documents folder",
            );
            return None;
        };
        Some((dir, stem))
    }

    /// Where the PDF of every page goes (see the module notes).
    pub(super) fn pdf_path(&mut self) -> Option<PathBuf> {
        let (dir, stem) = self.pdf_base()?;
        let saved = self.backend.file().is_some() && !self.backend.is_untitled();
        Some(if saved {
            self.own_pdf_path(&dir.join(format!("{stem}.pdf")))
        } else {
            free_path(&dir, &stem)
        })
    }

    /// `path` (or its numbered neighbour) as the saved project may write it:
    /// free, or a PDF of ours that came from this same project file.
    pub(super) fn own_pdf_path(&self, path: &Path) -> PathBuf {
        let owner = self.backend.file();
        replaceable_path_for(path, owner.as_deref())
    }

    /// Exports only the page on screen, to `<project> page <name>.pdf` in
    /// the PDF folder.
    pub(super) fn export_pdf_page(&mut self) -> Option<PathBuf> {
        let page = self.current_page?;
        let page_name = self
            .backend
            .document()?
            .project()
            .page(page)
            .map(|p| p.name.to_string())?;
        let (dir, stem) = self.pdf_base()?;
        let file = super::workshop::clean(&format!("{stem} page {page_name}.pdf"));
        let path = self.own_pdf_path(&dir.join(file));
        self.export_pdf_pages_to(&path, novo_pdf::PageSet::Pages(vec![page]))
    }

    /// The design checks as report pages after the drawing. A clean
    /// project prints none, so its PDF is the drawing alone.
    fn checks_appendix(&self) -> Option<novo_pdf::Appendix> {
        let lines = novo_reports::issues::report_lines(&*self.machine()?);
        // Headline and summary only: nothing to report.
        (lines.len() > 2).then(|| novo_pdf::Appendix {
            title: "Design checks".into(),
            lines: lines
                .into_iter()
                .map(|(bold, text)| novo_pdf::AppendixLine { text, bold })
                .collect(),
        })
    }

    /// Exports every page to `path`.
    pub fn export_pdf_to(&mut self, path: &Path) -> Option<PathBuf> {
        self.export_pdf_pages_to(path, novo_pdf::PageSet::All)
    }

    /// Exports `pages` to `path`.
    pub fn export_pdf_pages_to(
        &mut self,
        path: &Path,
        pages: novo_pdf::PageSet,
    ) -> Option<PathBuf> {
        self.export_pdf_choice_to(path, pages, &PdfChoice::default())
    }

    /// The PDF options for `pages` the way `choice` says, with `print` (the
    /// print preview's paper, scale and page numbers) when given.
    pub(super) fn pdf_options_for(
        &mut self,
        pages: novo_pdf::PageSet,
        choice: &PdfChoice,
        print: Option<novo_pdf::PrintSetup>,
    ) -> novo_pdf::PdfOptions {
        novo_pdf::PdfOptions {
            pages,
            style: novo_canvas::model::ModelStyle {
                part_numbers_default: !self.settings.part_numbers_off,
                // As on the screen (Preferences > Drawing).
                pin_numbers: !self.settings.hide_pin_numbers,
                ..options::style_of(choice)
            },
            bookmarks: choice.bookmarks,
            device_bookmarks: choice.bookmarks,
            links: choice.links,
            title: Some(choice.title.trim().to_owned()).filter(|t| !t.is_empty()),
            notes: if choice.xref_notes {
                self.xref_notes_by_page()
            } else {
                Default::default()
            },
            title_revisions: if choice.title_revisions {
                self.all_title_revisions()
            } else {
                Default::default()
            },
            changed_pages: if choice.changed_marks {
                self.pages_changed_since_latest()
            } else {
                Default::default()
            },
            appendix: if choice.checks_appendix {
                self.checks_appendix()
            } else {
                None
            },
            extra_appendices: if choice.review_notes {
                self.notes_appendix(true).into_iter().collect()
            } else {
                Vec::new()
            },
            markers: if choice.review_notes {
                self.notes_pdf_markers()
            } else {
                Default::default()
            },
            print,
            language: options::language_of(choice),
            stamp: Some(choice.stamp.clone()).filter(|s| !s.trim().is_empty()),
            cabinet_pictures: if choice.cabinet_picture {
                self.cabinet_pictures_for_pdf(
                    &choice.picture_view,
                    choice.picture_door,
                    choice.picture_heat,
                )
            } else {
                // The flag of a picture left out goes with the option.
                self.job_ok(three_d::JOB);
                Vec::new()
            },
        }
    }

    /// Exports `pages` to `path` the way `choice` says (everything but its
    /// page selection, which the caller has turned into `pages`).
    pub fn export_pdf_choice_to(
        &mut self,
        path: &Path,
        pages: novo_pdf::PageSet,
        choice: &PdfChoice,
    ) -> Option<PathBuf> {
        let options = self.pdf_options_for(pages, choice, None);
        self.export_options_to(path, &options)
    }

    /// Writes the PDF `options` describe to `path`, with the same checks,
    /// naming and message as every export.
    pub(super) fn export_options_to(
        &mut self,
        path: &Path,
        options: &novo_pdf::PdfOptions,
    ) -> Option<PathBuf> {
        let summary = Summary::of(self.problems());
        let replaced = path.exists();
        // The PDF is the machine of the current choice (the working project
        // keeps every option's pages).
        let project = self.machine()?;
        let art = self
            .library()
            .map(|lib| novo_editor::art::LibraryArt::new(lib, options.style.symbol));
        let result = match &art {
            Some(art) => novo_pdf::export_pdf_with_art(&project, options, art),
            None => novo_pdf::export_pdf_with_art(
                &project,
                options,
                &novo_canvas::model::PlaceholderArt,
            ),
        }
        .and_then(|mut bytes| {
            if let Some(owner) = self.backend.file()
                && !self.backend.is_untitled()
            {
                bytes.extend_from_slice(&owner_line(&owner));
            }
            write_replacing(path, &bytes).map_err(novo_pdf::PdfError::from)
        });
        self.finish_pdf_export(result, path, replaced, &summary, options.appendix.is_some())
    }

    /// The message and flag after a PDF write, the same for a write on this
    /// thread and one that ran in the background.
    fn finish_pdf_export(
        &mut self,
        result: Result<(), novo_pdf::PdfError>,
        path: &Path,
        replaced: bool,
        summary: &Summary,
        with_checks_page: bool,
    ) -> Option<PathBuf> {
        match result {
            Ok(()) => {
                let remaining = if summary.is_clean() && summary.not_checked > 0 {
                    " (not all devices could be checked: see Issues)".to_owned()
                } else if summary.is_clean() {
                    String::new()
                } else {
                    let verb = if summary.errors + summary.warnings == 1 {
                        "remains"
                    } else {
                        "remain"
                    };
                    format!(" ({} {verb})", summary.pill_text())
                };
                // Overwriting is never silent.
                let verb = if replaced { "Replaced" } else { "Exported" };
                let checks = if with_checks_page {
                    ", with a Design checks page at the end"
                } else {
                    ""
                };
                self.job_ok("export.pdf");
                self.message_file(
                    format!("{verb} {}{checks}{remaining}", path.display()),
                    path,
                );
                self.wb.exports.last = Some(path.to_owned());
                Some(path.to_owned())
            }
            Err(e) => {
                self.job_fail(
                    "export.pdf",
                    "PDF export failed",
                    Level::Error,
                    format!("Could not export the PDF: {e}"),
                );
                None
            }
        }
    }

    /// Whether the project is big enough that a PDF is written on a worker
    /// thread (a 600-page PDF takes over half a second).
    fn pdf_in_background(&self) -> bool {
        self.backend.document().is_some_and(|d| {
            let p = d.project();
            p.symbols().count() + p.wires().count() > BACKGROUND_FROM
        })
    }

    /// The File > Export PDF command. A big project is written on a worker
    /// thread while the window keeps drawing; a small one is written right
    /// here as always.
    pub(super) fn export_pdf_command(&mut self) {
        if !self.pdf_in_background() {
            self.export_pdf();
            return;
        }
        let Some(path) = self.pdf_path() else { return };
        let options = self.pdf_options_for(novo_pdf::PageSet::All, &PdfChoice::default(), None);
        self.start_pdf_export(path, options);
    }

    /// `export_pdf_choice_to` for the buttons: on a worker thread when the
    /// project is big, and the answer arrives later as a message.
    pub(super) fn export_pdf_choice_in_background(
        &mut self,
        path: &Path,
        pages: novo_pdf::PageSet,
        choice: &PdfChoice,
    ) {
        if !self.pdf_in_background() {
            self.export_pdf_choice_to(path, pages, choice);
            return;
        }
        let options = self.pdf_options_for(pages, choice, None);
        self.start_pdf_export(path.to_owned(), options);
    }

    /// `export_options_to` for the buttons: the same on a worker thread when
    /// the project is big.
    pub(super) fn export_options_in_background(
        &mut self,
        path: &Path,
        options: novo_pdf::PdfOptions,
    ) {
        if !self.pdf_in_background() {
            self.export_options_to(path, &options);
            return;
        }
        self.start_pdf_export(path.to_owned(), options);
    }

    /// Starts the worker that writes `options` to `path`.
    fn start_pdf_export(&mut self, path: PathBuf, options: novo_pdf::PdfOptions) {
        if self.wb.exports.pdf_job.is_some() {
            self.message(Level::Info, "A PDF export is already running");
            return;
        }
        let summary = Summary::of(self.problems());
        let replaced = path.exists();
        let Some(project) = self.machine().map(|m| (*m).clone()) else {
            return;
        };
        let owner = self
            .backend
            .file()
            .filter(|_| !self.backend.is_untitled())
            .map(|f| owner_line(&f));
        let library_art = self
            .library()
            .map(|lib| novo_editor::art::LibraryArt::new(lib, options.style.symbol));
        let appendix = options.appendix.is_some();
        let target = path.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let bytes = match &library_art {
                    Some(art) => novo_pdf::export_pdf_with_art(&project, &options, art),
                    None => novo_pdf::export_pdf_with_art(
                        &project,
                        &options,
                        &novo_canvas::model::PlaceholderArt,
                    ),
                };
                bytes.and_then(|mut bytes| {
                    if let Some(line) = &owner {
                        bytes.extend_from_slice(line);
                    }
                    write_replacing(&target, &bytes).map_err(novo_pdf::PdfError::from)
                })
            }))
            .unwrap_or_else(|_| {
                Err(novo_pdf::PdfError::Io(std::io::Error::other(
                    "the export worker stopped unexpectedly",
                )))
            });
            let _ = tx.send(result);
        });
        self.message(Level::Info, "Exporting the PDF in the background...");
        self.wb.exports.pdf_job = Some(PdfJob {
            rx,
            path,
            replaced,
            summary,
            appendix,
        });
    }

    /// Picks up the answer of a background PDF export, once per frame.
    pub(super) fn poll_pdf_export(&mut self, ctx: &eframe::egui::Context) {
        let Some(job) = &self.wb.exports.pdf_job else {
            return;
        };
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(novo_pdf::PdfError::Io(
                std::io::Error::other("the export worker stopped without an answer"),
            )),
        };
        let job = self.wb.exports.pdf_job.take().expect("checked above");
        self.finish_pdf_export(result, &job.path, job.replaced, &job.summary, job.appendix);
        self.next_pdf_part();
    }
}

/// A PDF export running on a worker thread.
pub(in crate::app) struct PdfJob {
    rx: std::sync::mpsc::Receiver<Result<(), novo_pdf::PdfError>>,
    path: PathBuf,
    replaced: bool,
    summary: Summary,
    appendix: bool,
}

/// Bytes KoperCAD puts in every PDF it writes, and the ones it wrote under
/// its earlier name.
const OUR_PRODUCERS: [&[u8]; 2] = [b"/Producer (KoperCAD)", b"/Producer (NovoElectric)"];

/// Whether `path` is a PDF this app wrote and nobody changed since, so
/// replacing it loses nothing the user made. A viewer that saves comments
/// or markup appends an incremental update with its own `%%EOF` and keeps
/// our Producer, so a second `%%EOF` means the file is the user's now.
fn is_ours(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| {
        let count = |pattern: &[u8]| {
            bytes
                .windows(pattern.len())
                .filter(|w| *w == pattern)
                .count()
        };
        OUR_PRODUCERS.iter().map(|p| count(p)).sum::<usize>() == 1 && count(b"%%EOF") == 1
    })
}

const OWNER_MARK: &[u8] = b"\n%KoperCAD-project: ";

/// A short stable tag of a project file's path (FNV-1a, 64 bit). The PDF
/// carries this and never the path itself, which would hand the sender's
/// user name and folders to whoever receives the PDF.
pub(super) fn owner_tag(project: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in project.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The comment line after `%%EOF` that tags the project file a PDF came from.
fn owner_line(project: &Path) -> Vec<u8> {
    let mut line = OWNER_MARK.to_vec();
    line.extend_from_slice(owner_tag(project).as_bytes());
    line.push(b'\n');
    line
}

/// The project tag in `path`, when it is one of our PDFs that carries one.
fn owner_of(path: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let at = bytes
        .windows(OWNER_MARK.len())
        .rposition(|w| w == OWNER_MARK)?;
    let rest = &bytes[at + OWNER_MARK.len()..];
    let end = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
    Some(rest[..end].to_vec())
}

/// [`replaceable_path`] for a saved project: a PDF tagged with another
/// project file is not ours to replace. One with no tag (written before
/// this) is claimed.
pub(super) fn replaceable_path_for(path: &Path, owner: Option<&Path>) -> PathBuf {
    let Some(owner) = owner else {
        return replaceable_path(path);
    };
    let tag = owner_tag(owner).into_bytes();
    first_free(path, |candidate| {
        is_ours(candidate) && owner_of(candidate).is_none_or(|o| o == tag)
    })
}

/// `path` itself when it is free or ours to replace, else the first free or
/// ours of `<stem> 2.pdf`, `<stem> 3.pdf`...
pub(super) fn replaceable_path(path: &Path) -> PathBuf {
    first_free(path, is_ours)
}

fn first_free(path: &Path, replaceable: impl Fn(&Path) -> bool) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map_or_else(|| "pdf".to_owned(), |e| e.to_string_lossy().into_owned());
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            path.to_owned()
        } else {
            path.with_file_name(format!("{stem} {n}.{ext}"))
        };
        if !candidate.exists() || replaceable(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Whether `path` is a DXF this app wrote and no CAD program saved since
/// (a CAD program rewrites the header and drops the producer comment).
fn dxf_is_ours(path: &Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(64).read_to_end(&mut head))
        .is_ok_and(|_| novo_interop::dxf::is_written_by_us(&head))
}

/// The DXF of a plate sheet: `path` itself when it is free or ours to
/// replace, else `<stem> (2).dxf`, `<stem> (3).dxf`... (a plain number is
/// the door sheet's, `plate 2.dxf`).
pub(super) fn replaceable_dxf_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            path.to_owned()
        } else {
            path.with_file_name(format!("{stem} ({n}).dxf"))
        };
        if !candidate.exists() || dxf_is_ours(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Writes `bytes` to a temporary file beside `path`, then renames it over
/// `path`. The temporary file is removed when anything fails.
pub(super) fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.part", std::process::id()));
    let temp = path.with_file_name(name);
    let written = std::fs::write(&temp, bytes).and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// `<dir>/<name>.pdf`, or `<name> 2.pdf`, `<name> 3.pdf`... when taken, so
/// an untitled project never replaces another project's PDF.
pub(super) fn free_path(dir: &Path, name: &str) -> PathBuf {
    let base = Path::new(&super::project_file_name(name))
        .with_extension("")
        .to_string_lossy()
        .into_owned();
    let mut n = 1;
    loop {
        let file = if n == 1 {
            format!("{base}.pdf")
        } else {
            format!("{base} {n}.pdf")
        };
        let path = dir.join(file);
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod options;
    mod three_d;

    #[test]
    fn only_our_own_pdfs_are_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Plant.pdf");
        assert_eq!(replaceable_path(&path), path, "free");

        let project = novo_core::Project::new("Plant");
        let ours = novo_pdf::export_pdf_with_art(
            &project,
            &Default::default(),
            &novo_canvas::model::PlaceholderArt,
        )
        .unwrap();
        write_replacing(&path, &ours).unwrap();
        assert!(is_ours(&path));
        assert_eq!(replaceable_path(&path), path, "ours");

        std::fs::write(&path, b"%PDF-1.7 the user's own drawing").unwrap();
        let next = dir.path().join("Plant 2.pdf");
        assert_eq!(replaceable_path(&path), next, "theirs stays");
        write_replacing(&next, &ours).unwrap();
        assert_eq!(
            replaceable_path(&path),
            next,
            "and the next export reuses ours"
        );
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"%PDF-1.7 the user's own drawing"
        );
    }

    #[test]
    fn two_projects_with_one_file_name_keep_their_own_pdfs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Pump.pdf");
        let project = novo_core::Project::new("Pump");
        let mut bytes = novo_pdf::export_pdf_with_art(
            &project,
            &Default::default(),
            &novo_canvas::model::PlaceholderArt,
        )
        .unwrap();
        let a = Path::new("D:\\A\\Pump.novo");
        let b = Path::new("D:\\B\\Pump.novo");
        assert_eq!(replaceable_path_for(&path, Some(a)), path, "free");
        bytes.extend_from_slice(&owner_line(a));
        write_replacing(&path, &bytes).unwrap();
        assert!(is_ours(&path), "the owner line keeps it ours");
        assert_eq!(replaceable_path_for(&path, Some(a)), path, "A again");
        let second = dir.path().join("Pump 2.pdf");
        assert_eq!(
            replaceable_path_for(&path, Some(b)),
            second,
            "B steps aside"
        );
        let mut for_b = bytes.clone();
        let cut = for_b.len() - owner_line(a).len();
        for_b.truncate(cut);
        for_b.extend_from_slice(&owner_line(b));
        write_replacing(&second, &for_b).unwrap();
        assert_eq!(replaceable_path_for(&path, Some(b)), second, "B again");
        assert_eq!(replaceable_path_for(&path, Some(a)), path, "A unchanged");
    }

    #[test]
    fn an_export_marked_up_in_a_viewer_is_the_users() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Plant.pdf");
        let project = novo_core::Project::new("Plant");
        let mut bytes = novo_pdf::export_pdf_with_art(
            &project,
            &Default::default(),
            &novo_canvas::model::PlaceholderArt,
        )
        .unwrap();
        // What a viewer's "Save" appends after adding a comment.
        bytes.extend_from_slice(
            b"\n99 0 obj\n<< /Type /Annot /Subtype /Text /Contents (check K1) >>\nendobj\n\
              xref\n99 1\n0000000000 00000 n \ntrailer\n<< /Size 100 >>\nstartxref\n0\n%%EOF\n",
        );
        std::fs::write(&path, &bytes).unwrap();
        assert!(!is_ours(&path));
        assert_eq!(replaceable_path(&path), dir.path().join("Plant 2.pdf"));
    }

    #[test]
    fn a_failed_write_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the PDF should go: the rename cannot replace it.
        let path = dir.path().join("Plant.pdf");
        std::fs::create_dir(&path).unwrap();
        assert!(write_replacing(&path, b"%PDF").is_err());
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("Plant.pdf")]);
    }

    #[test]
    fn an_untitled_export_never_takes_a_used_name() {
        let dir = tempfile::tempdir().unwrap();
        let first = free_path(dir.path(), "Pumps: v1");
        assert_eq!(first, dir.path().join("Pumps_ v1.pdf"));
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(
            free_path(dir.path(), "Pumps: v1"),
            dir.path().join("Pumps_ v1 2.pdf")
        );
    }
}
