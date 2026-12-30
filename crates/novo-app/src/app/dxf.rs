//! DXF export in the app (novo-interop, WS-24). One page goes to
//! `<project> - <page>.dxf` next to the project file; all pages go to a
//! folder `<project> DXF` beside it. A project with no file yet uses
//! `<Documents>\KoperCAD`. Millimetres, no dialog: the file opens upright in
//! any CAD program.
//!
//! Only a DXF KoperCAD wrote (its leading comment) is ever replaced: a
//! user's own file of the same name stays, and the export takes `<name> 2.dxf`.

use std::path::{Path, PathBuf};

use novo_core::{Command, PageId, Value};
use novo_interop::underlay as bg;

use super::{Level, NovoApp, projects_dir};

/// What a DXF background import left out, listed after it.
#[derive(Clone, Debug, Default)]
pub(crate) struct DxfReport {
    pub(super) name: String,
    pub(super) shapes: usize,
    pub(super) skipped: Vec<(String, usize)>,
    pub(super) warnings: Vec<String>,
}

/// Which pages the File menu asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DxfScope {
    CurrentPage,
    AllPages,
}

impl NovoApp {
    /// Exports to the default place (see the module notes); returns the
    /// files written.
    pub(super) fn export_dxf(&mut self, scope: DxfScope) -> Vec<PathBuf> {
        if self.project_name().is_none() {
            return Vec::new();
        }
        let Some((dir, stem)) = self.export_place() else {
            self.job_fail(
                "export.dxf",
                "DXF export failed",
                Level::Error,
                "Could not find the Documents folder",
            );
            return Vec::new();
        };
        self.export_dxf_to(scope, &dir, &stem)
    }

    /// The folder and the first part of the name of a drawing file: those of the project file, or
    /// the Documents folder and the project name when it has none yet.
    pub(super) fn export_place(&self) -> Option<(PathBuf, String)> {
        let name = self.project_name()?;
        let file = self.backend.file().filter(|_| !self.backend.is_untitled());
        match &file {
            Some(file) => Some((
                file.parent().map(Path::to_path_buf).unwrap_or_default(),
                file.file_stem()
                    .map_or(name, |s| s.to_string_lossy().into_owned()),
            )),
            None => Some((projects_dir()?, name)),
        }
    }

    /// Exports into `dir` (a folder `<stem> DXF` inside it for all pages).
    pub(super) fn export_dxf_to(
        &mut self,
        scope: DxfScope,
        dir: &Path,
        stem: &str,
    ) -> Vec<PathBuf> {
        let pages: Vec<PageId> = match scope {
            DxfScope::CurrentPage => self.current_page.into_iter().collect(),
            DxfScope::AllPages => self
                .backend
                .document()
                .map(|d| d.project().pages_in_order().iter().map(|p| p.id).collect())
                .unwrap_or_default(),
        };
        if pages.is_empty() {
            self.message(Level::Info, "There is no page to export");
            return Vec::new();
        }
        let target = match scope {
            DxfScope::CurrentPage => dir.to_path_buf(),
            DxfScope::AllPages => dir.join(format!("{} DXF", safe(stem))),
        };
        let style = crate::theme::model_style();
        let mut jobs = Vec::new();
        {
            let Some(doc) = self.backend.document() else {
                return Vec::new();
            };
            let art = self
                .library()
                .map(|lib| novo_editor::art::LibraryArt::new(lib, style.symbol));
            for id in pages {
                let Some(page) = doc.project().page(id) else {
                    continue;
                };
                let text = match &art {
                    Some(art) => novo_interop::bridge::page_dxf(doc.project(), id, art, style),
                    None => novo_interop::bridge::page_dxf(
                        doc.project(),
                        id,
                        &novo_canvas::model::PlaceholderArt,
                        style,
                    ),
                };
                if let Some(text) = text {
                    let file = novo_interop::bridge::page_file_name(stem, &page.name);
                    jobs.push((file, text));
                }
            }
        }
        let mut written = Vec::new();
        let mut replaced = false;
        for (file, text) in jobs {
            let path = replaceable_path(&target.join(file), novo_interop::dxf::is_written_by_us);
            replaced |= path.exists();
            if let Err(e) = write_replacing(&path, text.as_bytes()) {
                self.job_fail_at(
                    "export.dxf",
                    "DXF export failed",
                    Level::Error,
                    format!("Could not export {}: {e}", path.display()),
                    &path,
                );
                return written;
            }
            written.push(path);
        }
        let verb = if replaced { "Replaced" } else { "Exported" };
        let shown = match (scope, written.as_slice()) {
            (DxfScope::CurrentPage, [one]) => one.display().to_string(),
            _ => {
                let into = if replaced { "in" } else { "to" };
                format!("{} pages {into} {}", written.len(), target.display())
            }
        };
        match written.last() {
            Some(last) => {
                self.job_ok("export.dxf");
                self.message_file(format!("{verb} {shown}"), last)
            }
            None => self.message(Level::Info, format!("{verb} {shown}")),
        }
        if let Some(last) = written.last() {
            self.wb.exports.last = Some(last.clone());
        }
        written
    }
}

/// Whether a drawing's left edge and top (y up) are those of one drawn on a
/// sheet of `size`: a plate drawing runs down from y = 0, off the sheet.
fn on_sheet((left, top): (f64, f64), (width, height): (f64, f64)) -> bool {
    (-1.0..width).contains(&left) && (1.0..=height + 1.0).contains(&top)
}

impl NovoApp {
    /// Asks for a DXF and shows it under the current page.
    pub(super) fn import_dxf_background(&mut self) {
        let mut dialog = crate::dialogs::FileDialog::new()
            .set_title("Import DXF as background")
            .add_filter("DXF drawing", &["dxf"]);
        if let Some(dir) = projects_dir().filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            self.import_dxf_background_from(&path);
        }
    }

    /// Stores the DXF at `path` in the current page's properties (one undo
    /// step). It is reference geometry: no devices or wires come from it.
    pub fn import_dxf_background_from(&mut self, path: &Path) -> bool {
        let Some(page) = self.current_page else {
            self.message(Level::Info, "Open a page first");
            return false;
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let import = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| bg::import_underlay(&bytes, &name).map_err(|e| e.to_string()));
        let import = match import {
            Ok(import) => import,
            Err(e) => {
                self.job_fail_at(
                    "import.dxf",
                    "DXF import failed",
                    Level::Error,
                    format!("Could not import {name}: {e}"),
                    path,
                );
                return false;
            }
        };
        // A page KoperCAD exported goes back where it was drawn, at full size. Its
        // other drawings (a plate) have their own origin and go to the corner.
        let own = import.own_edges.and_then(|(left, top)| {
            let size = self
                .backend
                .document()?
                .project()
                .page(page)?
                .format
                .size_mm();
            on_sheet((left, top), size).then_some((left, size.1 - top))
        });
        let summary = format!(
            "{}. {}; View > Layers moves and scales it",
            import.summary(&name),
            if own.is_some() {
                "Placed where it was drawn"
            } else {
                "Placed at the page corner"
            }
        );
        let report =
            (!import.skipped.is_empty() || !import.warnings.is_empty()).then(|| DxfReport {
                name: name.clone(),
                shapes: import.entities,
                skipped: import
                    .skipped
                    .iter()
                    .map(|(k, n)| (k.clone(), *n))
                    .collect(),
                warnings: import.warnings.clone(),
            });
        let plan = self
            .backend
            .document()
            .and_then(|d| d.project().page(page))
            .and_then(novo_checks::plan::scale_of)
            .filter(|_| own.is_none());
        let mut commands: Vec<Command> = import
            .properties
            .into_iter()
            .map(|(key, value)| match own {
                Some((x, _)) if key == bg::KEY_DX => (key, Value::Float(x)),
                Some((_, y)) if key == bg::KEY_DY => (key, Value::Float(y)),
                _ => (key, value),
            })
            .map(|(key, value)| Command::SetProperty {
                target: page.into(),
                key: key.to_string(),
                value: Some(value),
            })
            .collect();
        // A floor plan page shows the drawing at its own scale.
        if let Some(scale) = plan {
            commands.push(Command::SetProperty {
                target: page.into(),
                key: bg::KEY_SCALE.into(),
                value: Some(novo_core::Value::Float(1.0 / scale)),
            });
        }
        self.run_background(Command::Batch {
            label: "Import DXF background".into(),
            commands,
        });
        self.job_ok("import.dxf");
        self.message(Level::Info, summary);
        self.wb.interop.dxf = report;
        self.learn_file(
            crate::app::learn::files::FileWork::Read,
            "file.import_dxf_background",
        );
        true
    }

    /// What the import left out, as a list: the status line only has room
    /// for the start of it.
    pub(super) fn dxf_report_dialog(&mut self, ctx: &eframe::egui::Context) {
        let Some(report) = &self.wb.interop.dxf else {
            return;
        };
        let mut close = false;
        let modal = super::panel::modal(ctx, "dxf_report", "DXF background", [420.0, 0.0], |ui| {
            ui.label(format!(
                "{} imported from {}",
                novo_interop::underlay::shape_count(report.shapes),
                report.name
            ));
            if !report.skipped.is_empty() {
                ui.add_space(6.0);
                novo_theme::widgets::section_label(ui, "Not imported");
                for (kind, n) in &report.skipped {
                    ui.label(format!("{n} {kind}"));
                }
            }
            if !report.warnings.is_empty() {
                ui.add_space(6.0);
                novo_theme::widgets::section_label(ui, "Notes");
                for w in &report.warnings {
                    ui.add(eframe::egui::Label::new(w).wrap());
                }
            }
            ui.add_space(8.0);
            close = ui.button("Close").clicked();
        });
        if close || modal.should_close() {
            self.wb.interop.dxf = None;
        }
    }

    pub(super) fn page_properties(&self) -> Option<&novo_core::Properties> {
        let page = self.current_page?;
        Some(&self.backend.document()?.project().page(page)?.properties)
    }

    pub(super) fn has_background(&self) -> bool {
        self.page_properties()
            .is_some_and(|p| bg::stored_text(p).is_some())
    }

    pub(super) fn background_shown(&self) -> bool {
        self.page_properties().is_some_and(bg::is_visible)
    }

    pub(super) fn toggle_background(&mut self) {
        let Some(page) = self.current_page else {
            return;
        };
        if !self.has_background() {
            self.message(Level::Info, "This page has no DXF background".to_owned());
            return;
        }
        let show = !self.background_shown();
        self.run_background(Command::SetProperty {
            target: page.into(),
            key: bg::KEY_VISIBLE.into(),
            value: Some(Value::Bool(show)),
        });
    }

    pub(super) fn remove_background(&mut self) {
        let Some(page) = self.current_page else {
            return;
        };
        if !self.has_background() {
            self.message(Level::Info, "This page has no DXF background".to_owned());
            return;
        }
        let keys = [
            bg::KEY_DXF,
            bg::KEY_HEIGHT,
            bg::KEY_NAME,
            bg::KEY_DX,
            bg::KEY_DY,
            bg::KEY_SCALE,
            bg::KEY_VISIBLE,
        ];
        self.run_background(Command::Batch {
            label: "Remove DXF background".into(),
            commands: keys
                .into_iter()
                .map(|key| Command::SetProperty {
                    target: page.into(),
                    key: key.into(),
                    value: None,
                })
                .collect(),
        });
    }

    pub(super) fn run_background(&mut self, command: Command) {
        if let Some(Err(e)) = self.execute(command) {
            self.job_fail(
                "import.dxf_background",
                "Background change failed",
                Level::Error,
                format!("Could not change the background: {e}"),
            );
        }
    }

    /// Hands the shown page's background to the canvas before it draws.
    /// The drawing is parsed only when the page or the project changed.
    pub(super) fn update_underlay(&mut self) {
        let Some(page) = self.current_page else {
            return;
        };
        let Some(project) = self.backend.document().map(|d| d.project()) else {
            return;
        };
        let revision = project.revision();
        let seen = self.wb.underlay_seen;
        let key = match seen {
            Some((p, r, key)) if p == page && r == revision => key,
            _ => project
                .page(page)
                .and_then(|p| bg::cache_key(&p.properties)),
        };
        self.wb.underlay_seen = Some((page, revision, key));
        let props = project.page(page).map(|p| &p.properties);
        if let Some(view) = self.canvas.schematic() {
            view.set_underlay(key, || props.and_then(bg::underlay_of));
        }
    }
}

/// `stem` without characters Windows does not allow in a folder name.
fn safe(stem: &str) -> String {
    let name = novo_interop::bridge::page_file_name(stem, "");
    name.trim_end_matches(".dxf").to_string()
}

/// `path` when it is free or ours to replace, else the first free or ours
/// of `<stem> 2.dxf`, `<stem> 3.dxf`... `ours` tells from its content whether KoperCAD wrote a file.
pub(super) fn replaceable_path(path: &Path, ours: impl Fn(&[u8]) -> bool) -> PathBuf {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            path.to_owned()
        } else {
            path.with_file_name(format!("{stem} {n}.{extension}"))
        };
        if !candidate.exists() || std::fs::read(&candidate).is_ok_and(|b| ours(&b)) {
            return candidate;
        }
        n += 1;
    }
}

/// Writes `bytes` to a temporary file beside `path`, then renames it over
/// `path`; the temporary file is removed when anything fails.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_dxf_files_are_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Plant - 1.dxf");
        assert_eq!(
            replaceable_path(&path, novo_interop::dxf::is_written_by_us),
            path,
            "free"
        );

        let ours = novo_interop::dxf::write_dxf(&novo_interop::dxf::Drawing::default());
        std::fs::write(&path, ours).unwrap();
        assert_eq!(
            replaceable_path(&path, novo_interop::dxf::is_written_by_us),
            path,
            "ours"
        );

        std::fs::write(&path, "0\r\nSECTION\r\n").unwrap();
        assert_eq!(
            replaceable_path(&path, novo_interop::dxf::is_written_by_us),
            dir.path().join("Plant - 1 2.dxf"),
            "the user's own file stays"
        );
    }

    #[test]
    fn only_a_drawing_from_a_sheet_goes_back_where_it_was() {
        let a3 = (420.0, 297.0);
        assert!(on_sheet((20.0, 267.0), a3));
        // A plate drawing: origin at its top-left corner, everything below it.
        assert!(!on_sheet((0.0, 0.0), a3));
        assert!(!on_sheet((-40.0, 0.0), a3));
        // From a bigger sheet than this one.
        assert!(!on_sheet((20.0, 500.0), a3));
    }

    #[test]
    fn folder_names_are_safe() {
        assert_eq!(safe("A/B"), "A_B");
    }
}
