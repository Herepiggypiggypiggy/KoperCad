//! The page on screen as a picture: `export.svg_page` and `export.png_page` write it beside the
//! project file (`Plant - 3.svg`), `edit.copy_picture` puts it on the clipboard for a mail or a
//! report. The picture is the printed page, black on white, with its frame and title block; it
//! is drawn by `novo_pdf::page_image` from what the PDF prints.
//!
//! Where the user finds it: File > Export... > Drawings, or Ctrl+K "copy page as picture".

use std::path::{Path, PathBuf};

use eframe::egui;
use novo_canvas::model::PlaceholderArt;
use novo_pdf::{DrawnSheet, PageSet, page_image};

use super::{Level, NovoApp};

/// Dots per inch of a PNG file, as sharp as a print.
const FILE_DPI: u32 = 300;
/// Dots per inch on the clipboard: sharp in a letter, and small enough to send.
const COPY_DPI: u32 = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Svg,
    Png,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Format::Svg => "svg",
            Format::Png => "png",
        }
    }

    fn bytes(self, sheet: &DrawnSheet) -> Vec<u8> {
        match self {
            Format::Svg => page_image::svg(sheet).into_bytes(),
            Format::Png => page_image::pixels(sheet, FILE_DPI).png(),
        }
    }
}

impl NovoApp {
    /// The page on screen as it prints; a generated page can have more sheets.
    fn printed_page(&mut self) -> Result<Vec<DrawnSheet>, String> {
        let page = self.current_page.ok_or("Open a page first")?;
        // The look the person chose for the PDF; pages that go behind the drawing stay out.
        let mut choice = self.settings.pdf_choice.clone();
        choice.checks_appendix = false;
        choice.cabinet_picture = false;
        choice.review_notes = false;
        let options = self.pdf_options_for(PageSet::Pages(vec![page]), &choice, None);
        let project = self.machine().ok_or("Open a project first")?;
        let mut reports = novo_reports::LiveReports::standard();
        let art = self
            .library()
            .map(|lib| novo_editor::art::LibraryArt::new(lib, options.style.symbol));
        match &art {
            Some(art) => novo_pdf::draw_sheets(&project, &options, art, &mut reports),
            None => novo_pdf::draw_sheets(&project, &options, &PlaceholderArt, &mut reports),
        }
        .map_err(|e| e.to_string())
    }

    /// Writes the page on screen beside the project file; the files written.
    pub(super) fn export_page_picture(&mut self, format: Format) -> Vec<PathBuf> {
        let Some((dir, stem)) = self.export_place() else {
            self.message(Level::Error, "Could not find the Documents folder");
            return Vec::new();
        };
        self.export_page_picture_to(format, &dir, &stem)
    }

    pub(super) fn export_page_picture_to(
        &mut self,
        format: Format,
        dir: &Path,
        stem: &str,
    ) -> Vec<PathBuf> {
        let (job, title) = match format {
            Format::Svg => ("export.svg", "SVG export failed"),
            Format::Png => ("export.png", "PNG export failed"),
        };
        let sheets = match self.printed_page() {
            Ok(sheets) => sheets,
            Err(e) => {
                self.job_fail(job, title, Level::Error, e);
                return Vec::new();
            }
        };
        let mut written = Vec::new();
        for sheet in &sheets {
            let name = novo_interop::bridge::page_file_name(stem, &sheet.name);
            let name = Path::new(name.trim_end_matches(".dxf"))
                .as_os_str()
                .to_owned();
            // Not `with_extension`: a page can be called 3.1.
            let mut file = name;
            file.push(".");
            file.push(format.extension());
            let path = super::dxf::replaceable_path(&dir.join(file), page_image::is_written_by_us);
            if let Err(e) = super::dxf::write_replacing(&path, &format.bytes(sheet)) {
                let text = format!("Could not write {}: {e}", path.display());
                self.job_fail_at(job, title, Level::Error, text, &path);
                return written;
            }
            written.push(path);
        }
        if let Some(last) = written.last() {
            self.job_ok(job);
            let shown = match written.as_slice() {
                [one] => one.display().to_string(),
                many => format!("{} sheets to {}", many.len(), dir.display()),
            };
            self.message_file(format!("Exported {shown}"), last);
            self.wb.exports.last = Some(last.clone());
        }
        written
    }

    /// Puts the page on screen on the clipboard as a picture.
    pub(super) fn copy_page_picture(&mut self, ctx: &egui::Context) {
        let sheets = match self.printed_page() {
            Ok(sheets) => sheets,
            Err(e) => {
                self.message(Level::Error, format!("Copy page as picture: {e}"));
                return;
            }
        };
        let Some(sheet) = sheets.first() else {
            self.message(Level::Info, "This page has nothing to copy");
            return;
        };
        let picture = page_image::pixels(sheet, COPY_DPI);
        ctx.copy_image(egui::ColorImage::from_rgb(
            [picture.width, picture.height],
            &picture.rgb,
        ));
        let name = &sheet.name;
        self.message(
            Level::Info,
            if sheets.len() > 1 {
                format!("Sheet {name} is on the clipboard as a picture")
            } else {
                format!("Page {name} is on the clipboard as a picture")
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::Format;
    use crate::actions::Action;
    use crate::app::gate1_tests::Drive;

    #[test]
    fn the_page_is_written_beside_the_project_and_only_our_own_file_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Drive::new(&dir.path().join("untitled"));
        let ctx = d.ctx.clone();
        d.app.run(&ctx, Action::NewProject);
        d.frame();
        d.place("coil", 80.0, 48.0);
        d.frame();
        for id in ["export.svg_page", "export.png_page", "edit.copy_picture"] {
            assert!(crate::app::workbench::app_runs(id), "{id}");
        }
        let out = dir.path().join("out");
        let svg = d.app.export_page_picture_to(Format::Svg, &out, "Plant");
        assert_eq!(svg, [out.join("Plant - 1.svg")]);
        let text = std::fs::read_to_string(&svg[0]).unwrap();
        assert!(text.contains(">-K1</text>"), "the tag is in it as text");
        // Ours is replaced, somebody else's is not.
        let again = d.app.export_page_picture_to(Format::Svg, &out, "Plant");
        assert_eq!(again, svg);
        std::fs::write(&svg[0], "<svg/>").unwrap();
        let beside = d.app.export_page_picture_to(Format::Svg, &out, "Plant");
        assert_eq!(beside, [out.join("Plant - 1 2.svg")]);
        assert_eq!(std::fs::read_to_string(&svg[0]).unwrap(), "<svg/>");
        let png = d.app.export_page_picture_to(Format::Png, &out, "Plant");
        let bytes = std::fs::read(&png[0]).unwrap();
        assert!(bytes.starts_with(b"\x89PNG"));
    }
}
